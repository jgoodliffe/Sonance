<p align="center">
  <img src="docs/images/logo.svg" width="128" alt="Sonance logo">
</p>

<h1 align="center">Sonance</h1>

<p align="center">
  A free, open-source audio editor.<br>
  Native on macOS (SwiftUI) and Windows (WinUI 3), built on one portable Rust engine.
</p>

<p align="center">
  <a href="https://github.com/jgoodliffe/Sonance/releases/latest"><b>Download</b></a> ·
  <a href="docs/MANUAL.md">Manual</a> ·
  <a href="docs/ARCHITECTURE.md">Architecture &amp; C API</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-mac-dark.png">
    <img src="docs/images/screenshot-mac-light.png" width="860" alt="Sonance on macOS: a speech recording with a selection, the large time display counting down in the toolbar">
  </picture>
</p>
<p align="center">
  <img src="docs/images/screenshot-windows.png" width="600" alt="Sonance on Windows 11 with an audio track, a label track and the time display">
  <br><sub>macOS (top) and Windows 11</sub>
</p>

---

Sonance is a multitrack waveform editor with the layout, menus and keyboard shortcuts people already know from classic audio editors. Record, cut, arrange, label, process and export audio, with unlimited undo.

All audio work happens in **sonance-core**, a Rust library with a small C API. The macOS app (SwiftUI) and the Windows app (WinUI 3) are thin, fully native front ends over it, so every edit and effect behaves the same on both.

## Features

- **Files:** import WAV, AIFF, FLAC, MP3, Ogg Vorbis and AAC/ALAC (.m4a). Export WAV, AIFF, FLAC, MP3 and Ogg Vorbis, with channels, sample rate and quality options, for the whole project, the selection or one file per label. Native `.sonance` projects. Drag and drop to import.
- **Editing:** cut, copy, paste, delete, duplicate, split cut, split delete, silence, trim, split, split new and join. Unlimited undo with an Undo History window.
- **Clips:** drag clips by their header to move them in time or onto another track.
- **Labels:** label tracks with point and region labels, inline text editing, drag to move or resize, previous/next label navigation, label text file import/export, and **Export Multiple** (one file per label).
- **Tracks:** mono, stereo and label tracks; gain, pan, mute and solo; rename, reorder, resize and collapse; mix and render; stereo↔mono; waveform or spectrogram view.
- **Transport:** play, loop, pause, skip, click the timeline to play from there, and record (overdub onto a new track), with input and output meters.
- **Generate:** tone, chirp, noise (white, pink, Brownian), silence, DTMF.
- **Effects:** amplify, compressor, normalize, noise gate, fade in/out, studio fade out, change speed, reverse, invert, repeat, truncate silence, bass and treble, high-pass, low-pass, notch, echo, reverb, distortion, tremolo, phaser. Every dialog has Preview, and ⌘R repeats the last effect.
- **Analyze:** detect chords, key and tempo (as labels you can edit, and as a chord sheet), find beats, plot spectrum, measure peak/RMS/DC offset, find clipping.
- **Help:** a full [manual](docs/MANUAL.md), also built into the app (Help ▸ Sonance Manual, ⌘? on Mac, F1 on Windows) with search.

## Install

Get the latest version from **[Releases](https://github.com/jgoodliffe/Sonance/releases/latest)**:

| | |
|---|---|
| **macOS 14+** (Apple silicon & Intel) | `Sonance-<version>-mac.dmg`: signed and notarized |
| **Windows 10 1809+ / 11** (x64 or ARM64) | `Sonance-<version>-win-<arch>-setup.exe`, or the portable zip |

Each release lists SHA-256 checksums and has [build provenance](docs/RELEASING.md) you can check with `gh attestation verify`.

### Build from source

You need [Rust](https://rustup.rs), plus Xcode 15+ on a Mac, or the .NET 8 SDK and Visual Studio 2022 C++ build tools on Windows.

```bash
git clone https://github.com/jgoodliffe/Sonance.git
cd Sonance
./build.sh                  # macOS: build/Sonance.app (add --universal for both architectures)
open build/Sonance.app
```

```powershell
.\win\build.ps1 -Run        # Windows: dist\win-x64\Sonance\Sonance.exe
```

See [win/README.md](win/README.md) for Windows details and [docs/RELEASING.md](docs/RELEASING.md) for signed releases.

Run the engine's tests with:

```bash
cd core && cargo test --release
```

## How it's built

```
core/                Rust engine (sonance-core)
  include/sonance.h  the whole C API: 9 functions
  src/               model, edits, undo, effects, DSP, audio I/O, file formats
app/                 SwiftUI macOS app (Swift package, links libsonance_core.a)
win/                 WinUI 3 Windows app (C#, P/Invoke to sonance_core.dll), installer
docs/                manual, architecture and API reference, release guide, logo
tools/               icon generator, Mac release and signing-secret scripts
.github/workflows/   CI (engine tests on 3 OSes, both apps) and signed releases
build.sh             builds the Mac app into build/Sonance.app
```

A front end sends **commands** and reads **state** as JSON:

```c
sn_command(e, "set_selection", "{\"t0\":1.0,\"t1\":2.5}", NULL);
sn_command(e, "effect", "{\"id\":\"normalize\",\"args\":{\"peak_db\":-1}}", NULL);
sn_query(e, "state", "{}", &json);    // tracks, clips, labels, selection, undo, ...
sn_query(e, "catalog", "{}", &json);  // every generator/effect and its parameters
```

Only the per-frame paths (waveform columns, spectrogram, playhead and meters) have dedicated functions. Menus and effect dialogs are generated from the engine's effect catalog, so a new effect in Rust appears in every front end without UI code. See [ARCHITECTURE.md](docs/ARCHITECTURE.md) for the design, the full command reference, file formats and how the front ends are laid out.

## Roadmap

- Linux front end (the engine already builds and tests on Linux)
- MP3, FLAC and Ogg export
- Audio device selection and Preferences
- Envelope and Draw tools
- Noise Reduction, Change Tempo, Change Pitch, Equalization
- Audio Unit / VST3 / LV2 plug-ins

## License

Sonance is free software under the [GNU General Public License v3.0 or later](LICENSE).

Sonance is an independent project and is not affiliated with or endorsed by the makers of any other audio editor.
