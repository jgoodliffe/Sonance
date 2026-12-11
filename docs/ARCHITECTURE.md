# Sonance Architecture

Sonance is split into a portable **engine** written in Rust and thin, fully native **front ends**. The engine owns every piece of state and every audio operation. A front end draws that state, turns user input into engine commands, and does nothing else. There are two front ends: SwiftUI on macOS and WinUI 3 on Windows. They mirror each other file for file.

```
┌──────────────────────────┐   ┌──────────────────────────┐
│  macOS: SwiftUI (app/)   │   │  Windows: WinUI 3 (win/)  │
│  Engine.swift wrapper    │   │  Engine.cs (P/Invoke)     │
└────────────┬─────────────┘   └────────────┬─────────────┘
             │        C ABI: core/include/sonance.h        │
┌────────────┴───────────────────────────────┴─────────────┐
│                  sonance-core (Rust, core/)              │
│  engine.rs   commands, queries, undo history            │
│  project.rs  Project → Track → Clip / Label, edits      │
│  effects.rs  effect catalog + DSP for every effect      │
│  dsp.rs      filters, resampler, reverb, FFT helpers    │
│  music.rs    chords, key, tempo and beat detection      │
│  audio.rs    playback & recording (cpal)                │
│  export.rs   WAV, AIFF, FLAC, MP3 and Ogg Vorbis encoders│
│  io.rs       import (Symphonia), WAV export (hound),    │
│              project files, label files                 │
│  buffer.rs   immutable sample buffers + summaries       │
│  ffi.rs      the C ABI                                  │
└──────────────────────────────────────────────────────────┘
```

## Design rules

1. **The engine is the source of truth.** Front ends never keep a second copy of the project. After any command they query `state` again and redraw. This is what makes a second front end cheap: there is no editing logic to port.
2. **A small, stable C ABI.** Nine functions. Nearly everything goes through two of them, `sn_command` and `sn_query`, which take a command name and JSON arguments and return JSON. Adding a feature means adding a command name, not a new exported function.
3. **Hot paths get dedicated functions.** Waveform columns, spectrogram images and transport position/meters are requested many times a second, so they fill caller-provided float arrays instead of going through JSON.
4. **Data-driven UI.** Effects, generators and analyzers are described by a catalog (`catalog` query): id, name, menu group and typed parameters. Front ends build their menus and effect dialogs from it. A new effect added to `effects.rs` appears in every front end with no UI code.

## Data model (`project.rs`)

```
Project { rate, tracks[], sel0, sel1 (seconds), next_id }
 └─ Track { id, name, nchannels (0 = label track, 1, 2), clips[], labels[],
            gain_db, pan, mute, solo, selected, view }
     ├─ Clip  { start (samples), channels[]: Arc<SampleBuf> }
     └─ Label { s0, s1 (samples), text }
```

- Positions are integer sample counts at the project rate, so edits are exact. Selection times are seconds.
- `SampleBuf` is immutable and reference-counted, with a min/max/sum-of-squares summary per 256 samples. Copying a project only copies pointers. Undo snapshots and the audio thread both depend on this.
- Clips in a track never overlap and are kept sorted. Labels are kept sorted by start.
- A label track is a `Track` with `nchannels == 0`. All the time-based edits (`delete`, `insert`, `copy`, `trim`, …) move labels as well as clips, so cutting time across audio and label tracks keeps them aligned.

## Undo (`engine.rs`)

History is a list of `(Project, description)` snapshots, capped at 300. Because buffers are shared, a snapshot costs only the track and clip structure, not the audio.

- `push(desc)` records a new undoable step.
- `amend()` updates the current step without adding one. It is used for selection, gain, pan, mute, solo and view changes, and for the live steps of a drag.
- Drags (`move_clip`, `set_label` with `"commit": false`) update the project live; the final call with `"commit": true` records one undo step for the whole gesture.
- `saved_idx` tracks which step was last saved, for the dirty flag.

## Audio (`audio.rs`)

Playback runs on cpal's output callback. The callback never locks: it holds an `Arc<Project>` snapshot, refreshed with `try_lock` when the engine publishes a new one, and mixes tracks with solo/mute, gain and a linear pan law. If the device rate differs from the project rate it interpolates linearly. Position, peak meters and flags are atomics read by `sn_transport`.

Recording captures from cpal's default input into a buffer. On stop, the engine resamples it to the project rate and adds it as a new track at the recording start. The other tracks play during recording (overdub).

## The C API

Header: [`core/include/sonance.h`](../core/include/sonance.h). The library is built as `libsonance_core.a` (static), `.dylib`/`.dll` (dynamic) and an rlib.

| Function | Purpose |
|---|---|
| `SnEngine *sn_engine_new(void)` | Create an engine (one per document window). |
| `void sn_engine_free(SnEngine *)` | Destroy it. |
| `int32_t sn_command(e, name, json_args, char **result)` | Run a command. Returns 0 on success, −1 on error. `*result` is JSON or NULL. |
| `int32_t sn_query(e, name, json_args, char **result)` | Read state. Same conventions. |
| `char *sn_last_error(e)` | The last error message, for a −1 return. |
| `void sn_string_free(char *)` | Free any string the engine returned. |
| `sn_waveform(e, track, ch, t0, sec_per_px, width, min[], max[], rms[])` | Fill one column per pixel. Columns with no audio are NaN. When zoomed past one sample per pixel, `min` holds interpolated sample values. |
| `sn_spectrogram(e, track, ch, t0, sec_per_px, width, height, out[])` | Fill `width × height` dB values, row 0 = Nyquist (top). |
| `sn_transport(e, double out6[6], float meters4[4])` | `out6`: position (s), playing, paused, recording, recorded seconds, reserved. `meters4`: output L/R, input L/R peaks. |

All calls on one engine must come from the same thread (the UI thread). Panics are caught at the boundary and reported as errors.

### Commands (`sn_command`)

Arguments are a JSON object; times are seconds; track ids are unsigned 64-bit integers.

| Command | Arguments | Result |
|---|---|---|
| `new` | | |
| `open` | `path` | |
| `save` | `path` | |
| `import` | `path` | |
| `export` | `path`; `format` (`wav`, `aiff`, `flac`, `mp3`, `ogg`; default from the extension); format options `bits` (WAV 8/16/24/32 = float, AIFF and FLAC 16/24), `mp3` (`cbr320` … `cbr32`, `v0` … `v9`), `ogg_quality` (0–10); `channels` (1, 2, or 0 = as mixed); `rate` (Hz, 0 = project); `range` (`project`/`selection`); `trim` (start at the first clip) | `{path, rate, channels, seconds}` |
| `export_multiple` | `dir`, plus `format`, its options, `channels` and `rate` as for `export` | `{files: [path]}` |
| `audio_settings` | any of `output`, `input` (device names, `""` = system default), `buffer` (frames, 0 = automatic), `record_channels` (0 = as recorded, 1, 2), `latency_ms`, `overdub` (bool), `default_rate` (Hz for new projects) | |
| `export_labels` / `import_labels` | `path` | |
| `set_rate` | `rate` (resamples all audio) | |
| `undo`, `redo` | | |
| `goto_history` | `index` | |
| `set_selection` | `t0`, `t1` | |
| `select_tracks` | `ids`, `exclusive`, `toggle` | |
| `select_all`, `select_none` | | |
| `cut`, `split_cut`, `copy`, `paste`, `delete`, `split_delete`, `silence`, `trim`, `split`, `join`, `duplicate`, `split_new` | | |
| `add_track` | `channels` (1, 2) or `kind: "label"` | `{id}` |
| `remove_tracks` | `id` (optional; default = selected tracks) | |
| `set_track` | `id`, any of `name`, `gain_db`, `pan`, `mute`, `solo`, `view` | |
| `move_track` | `id`, `to` (`up`, `down`, `top`, `bottom`) | |
| `mix_and_render`, `stereo_to_mono`, `make_stereo` | | |
| `move_clip` | `track`, `index`, `start`, `to_track` (optional), `commit` | `{track, index}` (where the clip ended up) |
| `add_label` | `text` (at the current selection) | `{track, index}` |
| `analyze_music` | `chords` (default true), `beats` (default false) | `{key, key_confidence, tempo, chords, beats, labels, chords_track, beats_track}`; adds a *Chords* and/or *Beats* label track for the selected audio (all audio if none selected) over the selection (whole project if empty). One undo step. |
| `set_label` | `track`, `index`, any of `text`, `t0`, `t1`; `commit` | `{track, index}` (labels re-sort) |
| `remove_label` | `track`, `index` | |
| `effect` | `id`, `args` (keys from the catalog) | |
| `preview` | `id`, `args` (plays up to 6 s, changes nothing) | |
| `play` | `t0`, `t1` (0 = to end), `loop` | |
| `stop`, `pause` | | |
| `record` | `t0` (optional; default = cursor) | |

### Queries (`sn_query`)

| Query | Arguments | Result |
|---|---|---|
| `state` | | The whole project for drawing: `rate, sel0, sel1, duration, version, can_undo, can_redo, undo_desc, redo_desc, dirty, playing, paused, recording, clipboard`, and `tracks[]` with `id, name, kind ("audio"/"label"), channels, gain_db, pan, mute, solo, selected, view, clips[{start, end}], labels[{t0, t1, text}]`. `version` increases whenever audio data changes, so a front end can cache waveforms. |
| `catalog` | | `[{id, name, category ("generate"/"effect"/"analyze"), group, params[{key, label, kind ("float"/"int"/"choice"/"bool"), min, max, default, unit, choices}]}]` |
| `export_formats` | | `[{id, name, ext, options[{key, label, default, choices[{value, label}]}]}]`, for the Export dialogs |
| `audio_devices` | | `{outputs: [name], inputs: [name], default_output, default_input}` |
| `audio_settings` | | the current preferences, as below |
| `history` | | `{index, entries: [description]}` |
| `selection_peak` | | `{peak}` (linear) |
| `spectrum` | `size` (FFT size, 128–65536) | `{rate, size, db: [..]}` (`size/2` bins from 0 Hz) |
| `measure` | | `[{track, peak_db, rms_db, dc}]` |
| `find_clipping` | | `[{track, time}]`, one entry per run of 3+ full-scale samples |

## File formats

**Project (`.sonance`)**: the 8 bytes `SONANCE1`, a little-endian `u64` length, that many bytes of JSON metadata (tracks, clips, labels, settings), then each clip's channels as raw little-endian `f32` samples, in metadata order. Saving writes to a temporary file and renames it, so a crash never leaves a half-written project. Unknown JSON fields are ignored and new fields have defaults, so newer versions read older files.

**Labels (`.txt`)**: one label per line, `start<TAB>end<TAB>text`, times in seconds. Lines starting with `\` (frequency ranges written by some editors) are skipped on import.

## The macOS front end (`app/`)

A Swift package with two targets: `CSonance` (a system-library module map that links `libsonance_core.a`) and the `Sonance` executable.

| File | Contents |
|---|---|
| `Engine.swift` | Swift wrapper over the C API. |
| `Model.swift` | `AppModel`: the observable view model. Holds the last `state`, view settings (zoom, scroll, track heights), transport polling (30 Hz), file dialogs, keyboard and scroll-wheel handling. |
| `SonanceApp.swift` | App entry point, windows and the full menu bar. |
| `MainView.swift` | Window layout, theme colours, status bar. |
| `Toolbars.swift` | Transport/edit toolbar, meters, selection toolbar, time fields. |
| `TrackViews.swift` | Timeline ruler, track lanes (waveform/spectrogram drawing), selection and clip-drag interaction, track control panel. |
| `Labels.swift` | Label tracks: drawing, inline editing, label and clip actions. |
| `Dialogs.swift` | Generic effect dialog (built from the catalog), Plot Spectrum, Undo History, Rename. |
| `Help.swift` | About panel and the Help window, which renders `docs/MANUAL.md`. |

## The Windows front end (`win/`)

A WinUI 3 app (.NET 8, Windows App SDK, unpackaged and self-contained) for x64 and ARM64. `sonance-core` is built as `sonance_core.dll` for `x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc` (cpal uses WASAPI) and loaded with `[LibraryImport]`. The UI is written in C# rather than XAML so it reads like the Swift app; see [win/README.md](../win/README.md) for the file-by-file map.

- `AppModel` mirrors the Swift `AppModel`: after each command it queries `state`, and it polls `sn_transport` on a 33 ms `DispatcherQueueTimer`.
- Lanes are drawn with Win2D (`CanvasControl`) from `sn_waveform` columns; spectrograms are cached per track `version`.
- Generate, Effect and Analyze menus and their dialogs are built from `catalog`.
- The manual is `docs/MANUAL.md`, rendered by Markdig into WebView2, with Mac key names rewritten for Windows (⌘ → Ctrl, ⌥ → Alt).
- Shortcuts are the Mac ones with ⌘ → Ctrl and ⌥ → Alt; F1 opens the manual.

## Builds and releases

`.github/workflows/ci.yml` runs the engine tests on macOS, Windows and Linux and builds both apps on every push. `.github/workflows/release.yml` runs on a `v*` tag: a universal, Developer ID–signed and notarized DMG; Windows installers and portable zips for x64 and ARM64 (code-signed when signing secrets are set); checksums and Sigstore build provenance. See [RELEASING.md](RELEASING.md).

## Adding an effect

1. Add an entry to `catalog()` in `core/src/effects.rs` with its parameters.
2. Handle its id in `apply()`: in place (`in_place`), or as a length-changing render.
3. Add it to the Effects section of `docs/MANUAL.md`. The `every_effect_runs` test runs every catalog effect automatically and checks the output is finite.

The menus and dialog appear automatically in every front end.
