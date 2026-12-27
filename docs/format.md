# The `.cg` file

*Format 2. It may change until 0.1.0; after that every version reads it.*

A `.cg` file is a ZIP:

```
compguru.json                 the manifest
circuits/full-adder.json      one file for each circuit
```

```json
{
  "format": 2,
  "kind": "project",
  "name": "Adder",
  "main": "k2m9x4ta",
  "circuits": [
    {"id":"k2m9x4ta","file":"circuits/full-adder.json"}
  ]
}
```

**A circuit holds** its name and legs, elements, wires, names, sets of inputs, the rows of the
diagram and table, and the settings of a run. **It does not hold** zoom, undo, results or the
moment shown, so looking at a circuit never changes its file.

**An element says what it is:**

| `use` | Means |
| --- | --- |
| `std/ram`, `"words": 16, "digits": 4` | one of the program |
| `here/p7d1c8we` | a circuit of this project |
| `afdk/0abcdef0-00000064` | one of an AFDK library, kept whole in `afdk` |

`looks` says how the circuits in use looked when the lines to them were drawn: size, and the ID, name
and row of each leg. A line belongs to the ID.

*Planned for 0.0.3: `"kind": "library"`, and libraries in use under `libraries/`.*

**`table` and `diagram`** list signals. One entry may join several into a number: `RG[7..0]`, or
`a, b, c` with the highest digit first. **`inputs`** are the sets: what the inputs do in time.

**Rules**

- Circuits, elements and legs are known by ID. Names may change freely.
- One element, wire or name on a line, in a steady order: a small change is a small diff.
- A newer format and unknown fields are refused with a message.
- Format 2 added `instant`: the elements answer at once. Format 1 is still read.
- There are limits on size, files, depth and legs (255). No `..`, no links, `/` only.
- A ZIP without `compguru.json` is not ours. The program says so.
