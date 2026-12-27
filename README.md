<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/cover-dark.en.jpg">
  <img alt="CompGuru" src="brand/cover-light.en.jpg">
</picture>

# CompGuru

Draw digital circuits and run them. Free, no account, no internet. [Українською](README.uk.md)

## Start

Download the file for your system from [Releases](https://github.com/pliffdax/compguru/releases).

| | File | First start |
| --- | --- | --- |
| **macOS** | `CompGuru-macos.dmg` | Drag it to Applications and open it. macOS refuses: press **Done**, then System Settings → Privacy & Security → **Open Anyway** |
| **Windows** | `CompGuru-windows.exe` | Run it. On the warning: **More info** → **Run anyway** |
| **Linux** | `CompGuru-linux.AppImage` | `chmod +x CompGuru-linux.AppImage && ./CompGuru-linux.AppImage` |

The warnings are there because the program is not signed yet.

## From source

You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22.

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
