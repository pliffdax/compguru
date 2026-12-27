//! The commands of the editor: a name and a JSON body, answered with JSON.

mod files;
mod parts;

use compguru_board::{
    doc::{Board, Kit, Own},
    library, own,
    run::{self, Stopped},
};
use compguru_net::Diagnostic;
pub use files::{Files, Import, files, import};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
};

pub type Result<T> = std::result::Result<T, Diagnostic>;

#[derive(Deserialize)]
struct Drawn {
    board: Board,
    /// Goes on until nothing but generators changes the signals.
    #[serde(default)]
    settle: bool,
}

#[derive(Deserialize)]
struct Parts {
    keys: Vec<String>,
}

#[derive(Deserialize)]
struct NewOwn {
    board: Board,
    key: String,
    name: String,
    legs: Vec<String>,
}

#[derive(Deserialize)]
struct Sent {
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

/// A drawing that the page has sent.
fn drawn(body: &str) -> Result<Drawn> {
    let drawn: Drawn = read(body)?;
    drawn.board.validate()?;
    Ok(drawn)
}

fn waited<T>(done: std::result::Result<T, Stopped>) -> Result<T> {
    done.map_err(|Stopped| Diagnostic::new("stopped", ""))
}

/// Answers one command. `stop` is asked often: when it says yes, nobody waits
/// for the answer any more. A fault of ours is an answer too, because the
/// drawings of the person must outlive it.
pub fn call(command: &str, body: &str, stop: &dyn Fn() -> bool) -> Result<String> {
    catch_unwind(AssertUnwindSafe(|| answer(command, body, stop)))
        .unwrap_or_else(|_| Err(Diagnostic::new("fault", command)))
}

fn answer(command: &str, body: &str, stop: &dyn Fn() -> bool) -> Result<String> {
    match command {
        "board" => {
            let Drawn { board, settle } = drawn(body)?;
            let run = if settle { run::settle } else { run::run };
            text(&waited(run(&board, stop))?)
        }
        "board_table" => text(&waited(run::table(&drawn(body)?.board, stop))?),
        "board_library" => {
            let all = library::standard().iter().map(|s| parts::part(s.key));
            text(&all.collect::<Vec<_>>())
        }
        "board_parts" => {
            let Parts { keys } = read(body)?;
            let all = keys.iter().map(|k| (k, parts::part(k)));
            text(&all.collect::<BTreeMap<_, _>>())
        }
        // Elements that the drawing brings along say little of themselves.
        "board_own" => {
            let board = drawn(body)?.board;
            let kit = Kit::new(&board);
            let one = |o: &Own| Some((o.key.clone(), parts::setting(&kit.get(&o.key)?.model)));
            let all = board.library.iter().filter_map(one);
            text(&all.collect::<BTreeMap<_, _>>())
        }
        "board_signals" => text(&own::signals(&drawn(body)?.board)),
        "board_element" => {
            let new: NewOwn = read(body)?;
            new.board.validate()?;
            text(&own::element(&new.board, &new.key, &new.name, &new.legs))
        }
        "board_export" => {
            let Sent { board, whole } = read(body)?;
            text(&files::export(&board, whole)?)
        }
        "board_import" => text(&files::decoded(&read::<File>(body)?.data)?),
        _ => Err(Diagnostic::new("unknown_command", command)),
    }
}
