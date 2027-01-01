//! Libraries that a person adds to the program: ready circuits, and plugins,
//! which calculate something. All of it may come from a stranger.
//!
//! A plugin is WebAssembly that can ask for nothing: it has no files, no network
//! and no clock. It gets a question as JSON and gives an answer as JSON, and the
//! program draws both, or a page of the plugin does in a frame that can reach as
//! little. `docs/plugins.md` says how to write one.

mod answer;
mod fields;
mod file;
pub mod page;
mod sandbox;

pub use answer::{Answer, Circuit, Part, Table, Trouble};
pub use fields::{Choice, Field, Kind};
pub use file::{Block, EXTENSION, Library, Plugin, Words, pack, read};
pub use sandbox::{Stop, TIME, ask, run, run_within};
