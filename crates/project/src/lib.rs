//! A project: circuits that belong together, and the file that keeps them.

mod circuit;
mod file;
mod project;
mod standard;

pub use circuit::{Circuit, HERE, InputSet, Leg, MOST_LEGS};
pub use file::{EXTENSION, read, read_files, read_folder, write, write_folder};
pub use project::Project;
pub use standard::{Sizes, key_of, name_of};

/// The number of the format. A change of what a file may hold changes it, and
/// `docs/format.md` with it.
pub const FORMAT: u32 = 2;

/// Eight letters and digits that nothing else in a project has.
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    const SIGNS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    // Every state is seeded anew by the system.
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (0..8)
        .map(|i| char::from(SIGNS[(random >> (5 * i)) as usize & 31]))
        .collect()
}
