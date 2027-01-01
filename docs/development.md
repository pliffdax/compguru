# Build, run, check

## Once

| | Install |
| --- | --- |
| everywhere | [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22, `cargo install cargo-deny` |
| macOS | `xcode-select --install` |
| Windows | [C++ build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) |
| Linux | the [packages for Tauri](https://v2.tauri.app/start/prerequisites/#linux) |

For the tests of the page: `cd page && npm ci && npx playwright install chromium webkit`

## Every day

On Windows: `.\run.ps1`, `.\check.ps1`.

```sh
./run              # the program
./run browser      # only the page, in a browser
./check            # everything, before a pull request
./check rust       # or one part: rust, page, licences
```

## Where things lie

| Folder | What |
| --- | --- |
| `crates/` | everything that calculates |
| `page/` | the window |
| `app/` | the desktop program around them |
| `plugins/` | plugins that are written here, and what they are written with |
| `examples/` | projects as folders; they are built into the program, and the tests run every one |
| `brand/` | logo, icons, covers |

A repair starts with a test that fails. A circuit out of an issue goes to `examples/faults/`, made
as small as it can be.

Tests with files of AFDK are skipped, because the files are not ours to give. Who has AFDK runs
them with `COMPGURU_AFDK_LIBRARY=…/StandardEng.AFL cargo test -- --include-ignored`.

After an update of Tauri, and after a change of `app/src/plugin.rs` or `crates/plugins/src/page.rs`, the hostile plugin is
run on each of the three systems. Nothing is shown, and the last line says `TRIAL PASSED`:

```sh
cargo run --release -p compguru-plugins --example pack -- plugins/hostile out/hostile.cglib
cargo run --release -p compguru --features trial -- --trial out/hostile.cglib
```

**Maintainer:** a build runs code. Read a stranger's change first, `Cargo.lock`,
`package-lock.json` and `build.rs` above all, and build it in a container.
