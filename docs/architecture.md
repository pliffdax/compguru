# The parts

```
page/              draws, takes clicks           React
crates/editor      projects, undo, runs          Rust
crates/plugins     libraries with plugins, and where they run
crates/project     .cg files, libraries, limits
crates/board       circuits, elements, simulator
crates/afdk        files of AFDK
crates/net         gates and their network
app/               windows, menus, files         Tauri
```

Each part knows only those below it. The page and `editor` speak JSON.

- **One process owns everything.** Windows and tabs only show it. A closed tab loses nothing.
- **A change names the revision it was made on.** An old one is refused, and the page asks again.
- **Undo belongs to a circuit**, not to a window. An update of a library is one step for all
  circuits that use it: undone in one, it is undone in all.
- **Every window is a full editor.** In a window a circuit is open in one place, a tab of one half.
  Two windows may show the same circuit: the later change is refused and asked for again.
- **A circuit as an element is a reference.** Its lines are kept with the look they were drawn for and
  the IDs of its legs, so a change of the legs never moves a line to another leg.
- **Each run has its own thread**, a copy of the circuit, a stop and limits. The same circuit with
  the same inputs always gives the same signals.
- **A plugin runs in a memory of its own** and can only answer. Each question begins it anew, with a budget of
  time that the plugins it asks share.
- **A page of a plugin has a window of its own.** In it is our page, and in a frame of that the one of the plugin. They
  speak through one port, and our page asks the core. Windows with projects never hold a frame.
- **The page never calculates.** Laying wires is drawing, so that it does.
