//! A project: circuits that belong together, and the file that keeps them.

mod circuit;
mod file;
mod library;
mod project;
mod standard;

pub use circuit::{Circuit, Face, HERE, InputSet, Leg, MOST_LEGS, bare, identifier};
pub use file::{
    EXTENSION, Refused, read, read_files, read_folder, read_within, unpack, write, write_folder,
};
pub use library::{Difference, Given, LIBRARY, Version, linked};
pub use project::Project;
pub use standard::{Sizes, key_of, name_of};

/// The number of the format. A change of what a file may hold changes it, and
/// `docs/format.md` with it.
pub const FORMAT: u32 = 5;

/// Eight letters and digits that nothing else in a project has.
pub fn new_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Every state is seeded anew by the system.
    let random = std::collections::hash_map::RandomState::new();
    signs(random.build_hasher().finish())
}

/// The same eight for the same text on every computer.
pub(crate) fn id_of(text: &str) -> String {
    let mix = |hash: u64, b: u8| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325, mix);
    signs(hash ^ hash >> 24)
}

fn signs(number: u64) -> String {
    const SIGNS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let one = |i: u32| char::from(SIGNS[(number >> (5 * i)) as usize & 31]);
    (0..8).map(one).collect()
}
