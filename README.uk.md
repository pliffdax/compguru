<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/cover-dark.uk.jpg">
  <img alt="Comp Guru" src="brand/cover-light.uk.jpg">
</picture>

# Comp Guru

Малюйте цифрові схеми й запускайте їх. Безкоштовно, без реєстрації, працює без інтернету.
[In English](README.md)

## Запуск

[Завантажте](https://github.com/pliffdax/compguru/releases) файл для вашої системи й відкрийте його.

Програма ще не має цифрового підпису, тому система один раз запитає, чи ви їй довіряєте.
**Windows:** «Докладніше», «Усе одно запустити». **macOS** (Apple silicon): «Системні параметри»,
«Приватність і безпека», «Все одно відкрити». **Linux:** `.deb` для Ubuntu 22.04, Debian 12 і новіших.

### З коду

Потрібні [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 і
[дещо для вашої системи](docs/development.md#once).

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
