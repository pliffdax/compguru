//! Projects of the Advanced Functional Designer's Kit 2.0.
//!
//! The format was worked out from files and from the behaviour of the program.
//! `docs/afdk.md` describes it together with what the elements do.

mod circuit;
pub mod file;
pub mod parts;
mod place;
mod sheet;
mod storage;
mod stream;

pub use circuit::project;
pub use compguru_net::{Diagnostic, Result, fail};
pub use file::File;
pub use storage::{Device, Storage};
pub use stream::fitting;
