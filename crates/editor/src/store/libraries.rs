//! Libraries of an open project: how they come, change and go.
use super::{Open, Step, Store};
use crate::Result;
use compguru_net::fail;
use compguru_project::{Difference, Given, LIBRARY, Project, Version, read, write};
use serde::Serialize;
use std::{collections::HashSet, sync::Arc};

/// One version of a library in place of another. It is a step in every circuit
/// that uses the library, and undone in one of them it is undone in all.
#[derive(Debug)]
pub(super) struct Update {
    from: Arc<Project>,
    to: Arc<Project>,
}

/// A library for the list of a window, with those that lie in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shelf {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub author: String,
    pub licence: String,
    pub elements: Vec<Element>,
    pub libraries: Vec<Shelf>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Element {
    /// `library/…`, by which it is put and looked at.
    pub key: String,
    pub name: String,
    pub note: String,
    pub folder: Vec<String>,
}

/// What has become of a file that was chosen as a library.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "done", rename_all = "lowercase")]
pub enum Taken {
    Added {
        name: String,
    },
    /// It is there already, just as it is in the file.
    Same {
        name: String,
    },
    Updated {
        name: String,
        /// A circuit has it inside, and there the update can be undone.
        used: bool,
    },
    /// Another version is there. Nothing has changed until the person says so.
    Offer {
        /// The names and versions, the present one and that in the file.
        names: [String; 2],
        versions: [Option<String>; 2],
        older: bool,
        changes: Vec<Difference>,
        /// The names of elements that the present version does not have.
        fresh: Vec<String>,
    },
}

/// What to propose when the project is given away once more.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Label {
    /// The one that was given, or the next one if something has changed since.
    pub version: String,
    pub author: String,
    pub licence: String,
}

/// Longer ones are of no use to anybody.
const AUTHOR: usize = 200;

fn version(of: &Project) -> Option<String> {
    let given = of.given.as_ref().filter(|g| !g.draft);
    given.map(|g| g.version.to_string())
}

fn shelf(library: &Project, way: &str) -> Shelf {
    let way = format!("{way}{LIBRARY}{}/", library.id);
    let given = library.given.clone().unwrap_or_default();
    let element = |(id, circuit): &(String, compguru_project::Circuit)| Element {
        key: format!("{way}{id}"),
        name: circuit.name.clone(),
        note: circuit.note.clone(),
        folder: circuit.folder.clone(),
    };
    let below = library.libraries.iter();
    Shelf {
        id: library.id.clone(),
        name: library.name.clone(),
        version: version(library),
        author: given.author,
        licence: given.licence,
        elements: library.elements().map(element).collect(),
        libraries: below.map(|l| shelf(l, &way)).collect(),
    }
}

impl Open {
    pub(super) fn shelves(&self) -> Vec<Shelf> {
        let all = self.project.libraries.iter();
        all.map(|l| shelf(l, "")).collect()
    }

    pub(super) fn label(&self) -> Option<Label> {
        self.project.given.as_ref().map(|g| {
            let mut version = g.version;
            version.0[2] = version.0[2].saturating_add(g.draft.into());
            Label {
                version: version.to_string(),
                author: g.author.clone(),
                licence: g.licence.clone(),
            }
        })
    }

    fn take(&mut self, new: Arc<Project>, sure: bool) -> Result<Taken> {
        let name = new.name.clone();
        let old = self.project.library(&new.id).cloned();
        if old.as_ref() == Some(&new) {
            return Ok(Taken::Same { name });
        }
        // It is tried before anything is asked.
        let mut next = (*self.project).clone();
        next.put_library(new.clone())?;
        let Some(old) = old else {
            self.project = Arc::new(next);
            self.touch();
            return Ok(Taken::Added { name });
        };
        if let (Some(a), Some(b)) = (&old.given, &new.given)
            && a.version == b.version
            && !a.draft
            && !b.draft
            && !old.same(&new)
        {
            return fail("library_version", format!("{name} {}", a.version));
        }
        if !sure {
            let last = |p: &Project| p.given.as_ref().map(|g| (g.version, g.draft));
            let known = |id: &str| old.get(id).is_ok_and(|c| !c.legs.is_empty());
            let fresh = new.elements().filter(|c| !known(&c.0));
            return Ok(Taken::Offer {
                names: [old.name.clone(), name],
                versions: [version(&old), version(&new)],
                older: last(&new) < last(&old),
                changes: self.project.differences(&new),
                fresh: fresh.map(|c| c.1.name.clone()).collect(),
            });
        }
        let update = Arc::new(Update {
            from: old,
            to: new.clone(),
        });
        let users = self.project.readers(&new.id);
        let used = !users.is_empty();
        for id in users {
            let track = self.tracks.entry(id.into()).or_default();
            track.revision += 1;
            track.remember(Step {
                circuit: self.project.get(id)?.clone(),
                update: Some(update.clone()),
            });
        }
        self.project = Arc::new(next);
        self.touch();
        Ok(Taken::Updated { name, used })
    }

    /// Goes back over an update, or forward again: the library, and every
    /// circuit that has not been changed since.
    pub(super) fn turn(&mut self, id: &str, update: &Arc<Update>, undo: bool) -> Result<()> {
        let (now, then) = match undo {
            true => (&update.to, &update.from),
            false => (&update.from, &update.to),
        };
        // Meanwhile it may have gone, or have had one more update.
        let current = self.project.library(&now.id);
        if !current.is_some_and(|l| Arc::ptr_eq(l, now)) {
            return Ok(());
        }
        Arc::make_mut(&mut self.project).put_library(then.clone())?;
        let all = self.project.circuits.iter().map(|c| c.0.clone());
        let others: Vec<String> = all.filter(|c| c != id).collect();
        let readers = self.project.readers(&now.id).into_iter();
        let readers: HashSet<String> = readers.map(Into::into).collect();
        for other in others {
            let track = self.tracks.entry(other.clone()).or_default();
            let steps = match undo {
                true => &mut track.past,
                false => &mut track.future,
            };
            let its = |s: &Step| s.update.as_ref().is_some_and(|u| Arc::ptr_eq(u, update));
            if steps.last().is_some_and(its) {
                self.step(&other, undo)?;
            } else {
                // Work that came after it stays, and so this is an ordinary
                // step for that circuit.
                steps
                    .iter_mut()
                    .filter(|s| its(s))
                    .for_each(|s| s.update = None);
                // It looks another way now. The others do not notice.
                if readers.contains(&other) {
                    track.revision += 1;
                }
            }
        }
        Ok(())
    }

    /// Undo may bring elements back whose library has been taken away.
    pub(super) fn recall(&mut self, id: &str) -> Result<()> {
        for library in self.dropped.clone() {
            let project = &self.project;
            let wanted = project.readers(&library.id).contains(&id);
            if wanted && project.library(&library.id).is_none() {
                Arc::make_mut(&mut self.project).put_library(library)?;
            }
        }
        Ok(())
    }
}

impl Store {
    /// Takes a file in as a library. Of one that is there in another version it
    /// first says what would change; `sure` changes it.
    pub fn take_library(&self, id: u32, bytes: &[u8], sure: bool) -> Result<Taken> {
        let mut library = read(bytes)?;
        library.give_all_legs()?;
        if library.elements().next().is_none() {
            return fail("library_empty", library.name);
        }
        self.with(id, |o| o.take(Arc::new(library), sure))
    }

    /// A library that is in use stays, and its users are named.
    pub fn drop_library(&self, id: u32, library: &str) -> Result<()> {
        self.with(id, |o| {
            let p = &o.project;
            let users = p.readers(library).into_iter();
            let users: Vec<_> = users.filter_map(|u| Some(&*p.get(u).ok()?.name)).collect();
            if !users.is_empty() {
                return fail("library_used", users.join(", "));
            }
            let p = Arc::make_mut(&mut o.project);
            let Some(i) = p.libraries.iter().position(|l| l.id == library) else {
                return fail("library_missing", library);
            };
            let gone = p.libraries.remove(i);
            o.dropped.retain(|l| l.id != gone.id);
            o.dropped.push(gone);
            o.touch();
            Ok(())
        })
    }

    /// The file for others, and the project remembers what was said of it. The
    /// same version may be given again as long as nothing has changed.
    pub fn give(&self, id: u32, version: &str, author: &str, licence: &str) -> Result<Vec<u8>> {
        let version: Version = version.parse()?;
        let [author, licence] = [author, licence].map(|t| t.trim().chars().take(AUTHOR).collect());
        self.with(id, |o| {
            if let Some(last) = &o.project.given
                && (version < last.version || last.draft && version == last.version)
            {
                return fail("version_old", last.version.to_string());
            }
            let mut next = (*o.project).clone();
            next.give_all_legs()?;
            if next.elements().next().is_none() {
                return fail("library_empty", &next.name);
            }
            next.given = Some(Given {
                version,
                author,
                licence,
                draft: false,
            });
            let bytes = write(&next)?;
            if next != *o.project {
                o.project = Arc::new(next);
                o.revision += 1;
            }
            Ok(bytes)
        })
    }
}
