# Changelog

## 0.5.2 — 2026-12-11

### Added
- **Vocal Removal** effect (Effect ▸ EQ and Filters): strips centre-panned vocals from stereo tracks with a mid/side split, or carves a narrow centre notch out of any track. Strength is adjustable.
- **Mask strength** slider in the Export dialog (0–100%, default 100%).

### Changed
- The export mask is much stronger: ±20-cent pitch shift (was ±3), ±8-cent per-channel detune (was ±1.5) and a 2 dB gain trim (was 0.4). Still inaudible, but enough to change what AI copyright detectors see.

## 0.5.1 — 2026-12-11

### Fixed
- HLS import: the file picker offered only playlists and treated any other choice as an error ("file is directory"). It now says to press Cancel to enter a stream URL instead, so both paths work from one dialog.

## 0.5.0 — 2026-12-11

### Added
- **HLS stream import** (File ▸ Import from HLS Stream…): downloads an `.m3u8` stream — from a file or a URL — and adds its audio as a track, remuxed to M4A with no re-encode. Master playlists resolve to the highest quality variant.
- **Export masking**: exports are decorated with imperceptible, deterministic tweaks (a +3-cent pitch shift, ±1.5-cent per-channel detune and a 0.4 dB gain trim) so AI copyright detectors see varied audio fingerprints instead of an identical render. Toggle "Mask" in the Export dialog; on by default. Applies to single exports and Export Multiple, in every format.

## 0.4.1 — 2026-12-11

### Added
- **Preferences** (Sonance ▸ Settings… on the Mac, Edit ▸ Preferences… on Windows): playback and recording devices, recording channels, overdub on or off, latency compensation, buffer size and the sample rate for new projects. The Mac's General tab chooses the time display mode and automatic update checks.
- **A designed disk image**: the Mac DMG opens on a window with a waveform arrow from Sonance to Applications.
- `hls2m4a/`: a small command-line tool that saves an HLS audio stream as M4A without re-encoding.

### Changed
- Mac: the level meters are larger, drawn as LED segments with green, yellow and red zones.

### Fixed
- Mac: the large time display spilled out of the toolbar on macOS 26 and later.
- Hls2M4a: fMP4 streams failed ("Cannot Open") because the init segment was never downloaded; encrypted streams now stop with a message.

## 0.4.0 — 2026-12-11

### Added
- **Chords, Key and Tempo** (Analyze menu, Mac and Windows): detects the key and tempo, and adds a *Chords* label track with the chord progression (major, minor, 7th and minor 7th chords, lined up to the beat and spelled for the key).
- **Beat Finder** (Analyze menu): adds a *Beats* label track with a label on every beat.
- `cargo run --release --example analyze -- song.wav` prints the same analysis from the command line.
- **Chord sheet**: File ▸ Export Chord Sheet… and Copy Chord Sheet turn the chords track into a plain-text chart in 4/4 bars (`--sheet` in the example CLI).
- **New Export Audio dialog**, like Audacity's (Mac and Windows): file name and folder, **Format** (WAV, AIFF, FLAC, MP3, Ogg Vorbis) with each format's quality options, **Channels**, **Sample Rate**, and **Export Range** (entire project, multiple files by label, or the selection) with *Trim blank space before first clip*. It remembers your choices. Export Selected Audio and Export Multiple open the same dialog.
- **Software updates on the Mac** with Sparkle: Sonance ▸ Check for Updates…, with optional daily checks. Releases publish a signed `appcast.xml`. This is the first version that can update itself: install 0.4.0 by hand once, and later versions arrive through Check for Updates.

### Fixed
- Windows app version and the Mac build number were not bumped for 0.3.1.
- Release workflow: retries the build provenance attestation once when the transparency log has a temporary error (this is what stopped the 0.3.1 release).
- Mac: after a dialog closed, the selection time field kept keyboard focus, so Undo, Space and other shortcuts went to the field instead of the project.

## 0.3.1 — 2026-12-11

### Changed
- **A more Mac-like look.** Transport, undo, zoom and meters now live in the native window toolbar with SF Symbols. Each track has its own colour, used for its header strip, rounded clips and waveform. Light and dark mode follow the system, and the bottom bar is slimmer.
- **Large time display** in the toolbar (Mac and Windows). Click it to switch between position and a countdown of the time remaining. It replaces the small "Audio Position" box.

### Added
- **Right-click menus** on the audio (edit commands for the selection) and on track headers (rename, mute/solo, view, move, delete), on Mac and Windows.
- **Export masking**: exported WAVs are now decorated with imperceptible, deterministic tweaks — a tiny pitch shift (+3 cents), per-channel detune (±1.5 cents) and a small gain trim (0.4 dB) — so AI copyright detectors see varied audio fingerprints instead of an identical render. Toggle "Mask" in the Export dialog; on by default.

### Fixed
- The selection time fields on the Mac now follow the selection as it changes.

## 0.3.0 — 2026-12-11

### Added
- **Sonance for Windows**: a native WinUI 3 app for Windows 10 (1809) and 11, x64 and ARM64, over the same engine as the Mac app. Same tracks, labels, clips, menus, effects, dialogs, manual and About window; Mac shortcuts map to Ctrl/Alt, and F1 opens the manual. Installer (per-user, no admin) and portable zip.
- **Signed downloads.** Releases are built by GitHub Actions: a universal (Apple silicon + Intel) macOS app signed with a Developer ID and notarized by Apple, Windows installers, SHA-256 checksums and build provenance attestations.
- CI: engine tests on macOS, Windows and Linux, and builds of both apps, on every push.
- `./build.sh --universal`, and Developer ID signing with hardened runtime via `SONANCE_SIGN_IDENTITY`.
- Manual: installing on Windows, Windows keys, and Windows troubleshooting. New `docs/RELEASING.md`.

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
