<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/cover-dark.en.jpg">
  <img alt="Comp Guru" src="brand/cover-light.en.jpg">
</picture>

# Comp Guru

Draw digital circuits and run them. Free, no account, works without internet. [Українською](README.uk.md)

## Start

[Download](https://github.com/pliffdax/compguru/releases) the file for your system and open it.

The program is not signed yet, so the system asks once whether you trust it. **Windows:** More info,
Run anyway. **macOS** (Apple silicon): System Settings, Privacy & Security, Open Anyway.
**Linux:** `.deb` for Ubuntu 22.04, Debian 12 and later.

### From source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 and
[a few things of your system](docs/development.md#once).

```sh
git clone https://github.com/pliffdax/compguru
cd compguru
./run            # Windows: .\run.ps1
```

## More

[Report a fault](https://github.com/pliffdax/compguru/issues/new/choose) ·
[Contribute](CONTRIBUTING.md) · [Documents](docs/README.md) · [Changes](CHANGELOG.md)

This is an alpha: the next version may not open today's files.
[MIT](LICENSE), except for the name and the logo.
