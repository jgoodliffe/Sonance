# Contributing to Sonance

Thanks for helping. Bug reports, fixes, effects, documentation and the Windows front end are all welcome.

## Reporting a problem

Open an [issue](https://github.com/jgoodliffe/Sonance/issues) with:

- what you did, what you expected, and what happened;
- your macOS version and Mac (Apple silicon or Intel);
- if it involves a file, its format, and a short sample if you can share one.

## Building

See [README.md](README.md#build-from-source). In short: on a Mac `./build.sh`, then `open build/Sonance.app`; on Windows `.\win\build.ps1 -Run`.

For quick iteration on the app alone, after the engine is built once:

```bash
(cd core && cargo build --release) && (cd app && swift run)
```

## Where things go

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first. The rule that matters most: **all editing and audio logic goes in the Rust engine (`core/`)**. Front ends only draw state and send commands. Anything added to one front end alone has to be written again for the other, so UI changes should land in both `app/` and `win/` (CI builds both).

- A new edit or feature: add a command in `core/src/engine.rs` (and model changes in `project.rs`), with a test, then call it from the app.
- A new effect or generator: add it to the catalog in `core/src/effects.rs`. The menu entry and dialog appear automatically.
- UI-only changes (layout, drawing, interaction): `app/Sources/Sonance/`.

## Before you open a pull request

- `cd core && cargo test --release` passes, and new engine behaviour has a test.
- `./build.sh` (Mac) and `win\build.ps1` (Windows) succeed with no new warnings. CI builds both on every push, so you can rely on it for the platform you don't have.
- You tried the change in the app.
- If you changed anything a user can see, update [docs/MANUAL.md](docs/MANUAL.md). The in-app Help window shows that file, so the manual and the app stay in step.
- Add a line to [CHANGELOG.md](CHANGELOG.md) under *Unreleased*.

## Style

- Rust: `cargo fmt`. Keep the audio callback in `audio.rs` free of locks and allocation.
- Swift: follow the existing files; keep views small and put logic in `AppModel`.
- C#: the Windows files mirror the Swift ones (see `win/README.md`); keep the two in step.
- User-facing text: short, plain sentences; menu names in **bold**, keys in `<kbd>` in the manual.

## Logo and icon

The logo is drawn in code. Edit `tools/make_icon.swift` (and the matching path in `docs/images/logo.svg`), then run `tools/make_icons.sh` to regenerate `app/Resources/AppIcon.icns` and the images in `docs/images/`.

## License

By contributing, you agree that your contributions are licensed under the GNU GPL v3.0 or later, the same as Sonance.

Do not copy code, artwork or text from other audio editors into Sonance.
