# The parts

```
page/              draws, takes clicks           React
crates/editor      projects, undo, runs          Rust
crates/project     .cg files, libraries, limits
crates/board       circuits, elements, simulator
crates/afdk        files of AFDK
crates/net         gates and their network
app/               windows, menus, files         Tauri
```

*`crates/project` is not there yet, and `app` is one plain window so far.*

Each part knows only those below it. The page and `editor` speak JSON.

- **One process owns everything.** Windows and tabs only show it. A closed tab loses nothing.
- **A change names the revision it was made on.** An old one is refused, and the page asks again.
- **Undo belongs to a circuit**, not to a window.
- **Every window is a full editor.** A circuit is open in one place: a tab, a half or a window.
- **Each run has its own thread**, a copy of the circuit, a stop and limits. The same circuit with
  the same inputs always gives the same signals.
- **The page never calculates.** Laying wires is drawing, so that it does.
