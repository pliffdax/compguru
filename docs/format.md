# The `.cg` file

*Format 5. It may change until 0.1.0; after that every version reads it.*

A `.cg` file is a ZIP:

```
compguru.json                 the manifest
circuits/full-adder.json      one file for each circuit
libraries/a81kd0zz/…          a library in use, whole: the same files again
```

```json
{
  "format": 5,
  "kind": "project",
  "id": "h3v8w2qe",
  "name": "Adder",
  "version": "1.2.0",
  "author": "",
  "licence": "MIT",
  "main": "k2m9x4ta",
  "circuits": [
    {"id":"k2m9x4ta","file":"circuits/full-adder.json"}
  ],
  "libraries": [
    "a81kd0zz"
  ]
}
```

**`id`** is what other projects know this one by. Without it, it is the ID of the first circuit.
**`version`**, `author` and `licence` are there once the project was given to others, and
`"draft": true` if it has changed since. **`libraries`** are the IDs of those in `libraries/`.
Any project can be a library, so there is no other `kind`.

**A circuit holds** its name and legs, elements, wires, names, sets of inputs, the rows of the
diagram and table, and the settings of a run. **It does not hold** zoom, undo, results or the
moment shown, so looking at a circuit never changes its file.

**An element says what it is:**

| `use` | Means |
| --- | --- |
| `std/ram`, `"words": 16, "digits": 4` | one of the program |
| `here/p7d1c8we` | a circuit of this project |
| `library/a81kd0zz/m3n4p5q6` | a circuit of a library of this project |
| `afdk/0abcdef0-00000064` | one of an AFDK library, kept whole in `afdk` |

`looks` says how the circuits in use looked when the lines to them were drawn: size, and the ID, name
and row of each leg. A line belongs to the ID.

**A circuit as an element** is written with its name, or with `title` if it has one. `note` is what its
author says of it, up to 255 letters, and `folder` is where it lies in a library, from the outermost
folder: `["Counters", "BCD"]`. Inputs stand on
the left and outputs on the right in the order of `legs`. A leg that is drawn in another way says so:

```json
{"id":"q7","name":"C","look":{"side":"right","gap":1,"line":"S","circle":true,"slash":true}}
```

`gap` are free rows above it, and `line` is a line above it with what is written under this line. A
circle and a slash are only drawn: the leg does the same as without them.

**An automaton** has a `graph` in the place of elements, wires and names, which are made of it:

```json
"graph": {"type": "mealy", "blocks": [
  {"id":"b1","is":"begin","at":[0,0],"next":"o1"},
  {"id":"o1","is":"operation","at":[0,6],"text":"Y1, Y2","next":"c1"},
  {"id":"c1","is":"condition","at":[0,12],"text":"X1","next":"e1","other":"o1"},
  {"id":"e1","is":"end","at":[0,18]}
]}
```

`type` is `mealy` or `moore`. `next` is the block after this one; of a condition, that at 1, and `other`
that at 0. The inputs and outputs are the names in the blocks, and C and R are always there. `corners`
of a condition are where these two lines begin, `["right","down"]`: two of `right`, `left` and `down`,
and `["right","left"]` if nothing is said.

`"trigger"` is `t`, `jk` or `rs` if the formulas are not for D flip-flops, and `"delays"` are the times from
R and from C to the outputs if they are not `[1.0,1.0]`.

**`table` and `diagram`** list signals. One entry may join several into a number: `RG[7..0]`, or
`a, b, c` with the highest digit first. **`inputs`** are the sets: what the inputs do in time.

**`contents`** are the words of a memory. Those that are not there are 0, but a RAM without any holds
ones, as one that nobody has written.

**Rules**

- Circuits, elements and legs are known by ID. Names may change freely.
- One element, wire or name on a line, in a steady order: a small change is a small diff.
- A newer format and unknown fields are refused with a message.
- Format 2 added `instant`: the elements answer at once. Format 3 added `id`, `version` and what
  belongs to it, `libraries`, and elements with legs of one's choice: `std/and-cs`, `std/pla-always`,
  `"controls": ["up", "reset"]` of `std/register`. Format 4 added `title`, `note`, `folder`, `look`, `graph` and `pulses`, and the
  signs of a `look` in `looks`. Format 5 added `corners` and the trigger `rs`. A project is written in the oldest format that has all it needs, so Comp Guru 0.0.2 opens
  one of format 2, and 0.0.3 one of format 3. Older formats are read.
- A library finds the libraries that it uses inside of itself. None may have itself inside.
- There are limits on size, files, depth (8, of circuits and of libraries) and legs (255). No `..`,
  no links, `/` only.
- A ZIP without `compguru.json` is not ours. The program says so.
