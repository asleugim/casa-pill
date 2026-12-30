# Contributing

Issues and pull requests are welcome in English or Portuguese. For anything larger than a fix, open an issue first so nobody works for nothing.

The code, its names and its comments are in Portuguese. Please keep it that way inside `src/`; ask for help with the words if you need it.

## Build and try

You need Windows 11, [Rust](https://rustup.rs) 1.90 or newer with the MSVC tools, and Smooth running.

```powershell
cargo run -- --demo
```

`--demo` opens an example home and connects to nothing. Other options: `--experimentar` (open without offering to install), `--instalar`, `--desinstalar`, `--calado` (no questions, with either of those) and `--sair` (close the running copy).

## Before a pull request

```powershell
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
python -I .github/conferir.py
```

- After changing a dependency, run `python -I .github/conferir.py licencas`.
- Every text on screen lives in `src/textos.rs`, in both languages. A test measures them with the real font and fails if one is cut off.
- Two tests need something real and are skipped: `anuncios_de_verdade` looks for homes on your network, and `casa_de_verdade` signs in to the home in `CASA_URL`. Use a test Home Assistant for that one, never your own home.

## Rules that do not bend

- **Smooth is never modified**, and nothing is written to its files.
- **No code from Smooth's GPL crates.** `smooth-compose`, `smooth-shapes` and `smooth-motion` are MIT/Apache and are used as libraries. The rest of Smooth is GPL 3: read it to understand how it behaves, but do not copy from it.
- **No data from a real home** in code, tests, screenshots or issues. Take screenshots with `--demo`.
- Nothing is sent anywhere except to the person's own Home Assistant.

[docs/DESIGN.md](docs/DESIGN.md) explains how the parts fit together (in Portuguese).

By contributing you agree to license your work under MIT and Apache 2.0, like the rest of the project.
