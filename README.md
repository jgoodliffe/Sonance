# Sonance

An open-source audio editor in the spirit of the classic multitrack waveform
editors: a **portable Rust engine** with **native front ends**. The macOS
front end is SwiftUI. A WinUI front end can sit on the same C ABI.

```
core/      Rust engine (sonance-core): model, edits, undo, effects, I/O, playback/recording
  include/sonance.h   the entire C API (9 functions)
app/       SwiftUI macOS app (Swift Package, links libsonance_core.a)
build.sh   builds core + app and assembles build/Sonance.app
```

## Build & run (macOS 14+, Rust, Xcode CLT)

```bash
./build.sh && open build/Sonance.app
```

Core tests: `cd core && cargo test --release`

## Architecture

The front end does no audio work. It sends **commands** and reads **state**:

```c
sn_command(e, "set_selection", "{\"t0\":1.0,\"t1\":2.5}", NULL);
sn_command(e, "effect", "{\"id\":\"normalize\",\"args\":{\"peak_db\":-1}}", NULL);
sn_query(e, "state", NULL, &json);      // tracks, clips, selection, undo labels, ...
sn_query(e, "catalog", NULL, &json);    // every generator/effect + parameter specs
```

Only the per-frame hot paths have their own functions: `sn_waveform`
(per-pixel min/max/RMS from a 256-sample summary pyramid), `sn_spectrogram`,
and `sn_transport` (playhead and meters).

The **effects catalog is data-driven**. The Generate, Effect and Analyze menus
and every parameter dialog are built from `catalog`. An effect added in
`core/src/effects.rs` therefore shows up in every front end with no UI code.

Audio buffers are immutable `Arc`s, so undo snapshots are cheap and the audio
thread reads a project snapshot without locking the UI. Playback and recording
use `cpal` (CoreAudio, WASAPI, ALSA).

## Features

- **Files:** import WAV/AIFF/FLAC/MP3/Ogg Vorbis/M4A (AAC/ALAC). Export WAV
  (16-bit, 24-bit or 32-bit float), either the whole project or the selection.
  Native `.sonance` project files. Drag-and-drop to import.
- **Edit:** cut, copy, paste, delete, duplicate, split cut, split delete,
  silence, trim, split, split new and join. Unlimited undo/redo and an
  Undo History window.
- **Tracks:** mono and stereo tracks with gain, pan, mute, solo, rename and
  reorder. Collapse and resize tracks. Mix and render, stereo↔mono.
  Waveform or spectrogram view.
- **Transport:** play, loop, pause, stop, skip, click the ruler for quick-play,
  and record (overdub into a new track). Input and output peak meters.
- **Generate:** tone, chirp, noise (white/pink/brown), silence, DTMF.
- **Effects:** amplify, compressor, normalize, noise gate, fades (including a
  studio fade), change speed, reverse, invert, repeat, truncate silence,
  bass/treble, high-pass, low-pass, notch, echo, reverb, distortion, tremolo,
  phaser. Effect dialogs have a preview button, and the last effect can be
  repeated with ⌘R.
- **Analyze:** plot spectrum, measure (peak/RMS/DC), find clipping.
- **Keys:** Space play/stop, Shift+Space loop, P pause, R record, Home/End,
  J/K, ←/→, ⌘1/⌘2/⌘3 zoom, ⌘E zoom to selection, ⌘F fit, ⌘/Ctrl+scroll to zoom,
  horizontal scroll or Shift+scroll to pan.

## Not yet implemented (roadmap)

Label tracks; dragging clips (time-shift); the envelope and draw tools;
MP3/FLAC/Ogg export; noise reduction, change tempo and change pitch (these need
time-stretching); choosing audio devices; plugin hosting (VST3/AU/LV2); the
WinUI front end.
