//! Where a plugin calculates. It can reach nothing but its own memory, and it is
//! stopped when it takes too long, too much, or when nobody waits any more.
use crate::{
    Library, Plugin,
    answer::{Answer, BYTES, BYTES_FOR_PAGE},
    fields,
};
use compguru_net::{Diagnostic, Result, fail};
use serde::Serialize;
use serde_json::{
    Map, Value,
    value::{RawValue, to_raw_value},
};
use std::time::{Duration, Instant};
use wasmi::{
    CompilationMode, Config, EnforcedLimits, Engine, ExternType, Instance, Linker, Module, Store,
    StoreLimits, StoreLimitsBuilder, TypedFunc, TypedResumableCall, ValType, WasmParams,
    WasmResults,
};

/// Asked often: yes when nobody waits for the answer.
pub type Stop<'a> = &'a dyn Fn() -> bool;

/// Compiled, it takes far more than that.
const CODE: usize = 2 << 20;
const MEMORY: usize = 128 << 20;
/// Steps between two looks at the time and at `Stop`: some hundredths of a second.
const SLICE: u64 = 20_000_000;
/// For one question, with all that other plugins do for it.
pub const TIME: Duration = Duration::from_secs(20);
/// One plugin asks another, and that one the next.
const DEEP: usize = 8;
/// Questions of plugins to plugins for one question of the person.
const ASKED: usize = 1000;

fn engine() -> Engine {
    let mut config = Config::default();
    config
        .consume_fuel(true)
        .allow_start_fn(false)
        // A block with 32 results turns each branch of 4 bytes into 2,000.
        .wasm_multi_value(false)
        .ignore_custom_sections(true)
        // All of it is looked at before anything runs.
        .compilation_mode(CompilationMode::Eager)
        .enforced_limits(EnforcedLimits::strict())
        .set_max_recursion_depth(2000)
        .set_max_cached_stacks(1);
    Engine::new(&config)
}

fn module(engine: &Engine, code: &[u8]) -> Result<Module> {
    if code.len() > CODE {
        return fail("library_size", "");
    }
    let broken = || Diagnostic::new("plugin_broken", "");
    let module = Module::new(engine, code).map_err(|_| broken())?;
    // Nothing is given to it, so it may not ask for anything.
    if module.imports().next().is_some() {
        return fail("plugin_reaches_out", "");
    }
    use ValType::{I32, I64};
    let function = |name: &str, takes: &[ValType], gives: &[ValType]| match module.get_export(name)
    {
        Some(ExternType::Func(f)) => f.params() == takes && f.results() == gives,
        _ => false,
    };
    let memory = matches!(module.get_export("memory"), Some(ExternType::Memory(_)));
    if !memory || !function("room", &[I32], &[I32]) || !function("answer", &[I32, I32], &[I64]) {
        return Err(broken());
    }
    Ok(module)
}

/// Whether it can run at all. Nothing of it runs here.
pub(crate) fn check(code: &[u8]) -> Result<()> {
    module(&engine(), code).map(|_| ())
}

/// What is left for one question.
struct Budget<'a> {
    end: Instant,
    asked: usize,
    /// Bytes of one answer, and of one question.
    most: usize,
    /// Bytes of answers that wait for the plugins that have asked for them.
    held: usize,
    stop: Stop<'a>,
}

/// As the plugin reads it. What other plugins have said stays text.
#[derive(Serialize)]
struct Question<'a> {
    command: &'a str,
    language: &'a str,
    body: Option<&'a RawValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    answers: Vec<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep: Option<Box<RawValue>>,
}

fn raw(value: &impl Serialize) -> Result<Box<RawValue>> {
    to_raw_value(value).map_err(|_| Diagnostic::new("plugin_answer", ""))
}

impl Budget<'_> {
    fn look(&self) -> Result<()> {
        if (self.stop)() {
            return fail("stopped", "");
        }
        if Instant::now() >= self.end {
            return fail("plugin_slow", "");
        }
        Ok(())
    }
}

struct Room {
    store: Store<StoreLimits>,
    instance: Instance,
}

fn broken(_: wasmi::Error) -> Diagnostic {
    Diagnostic::new("plugin_broken", "")
}

impl Room {
    fn new(code: &[u8]) -> Result<Self> {
        let engine = engine();
        let module = module(&engine, code)?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(MEMORY)
            .table_elements(100_000)
            .instances(1)
            .tables(4)
            .memories(1)
            .build();
        let mut store = Store::new(&engine, limits);
        store.limiter(|limits| limits);
        store.set_fuel(SLICE).map_err(broken)?;
        let instance = Linker::new(&engine)
            .instantiate_and_start(&mut store, &module)
            .map_err(broken)?;
        Ok(Self { store, instance })
    }

    fn call<P: WasmParams, R: WasmResults>(
        &mut self,
        name: &str,
        params: P,
        budget: &Budget<'_>,
    ) -> Result<R> {
        let function: TypedFunc<P, R> = self
            .instance
            .get_typed_func(&self.store, name)
            .map_err(broken)?;
        self.store.set_fuel(SLICE).map_err(broken)?;
        let mut call = function
            .call_resumable(&mut self.store, params)
            .map_err(broken)?;
        loop {
            call = match call {
                TypedResumableCall::Finished(result) => return Ok(result),
                // It has nobody to call.
                TypedResumableCall::HostTrap(_) => return fail("plugin_broken", ""),
                TypedResumableCall::OutOfFuel(rest) => {
                    budget.look()?;
                    let fuel = rest.required_fuel().max(SLICE);
                    self.store.set_fuel(fuel).map_err(broken)?;
                    rest.resume(&mut self.store).map_err(broken)?
                }
            }
        }
    }

    fn ask(&mut self, question: &str, budget: &Budget<'_>) -> Result<Answer> {
        let long = || Diagnostic::new("plugin_question", "");
        if question.len() > budget.most {
            return Err(long());
        }
        let length = i32::try_from(question.len()).map_err(|_| long())?;
        let at: i32 = self.call("room", length, budget)?;
        let memory = self.instance.get_memory(&self.store, "memory");
        let memory = memory.ok_or_else(|| Diagnostic::new("plugin_broken", ""))?;
        let wrong = |_| Diagnostic::new("plugin_broken", "");
        memory
            .write(&mut self.store, at as u32 as usize, question.as_bytes())
            .map_err(wrong)?;
        let packed: i64 = self.call("answer", (at, length), budget)?;
        let (at, length) = ((packed as u64 >> 32) as usize, packed as u32 as usize);
        if length > budget.most {
            return fail("plugin_answer", format!("{} MB", budget.most >> 20));
        }
        let wrong = |why: &str| Diagnostic::new("plugin_answer", why);
        let bytes = memory.data(&self.store).get(at..at + length);
        let bytes = bytes.ok_or_else(|| wrong("outside of the memory"))?;
        // Where the fault is, and not the words of the plugin.
        let place = |e: serde_json::Error| wrong(&format!("JSON, column {}", e.column()));
        let answer: Answer = serde_json::from_slice(bytes).map_err(place)?;
        answer.fits().map_err(|rule| wrong(&rule))?;
        Ok(answer)
    }
}

/// One question to one plugin. It begins anew each time, so the same question
/// always has the same answer.
fn answered(
    library: &Library,
    plugin: &Plugin,
    mut question: Question<'_>,
    deep: usize,
    budget: &mut Budget<'_>,
) -> Result<Answer> {
    loop {
        budget.look()?;
        let text = raw(&question)?;
        budget.held -= weight(&question.answers);
        question.answers.clear();
        let mut answer = Room::new(&plugin.code)?.ask(text.get(), budget)?;
        let Some(asked) = answer.ask.take() else {
            return Ok(answer);
        };
        for one in asked {
            budget.asked += 1;
            if deep == DEEP || budget.asked > ASKED {
                return fail("plugin_circle", "");
            }
            let of = match one.plugin.split_once('/') {
                None => Some((library, &*one.plugin)),
                Some((id, plugin)) => {
                    let mut all = library.libraries.iter();
                    all.find(|l| l.id == id).map(|l| (l, plugin))
                }
            };
            let found = of.and_then(|(l, id)| Some((l, l.plugins.iter().find(|p| p.id == id)?)));
            let Some((library, plugin)) = found else {
                return fail("plugin_missing", one.plugin);
            };
            let inner = Question {
                command: &one.command,
                language: question.language,
                body: one.body.as_deref(),
                answers: vec![],
                keep: None,
            };
            let answer = raw(&answered(library, plugin, inner, deep + 1, budget)?)?;
            budget.held += answer.get().len();
            if budget.held > budget.most {
                return fail("plugin_question", "");
            }
            question.answers.push(answer);
        }
        question.keep = answer.keep;
    }
}

fn weight(answers: &[Box<RawValue>]) -> usize {
    answers.iter().map(|a| a.get().len()).sum()
}

/// What the plugin says to the person who has filled in its fields. `language` is
/// `en` or `uk`.
pub fn run(
    library: &Library,
    plugin: &str,
    language: &str,
    body: &Map<String, Value>,
    stop: Stop<'_>,
) -> Result<Answer> {
    run_within(TIME, library, plugin, language, body, stop)
}

/// The same with another limit of time.
pub fn run_within(
    time: Duration,
    library: &Library,
    plugin: &str,
    language: &str,
    body: &Map<String, Value>,
    stop: Stop<'_>,
) -> Result<Answer> {
    let found = library.plugins.iter().find(|p| p.id == plugin);
    let known = found.and_then(|p| Some((p, p.fields.as_ref()?)));
    let Some((plugin, fields)) = known else {
        return fail("plugin_missing", plugin);
    };
    let body = raw(&fields::filled(fields, body)?)?;
    let answer = asked(time, library, plugin, language, ("run", &body), BYTES, stop)?;
    // `data` is for plugins. A person cannot read it.
    match answer.data {
        Some(_) => fail("plugin_answer", "data is for plugins and pages"),
        None => Ok(answer),
    }
}

/// What the plugin says to its own page: `data` or `trouble`.
pub fn ask(
    library: &Library,
    plugin: &str,
    language: &str,
    command: &str,
    body: Option<&RawValue>,
    stop: Stop<'_>,
) -> Result<Answer> {
    let mut plugins = library.plugins.iter();
    let Some(plugin) = plugins.find(|p| p.id == plugin && p.page.is_some()) else {
        return fail("plugin_missing", plugin);
    };
    let empty = RawValue::from_string("{}".into()).expect("JSON");
    let body = body.unwrap_or(&empty);
    let asked = asked(
        TIME,
        library,
        plugin,
        language,
        (command, body),
        BYTES_FOR_PAGE,
        stop,
    );
    let answer = asked?;
    match answer.show {
        Some(_) => fail("plugin_answer", "a page shows data"),
        None => Ok(answer),
    }
}

/// A question from outside, with its command and body.
fn asked(
    time: Duration,
    library: &Library,
    plugin: &Plugin,
    language: &str,
    (command, body): (&str, &RawValue),
    most: usize,
    stop: Stop<'_>,
) -> Result<Answer> {
    let question = Question {
        command,
        language: if language == "en" { "en" } else { "uk" },
        body: Some(body),
        answers: vec![],
        keep: None,
    };
    let mut budget = Budget {
        end: Instant::now() + time,
        asked: 0,
        most,
        held: 0,
        stop,
    };
    answered(library, plugin, question, 0, &mut budget)
}
