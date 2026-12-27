# Versions and releases

0.0.1, 0.0.2, … are alphas and may break files. 0.1.0 is the first release. After that:
[SemVer](https://semver.org).

1. Pull request `chore: release 0.0.2`: the version in `Cargo.toml`, the date in `CHANGELOG.md`.
2. `./check` on macOS, Windows and Linux.
3. `./release` on each (planned with 0.0.1). It builds from a clean copy, removes the paths of the computer, adds the
   licences of others, and signs the macOS bundle ad hoc.
4. Download each file with a browser, start it on a clean system, open and run an example.
5. Tag `v0.0.2`. Draft on GitHub with the files and `SHA256SUMS`, marked pre-release. Publish.

A tag never moves and a file is never exchanged. A fault gets the next number.
