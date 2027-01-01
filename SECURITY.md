# Security

A circuit from a stranger must never read your files, reach the network, run code or freeze the
computer. A plugin does run code, but only where it has nothing: no files, no network, no clock, no
projects, and an end to its time and memory. The program draws its answer and never runs it.

A plugin may have a page of its own. It runs in a frame without an origin, in a window that has no network
(on macOS from version 14 on), no storage and only the few commands that its plugin needs.
[`plugins/hostile`](plugins/hostile) tries to get out of there, and after each update of Tauri it is run on all three
systems: `cargo run -p compguru --features trial -- --trial FILE`. What a page can do: hang its own window.

The program itself reaches the network for one thing: when you press "look for a newer one", it asks
GitHub for the list of releases. It sends nothing of yours.

Found a way? Do not open an issue. Send a
[private report](https://github.com/pliffdax/compguru/security/advisories/new) with the file.

Only the last version is repaired.
