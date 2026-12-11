# Changelog

## 0.2.0 — 2026-12-11

### Added
- **Label tracks.** Point and region labels; add at the selection (⌘B) or at the playback position (⌘.); edit text inline; drag a label to move it or its edges to resize it; Previous/Next Label (⌥← / ⌥→); Delete Label.
- Labels move with cut, delete, paste, insert, copy and trim when their track is selected.
- **Export Multiple** (⇧⌘L): one WAV per label, named after the label text.
- Import and export of label text files (`start⇥end⇥text`).
- **Moving clips**: drag a clip by its header to move it in time or onto another audio track. One undo step per drag.
- Tracks ▸ Add New ▸ Label Track.
- App icon and logo.
- About panel with version, licence and credits.
- **Sonance Manual**: a complete user guide in `docs/MANUAL.md`, shown in the app under Help ▸ Sonance Manual (⌘?) with contents and search. Help menu links for keyboard shortcuts, getting started, GitHub and reporting problems.
- Architecture and C API reference (`docs/ARCHITECTURE.md`), contributing guide, GPL-3.0 licence text.

### Fixed
- Changing the project rate now resamples the audio. Before, it changed the speed and pitch of everything.
- Playback and export end at the last audio, not at a label placed after it.

## 0.1.0 — 2026-12-11

First version: Rust engine with a C API and a SwiftUI macOS app. Import, export (WAV), projects, editing, unlimited undo, mono and stereo tracks, playback, recording, 5 generators, 22 effects, 3 analyzers, waveform and spectrogram views.
