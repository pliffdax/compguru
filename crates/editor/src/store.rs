//! Open projects. They live here and nowhere else: a window only shows them,
//! and names the revision that it has seen when it changes something.
mod libraries;
mod plugins;

use crate::Result;
use compguru_board::{
    doc::{Board, Own, Press},
    graph::{Graph, Machine},
};
use compguru_net::{Diagnostic, fail};
use compguru_project::{
    Circuit, Face, HERE, InputSet, LIBRARY, Leg, Project, bare, linked, new_id, read, write,
};
use libraries::Update;
pub use libraries::{Element, Label, Shelf, Taken};
pub use plugins::{List, Named, Placed, Reply, Seen, Shown, Told, Tool};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime},
};

/// How far back a person can go.
const STEPS: usize = 200;
/// More sets of inputs than anybody writes for one circuit.
const SETS: usize = 1000;

/// What a circuit was before and after, for undo.
#[derive(Debug, Default)]
struct Track {
    revision: u64,
    past: Vec<Step>,
    future: Vec<Step>,
}

#[derive(Debug)]
struct Step {
    circuit: Circuit,
    /// What changed was a library and not the drawing.
    update: Option<Arc<Update>>,
}

impl Track {
    fn remember(&mut self, step: Step) {
        if self.past.len() == STEPS {
            self.past.remove(0);
        }
        self.past.push(step);
        self.future.clear();
    }
}

#[derive(Debug)]
struct Open {
    /// A run takes a copy and leaves the rest to go on.
    project: Arc<Project>,
    path: Option<PathBuf>,
    /// The file as it was when it was read or written.
    stamp: Option<(SystemTime, u64)>,
    tracks: HashMap<String, Track>,
    /// Counts changes. The other two are where it was saved and copied.
    revision: u64,
    saved: u64,
    copied: u64,
    /// The name of its copy. Numbers begin anew with every start.
    copy: String,
    /// Libraries that were taken away. An undone step may need them.
    dropped: Vec<Arc<Project>>,
}

#[derive(Debug, Default)]
struct State {
    version: u64,
    last: u32,
    projects: BTreeMap<u32, Open>,
    /// What was copied, and the project whose circuits it may have inside.
    clip: Option<(u32, Board)>,
}

#[derive(Debug, Default)]
pub struct Store {
    state: Mutex<State>,
    changed: Condvar,
    /// Where copies are kept for the day when the program ends by itself.
    copies: Option<PathBuf>,
    plugins: plugins::Plugins,
}

/// A project for the list of a window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Overview {
    pub id: u32,
    pub name: String,
    pub path: Option<PathBuf>,
    pub unsaved: bool,
    pub main: String,
    pub circuits: Vec<Listed>,
    pub libraries: Vec<Shelf>,
    /// Elements that one of the circuits has from a library of AFDK.
    pub afdk: Vec<Brought>,
    /// Nothing until the project was given to others.
    pub given: Option<Label>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Brought {
    pub key: String,
    pub name: String,
    /// What is written inside of it.
    pub title: String,
    pub note: String,
    pub folder: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub note: String,
    pub folder: Vec<String>,
    /// It is drawn as a graph, and no element can be put into it.
    pub machine: bool,
    pub revision: u64,
    /// The circuits that have it as an element.
    pub users: Vec<String>,
    /// The circuits that it may not have inside, because they have it.
    pub around: Vec<String>,
}

/// A circuit for the window that draws it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    pub revision: u64,
    pub name: String,
    /// What is written on it as an element, if it is not the name.
    pub title: Option<String>,
    pub legs: Vec<Leg>,
    /// Of a state machine, and what is made of it.
    pub graph: Option<Graph>,
    pub machine: Option<Machine>,
    pub board: Board,
    /// The names of the sets of inputs, and which of them is in the board.
    pub sets: Vec<String>,
    pub current: usize,
    pub undo: bool,
    pub redo: bool,
    /// Circuits that look another way now than when the lines were drawn.
    pub fresh: Vec<Own>,
}

/// An automaton out of a library of AFDK that is a circuit of the project now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Unfolded {
    pub id: String,
    /// The circuit where it stood.
    pub view: View,
}

/// A copy of a project that nobody has saved.
#[derive(Serialize, Deserialize)]
struct Copy {
    path: Option<PathBuf>,
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let of = std::fs::metadata(path).ok()?;
    Some((of.modified().ok()?, of.len()))
}

/// The new file is whole before the old one goes.
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let failed = |e: std::io::Error| Diagnostic::new("file_write_failed", e.to_string());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let beside = path.with_file_name(format!(".{name}.{}", new_id()));
    let done = std::fs::File::create(&beside).and_then(|mut file| {
        std::io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
        std::fs::rename(&beside, path)
    });
    done.map_err(|e| {
        let _ = std::fs::remove_file(&beside);
        failed(e)
    })
}

/// The presses of the inputs when `then` has other names in the same places.
fn renamed(now: &Circuit, then: &Circuit) -> Vec<Press> {
    let (graphs, now, then) = ((&now.graph, &then.graph), &now.board, &then.board);
    // The rows of an automaton are not its own. One name for another is seen by
    // what else is there.
    if let (Some(a), Some(b)) = graphs {
        let ([a, _], [b, _]) = (a.machine().names(), b.machine().names());
        let gone: Vec<_> = a.iter().filter(|n| !b.contains(n)).collect();
        let come: Vec<_> = b.iter().filter(|n| !a.contains(n)).collect();
        let mut presses = now.presses.clone();
        if let ([gone], [come]) = (&gone[..], &come[..]) {
            for p in presses.iter_mut().filter(|p| p.signal == **gone) {
                p.signal.clone_from(come);
            }
        }
        return presses;
    }
    let known: HashSet<&str> = then.names.iter().map(|n| n.name.as_str()).collect();
    let to = |signal: &str| {
        if known.contains(signal) {
            return None;
        }
        let mut places = now.names.iter().filter(|n| n.name == signal);
        places.find_map(|n| then.names.iter().find(|t| t.at == n.at))
    };
    let mut presses = now.presses.clone();
    for p in &mut presses {
        if let Some(n) = to(&p.signal) {
            p.signal.clone_from(&n.name);
        }
    }
    presses
}

impl Open {
    fn new(project: Project, path: Option<PathBuf>) -> Self {
        Self {
            project: Arc::new(project),
            stamp: path.as_deref().and_then(stamp),
            path,
            tracks: HashMap::new(),
            revision: 0,
            saved: 0,
            copied: 0,
            copy: new_id(),
            dropped: vec![],
        }
    }

    /// The project is not as it was saved, nor as it was given to others.
    fn touch(&mut self) {
        self.revision += 1;
        if self.project.given.as_ref().is_some_and(|g| !g.draft)
            && let Some(given) = &mut Arc::make_mut(&mut self.project).given
        {
            given.draft = true;
        }
    }

    /// Changes a circuit and keeps what it was if it is a step of its own.
    fn change(&mut self, id: &str, step: bool, act: impl FnOnce(&mut Circuit)) -> Result<()> {
        let circuit = Arc::make_mut(&mut self.project).get_mut(id)?;
        let before = circuit.clone();
        act(circuit);
        if *circuit == before {
            return Ok(());
        }
        let track = self.tracks.entry(id.into()).or_default();
        track.revision += 1;
        if step {
            track.remember(Step {
                circuit: before,
                update: None,
            });
        }
        self.touch();
        Ok(())
    }

    fn back(&mut self, id: &str, undo: bool) -> Result<()> {
        if let Some(update) = self.step(id, undo)?
            && let Err(e) = self.turn(id, &update, undo)
        {
            self.step(id, !undo)?;
            return Err(e);
        }
        self.recall(id)
    }

    /// One circuit goes one step. Says whether that step was an update.
    fn step(&mut self, id: &str, undo: bool) -> Result<Option<Arc<Update>>> {
        let circuit = Arc::make_mut(&mut self.project).get_mut(id)?;
        let track = self.tracks.entry(id.into()).or_default();
        let from = if undo {
            &mut track.past
        } else {
            &mut track.future
        };
        let Some(Step {
            circuit: mut then,
            update,
        }) = from.pop()
        else {
            return Ok(None);
        };
        // What the inputs do is not a part of the drawing.
        then.board.presses = renamed(circuit, &then);
        // It got them when it was used, which is no step.
        if then.legs.is_empty() {
            then.legs.clone_from(&circuit.legs);
        }
        let presses = then.board.presses.clone();
        then.sets.clone_from(&circuit.sets);
        then.current = circuit.current;
        if let Some(set) = then.sets.get_mut(then.current) {
            set.presses = presses;
        }
        let now = std::mem::replace(circuit, then);
        let to = if undo {
            &mut track.future
        } else {
            &mut track.past
        };
        to.push(Step {
            circuit: now,
            update: update.clone(),
        });
        track.revision += 1;
        self.touch();
        Ok(update)
    }

    fn overview(&self, id: u32) -> Overview {
        let p = &self.project;
        let names = |ids: Vec<&str>| {
            let names = ids.into_iter().filter_map(|id| p.get(id).ok());
            names.map(|c| c.name.clone()).collect()
        };
        let circuits = p.circuits.iter().map(|(id, c)| Listed {
            id: id.clone(),
            name: c.name.clone(),
            note: c.note.clone(),
            folder: c.folder.clone(),
            machine: c.graph.is_some(),
            revision: self.tracks.get(id).map_or(0, |t| t.revision),
            users: names(p.users(id)),
            around: {
                let others = p.circuits.iter().map(|o| o.0.clone());
                others.filter(|o| p.way(o, id).is_some()).collect()
            },
        });
        Overview {
            id,
            name: p.name.clone(),
            path: self.path.clone(),
            unsaved: self.revision != self.saved,
            main: p.main.clone(),
            circuits: circuits.collect(),
            libraries: self.shelves(),
            afdk: {
                let one = |o: &Own| Brought {
                    key: o.key.clone(),
                    name: o.name.clone(),
                    title: o.shape.title.clone(),
                    note: o.note.clone(),
                    folder: o.folder.clone(),
                };
                p.from_afdk().into_iter().map(one).collect()
            },
            given: self.label(),
        }
    }

    fn view(&self, id: &str) -> Result<View> {
        let circuit = self.project.seen(id)?;
        let board = self.project.shown(id)?;
        let closed = id.starts_with(LIBRARY);
        let mut fresh = vec![];
        for own in &board.library {
            let used = own.key.strip_prefix(HERE).unwrap_or(&own.key);
            if linked(&own.key)
                && !closed
                && let Ok(mut now) = self.project.element(used)
            {
                now.body = Default::default();
                if now.legs != own.legs || now.shape != own.shape {
                    fresh.push(now);
                }
            }
        }
        let track = self.tracks.get(id);
        Ok(View {
            revision: track.map_or(0, |t| t.revision),
            name: circuit.name.clone(),
            title: circuit.title.clone(),
            legs: circuit.legs.clone(),
            machine: circuit.graph.as_ref().map(Graph::machine),
            graph: circuit.graph.clone(),
            board,
            // The inside of a library is only looked at, with its present set.
            sets: match closed {
                true => vec![String::new()],
                false => circuit.sets.iter().map(|s| s.name.clone()).collect(),
            },
            current: if closed { 0 } else { circuit.current },
            undo: track.is_some_and(|t| !t.past.is_empty()),
            redo: track.is_some_and(|t| !t.future.is_empty()),
            fresh,
        })
    }
}

impl Store {
    /// Brings back what was not saved when the program ended the last time.
    pub fn new(copies: Option<PathBuf>) -> Self {
        let store = Self {
            copies,
            ..Default::default()
        };
        let Some(folder) = &store.copies else {
            return store;
        };
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
        for path in files.map(|f| f.path()) {
            if path.extension().is_none_or(|e| e != "cg") {
                continue;
            }
            let project = std::fs::read(&path).ok().and_then(|b| read(&b).ok());
            let beside = path.with_extension("json");
            let copy = std::fs::read(&beside).ok();
            let copy = copy.and_then(|b| serde_json::from_slice::<Copy>(&b).ok());
            // A copy that cannot be read stays where it is.
            let (Some(project), Some(Copy { path: of })) = (project, copy) else {
                continue;
            };
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let open = Open {
                revision: 1,
                copied: 1,
                copy: name.into_owned(),
                ..Open::new(project, of)
            };
            let mut state = store.lock();
            state.last += 1;
            let id = state.last;
            state.projects.insert(id, open);
        }
        store
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A fault while the lock was held is told where it happened.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state and tells all windows.
    fn act<T>(&self, act: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let mut state = self.lock();
        let done = act(&mut state)?;
        state.version += 1;
        self.changed.notify_all();
        Ok(done)
    }

    fn with<T>(&self, id: u32, act: impl FnOnce(&mut Open) -> Result<T>) -> Result<T> {
        self.act(|state| act(open(state, id)?))
    }

    /// The version after `seen`, or the same one if nothing changes in time.
    pub fn wait(&self, seen: u64, most: Duration) -> u64 {
        let same = |s: &mut State| s.version == seen;
        let done = self.changed.wait_timeout_while(self.lock(), most, same);
        done.unwrap_or_else(PoisonError::into_inner).0.version
    }

    pub fn list(&self) -> Vec<Overview> {
        let state = self.lock();
        state
            .projects
            .iter()
            .map(|(&id, o)| o.overview(id))
            .collect()
    }

    pub fn overview(&self, id: u32) -> Result<Overview> {
        Ok(open(&mut self.lock(), id)?.overview(id))
    }

    fn insert(&self, new: Open) -> Result<u32> {
        self.act(|state| {
            state.last += 1;
            state.projects.insert(state.last, new);
            Ok(state.last)
        })
    }

    pub fn create(&self, name: &str, circuit: &str) -> Result<u32> {
        self.insert(Open::new(Project::new(name, circuit), None))
    }

    /// One that comes with the program.
    pub(crate) fn begin(&self, mut project: Project) -> Result<u32> {
        // What everybody begins from is not one library in many hands.
        project.id = new_id();
        self.insert(Open::new(project, None))
    }

    /// A project out of bytes, which has no file on this computer.
    pub fn take(&self, bytes: &[u8]) -> Result<u32> {
        self.insert(Open::new(read(bytes)?, None))
    }

    /// The same file is the same project, whoever opens it.
    pub fn open(&self, path: &Path) -> Result<u32> {
        let failed = |e: std::io::Error| Diagnostic::new("file_read_failed", e.to_string());
        let path = path.canonicalize().map_err(failed)?;
        let known = |s: &State| {
            let mut all = s.projects.iter();
            all.find(|p| p.1.path.as_ref() == Some(&path)).map(|p| *p.0)
        };
        if let Some(id) = known(&self.lock()) {
            return Ok(id);
        }
        let new = Open::new(
            read(&std::fs::read(&path).map_err(failed)?)?,
            Some(path.clone()),
        );
        self.act(|state| {
            if let Some(id) = known(state) {
                return Ok(id);
            }
            state.last += 1;
            state.projects.insert(state.last, new);
            Ok(state.last)
        })
    }

    pub fn bytes(&self, id: u32) -> Result<Vec<u8>> {
        let project = open(&mut self.lock(), id)?.project.clone();
        write(&project)
    }

    /// `force` goes over a file that somebody else has changed meanwhile.
    pub fn save(&self, id: u32, to: Option<&Path>, force: bool) -> Result<()> {
        let (project, revision, path, known) = {
            let mut state = self.lock();
            let o = open(&mut state, id)?;
            (o.project.clone(), o.revision, o.path.clone(), o.stamp)
        };
        let Some(path) = to.map(Path::to_owned).or_else(|| path.clone()) else {
            return fail("project_unnamed", "");
        };
        let own = to.is_none_or(|to| {
            to.canonicalize()
                .ok()
                .is_some_and(|to| Some(to) == self.path(id))
        });
        if own && !force && known.is_some() && stamp(&path) != known {
            return fail("project_changed", path.to_string_lossy());
        }
        let taken = |s: &State| {
            let real = path.canonicalize().ok();
            s.projects
                .iter()
                .any(|(&other, o)| other != id && real.is_some() && o.path == real)
        };
        if taken(&self.lock()) {
            return fail("project_taken", path.to_string_lossy());
        }
        replace(&path, &write(&project)?)?;
        self.with(id, |o| {
            o.stamp = stamp(&path);
            o.path = Some(path.canonicalize().unwrap_or(path));
            o.saved = revision;
            Ok(())
        })?;
        self.copy();
        Ok(())
    }

    fn path(&self, id: u32) -> Option<PathBuf> {
        self.lock().projects.get(&id)?.path.clone()
    }

    /// Unsaved work is let go only when the person has said so.
    pub fn close(&self, id: u32, force: bool) -> Result<()> {
        let copy = self.act(|state| {
            let o = open(state, id)?;
            if o.revision != o.saved && !force {
                return fail("project_unsaved", &o.project.name);
            }
            let gone = state.projects.remove(&id);
            Ok(gone.map(|o| o.copy))
        })?;
        if let Some(copy) = copy {
            self.forget(&copy);
        }
        Ok(())
    }

    fn place(&self, copy: &str) -> Option<PathBuf> {
        Some(self.copies.as_ref()?.join(format!("{copy}.cg")))
    }

    fn forget(&self, copy: &str) {
        if let Some(path) = self.place(copy) {
            let _ = std::fs::remove_file(path.with_extension("json"));
            let _ = std::fs::remove_file(path);
        }
    }

    /// Writes a copy of every project that has changed since the last one. The
    /// program does it every few seconds.
    pub fn copy(&self) {
        self.plugins.write();
        let Some(folder) = &self.copies else { return };
        let all: Vec<_> = {
            let mut state = self.lock();
            let changed = state
                .projects
                .iter_mut()
                .filter(|(_, o)| o.copied != o.revision || o.saved == o.revision);
            changed
                .map(|(&id, o)| {
                    o.copied = o.revision;
                    let unsaved = o.saved != o.revision;
                    let project = unsaved.then(|| o.project.clone());
                    (id, o.copy.clone(), project, o.path.clone())
                })
                .collect()
        };
        for (id, copy, project, path) in all {
            let (Some(project), Some(place)) = (project, self.place(&copy)) else {
                self.forget(&copy);
                continue;
            };
            let kept = std::fs::create_dir_all(folder)
                .map_err(|e| Diagnostic::new("file_write_failed", e.to_string()))
                .and_then(|()| replace(&place, &write(&project)?))
                .and_then(|()| {
                    let text = serde_json::to_vec(&Copy { path }).expect("a path");
                    replace(&place.with_extension("json"), &text)
                });
            if kept.is_err()
                && let Some(o) = self.lock().projects.get_mut(&id)
            {
                // The next round tries again.
                o.copied = o.saved;
            }
        }
    }

    // Circuits ---------------------------------------------------------------

    pub fn view(&self, id: u32, circuit: &str) -> Result<View> {
        open(&mut self.lock(), id)?.view(circuit)
    }

    /// `base` is the revision that the person has changed.
    pub fn change(&self, id: u32, circuit: &str, base: u64, board: Board) -> Result<View> {
        self.changed(id, circuit, base, board, true)
    }

    /// The same drawing with its lines laid anew for elements that look another
    /// way now. That is no step: undo would only ask for it again.
    pub fn lay(&self, id: u32, circuit: &str, base: u64, board: Board) -> Result<View> {
        self.changed(id, circuit, base, board, false)
    }

    fn changed(&self, id: u32, circuit: &str, base: u64, board: Board, own: bool) -> Result<View> {
        board.validate()?;
        self.with(id, |o| {
            if o.tracks.get(circuit).map_or(0, |t| t.revision) != base {
                return fail("circuit_changed", circuit);
            }
            o.project.allowed(circuit, &board)?;
            let old = &o.project.get(circuit)?.board;
            let still = |b: &Board| {
                let mut b = Board {
                    presses: vec![],
                    time: 0.0,
                    ..b.clone()
                };
                b.library.iter_mut().for_each(bare);
                b
            };
            let step = own && still(old) != still(&board);
            o.change(circuit, step, |c| c.change(board))?;
            o.view(circuit)
        })
    }

    /// The same for the graph of a state machine.
    pub fn draw(&self, id: u32, circuit: &str, base: u64, graph: Graph) -> Result<View> {
        if !graph.fits() {
            return fail("graph_large", "");
        }
        self.with(id, |o| {
            if o.tracks.get(circuit).map_or(0, |t| t.revision) != base {
                return fail("circuit_changed", circuit);
            }
            if o.project.get(circuit)?.graph.is_none() {
                return fail("invalid_request", "graph");
            }
            o.change(circuit, true, |c| c.draw(graph))?;
            o.view(circuit)
        })
    }

    pub fn back(&self, id: u32, circuit: &str, undo: bool) -> Result<View> {
        self.with(id, |o| {
            o.back(circuit, undo)?;
            // Another circuit may have got this one inside since then.
            let board = &o.project.get(circuit)?.board;
            if let Err(e) = o.project.allowed(circuit, board) {
                o.back(circuit, !undo)?;
                return Err(e);
            }
            o.view(circuit)
        })
    }

    /// A state machine: this one, or a new one with a begin and an end. A copy
    /// takes the inputs, the rows and the settings of a run from `like`.
    pub fn add_graph(
        &self,
        id: u32,
        name: &str,
        graph: Option<Graph>,
        like: Option<Board>,
    ) -> Result<String> {
        let like = like.unwrap_or_default();
        like.validate()?;
        let graph = graph.unwrap_or_else(|| Graph::new([new_id(), new_id()]));
        if !graph.fits() {
            return fail("graph_large", "");
        }
        self.with(id, |o| {
            let project = Arc::make_mut(&mut o.project);
            let mut circuit = Circuit::machine(name, graph);
            circuit.change(like);
            let id = project.add(circuit);
            o.touch();
            Ok(id)
        })
    }

    /// The graph of an automaton out of a library of AFDK, to be changed. Undo
    /// in the circuit where it stood brings the element back.
    pub fn unfold(&self, id: u32, circuit: &str, element: &str) -> Result<Unfolded> {
        self.with(id, |o| {
            let (new, board) = Arc::make_mut(&mut o.project).unfold(circuit, element)?;
            o.change(circuit, true, |c| c.change(board))?;
            let view = o.view(circuit)?;
            Ok(Unfolded { id: new, view })
        })
    }

    pub fn add(&self, id: u32, name: &str, board: Option<Board>) -> Result<String> {
        if let Some(b) = &board {
            b.validate()?;
        }
        self.with(id, |o| {
            let mut circuit = Circuit::new(name);
            circuit.change(board.unwrap_or_default());
            let project = Arc::make_mut(&mut o.project);
            let id = project.add(circuit);
            if let Err(e) = project.allowed(&id, &project.get(&id)?.board) {
                project.circuits.pop();
                return Err(e);
            }
            o.touch();
            Ok(id)
        })
    }

    pub fn rename(&self, id: u32, circuit: Option<&str>, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 100 {
            return fail("name_length", name);
        }
        self.with(id, |o| match circuit {
            Some(circuit) => o.change(circuit, false, |c| c.name = name.into()),
            None => {
                Arc::make_mut(&mut o.project).name = name.into();
                o.touch();
                Ok(())
            }
        })
    }

    /// A circuit that others have inside stays, and its users are named.
    pub fn remove(&self, id: u32, circuit: &str) -> Result<()> {
        self.with(id, |o| {
            let p = Arc::make_mut(&mut o.project);
            let users: Vec<String> = p
                .users(circuit)
                .into_iter()
                .filter_map(|u| Some(p.get(u).ok()?.name.clone()))
                .collect();
            if !users.is_empty() {
                return fail("circuit_used", users.join(", "));
            }
            p.get(circuit)?;
            if p.circuits.len() == 1 {
                return fail("circuit_last", "");
            }
            p.circuits.retain(|c| c.0 != circuit);
            if p.main == circuit {
                p.main.clone_from(&p.circuits[0].0);
            }
            o.tracks.remove(circuit);
            o.touch();
            Ok(())
        })
    }

    /// How the circuit looks as an element. A leg that was there keeps its ID,
    /// so that the lines to it stay.
    pub fn look(&self, id: u32, circuit: &str, face: Face) -> Result<View> {
        face.check()?;
        self.with(id, |o| {
            o.change(circuit, true, |c| c.put_face(circuit, face))?;
            o.view(circuit)
        })
    }

    /// The same before the person has agreed to it: nothing is changed.
    pub fn try_look(&self, id: u32, circuit: &str, face: Face) -> Result<Own> {
        let project = open(&mut self.lock(), id)?.project.clone();
        let mut own = project.tried(circuit, face)?;
        own.body = Default::default();
        Ok(own)
    }

    /// Changes the sets of inputs. The drawing stays as it is, so that is no
    /// step for undo.
    fn sets(
        &self,
        id: u32,
        circuit: &str,
        act: impl FnOnce(&mut Vec<InputSet>, &mut usize) -> Result<()>,
    ) -> Result<View> {
        self.with(id, |o| {
            let now = o.project.get(circuit)?;
            let (mut sets, mut current) = (now.sets.clone(), now.current);
            act(&mut sets, &mut current)?;
            if sets.len() > SETS || sets.iter().any(|s| s.name.chars().count() > 100) {
                return fail("set_limit", "");
            }
            let Some(set) = sets.get(current) else {
                return fail("set_missing", "");
            };
            let presses = set.presses.clone();
            o.change(circuit, false, |c| {
                (c.sets, c.current, c.board.presses) = (sets, current, presses);
            })?;
            o.view(circuit)
        })
    }

    pub fn choose_set(&self, id: u32, circuit: &str, index: usize) -> Result<View> {
        self.sets(id, circuit, |_, current| {
            *current = index;
            Ok(())
        })
    }

    /// One more set, which begins as the current one is.
    pub fn add_set(&self, id: u32, circuit: &str, name: &str) -> Result<View> {
        self.sets(id, circuit, |sets, current| {
            let presses = sets.get(*current).map_or(vec![], |s| s.presses.clone());
            *current += 1;
            let name = name.trim().into();
            sets.insert(*current, InputSet { name, presses });
            Ok(())
        })
    }

    pub fn rename_set(&self, id: u32, circuit: &str, index: usize, name: &str) -> Result<View> {
        self.sets(id, circuit, |sets, _| {
            let missing = || Diagnostic::new("set_missing", "");
            sets.get_mut(index).ok_or_else(missing)?.name = name.trim().into();
            Ok(())
        })
    }

    /// There is always one.
    pub fn remove_set(&self, id: u32, circuit: &str, index: usize) -> Result<View> {
        self.sets(id, circuit, |sets, current| {
            if index >= sets.len() || sets.len() == 1 {
                return fail("set_missing", "");
            }
            sets.remove(index);
            if *current > index || *current == sets.len() {
                *current -= 1;
            }
            Ok(())
        })
    }

    /// All of them at once, as a file of AFDK brings them.
    pub fn put_sets(&self, id: u32, circuit: &str, new: Vec<InputSet>) -> Result<View> {
        for set in &new {
            let presses = set.presses.clone();
            Board {
                presses,
                ..Default::default()
            }
            .validate()?;
        }
        self.sets(id, circuit, |sets, current| {
            (*sets, *current) = (new, 0);
            Ok(())
        })
    }

    /// A circuit as an element for a sheet, one of the project or of a library.
    /// It gets legs if it has none yet.
    pub fn element(&self, id: u32, circuit: &str) -> Result<Own> {
        self.with(id, |o| {
            if !circuit.starts_with(LIBRARY) && o.project.get(circuit)?.legs.is_empty() {
                Arc::make_mut(&mut o.project).give_legs(circuit)?;
                o.touch();
            }
            let mut own = o.project.element(circuit)?;
            if own.legs.is_empty() {
                return fail("circuit_no_legs", &own.name);
            }
            own.body = Default::default();
            Ok(own)
        })
    }

    /// An element out of a library of AFDK for a circuit that does not have it,
    /// and those that it is made of.
    pub fn from_afdk(&self, id: u32, key: &str) -> Result<Vec<Own>> {
        self.with(id, |o| o.project.with_parts(key))
    }

    pub fn copied(&self, id: u32, board: Board) -> Result<()> {
        board.validate()?;
        self.lock().clip = Some((id, board));
        Ok(())
    }

    /// What was copied, in this window or in another one. The circuits of
    /// another project do not come along.
    pub fn pasted(&self, id: u32) -> Result<Option<Board>> {
        let mut state = self.lock();
        let Some((from, board)) = state.clip.clone() else {
            return Ok(None);
        };
        // Those of a library do if it is there too.
        let mut parts = board.elements.iter().map(|e| &*e.part);
        let project = &open(&mut state, id)?.project;
        if parts
            .any(|p| p.starts_with(LIBRARY) && (p.matches(LIBRARY).count() > 1 || !project.has(p)))
        {
            return fail("clip_library", "");
        }
        if from != id && board.elements.iter().any(|e| e.part.starts_with(HERE)) {
            return fail("clip_circuits", "");
        }
        Ok(Some(board))
    }

    /// The person has the file by another way than `save`.
    pub fn saved(&self, id: u32) -> Result<()> {
        self.with(id, |o| {
            o.saved = o.revision;
            Ok(())
        })
    }

    /// The drawing with all that its elements have inside, for a run.
    pub fn filled(&self, id: u32, board: &Board) -> Result<Board> {
        let project = open(&mut self.lock(), id)?.project.clone();
        project.filled(board)
    }
}

fn open(state: &mut State, id: u32) -> Result<&mut Open> {
    let found = state.projects.get_mut(&id);
    found.ok_or_else(|| Diagnostic::new("project_missing", id.to_string()))
}
