//! Files of AFDK, whose bytes travel to the page as text.
use crate::Result;
use base64::prelude::{BASE64_STANDARD, Engine as _};
use compguru_afdk::{File, file::Content};
use compguru_board::{
    afp,
    doc::{Board, Own},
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
}

#[derive(Debug, Serialize)]
pub(crate) struct Export {
    project: String,
    library: Option<String>,
    split: Vec<usize>,
    kept: Vec<usize>,
}

/// What a file of AFDK has inside.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Import {
    Board(Box<Board>),
    Library(Vec<Own>),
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
    })
}

pub(crate) fn export(board: &Board, whole: bool) -> Result<Export> {
    let f = files(board, whole)?;
    Ok(Export {
        project: BASE64_STANDARD.encode(f.project),
        library: f.library.map(|l| BASE64_STANDARD.encode(l)),
        split: f.split,
        kept: f.kept,
    })
}

pub fn import(bytes: &[u8]) -> Result<Import> {
    let file = File::read(bytes)?;
    Ok(match &file.item.content {
        Content::Library { .. } => Import::Library(afp::library(&file)?),
        _ => Import::Board(Box::new(afp::read(&file)?)),
    })
}

pub(crate) fn decoded(data: &str) -> Result<Import> {
    let bytes = BASE64_STANDARD.decode(data);
    import(&bytes.map_err(|_| Diagnostic::new("invalid_request", "data"))?)
}
