<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/cover-dark.uk.jpg">
  <img alt="CompGuru" src="brand/cover-light.uk.jpg">
</picture>

# CompGuru

Малюйте цифрові схеми й запускайте їх. Безкоштовно, без реєстрації та інтернету.
[In English](README.md)

## Запуск

Завантажте файл для своєї системи зі сторінки
[Releases](https://github.com/pliffdax/compguru/releases).

| | Файл | Перший запуск |
| --- | --- | --- |
| **macOS** | `CompGuru-macos.dmg` | Перетягніть у «Програми» й відкрийте. macOS не дозволить: натисніть **«Готово»**, далі «Системні параметри» → «Приватність і безпека» → **«Все одно відкрити»** |
| **Windows** | `CompGuru-windows.exe` | Запустіть. На попередження: **«Докладніше»** (More info) → **«Усе одно запустити»** (Run anyway) |
| **Linux** | `CompGuru-linux.AppImage` | `chmod +x CompGuru-linux.AppImage && ./CompGuru-linux.AppImage` |

Система попереджає, бо програму ще не підписано.

## З коду

Потрібні [Rust](https://rustup.rs) і [Node.js](https://nodejs.org) 22.

```sh
git clone https://github.com/pliffdax/compguru
cd compguru
./run            # Windows: .\run.ps1
```

## Ще

[Повідомити про помилку](https://github.com/pliffdax/compguru/issues/new/choose) ·
[Долучитися](CONTRIBUTING.md) · [Документи](docs/README.md) · [Зміни](CHANGELOG.md)

Це альфа-версія: наступна може не відкрити сьогоднішніх файлів.
[MIT](LICENSE), крім назви та логотипа.
