# Plugins

A plugin calculates something: it gets what a person has typed, and answers with text, a table or a
circuit. It comes in a **library**, a `.cglib` file, together with **blocks** (ready circuits) and other
libraries. A project never needs one to be opened: a circuit out of a plugin is an ordinary circuit.

**Use one:** Plugins, on the start screen or in the menu of the project; Add a file. The files are kept in the
folder of the program.

A plugin has no files, no network and none of your projects. It is stopped after 20 seconds or
with 128 MB. That it calculates right, nobody but its author can promise. Only a circuit is tried out before you get it.

## Make one

[`plugins/gray`](../plugins/gray) is a whole library with two plugins: `gray` answers with parts, `wheel` has a page.
Copy the folder, keep one of them and give it a name: the folder `plugins/ID`, and `name` in its `Cargo.toml`, which is
the same. What lies in `plugins/` belongs to the workspace by itself.

```sh
cargo test -p gray
cargo run --release -p compguru-plugins --example pack -- plugins/gray gray.cglib
```

`pack` builds the plugins, puts the file together and reads it as the program would. The folder may also lie in a
repository of your own: give its path, and `compguru-kit` as a dependency from git. Rust gets the target
`wasm32-unknown-unknown` by `rustup target add`, if it says that it is missing.

To try it: `./run browser`, Plugins, Add a file. After a change pack it again and add the file again; a window
that is open takes the new page by itself. What goes wrong in a page stands in the console of the browser. A tool that panics
says nothing here, so it is tried with `cargo test`.

```
library.json              format, id, version, name in English and Ukrainian, author, licence
README.md, README.uk.md   what a person reads before they install it; plain text
LICENCES.txt              if there is work of others inside
blocks/ID.cg              projects whose circuits become elements
plugins/ID/plugin.json    name, about, fields
plugins/ID/tool.wasm      made by pack out of Cargo.toml and src/ beside it
plugins/ID/page.js, page.css   a page of its own, in place of fields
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
without `fields` and without a page is only for other plugins.

### The answer

One of these, as [`compguru-kit`](../plugins/kit/src/lib.rs) writes them:

| | |
| --- | --- |
| `show` | parts one under another: `text`, `lines`, `table`, `circuit` |
| `trouble` | what is wrong, and with which field |
| `data` | anything, for a plugin or a page that has asked |
| `ask` | questions to `PLUGIN` of the same library or to `LIBRARY/PLUGIN` of one inside. Then the same question comes again, with `answers` and with what was in `keep` |

A `circuit` is gates and lines without places, and the table of what it does. The program draws it and tries every
row. If one is wrong, the person does not get it. An input may be left unused, but each gate is read by something.
The names of its lines have no spaces and commas, and each is there once. `constant` is for an output that never changes.

What another plugin asks is not looked at, and its fields are not filled in: check it yourself.

| | At most |
| --- | --- |
| an answer, and all answers that one plugin has asked for | 2 MB, and 8 MB for a page |
| parts | 100, with 4 circuits |
| `text` | 20,000 letters |
| `lines` | 2,000 in all, of 1,000 letters |
| `table` | 2,048 rows, 64 columns, 131,072 cells in all, of 1,000 letters |
| `circuit` | 10 inputs, 16 outputs, 256 of them and gates together (512 from a page), 1024 lines |
| `trouble` | 1,000 letters |
| `ask` | 32 at a time, 1,000 for one question of a person, 8 deep |
| `tool.wasm` | 2 MB, one result for a function or a block |

### A page of its own

Take it only if the parts above cannot show the answer: something that is drawn, turned or dragged.
[`wheel`](../plugins/gray/plugins/wheel) is one. It opens in a window of its own, and if it hangs, only that window does.

`page.js` is one ordinary script and not a module, `page.css` may be left out. Both are text, up to 8 MB and 1 MB;
a bundler can make them. The page is sent in one piece and can load nothing after that, so pictures and fonts are inside. The page begins empty, with the font, the colours and the controls of the program:
[`base.css`](../page/src/style/base.css) says which. It has nothing else but `kit`:

| | |
| --- | --- |
| `await kit.ask(command, body, {signal})` | asks the tool of this plugin, and gives its `data`. `trouble` is thrown as an error with its text and `field` |
| `await kit.add(circuit)` | puts a circuit into the project: what `Circuit::value` gives. The program draws it and tries it out first |
| `await kit.save(name, data)` | a text or a `Blob` for a file: svg, png, txt, csv or json, up to 32 MB, with a name of 100 letters and without `/ \ : * ? " < > \|`. The person chooses the place; `false` if none |
| `kit.keep(value)`, `kit.kept` | one value, as JSON up to 1 MB, and what it was the last time or `null`. It may come from an older version of the page, so look whether it fits |
| `kit.language`, `kit.theme`, `kit.onlook` | `en` or `uk`, `light` or `dark`, and a function that is called when they change |

- `add` and `save` work only right after the person has pressed something in the page, or as soon as a question is answered
  that was asked right after that. One of them at a time, and three in a few seconds.
- At most 4 questions are answered at a time, and 100 wait. Stop those that nobody needs any more.
- There is no `localStorage`, `fetch`, `eval`, worker, other window, printing, `alert` and `confirm`, and no
  `onclick="…"` in HTML. A form is never sent, and `onsubmit` comes; only `form.submit()` must not be called, on Windows the page is gone after it. A picture is `data:` or `blob:`. Copying is
  `navigator.clipboard.write`, right in the click.
- All that is calculated is asked of the tool, where it can be tested. The page draws.
- It works with the keys alone, in both themes and languages, and in a narrow window.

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

- A list to install from, and a link in place of a file.

All of this may change until 0.1.0.
