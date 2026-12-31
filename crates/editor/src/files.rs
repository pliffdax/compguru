//! Files of AFDK, whose bytes travel to the page as text.
use crate::Result;
use base64::prelude::{BASE64_STANDARD, Engine as _};
use compguru_afdk::{File, file::Content};
use compguru_board::{
    afp,
    doc::{Board, Own, Press},
    write,
};
use compguru_net::Diagnostic;
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

/// The files for AFDK.
#[derive(Debug)]
pub struct Files {
    pub project: Vec<u8>,
    pub library: Option<Vec<u8>>,
    /// Elements drawn as gates, and those that need the library.
    pub split: Vec<usize>,
    pub kept: Vec<usize>,
    /// Elements of other libraries that have to be there as well.
    pub foreign: Vec<String>,
    /// Automata that got D flip-flops in the place of RS. An empty name is that of
    /// the board itself.
    pub turned: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Export {
    project: String,
    library: Option<String>,
    split: Vec<usize>,
    kept: Vec<usize>,
    foreign: Vec<String>,
    turned: Vec<String>,
}

/// What a file of AFDK has inside.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", untagged)]
pub enum Import {
    Board {
        board: Box<Board>,
        /// What the inputs are in each row that a person has written.
        sets: Vec<Vec<Press>>,
        /// What of the project has not come: `words`.
        lost: Vec<&'static str>,
    },
    Library {
        library: Vec<Own>,
    },
}

/// Days from the first one of AFDK's calendar, 30 December 1899.
fn today() -> f64 {
    const BEFORE_1970: f64 = 25_569.0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    BEFORE_1970 + now.map_or(0.0, |d| d.as_secs_f64() / 86_400.0)
}

pub fn files(board: &Board, whole: bool) -> Result<Files> {
    board.validate()?;
    let e = write(board, today(), whole)?;
    Ok(Files {
        project: e.file.write()?,
        library: e.library.map(|l| l.write()).transpose()?,
        split: e.split,
        kept: e.kept,
        foreign: e.foreign,
        turned: e.turned,
    })
}

pub(crate) fn export(board: &Board, whole: bool) -> Result<Export> {
    let f = files(board, whole)?;
    Ok(Export {
        project: BASE64_STANDARD.encode(f.project),
        library: f.library.map(|l| BASE64_STANDARD.encode(l)),
        split: f.split,
        kept: f.kept,
        foreign: f.foreign,
        turned: f.turned,
    })
}

pub fn import(bytes: &[u8]) -> Result<Import> {
    let file = File::read(bytes)?;
    Ok(match &file.item.content {
        Content::Library { .. } => Import::Library {
            library: afp::library(&file)?,
        },
        _ => Import::Board {
            board: Box::new(afp::read(&file)?),
            sets: afp::sets(&file),
            lost: afp::lost(&file),
        },
    })
}

pub(crate) fn decoded(data: &str) -> Result<Import> {
    import(&bytes(data)?)
}

/// Bytes as the page sends them, and as it gets them.
pub(crate) fn bytes(data: &str) -> Result<Vec<u8>> {
    let bytes = BASE64_STANDARD.decode(data);
    bytes.map_err(|_| Diagnostic::new("invalid_request", "data"))
}

pub(crate) fn text(bytes: &[u8]) -> String {
    BASE64_STANDARD.encode(bytes)
}
