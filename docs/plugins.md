# Plugins

A plugin calculates something: it gets what a person has typed, and answers with text, a table or a
circuit. It comes in a **library**, a `.cglib` file, together with **blocks** (ready circuits) and other
libraries. A project never needs one to be opened: a circuit out of a plugin is an ordinary circuit.

**Use one:** Plugins, on the start screen or in the menu of the project; Add a file. The files are kept in the
folder of the program.

A plugin has no files, no network, no clock and none of your projects. It is stopped after 20 seconds or
with 128 MB. That it calculates right, nobody but its author can promise. Only a circuit is tried out before you get it.

## Make one

[`plugins/gray`](../plugins/gray) is a whole library: copy the folder, change the names, and add
the plugin to the workspace by being there.

```sh
cargo test -p gray
cargo run --release -p compguru-plugins --example pack -- plugins/gray gray.cglib
```

`pack` builds the plugins, puts the file together and reads it as the program would. Rust gets the target
`wasm32-unknown-unknown` by `rustup target add`, if it says that it is missing.

```
library.json              format, id, version, name in English and Ukrainian, author, licence
README.md, README.uk.md   what a person reads before they install it; plain text
LICENCES.txt              if there is work of others inside
blocks/ID.cg              projects whose circuits become elements
plugins/ID/plugin.json    name, about, fields
plugins/ID/tool.wasm      made by pack out of Cargo.toml and src/ beside it
libraries/ID/…            another library with the same files, at most 8 deep
```

An ID has small letters, digits and hyphens, 32 at most. A library that lies inside is known only to the one that holds
it, and is updated only with it. The plugins in it are added by hand to `members` in `Cargo.toml`.

### Fields

| `is` | |
| --- | --- |
| `{"text": {"value": "", "long": false}}` | up to 20,000 letters |
| `{"number": {"value": 4, "min": 2, "max": 8}}` | a whole number |
| `{"choice": {"value": "a", "options": [{"value": "a", "name": {…}}]}}` | |
| `{"switch": {"value": false}}` | |

`value` is there at the beginning. The program refuses everything else before the plugin is asked. A plugin
without `fields` is only for other plugins.

### The answer

One of these, as [`compguru-kit`](../plugins/kit/src/lib.rs) writes them:

| | |
| --- | --- |
| `show` | parts one under another: `text`, `lines`, `table`, `circuit` |
| `trouble` | what is wrong, and with which field |
| `data` | anything, for a plugin that has asked |
| `ask` | questions to `PLUGIN` of the same library or to `LIBRARY/PLUGIN` of one inside. Then the same question comes again, with `answers` and with what was in `keep` |

A `circuit` is gates and lines without places, and the table of what it does. The program draws it and tries every
row. If one is wrong, the person does not get it. An input may be left unused, but each gate is read by something.
The names of its lines have no spaces and commas, and each is there once.

What another plugin asks is not looked at, and its fields are not filled in: check it yourself.

| | At most |
| --- | --- |
| an answer, and all answers that one plugin has asked for | 2 MB |
| parts | 100, with 4 circuits |
| `text` | 20,000 letters |
| `lines` | 2,000 in all, of 1,000 letters |
| `table` | 2,048 rows, 64 columns, 131,072 cells in all, of 1,000 letters |
| `circuit` | 10 inputs, 16 outputs, 256 of them and gates together |
| `trouble` | 1,000 letters |
| `ask` | 32 at a time, 1,000 for one question of a person, 8 deep |
| `tool.wasm` | 2 MB, one result for a function or a block |

### Rules

- The same question always has the same answer. Nothing is kept from one to the next.
- Say the largest task, and refuse more with `trouble`.
- Do not say more than is proven: a short formula is not yet the shortest.
- Both languages everywhere. `q.say([en, uk])` takes the right one.
- A test with an answer that does not come from your own code.
- A new version for each file that you give away: 1.2.1 is a repair, 1.3.0 has something new, in 2.0.0 something is gone.

### Without Rust

Any language that makes WebAssembly without imports will do. The module exports `memory`, `room(length: i32) -> i32`,
which gives a place for the question, and `answer(place: i32, length: i32) -> i64`: where the answer is in the higher 32
digits, and its length in the lower ones. Both are JSON in UTF-8:

```json
{"command": "run", "language": "uk", "body": {"digits": 4}}
{"show": [{"as": "text", "text": "…"}]}
```

## Later

- A window of its own for a plugin that draws more than this.
- A list to install from, and a link in place of a file.

All of this may change until 0.1.0.
