//! Libraries of the program: they are there in every project, and no project needs
//! them to be opened.
use super::{Store, replace};
use crate::{Result, Taken};
use compguru_board::{
    afp,
    doc::Board,
    run::{self, Stopped},
};
use compguru_net::{Diagnostic, Network, Node, fail};
use compguru_plugins::{
    Circuit, EXTENSION, Field, Library, Part, TIME, Table, Trouble, Words, ask,
    page::{self, Page},
    read, run_within,
};
use serde::Serialize;
use serde_json::{Map, Value, value::RawValue};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

/// More than anybody finds something in.
const MOST: usize = 200;
/// Bytes that one plugin may keep for the next time.
const KEPT: usize = 1 << 20;

#[derive(Debug, Default)]
pub(super) struct Plugins {
    /// Where the files are kept. Without it they live as long as the program.
    folder: Option<PathBuf>,
    /// Nothing until somebody asks for them.
    held: Mutex<Option<Held>>,
    /// What plugins have kept, by the name of the file, and whether it is written.
    notes: Mutex<HashMap<String, (String, bool)>>,
}

#[derive(Debug, Default)]
struct Held {
    libraries: BTreeMap<String, Arc<Library>>,
    broken: Vec<String>,
}

impl Plugins {
    fn path(folder: &Path, id: &str) -> PathBuf {
        folder.join(format!("{id}.{EXTENSION}"))
    }

    fn held(&self) -> MutexGuard<'_, Option<Held>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.get_or_insert_with(|| {
            let folder = self.folder.as_deref();
            folder.map(Held::read).unwrap_or_default()
        });
        held
    }

    fn get(&self, id: &str) -> Result<Arc<Library>> {
        let held = self.held();
        let found = held.as_ref().and_then(|h| h.libraries.get(id));
        found
            .cloned()
            .ok_or_else(|| Diagnostic::new("plugins_missing", id))
    }
}

/// The file of what a plugin keeps. Both IDs have no dots.
fn note(library: &str, plugin: &str) -> String {
    format!("{library}.{plugin}.json")
}

impl Plugins {
    fn notes(&self) -> MutexGuard<'_, HashMap<String, (String, bool)>> {
        self.notes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn place(&self) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join("kept"))
    }

    /// Writes what was kept since the last time.
    pub(super) fn write(&self) {
        let Some(folder) = self.place() else { return };
        let mut notes = self.notes();
        for (name, (text, written)) in notes.iter_mut().filter(|n| !n.1.1) {
            // It is only a convenience, and is tried again the next time.
            *written = std::fs::create_dir_all(&folder).is_ok()
                && replace(&folder.join(name), text.as_bytes()).is_ok();
        }
    }

    /// Everything that the plugins of a library have kept.
    fn forget(&self, library: &str) {
        let own = |name: &str| {
            name.strip_prefix(library)
                .is_some_and(|n| n.starts_with('.'))
        };
        self.notes().retain(|name, _| !own(name));
        let files = self
            .place()
            .and_then(|folder| std::fs::read_dir(folder).ok());
        for file in files.into_iter().flatten().flatten() {
            if own(&file.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(file.path());
            }
        }
    }
}

/// Whether both lead to one file. A disk may take `One` for `one`.
fn is(a: &Path, b: &Path) -> bool {
    let whole = |p: &Path| std::fs::canonicalize(p).ok();
    a == b || whole(a).is_some_and(|a| whole(b) == Some(a))
}

impl Held {
    /// A file that cannot be read stays where it is, and the person hears of it.
    fn read(folder: &Path) -> Self {
        let mut all = Self::default();
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
        for path in files.map(|f| f.path()) {
            if path.extension().is_none_or(|e| e != EXTENSION) {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap_or_default();
            match read(&bytes) {
                Ok(library) if is(&Plugins::path(folder, &library.id), &path) => {
                    let id = library.id.clone();
                    all.libraries.insert(id, Arc::new(library));
                }
                _ => {
                    let name = path.file_name().unwrap_or_default();
                    all.broken.push(name.to_string_lossy().into_owned());
                }
            }
        }
        all.broken.sort();
        all
    }
}

/// A library as the page shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Told {
    pub id: String,
    pub name: Words,
    pub version: String,
    pub author: String,
    pub licence: String,
    pub about: Words,
    pub blocks: Vec<Named>,
    pub plugins: Vec<Tool>,
    /// The names of those that lie inside, all the way down.
    pub inside: Vec<Words>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tool {
    pub id: String,
    pub name: Words,
    pub about: Words,
    pub fields: Vec<Field>,
    /// It has a page of its own in place of them. Another one has another mark.
    pub page: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct List {
    pub libraries: Vec<Told>,
    /// Files that could not be read.
    pub broken: Vec<String>,
}

/// A file that a person has chosen. Nothing has happened yet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Seen {
    pub library: Told,
    /// The version that is there now, if there is one.
    pub now: Option<String>,
    pub older: bool,
    /// It is there already, just as it is in the file.
    pub same: bool,
}

/// What a plugin has said to its page.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    Data(Box<RawValue>),
    Trouble(Trouble),
}

/// What a plugin has said, ready to be drawn.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    Show(Vec<Shown>),
    Trouble(Trouble),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Shown {
    Circuit(Placed),
    Part(Part),
}

/// A circuit that does what its table says.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed {
    #[serde(rename = "as")]
    kind: &'static str,
    pub name: String,
    pub board: Board,
}

fn told(library: &Library) -> Told {
    fn below(library: &Library, all: &mut Vec<Words>) {
        for l in &library.libraries {
            all.push(l.name.clone());
            below(l, all);
        }
    }
    let mut inside = vec![];
    below(library, &mut inside);
    let blocks = library.blocks.iter().map(|b| Named {
        id: b.id.clone(),
        name: b.name.clone(),
    });
    let tools = library.plugins.iter().filter_map(|p| {
        let page = p.page_mark().map(str::to_owned);
        // The others are for plugins only.
        (page.is_some() || p.fields.is_some()).then(|| Tool {
            id: p.id.clone(),
            name: p.name.clone(),
            about: p.about.clone(),
            fields: p.fields.clone().unwrap_or_default(),
            page,
        })
    });
    Told {
        id: library.id.clone(),
        name: library.name.clone(),
        version: library.version.to_string(),
        author: library.author.clone(),
        licence: library.licence.clone(),
        about: library.about.clone(),
        blocks: blocks.collect(),
        plugins: tools.collect(),
        inside,
    }
}

/// The gates of a plugin as a drawing. It has to do what the plugin says that it
/// does, on the sheet and not only in thought.
fn placed(circuit: Circuit, stop: &dyn Fn() -> bool) -> Result<Placed> {
    let Circuit {
        name,
        network,
        table,
    } = circuit;
    let wanted: Vec<&String> = table.inputs.iter().chain(&table.outputs).collect();
    // The drawing is made as for AFDK, which knows few names. So the lines get plain
    // ones for that time.
    let plain = |i: usize| format!("L{i}_");
    let nodes = network.nodes().iter().map(|n| {
        let at = wanted.iter().position(|w| *w == n.label());
        let ends = matches!(n.op.as_str(), "INPUT" | "OUTPUT");
        Node {
            name: at.filter(|_| ends).map(plain).unwrap_or_default(),
            ..n.clone()
        }
    });
    let network = Network::new(nodes.collect(), network.wires().to_vec());
    let failed = |e: Diagnostic| {
        let why = format!("circuit: network: {} {}", e.code, e.field);
        Diagnostic::new("plugin_answer", why.trim_end())
    };
    let file = compguru_afdk::project(0.0, &network, &[]).map_err(failed)?;
    let mut board = afp::read(&file).map_err(failed)?;
    let own = |now: &str| {
        let i: usize = now.strip_prefix('L')?.strip_suffix('_')?.parse().ok()?;
        wanted.get(i).map(|name| (*name).clone())
    };
    // Lines inside that got a name because they could not be drawn keep it, unless
    // it is one of the others.
    let mut used: HashSet<String> = wanted.iter().map(|name| (*name).clone()).collect();
    let mut inner = HashMap::new();
    let mut named = |now: &str| {
        own(now).unwrap_or_else(|| {
            let free = |used: &HashSet<String>| {
                let mut all =
                    std::iter::once(now.to_owned()).chain((2..).map(|n| format!("{now}_{n}")));
                all.find(|name| !used.contains(name)).unwrap_or_default()
            };
            let name = inner.entry(now.to_owned()).or_insert_with(|| {
                let name = free(&used);
                used.insert(name.clone());
                name
            });
            name.clone()
        })
    };
    for n in &mut board.names {
        n.name = named(&n.name);
    }
    for p in &mut board.presses {
        p.signal = named(&p.signal);
    }
    board.table = wanted.iter().map(|name| (*name).clone()).collect();
    board.diagram.clone_from(&board.table);
    let done = run::table(&board, stop).map_err(|Stopped| Diagnostic::new("stopped", ""))?;
    match does(&done, &table) {
        true => Ok(Placed {
            kind: "circuit",
            name,
            board,
        }),
        false => fail("plugin_circuit", name),
    }
}

/// Whether a circuit does what was wanted. An input that no gate reads is not drawn,
/// and then the outputs must be the same for both of its values.
fn does(done: &run::Table, wanted: &Table) -> bool {
    let places = wanted.inputs.iter().enumerate();
    let read: Vec<usize> = places
        .filter(|(_, name)| done.inputs.contains(name))
        .map(|(i, _)| i)
        .collect();
    let last = wanted.inputs.len() - 1;
    let row = |n: usize| {
        let one = |at: usize, place: &usize| at << 1 | n >> (last - place) & 1;
        done.rows.get(read.iter().fold(0, one))
    };
    read.iter().map(|i| &wanted.inputs[*i]).eq(&done.inputs)
        && done.outputs == wanted.outputs
        && done.problems.is_empty()
        && wanted.rows.iter().enumerate().all(|(n, outputs)| {
            row(n).is_some_and(|is| {
                let mut all = is.bytes().skip(read.len()).zip(outputs.bytes());
                all.all(|(is, wanted)| wanted == b'-' || is == wanted)
            })
        })
}

impl Store {
    /// Where the libraries of the program are kept.
    pub fn with_libraries(mut self, folder: PathBuf) -> Self {
        self.plugins.folder = Some(folder);
        self
    }

    pub fn plugins(&self) -> List {
        let held = self.plugins.held();
        let held = held.as_ref();
        List {
            libraries: held.map_or(vec![], |h| h.libraries.values().map(|k| told(k)).collect()),
            broken: held.map_or(vec![], |h| h.broken.clone()),
        }
    }

    /// What is in a file, before it is taken in.
    pub fn look_at_plugins(&self, bytes: &[u8]) -> Result<Seen> {
        let library = read(bytes)?;
        let now = self.plugins.get(&library.id).ok();
        Ok(Seen {
            older: now.as_ref().is_some_and(|k| library.version < k.version),
            same: now.as_ref().is_some_and(|k| **k == library),
            now: now.map(|k| k.version.to_string()),
            library: told(&library),
        })
    }

    /// Takes a library in, or another version in place of the one that is there.
    pub fn add_plugins(&self, bytes: &[u8]) -> Result<()> {
        let library = read(bytes)?;
        let mut held = self.plugins.held();
        let held_now = held.get_or_insert_default();
        let all = &mut held_now.libraries;
        let id = library.id.clone();
        if all.len() >= MOST && !all.contains_key(&id) {
            return fail("library_size", "");
        }
        if let Some(folder) = &self.plugins.folder {
            std::fs::create_dir_all(folder)
                .map_err(|e| Diagnostic::new("file_write_failed", e.to_string()))?;
            let path = Plugins::path(folder, &id);
            replace(&path, bytes)?;
            // What could not be read was in its place.
            held_now
                .broken
                .retain(|name| !is(&folder.join(name), &path));
        }
        all.insert(id, Arc::new(library));
        drop(held);
        self.act(|_| Ok(()))
    }

    pub fn drop_plugins(&self, id: &str) -> Result<()> {
        // The ID is one of ours after this, and no path from anywhere.
        let kept = self.plugins.get(id)?;
        let mut held = self.plugins.held();
        if let Some(folder) = &self.plugins.folder {
            match std::fs::remove_file(Plugins::path(folder, &kept.id)) {
                // Somebody has done it already.
                Err(e) if e.kind() != ErrorKind::NotFound => {
                    return fail("file_write_failed", e.to_string());
                }
                _ => {}
            }
        }
        held.get_or_insert_default().libraries.remove(id);
        drop(held);
        self.plugins.forget(id);
        self.act(|_| Ok(()))
    }

    /// Asks a plugin what the person wants to know.
    pub fn ask_plugin(
        &self,
        library: &str,
        plugin: &str,
        language: &str,
        fields: &Map<String, Value>,
        stop: &dyn Fn() -> bool,
    ) -> Result<Reply> {
        let kept = self.plugins.get(library)?;
        // One limit for all that the person waits for, the circuits included.
        let end = Instant::now() + TIME;
        let stopped = || stop() || Instant::now() >= end;
        let answer = run_within(TIME, &kept, plugin, language, fields, stop)?;
        if let Some(trouble) = answer.trouble {
            return Ok(Reply::Trouble(trouble));
        }
        let parts = answer.show.unwrap_or_default().into_iter();
        let shown = parts.map(|part| match part {
            Part::Circuit(_) if stopped() => fail("stopped", ""),
            Part::Circuit(circuit) => placed(circuit, &stopped).map(Shown::Circuit),
            other => Ok(Shown::Part(other)),
        });
        let shown = shown.collect::<Result<_>>().map(Reply::Show);
        shown.map_err(|e| match e.code {
            "stopped" if !stop() => Diagnostic::new("plugin_slow", ""),
            _ => e,
        })
    }

    /// The page of a plugin with the headers that it has to be sent with.
    pub fn page<T>(&self, library: &str, plugin: &str, send: impl FnOnce(&Page) -> T) -> Option<T> {
        let kept = self.plugins.get(library).ok()?;
        page::of(&kept, plugin).map(send)
    }

    /// What the page of a plugin wants to know from its tool.
    pub fn ask_for_page(
        &self,
        library: &str,
        plugin: &str,
        language: &str,
        command: &str,
        body: Option<&RawValue>,
        stop: &dyn Fn() -> bool,
    ) -> Result<Said> {
        let kept = self.plugins.get(library)?;
        let answer = ask(&kept, plugin, language, command, body, stop)?;
        match (answer.data, answer.trouble) {
            (Some(data), _) => Ok(Said::Data(data)),
            (_, Some(trouble)) => Ok(Said::Trouble(trouble)),
            _ => fail("plugin_answer", "data or trouble"),
        }
    }

    /// Keeps one text for the page of a plugin.
    pub fn keep_for_page(&self, library: &str, plugin: &str, text: String) -> Result<()> {
        self.has_page(library, plugin)?;
        if text.len() > KEPT {
            return fail("plugin_question", "");
        }
        self.plugins
            .notes()
            .insert(note(library, plugin), (text, false));
        Ok(())
    }

    pub fn kept_for_page(&self, library: &str, plugin: &str) -> Result<Option<String>> {
        self.has_page(library, plugin)?;
        let name = note(library, plugin);
        if let Some((text, _)) = self.plugins.notes().get(&name) {
            return Ok(Some(text.clone()));
        }
        let path = self.plugins.place().map(|folder| folder.join(name));
        let bytes = path.and_then(|path| std::fs::read(path).ok());
        let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        Ok(text.filter(|text| text.len() <= KEPT))
    }

    fn has_page(&self, library: &str, plugin: &str) -> Result<()> {
        match self.page(library, plugin, |_| ()) {
            Some(()) => Ok(()),
            None => fail("plugins_missing", plugin),
        }
    }

    /// The circuit that the page of a plugin gives, drawn and tried out.
    pub fn draw_gates(&self, circuit: Circuit, stop: &dyn Fn() -> bool) -> Result<Placed> {
        circuit.check()?;
        let end = Instant::now() + TIME;
        placed(circuit, &|| stop() || Instant::now() >= end).map_err(|e| match e.code {
            "stopped" if !stop() => Diagnostic::new("plugin_slow", ""),
            _ => e,
        })
    }

    /// Puts a block into a project, as a library of that project.
    pub fn take_block(&self, id: u32, library: &str, block: &str, sure: bool) -> Result<Taken> {
        let kept = self.plugins.get(library)?;
        let mut blocks = kept.blocks.iter();
        let Some(block) = blocks.find(|b| b.id == block) else {
            return fail("plugins_missing", block);
        };
        self.take_library(id, &block.bytes, sure)
    }
}
