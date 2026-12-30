//! Circuits that belong together.
use crate::{Circuit, Face, Given, HERE, LIBRARY, MOST_LEGS, library, linked, new_id};
use compguru_afdk::file::Model;
use compguru_board::{
    doc::{Board, Body, Own},
    own,
};
use compguru_net::{Diagnostic, Result, fail};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::Arc,
};

/// Circuits inside of circuits.
const DEPTH: usize = 8;
/// Elements, lines and names of a drawing with all that is inside of it. A file
/// of a few lines can ask for more than any memory holds.
pub(crate) const UNFOLDED: usize = 2_000_000;

/// How much deeper and how much larger it may still get.
#[derive(Clone, Copy)]
struct Room<'a> {
    depth: usize,
    left: &'a Cell<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    /// By it another project knows this one as a library.
    pub id: String,
    pub name: String,
    /// The circuit that opens first.
    pub main: String,
    /// In the order of the list, each with its ID.
    pub circuits: Vec<(String, Circuit)>,
    /// The projects whose circuits stand in these, each whole.
    pub libraries: Vec<Arc<Project>>,
    /// Nothing until the person has given it to others.
    pub given: Option<Given>,
}

impl<'a> Room<'a> {
    fn new(left: &'a Cell<usize>) -> Self {
        Self { depth: DEPTH, left }
    }

    fn with(self, board: &Board) -> Result<Self> {
        let size = 1 + board.elements.len() + board.wires.len() + board.names.len();
        let Some(left) = self.left.get().checked_sub(size) else {
            return fail("board_size", "library");
        };
        let Some(depth) = self.depth.checked_sub(1) else {
            return fail("board_depth", "library");
        };
        self.left.set(left);
        Ok(Self { depth, ..self })
    }
}

/// The circuits whose elements a drawing has.
fn used(board: &Board) -> BTreeSet<&str> {
    let parts = board.elements.iter();
    parts.filter_map(|e| e.part.strip_prefix(HERE)).collect()
}

/// A circuit of a library is changed where it belongs.
fn absent(id: &str) -> Diagnostic {
    let code = match id.starts_with(LIBRARY) {
        true => "library_closed",
        false => "circuit_missing",
    };
    Diagnostic::new(code, id)
}

impl Project {
    /// With one empty circuit.
    pub fn new(name: &str, circuit: &str) -> Self {
        let id = new_id();
        Self {
            id: id.clone(),
            name: name.into(),
            main: id.clone(),
            circuits: vec![(id, Circuit::new(circuit))],
            ..Default::default()
        }
    }

    pub fn get(&self, id: &str) -> Result<&Circuit> {
        let found = self.circuits.iter().find(|c| c.0 == id);
        found.map(|c| &c.1).ok_or_else(|| absent(id))
    }

    pub fn get_mut(&mut self, id: &str) -> Result<&mut Circuit> {
        let found = self.circuits.iter_mut().find(|c| c.0 == id);
        found.map(|c| &mut c.1).ok_or_else(|| absent(id))
    }

    pub fn add(&mut self, circuit: Circuit) -> String {
        let id = loop {
            let id = new_id();
            if self.get(&id).is_err() {
                break id;
            }
        };
        self.circuits.push((id.clone(), circuit));
        id
    }

    /// The circuits that have this one as an element.
    pub fn users(&self, id: &str) -> Vec<&str> {
        let has = |c: &&(String, Circuit)| used(&c.1.board).contains(id);
        self.circuits
            .iter()
            .filter(has)
            .map(|c| c.0.as_str())
            .collect()
    }

    /// The names of the circuits on the way from one to another that it has
    /// inside, however deep, both of them included.
    pub fn way(&self, from: &str, to: &str) -> Option<Vec<String>> {
        let mut seen = BTreeSet::new();
        let mut ways = vec![vec![from.to_owned()]];
        while let Some(way) = ways.pop() {
            let last = way.last()?.clone();
            let names = || {
                way.iter()
                    .filter_map(|id| Some(self.get(id).ok()?.name.clone()))
            };
            if last == to {
                return Some(names().collect());
            }
            if !seen.insert(last.clone()) {
                continue;
            }
            if let Ok(circuit) = self.get(&last) {
                ways.extend(used(&circuit.board).into_iter().map(|next| {
                    let mut way = way.clone();
                    way.push(next.into());
                    way
                }));
            }
        }
        None
    }

    /// A drawing may not have an element that has the drawing itself inside.
    pub fn allowed(&self, id: &str, board: &Board) -> Result<()> {
        let mut keys = board.elements.iter().map(|e| &e.part);
        if let Some(key) = keys.find(|k| linked(k) && !library::plain(k)) {
            return fail("project_element", key);
        }
        for next in used(board) {
            if let Some(mut way) = self.way(next, id) {
                way.insert(0, self.get(id)?.name.clone());
                return fail("project_circle", way.join(" → "));
            }
        }
        Ok(())
    }

    /// Nobody can save a project whose circuits hold one another.
    pub(crate) fn check(&self) -> Result<()> {
        for (id, circuit) in &self.circuits {
            self.allowed(id, &circuit.board)?;
        }
        if self.get(&self.main).is_err() {
            return fail("project_damaged", "main");
        }
        self.libraries.iter().try_for_each(|l| l.check())
    }

    /// The circuit gets legs when it is used for the first time: its inputs and
    /// the outputs that lead nowhere else.
    pub fn give_legs(&mut self, id: &str) -> Result<()> {
        self.legs_within(id, &Cell::new(UNFOLDED))
    }

    pub(crate) fn legs_within(&mut self, id: &str, left: &Cell<usize>) -> Result<()> {
        if !self.get(id)?.legs.is_empty() {
            return Ok(());
        }
        let board = self.fill(&self.get(id)?.board, Room::new(left))?;
        let mut legs = own::signals(&board);
        legs.retain(|s| s.leg);
        legs.sort_by_key(|s| !s.input);
        let legs = legs.into_iter().take(MOST_LEGS);
        let legs = legs.map(|s| (s.name, own::Look::default())).collect();
        self.get_mut(id)?.put_legs(id, legs);
        Ok(())
    }

    /// A circuit as an element, as it looks now: one of the project by its ID,
    /// or one of a library by `library/…`.
    pub fn element(&self, circuit: &str) -> Result<Own> {
        let key = match circuit.starts_with(LIBRARY) {
            true => circuit.to_owned(),
            false => format!("{HERE}{circuit}"),
        };
        self.inside(&key, Room::new(&Cell::new(UNFOLDED)))
    }

    /// How a circuit of the project would look with another face.
    pub fn tried(&self, circuit: &str, face: Face) -> Result<Own> {
        face.check()?;
        let mut other = self.clone();
        other.get_mut(circuit)?.put_face(circuit, face);
        other.element(circuit)
    }

    fn inside(&self, key: &str, room: Room) -> Result<Own> {
        let missing = || Diagnostic::new("circuit_missing", key);
        let (of, id) = self.behind(key).ok_or_else(missing)?;
        let circuit = of.get(id)?;
        let Face { title, legs } = circuit.face();
        let board = of.fill(&circuit.board, room)?;
        let title = title.as_deref().unwrap_or(&circuit.name);
        let mut own = own::drawn(&board, key, &circuit.name, title, &legs);
        let shown = own.shape.left.iter().chain(&own.shape.right);
        // A name that no signal has any more is not a leg.
        let ids = shown.filter_map(|l| circuit.legs.iter().find(|c| c.name == l.label));
        own.legs = ids.map(|l| l.id.clone()).collect();
        Ok(own)
    }

    /// The elements out of AFDK's libraries that some circuit has, each once.
    pub fn from_afdk(&self) -> Vec<&Own> {
        let mut seen = HashSet::new();
        let all = self.circuits.iter().flat_map(|(_, c)| &c.board.library);
        all.filter(|o| !linked(&o.key) && seen.insert(&o.key))
            .collect()
    }

    /// One of them for another circuit, and after it all that it is made of.
    pub fn with_parts(&self, key: &str) -> Result<Vec<Own>> {
        let has = |c: &&(String, Circuit)| c.1.board.library.iter().any(|o| o.key == key);
        let Some((_, circuit)) = self.circuits.iter().find(has) else {
            return fail("circuit_missing", key);
        };
        let library = &circuit.board.library;
        let mut all: Vec<&Own> = library.iter().filter(|o| o.key == key).collect();
        let mut next = 0;
        while let Some(own) = all.get(next) {
            next += 1;
            let Body::Model(inside) = &own.body else {
                continue;
            };
            let Model::Net { elements, .. } = &inside.0 else {
                continue;
            };
            let edition = own.edition;
            for part in elements.iter().map(|e| e.part) {
                let mine = |o: &&Own| o.part == Some(part) && o.edition == edition;
                if let Some(own) = library.iter().find(mine)
                    && all.iter().all(|o| o.key != own.key)
                {
                    all.push(own);
                }
            }
        }
        Ok(all.into_iter().cloned().collect())
    }

    /// The drawing with everything that its elements have inside.
    pub fn filled(&self, board: &Board) -> Result<Board> {
        self.fill(board, Room::new(&Cell::new(UNFOLDED)))
    }

    fn fill(&self, board: &Board, room: Room) -> Result<Board> {
        let room = room.with(board)?;
        let mut board = board.clone();
        for look in &mut board.library {
            // Without its circuit it stays unknown, and the run says so.
            let Some((of, id)) = self.behind(&look.key) else {
                continue;
            };
            let now = self.inside(&look.key, room)?;
            let names = of.names(id)?;
            let shape = &mut look.shape;
            for (leg, id) in shape
                .left
                .iter_mut()
                .chain(&mut shape.right)
                .zip(&look.legs)
            {
                leg.label = names
                    .get(id.as_str())
                    .map_or(String::new(), |n| (*n).into());
            }
            look.name.clone_from(&now.name);
            look.shape.title.clone_from(&now.shape.title);
            look.body = now.body;
        }
        Ok(board)
    }

    fn names(&self, id: &str) -> Result<BTreeMap<&str, &str>> {
        let legs = self.get(id)?.legs.iter();
        Ok(legs.map(|l| (l.id.as_str(), l.name.as_str())).collect())
    }

    /// The drawing as a person sees it: names of legs as they are now, and
    /// nothing of what is inside.
    pub fn shown(&self, circuit: &str) -> Result<Board> {
        let mut board = self.filled(&self.seen(circuit)?.board)?;
        for own in &mut board.library {
            if linked(&own.key) {
                own.body = Body::Shape;
            }
        }
        Ok(board)
    }
}
