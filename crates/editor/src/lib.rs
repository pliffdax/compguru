//! The commands of the editor: a name and a JSON body, answered with JSON.

mod examples;
mod files;
mod newer;
mod parts;
mod store;

use compguru_board::{
    doc::{Board, Kit, Own},
    functions::functions,
    graph::Graph,
    library, own,
    paths::paths,
    run::{self, Stopped},
};
use compguru_net::Diagnostic;
pub use compguru_plugins::page::Page;
use compguru_project::{Face, InputSet};
pub use files::{Files, Import, files, import};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    time::Duration,
};
pub use store::{
    Element, Label, List, Listed, Named, Overview, Placed, Reply, Seen, Shelf, Shown, Store, Taken,
    Told, Tool, Unfolded, View,
};

pub type Result<T> = std::result::Result<T, Diagnostic>;

#[derive(Deserialize)]
struct Drawn {
    /// The project whose circuits stand in the drawing.
    #[serde(default)]
    project: Option<u32>,
    board: Board,
    /// Goes on until nothing but generators changes the signals.
    #[serde(default)]
    settle: bool,
}

#[derive(Deserialize)]
struct Ticked {
    #[serde(default)]
    project: Option<u32>,
    board: Board,
    /// The generator whose tact it is, by its place among the elements.
    generator: usize,
}

#[derive(Deserialize)]
struct Parts {
    keys: Vec<String>,
}

#[derive(Deserialize)]
struct Sent {
    #[serde(default)]
    project: Option<u32>,
    board: Board,
    /// Elements that AFDK does not have go to a library and not in pieces.
    #[serde(default)]
    whole: bool,
}

#[derive(Deserialize)]
struct File {
    data: String,
}

fn read<T: DeserializeOwned>(body: &str) -> Result<T> {
    serde_json::from_str(body).map_err(|e| Diagnostic::new("invalid_request", e.to_string()))
}

fn text(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|_| Diagnostic::new("invalid_result", ""))
}

/// The project and the circuit that a command is about. What is left out is not
/// needed for it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct About {
    project: u32,
    circuit: Option<String>,
    name: String,
    /// The revision that the person has seen.
    base: u64,
    board: Option<Board>,
    names: Vec<String>,
    data: String,
    /// `en` or `uk`.
    language: String,
    /// Which of the sets of inputs.
    index: usize,
    sets: Vec<InputSet>,
    version: u64,
    force: bool,
    /// The lines were laid anew, and the person has done nothing.
    laid: bool,
    /// Which library, by its ID.
    library: String,
    /// What a person says of the project that they give to others.
    label: Said,
    /// How the circuit looks as an element.
    face: Face,
    graph: Option<Graph>,
    /// What a person has filled in for a plugin.
    fields: serde_json::Map<String, serde_json::Value>,
    /// What the page of a plugin asks its tool, and with what.
    command: String,
    body: Option<Box<serde_json::value::RawValue>>,
    /// Gates that the page of a plugin gives.
    made: Option<serde_json::Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    version: String,
    author: String,
    licence: String,
}

impl About {
    fn circuit(&self) -> Result<&str> {
        let missing = || Diagnostic::new("invalid_request", "circuit");
        self.circuit.as_deref().ok_or_else(missing)
    }
}

/// A drawing that the page has sent, with all that its elements have inside.
fn filled(store: &Store, project: Option<u32>, board: Board) -> Result<Board> {
    board.validate()?;
    match project {
        Some(id) => store.filled(id, &board),
        None => Ok(board),
    }
}

/// How long a window waits for news before it asks again.
const WAIT: Duration = Duration::from_secs(20);

fn waited<T>(done: std::result::Result<T, Stopped>) -> Result<T> {
    done.map_err(|Stopped| Diagnostic::new("stopped", ""))
}

/// Answers one command. `stop` is asked often: when it says yes, nobody waits
/// for the answer any more. A fault of ours is an answer too, because the
/// drawings of the person must outlive it.
pub fn ask(store: &Store, command: &str, body: &str, stop: &dyn Fn() -> bool) -> Result<String> {
    catch_unwind(AssertUnwindSafe(|| answer(store, command, body, stop)))
        .unwrap_or_else(|_| Err(Diagnostic::new("fault", command)))
}

/// The same for a drawing that belongs to no project.
pub fn call(command: &str, body: &str, stop: &dyn Fn() -> bool) -> Result<String> {
    ask(&Store::default(), command, body, stop)
}

fn answer(store: &Store, command: &str, body: &str, stop: &dyn Fn() -> bool) -> Result<String> {
    if let Some(command) = command.strip_prefix("board") {
        return drawing(store, command, body, stop);
    }
    let a: About = read(body)?;
    let id = a.project;
    match command {
        "projects" => text(&store.list()),
        "project" => text(&store.overview(id)?),
        "project_new" => text(&store.create(&a.name, &a.names.concat())?),
        "examples" => text(&examples::list(&a.language)),
        // `names` are the names of the releases.
        "newer" => text(&newer::newer(&a.names)),
        "example" => text(&store.begin(examples::project(&a.name, &a.language)?)?),
        "project_take" => text(&store.take(&files::bytes(&a.data)?)?),
        "project_bytes" => text(&files::text(&store.bytes(id)?)),
        "project_rename" => text(&store.rename(id, None, &a.name)?),
        "project_close" => text(&store.close(id, a.force)?),
        "project_saved" => text(&store.saved(id)?),
        "library_take" => text(&store.take_library(id, &files::bytes(&a.data)?, a.force)?),
        "library_drop" => text(&store.drop_library(id, &a.library)?),
        "library_give" => {
            let Said {
                version,
                author,
                licence,
            } = &a.label;
            text(&files::text(&store.give(id, version, author, licence)?))
        }
        "plugins" => text(&store.plugins()),
        "plugins_look" => text(&store.look_at_plugins(&files::bytes(&a.data)?)?),
        "plugins_add" => text(&store.add_plugins(&files::bytes(&a.data)?)?),
        "plugins_drop" => text(&store.drop_plugins(&a.library)?),
        // `name` is the ID of the plugin, or of the block.
        "plugin" => text(&store.ask_plugin(&a.library, &a.name, &a.language, &a.fields, stop)?),
        "plugin_ask" => {
            let body = a.body.as_deref();
            text(&store.ask_for_page(&a.library, &a.name, &a.language, &a.command, body, stop)?)
        }
        "plugin_kept" => text(&store.kept_for_page(&a.library, &a.name)?),
        "plugin_keep" => text(&store.keep_for_page(&a.library, &a.name, a.data)?),
        "plugin_circuit" => {
            // The page of the plugin hears what is wrong with it, and nobody else.
            let wrong = |e: serde_json::Error| Diagnostic::new("plugin_made", e.to_string());
            let made = serde_json::from_value(a.made.unwrap_or_default()).map_err(wrong)?;
            text(&store.draw_gates(made, stop)?)
        }
        "block_take" => text(&store.take_block(id, &a.library, &a.name, a.force)?),
        "clip_put" => text(&store.copied(id, a.board.unwrap_or_default())?),
        "clip_get" => text(&store.pasted(id)?),
        "circuit" => text(&store.view(id, a.circuit()?)?),
        "circuit_change" => {
            let board = a.board.clone().unwrap_or_default();
            let act = if a.laid { Store::lay } else { Store::change };
            text(&act(store, id, a.circuit()?, a.base, board)?)
        }
        "graph_change" => {
            let graph = a.graph.clone().unwrap_or_default();
            text(&store.draw(id, a.circuit()?, a.base, graph)?)
        }
        "graph_functions" => text(&functions(&a.graph.unwrap_or_default())),
        "graph_paths" => text(&paths(&a.graph.unwrap_or_default())),
        // `name` is the ID of the element.
        "graph_take" => text(&store.unfold(id, a.circuit()?, &a.name)?),
        "graph_add" => text(&store.add_graph(id, &a.name, a.graph, a.board)?),
        "circuit_undo" => text(&store.back(id, a.circuit()?, true)?),
        "circuit_redo" => text(&store.back(id, a.circuit()?, false)?),
        "circuit_add" => text(&store.add(id, &a.name, a.board)?),
        "circuit_rename" => text(&store.rename(id, Some(a.circuit()?), &a.name)?),
        "circuit_remove" => text(&store.remove(id, a.circuit()?)?),
        "set_choose" => text(&store.choose_set(id, a.circuit()?, a.index)?),
        "set_add" => text(&store.add_set(id, a.circuit()?, &a.name)?),
        "set_rename" => text(&store.rename_set(id, a.circuit()?, a.index, &a.name)?),
        "set_remove" => text(&store.remove_set(id, a.circuit()?, a.index)?),
        "sets_put" => text(&store.put_sets(id, a.circuit()?, a.sets.clone())?),
        "circuit_look" => text(&store.look(id, a.circuit()?, a.face.clone())?),
        "look_try" => text(&store.try_look(id, a.circuit()?, a.face.clone())?),
        "afdk_element" => text(&store.from_afdk(id, a.circuit()?)?),
        "circuit_element" => text(&store.element(id, a.circuit()?)?),
        "wait" => text(&store.wait(a.version, WAIT)),
        _ => Err(Diagnostic::new("unknown_command", command)),
    }
}

/// Commands about a drawing as it is on the sheet, saved or not.
fn drawing(store: &Store, command: &str, body: &str, stop: &dyn Fn() -> bool) -> Result<String> {
    let drawn = || -> Result<(Board, bool)> {
        let Drawn {
            project,
            board,
            settle,
        } = read(body)?;
        Ok((filled(store, project, board)?, settle))
    };
    match command {
        "" => {
            let (board, settle) = drawn()?;
            let run = if settle { run::settle } else { run::run };
            text(&waited(run(&board, stop))?)
        }
        "_table" => text(&waited(run::table(&drawn()?.0, stop))?),
        "_tact" => {
            let Ticked {
                project,
                board,
                generator,
            } = read(body)?;
            let board = filled(store, project, board)?;
            let tact = waited(run::tact(&board, generator, stop))?;
            text(&tact.ok_or_else(|| Diagnostic::new("generator_stands", ""))?)
        }
        "_signals" => text(&own::signals(&drawn()?.0)),
        "_library" => {
            let all = library::standard().iter().map(|s| parts::part(s.key));
            text(&all.collect::<Vec<_>>())
        }
        "_parts" => {
            let Parts { keys } = read(body)?;
            let all = keys.iter().map(|k| (k, parts::part(k)));
            text(&all.collect::<BTreeMap<_, _>>())
        }
        // Elements that the drawing brings along say little of themselves.
        "_own" => {
            let board = drawn()?.0;
            let kit = Kit::new(&board);
            let one = |o: &Own| Some((o.key.clone(), parts::setting(&kit.get(&o.key)?.model)));
            let all = board.library.iter().filter_map(one);
            text(&all.collect::<BTreeMap<_, _>>())
        }
        "_export" => {
            let Sent {
                project,
                board,
                whole,
            } = read(body)?;
            text(&files::export(&filled(store, project, board)?, whole)?)
        }
        "_import" => text(&files::decoded(&read::<File>(body)?.data)?),
        _ => Err(Diagnostic::new(
            "unknown_command",
            format!("board{command}"),
        )),
    }
}
