<p align="center">
  <img src="docs/images/logo.svg" width="128" alt="Sonance logo">
</p>

<h1 align="center">Sonance</h1>

<p align="center">
  A free, open-source audio editor.<br>
  Native SwiftUI on macOS, built on a portable Rust engine.
</p>

<p align="center">
  <a href="docs/MANUAL.md">Manual</a> ·
  <a href="docs/ARCHITECTURE.md">Architecture &amp; C API</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

---

Sonance is a multitrack waveform editor with the layout, menus and keyboard shortcuts people already know from classic audio editors. Record, cut, arrange, label, process and export audio, with unlimited undo.

All audio work happens in **sonance-core**, a Rust library with a small C API. The macOS app is a thin, fully native SwiftUI front end over it, and a WinUI 3 front end for Windows can use the same engine without porting any editing logic.

## Features

- **Files:** import WAV, AIFF, FLAC, MP3, Ogg Vorbis and AAC/ALAC (.m4a). Export WAV at 16-bit, 24-bit or 32-bit float, for the whole project or the selection. Native `.sonance` projects. Drag and drop to import.
- **Editing:** cut, copy, paste, delete, duplicate, split cut, split delete, silence, trim, split, split new and join. Unlimited undo with an Undo History window.
- **Clips:** drag clips by their header to move them in time or onto another track.
- **Labels:** label tracks with point and region labels, inline text editing, drag to move or resize, previous/next label navigation, label text file import/export, and **Export Multiple** (one file per label).
- **Tracks:** mono, stereo and label tracks; gain, pan, mute and solo; rename, reorder, resize and collapse; mix and render; stereo↔mono; waveform or spectrogram view.
- **Transport:** play, loop, pause, skip, click the timeline to play from there, and record (overdub onto a new track), with input and output meters.
- **Generate:** tone, chirp, noise (white, pink, Brownian), silence, DTMF.
- **Effects:** amplify, compressor, normalize, noise gate, fade in/out, studio fade out, change speed, reverse, invert, repeat, truncate silence, bass and treble, high-pass, low-pass, notch, echo, reverb, distortion, tremolo, phaser. Every dialog has Preview, and ⌘R repeats the last effect.
- **Analyze:** plot spectrum, measure peak/RMS/DC offset, find clipping.
- **Help:** a full [manual](docs/MANUAL.md), also built into the app (Help ▸ Sonance Manual, ⌘?) with search.

## Install

There is no signed download yet; build from source. You need macOS 14 or later, Xcode 15 or later (or the command-line tools) and [Rust](https://rustup.rs).

```bash
git clone https://github.com/jgoodliffe/Sonance.git
cd Sonance
./build.sh
open build/Sonance.app
```

`build.sh` builds the Rust engine, builds the Swift app and assembles `build/Sonance.app`. The app is signed only for your own Mac.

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
docs/                manual, architecture and API reference, logo
tools/               icon generator
build.sh             builds everything into build/Sonance.app
```

A front end sends **commands** and reads **state** as JSON:

```c
sn_command(e, "set_selection", "{\"t0\":1.0,\"t1\":2.5}", NULL);
sn_command(e, "effect", "{\"id\":\"normalize\",\"args\":{\"peak_db\":-1}}", NULL);
sn_query(e, "state", "{}", &json);    // tracks, clips, labels, selection, undo, ...
sn_query(e, "catalog", "{}", &json);  // every generator/effect and its parameters
```

Only the per-frame paths (waveform columns, spectrogram, playhead and meters) have dedicated functions. Menus and effect dialogs are generated from the engine's effect catalog, so a new effect in Rust appears in every front end without UI code. See [ARCHITECTURE.md](docs/ARCHITECTURE.md) for the design, the full command reference, file formats and a plan for the WinUI front end.

## Roadmap

- WinUI 3 front end for Windows
- MP3, FLAC and Ogg export
- Audio device selection and Preferences
- Envelope and Draw tools
- Noise Reduction, Change Tempo, Change Pitch, Equalization
- Audio Unit / VST3 / LV2 plug-ins

## License

Sonance is free software under the [GNU General Public License v3.0 or later](LICENSE).

Sonance is an independent project and is not affiliated with or endorsed by the makers of any other audio editor.
