# The `.cg` file

*Format 1, planned for 0.0.1. It may change until 0.1.0; after that every version reads it.*

A `.cg` file is a ZIP:

```
compguru.json                 the manifest
circuits/full-adder.json      one file for each circuit
libraries/registers/…         a library in use, whole
```

```json
{
  "format": 1,
  "kind": "project",
  "name": "Adder",
  "main": "k2m9x4ta",
  "circuits": { "k2m9x4ta": "circuits/full-adder.json" },
  "libraries": { "registers": { "id": "91be…", "version": "1.2.0", "digest": "sha256:…" } }
}
```

**A circuit holds** its name and legs, elements, wires, names, sets of inputs, the rows of the
diagram and table, and the settings of a run. **It does not hold** zoom, undo, results or the
moment shown, so looking at a circuit never changes its file.

**An element says what it is:**

| `use` | Means |
| --- | --- |
| `std/ram`, `"words": 16` | one of the program |
| `here/p7d1c8we` | a circuit of this project |
| `registers/a81kd0zz` | one of a library |

**Rules**

- Circuits, elements and legs are known by ID. Names may change freely.
- One element, wire or name on a line, in a steady order: a small change is a small diff.
- A newer format and unknown fields are refused with a message.
- There are limits on size, files, depth and legs (255). No `..`, no links, `/` only.
- A ZIP without `compguru.json` is not ours. The program says so.
