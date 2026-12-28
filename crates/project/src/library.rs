//! A project inside of another one, which uses its circuits as elements. Any
//! project can be used so.
use crate::{Circuit, HERE, Project, project::UNFOLDED};
use compguru_board::doc::Board;
use compguru_net::{Diagnostic, Result, fail};
use std::{cell::Cell, fmt, str::FromStr, sync::Arc};

/// Before the ID of a library and that of its circuit, in the key of an
/// element: `library/k2m9x4ta/p7d1c8we`. The inside of a library may use another
/// one, which lies in it: `library/k2m9x4ta/library/a81kd0zz/m3n4p5q6`.
pub const LIBRARY: &str = "library/";
/// Libraries inside of libraries.
pub(crate) const DEEP: usize = 8;

/// What a person has said when they gave the project to others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub version: Version,
    pub author: String,
    pub licence: String,
    /// The project has changed since then, so it is not that version any more.
    pub draft: bool,
}

/// `1.2.0`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub [u32; 3]);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

impl FromStr for Version {
    type Err = Diagnostic;

    fn from_str(text: &str) -> Result<Self> {
        let bad = || Diagnostic::new("version_wrong", text.chars().take(40).collect::<String>());
        let mut parts = text.trim().split('.').map(|n| {
            let plain = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
            n.parse::<u32>().ok().filter(|_| plain)
        });
        let mut next = || parts.next().flatten().ok_or_else(bad);
        let version = [next()?, next()?, next()?];
        match parts.next() {
            None => Ok(Self(version)),
            Some(_) => Err(bad()),
        }
    }
}

/// What another version of a library changes for an element that is in use.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Difference {
    pub name: String,
    /// The circuits that have it inside.
    pub users: Vec<String>,
    /// The other version does not have the element.
    pub gone: bool,
    /// The legs that go, and those that come.
    pub lost: Vec<String>,
    pub come: Vec<String>,
}

/// Whether the key of an element leads to a circuit and not to a part.
pub fn linked(key: &str) -> bool {
    key.starts_with(HERE) || key.starts_with(LIBRARY)
}

/// The ID of the library in the key of an element.
fn library_of(key: &str) -> Option<&str> {
    Some(key.strip_prefix(LIBRARY)?.split_once('/')?.0)
}

/// The key of an element in a circuit of the project itself: a file has no
/// other ones, because each library knows its own libraries.
pub(crate) fn plain(key: &str) -> bool {
    let id = |id: &str| crate::circuit::identifier(id);
    match key.strip_prefix(LIBRARY).map(|rest| rest.split_once('/')) {
        Some(Some((library, circuit))) => id(library) && id(circuit),
        Some(None) => false,
        None => key.strip_prefix(HERE).is_some_and(id),
    }
}

impl Project {
    pub fn library(&self, id: &str) -> Option<&Arc<Project>> {
        self.libraries.iter().find(|l| l.id == id)
    }

    /// The project and the ID in it of the circuit behind an element.
    pub(crate) fn behind<'a>(&'a self, key: &'a str) -> Option<(&'a Project, &'a str)> {
        let (of, id) = match key.strip_prefix(LIBRARY) {
            None => (self, key.strip_prefix(HERE)?),
            Some(rest) => {
                let (library, rest) = rest.split_once('/')?;
                let library = self.library(library)?;
                if rest.starts_with(LIBRARY) {
                    return library.behind(rest);
                }
                (library.as_ref(), rest)
            }
        };
        of.get(id).ok().map(|_| (of, id))
    }

    pub fn has(&self, key: &str) -> bool {
        self.behind(key).is_some()
    }

    /// The names of the circuits that use elements of a library.
    pub fn readers(&self, library: &str) -> Vec<&str> {
        let reads = |b: &Board| {
            b.elements
                .iter()
                .any(|e| library_of(&e.part) == Some(library))
        };
        let all = self.circuits.iter().filter(|c| reads(&c.1.board));
        all.map(|c| c.0.as_str()).collect()
    }

    /// A circuit by its ID, or one of a library by `library/…`. That one has the
    /// keys of its elements as they are seen from here.
    pub fn seen(&self, circuit: &str) -> Result<Circuit> {
        if !circuit.starts_with(LIBRARY) {
            return self.get(circuit).cloned();
        }
        let missing = || Diagnostic::new("circuit_missing", circuit);
        let (of, id) = self.behind(circuit).ok_or_else(missing)?;
        let mut found = of.get(id)?.clone();
        let way = circuit.strip_suffix(id).unwrap_or_default();
        let from_here = |key: &mut String| {
            if let Some(id) = key.strip_prefix(HERE) {
                *key = format!("{way}{id}");
            } else if key.starts_with(LIBRARY) {
                *key = format!("{way}{key}");
            }
        };
        let board = &mut found.board;
        board
            .elements
            .iter_mut()
            .for_each(|e| from_here(&mut e.part));
        board.library.iter_mut().for_each(|o| from_here(&mut o.key));
        Ok(found)
    }

    /// Takes a library in, or another version of one that is there. Says no if
    /// the project could not be kept in a file then.
    pub fn put_library(&mut self, library: Arc<Project>) -> Result<()> {
        if library.id == self.id {
            return fail("library_itself", &library.name);
        }
        let mut next = self.clone();
        match next.libraries.iter_mut().find(|l| l.id == library.id) {
            Some(there) => *there = library,
            None => next.libraries.push(library),
        }
        crate::file::fits(&next)?;
        *self = next;
        Ok(())
    }

    /// Whether the circuits are the same ones. Names and versions may differ.
    pub fn same(&self, other: &Self) -> bool {
        let below = self.libraries.iter().zip(&other.libraries);
        self.circuits == other.circuits
            && self.libraries.len() == other.libraries.len()
            && below.into_iter().all(|(a, b)| a.id == b.id && a.same(b))
    }

    /// What `new` changes for the circuits of this project, in place of the
    /// library that it has under the same ID.
    pub fn differences(&self, new: &Project) -> Vec<Difference> {
        let Some(old) = self.library(&new.id) else {
            return vec![];
        };
        let mut all = vec![];
        for (id, was) in &old.circuits {
            let key = format!("{LIBRARY}{}/{id}", new.id);
            let has = |c: &&(String, Circuit)| c.1.board.elements.iter().any(|e| e.part == key);
            let users: Vec<_> = self.circuits.iter().filter(has).collect();
            if users.is_empty() {
                continue;
            }
            let now = new.get(id).ok();
            let legs = |of: Option<&Circuit>, not: Option<&Circuit>| -> Vec<String> {
                let not = not.map_or(&[][..], |c| &c.legs);
                let legs = of.map_or(&[][..], |c| &c.legs).iter();
                let left = legs.filter(|l| not.iter().all(|n| n.id != l.id));
                left.map(|l| l.name.clone()).collect()
            };
            // What an element does is seen from what it has inside.
            let inside = |p: &Project| {
                let mut own = p.element(id).ok()?;
                // Another name of it is no other element.
                own.shape.title.clear();
                own.shape.size = [0, 0];
                Some((own.shape, own.body, own.legs))
            };
            if now.is_some() && inside(old) == inside(new) {
                continue;
            }
            all.push(Difference {
                name: was.name.clone(),
                users: users.iter().map(|c| c.1.name.clone()).collect(),
                gone: now.is_none(),
                lost: now.map_or(vec![], |_| legs(Some(was), now)),
                come: legs(now, Some(was)),
            });
        }
        all
    }

    /// The circuits that others can use as elements.
    pub fn elements(&self) -> impl Iterator<Item = &(String, Circuit)> {
        self.circuits.iter().filter(|c| !c.1.legs.is_empty())
    }

    /// Every circuit with names at its lines becomes an element.
    pub fn give_all_legs(&mut self) -> Result<()> {
        let ids: Vec<String> = self.circuits.iter().map(|c| c.0.clone()).collect();
        // One limit for all of them together.
        let left = Cell::new(UNFOLDED);
        ids.iter().try_for_each(|id| self.legs_within(id, &left))
    }

    /// No library is inside of itself, and none is there twice.
    pub(crate) fn check_libraries<'a>(&'a self, above: &mut Vec<&'a Project>) -> Result<()> {
        if above.len() > DEEP {
            return fail("library_depth", "");
        }
        if let Some(i) = above.iter().position(|p| p.id == self.id) {
            let way = above[i..].iter().chain([&self]).map(|p| p.name.clone());
            return fail("library_circle", way.collect::<Vec<_>>().join(" → "));
        }
        above.push(self);
        for (i, library) in self.libraries.iter().enumerate() {
            if self.libraries[..i].iter().any(|l| l.id == library.id) {
                return fail("project_damaged", &library.id);
            }
            library.check_libraries(above)?;
        }
        above.pop();
        Ok(())
    }
}
