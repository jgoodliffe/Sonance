# Sonance Manual

![Sonance](images/logo-mark.png)

Sonance is a free, open-source audio editor. You can record, cut, arrange, label, process and export audio with it. If you have used a classic multitrack waveform editor, you already know how most of it works: the same layout, the same menus and the same keyboard shortcuts.

This manual covers version 0.3, on macOS and Windows. **Help ▸ Sonance Manual** (⌘? on a Mac, F1 on Windows) opens it inside the app, with a list of contents and a search field.

> **Mac and Windows keys.** Shortcuts here are written the Mac way. On Windows, use <kbd>Ctrl</kbd> for ⌘, <kbd>Alt</kbd> for ⌥ and <kbd>Shift</kbd> for ⇧: ⇧⌘E becomes Ctrl+Shift+E. The manual inside the Windows app already shows Windows keys. Windows also accepts Ctrl+Y for Redo.

---

## Getting Started

### Installing

Download the latest version from the [Releases page](https://github.com/jgoodliffe/Sonance/releases).

**macOS 14 (Sonoma) or later**, Apple silicon or Intel: download `Sonance-<version>-mac.dmg`, open it and drag **Sonance** to **Applications**. The app is signed with a Developer ID and notarized by Apple, so it opens normally.

**Updates (Mac).** Sonance checks for new versions with **Sonance ▸ Check for Updates…**. On its second launch it asks whether to check automatically once a day; you can change that later in **Sonance ▸ Settings ▸ General**. Updates are downloaded from the GitHub release, checked against the project's signing key, and installed when you choose **Install and Relaunch**. The Windows app doesn't update itself yet: download the new installer and run it over the old one.

**Windows 10 (version 1809) or later, or Windows 11**: download `Sonance-<version>-win-x64-setup.exe` (or `win-arm64` for ARM PCs such as Snapdragon laptops) and run it. It installs for your account only, without needing administrator rights, and adds Sonance to the Start menu. If you'd rather not install anything, the `portable.zip` runs from any folder: unzip it and open `Sonance.exe`. The Help window needs the Microsoft Edge WebView2 Runtime, which Windows 10 and 11 normally include.

#### Building from source

You need Rust from [rustup.rs](https://rustup.rs), plus:

- **Mac:** Xcode 15 or later (or its command-line tools). Run `./build.sh`, then `open build/Sonance.app`.
- **Windows:** the .NET 8 SDK and Visual Studio 2022 Build Tools with the "Desktop development with C++" workload. In PowerShell, run `.\win\build.ps1 -Run`.

```
git clone https://github.com/jgoodliffe/Sonance.git
cd Sonance
./build.sh                # Mac
.\win\build.ps1 -Run      # Windows
```

### Your first edit

1. **Bring in some audio.** Drag an audio file onto the window, or choose **File ▸ Import Audio…** (<kbd>⇧⌘I</kbd>). You can also press <kbd>R</kbd> to record from your microphone.
2. **Listen.** Press <kbd>Space</kbd> to play from the cursor and <kbd>Space</kbd> again to stop.
3. **Select.** Drag across the waveform to select part of it. The selected region turns white.
4. **Edit.** Press <kbd>⌘X</kbd> to cut the selection, or choose an effect from the **Effect** menu.
5. **Undo freely.** <kbd>⌘Z</kbd> undoes, <kbd>⇧⌘Z</kbd> redoes, and nothing is ever lost until you close the project.
6. **Export.** Choose **File ▸ Export Audio…** (<kbd>⇧⌘E</kbd>) to write a WAV file, or **File ▸ Save Project** (<kbd>⌘S</kbd>) to keep everything editable.

> Effects act on the **selection**. If an effect says no audio is selected, press <kbd>⌘A</kbd> to select everything and try again.

---

## The Main Window

From top to bottom:

| Area | What it does |
|---|---|
| **Toolbar** | Transport buttons (Skip to Start, Play/Pause, Stop, Record, Skip to End, Loop), the **time display**, Undo/Redo, Zoom, and the recording (microphone) and playback (speaker) level meters. On Windows the toolbar also has Cut, Copy, Paste, Trim and Silence buttons. |
| **Timeline** | The time ruler. Click it to start playback from that point. The selection is shaded and the playback position is a triangle. |
| **Tracks** | One row per track. On the left is the **track control panel**, then a small amplitude scale, then the audio itself. |
| **Horizontal scroll bar** | Scrolls through the project when you are zoomed in. |
| **Selection bar** | Project rate, exact selection times you can type into, and what Sonance is doing (Playing, Recording, Stopped). |

### Time display

The large clock in the middle of the toolbar shows the playback position in hours, minutes, seconds and milliseconds. While stopped it shows the start of the selection; while recording it shows how long you have recorded, in red. Under the time are the current state and the mode.

**Click the time display** to switch between:

- **Position**: time from the start of the project.
- **Remaining**: a countdown (shown with a minus sign) to the end of the selection, or to the end of the project when nothing is selected or playback has passed the selection.

Sonance remembers your choice. Beside the clock are the selection's start and length.

### Right-click menus

- **Right-click the audio** (or label lane) for Cut, Copy, Paste, Delete, Split, Split New, Join, Duplicate, Silence Audio, Trim Audio, Add Label at Selection, Zoom to Selection and Play. These act on the current selection.
- **Right-click a track's control panel** for Rename, Mute/Solo, Waveform/Spectrogram view, Make Mono/Stereo, Move Track, Collapse/Expand and Delete Track.

On a Mac, <kbd>Control</kbd>-click or a two-finger click works too.

### Track control panel

Each track has a coloured strip on the left; its clips and waveform are drawn in the same colour. Each audio track has:

- **✕** closes (removes) the track.
- **The track name**, which opens the track menu: rename, move up/down/top/bottom, switch between **Waveform** and **Spectrogram** view, and Make Mono / Make Stereo.
- **Mute** silences the track. **Solo** plays only soloed tracks.
- **Gain** slider (−36 to +36 dB) and **Pan** slider (left to right). Double-click a slider to reset it.
- Format information (mono/stereo, sample rate).
- **Collapse/expand** button (the chevron) to make the track short.

Click an empty part of the panel to select the track. <kbd>⇧</kbd>-click adds tracks to the selection and <kbd>⌘</kbd>-click toggles one track. Drag the thick line under a track to change its height.

Label tracks have a simpler panel: a count of labels and an **Add Label** button. See [Labels](#labels).

### Level meters

The two meters in the toolbar show the recording input (microphone icon) and the playback output (speaker icon), left channel above right. Each meter runs from −60 dB on the left to 0 dB on the right: green up to about −12 dB, yellow to −3 dB, then red. A thin line holds each recent peak, and turns red if the signal clipped.

---

## Selecting Audio

Almost everything in Sonance acts on the selection: a time range together with one or more selected tracks.

| To select… | Do this |
|---|---|
| A region | Drag across a track. Drag up or down to include more tracks. |
| A point (place the cursor) | Click once. The cursor is a thin black line. |
| More or less | <kbd>⇧</kbd>-click or <kbd>⇧</kbd>-drag to extend the nearest edge. You can also drag either edge of an existing selection. |
| A whole clip | Double-click it. |
| Everything | <kbd>⌘A</kbd> (Edit ▸ Select All). |
| Nothing | <kbd>⇧⌘A</kbd> (Edit ▸ Select None), or <kbd>Esc</kbd> to collapse the selection to its start. |
| Start of project to cursor | <kbd>⇧J</kbd>. <kbd>J</kbd> alone moves the cursor to the start. |
| Cursor to end of project | <kbd>⇧K</kbd>. <kbd>K</kbd> alone moves the cursor to the end. |
| Add/remove one track | <kbd>⌘</kbd>-click in the track. |
| A label's region | Click the label. See [Labels](#labels). |

For exact times, type into the **Selection** fields in the bottom toolbar. The menu beside them switches between *Start and End* and *Start and Length*. Times are hours:minutes:seconds; you can also type plain seconds such as `12.5`.

The left and right arrow keys move the cursor. <kbd>⇧→</kbd> extends the selection to the right.

---

## Playing and Recording

| Action | Key | Notes |
|---|---|---|
| Play / Stop | <kbd>Space</kbd> or <kbd>X</kbd> | Plays the selection if there is one, otherwise from the cursor to the end. |
| Loop Play | <kbd>⇧Space</kbd> | Loops the selection until you stop. |
| Toggle Loop | <kbd>L</kbd> | Turns looping on or off for every Play (the loop button in the toolbar). |
| Pause / Resume | <kbd>P</kbd> | |
| Record | <kbd>R</kbd> | Press again, or Space, to stop. |
| Skip to Start | <kbd>Home</kbd> | |
| Skip to End | <kbd>End</kbd> | |
| Stop | <kbd>Esc</kbd> | |

Clicking the timeline starts playback from where you click. While playing, the view follows the green playback line, scrolling a page at a time.

### Recording

Press <kbd>R</kbd> or the red Record button. Sonance records from the input device chosen in Preferences (the system default unless you change it) onto a **new track** that starts at the cursor. Your existing tracks play while you record, so you can overdub (turn this off in Preferences). Stop recording with <kbd>R</kbd>, <kbd>Space</kbd> or the Stop button.

The first time you record, macOS asks for permission to use the microphone. If you said no, turn it on in **System Settings ▸ Privacy & Security ▸ Microphone**. On Windows, recording needs **Settings ▸ Privacy & security ▸ Microphone ▸ Let desktop apps access your microphone** to be on.

Recordings are converted to the project rate. Mono and stereo inputs are kept as they are, and inputs with more channels are recorded as stereo, unless you choose Mono or Stereo in Preferences.

### Preferences

**Sonance ▸ Settings…** (<kbd>⌘,</kbd>) on the Mac, **Edit ▸ Preferences…** (<kbd>Ctrl+P</kbd>) on Windows. Changes take effect the next time you play or record.

- **Playback device** and **Recording device**: *System default* follows the device chosen in your system's sound settings. If a chosen device is unplugged, Sonance uses the system default until it's back.
- **Recording channels**: as the device records, or always mono (left and right mixed) or always stereo (a mono input copied to both sides).
- **Play other tracks while recording (overdub)**: on by default. Turn it off to record in silence.
- **Latency compensation**: if recordings land a little late against the tracks you heard while recording, enter how many milliseconds to move new recordings earlier. To measure it, record a click track's sound back through a microphone and compare the two.
- **Sample rate for new projects**: used by **File ▸ New** and by the empty project Sonance starts with. Importing audio into an empty project still uses the file's rate.
- **Buffer size**: *Automatic* lets the device decide. Smaller buffers respond faster; larger ones are safer if you hear crackles or dropouts.

On the Mac, the **General** tab also chooses what the large time display shows and whether to check for updates automatically.

---

## Editing

The edit commands act on the selected time range in the selected tracks. They are in the **Edit** menu and most have toolbar buttons.

| Command | Key | What happens |
|---|---|---|
| Cut | <kbd>⌘X</kbd> | Removes the selection to the clipboard and closes the gap. |
| Delete | <kbd>⌘K</kbd>, <kbd>Delete</kbd> | Removes the selection and closes the gap. |
| Copy | <kbd>⌘C</kbd> | Copies the selection to the clipboard. |
| Paste | <kbd>⌘V</kbd> | Inserts the clipboard at the cursor, or replaces the selection. Later audio moves right to make room. If the clipboard holds more tracks than are selected, the extra ones become new tracks. |
| Duplicate | <kbd>⌘D</kbd> | Copies the selection to a new track at the same time position. |
| Split Cut | <kbd>⌥⌘X</kbd> | Cuts but leaves a gap instead of closing it. |
| Split Delete | <kbd>⌥⌘K</kbd> | Deletes but leaves a gap. |
| Silence Audio | <kbd>⌘L</kbd> | Replaces the selection with silence. |
| Trim Audio | <kbd>⌘T</kbd> | Keeps only the selection in each selected track and removes everything else. The audio stays where it was in time. |

Sonance's clipboard is internal. You can copy and paste between tracks and projects in the same session, but not to other apps; use Export for that. If you paste into a project with a different sample rate, the audio is converted.

When a text field has focus (a label, a time field, a dialog), Cut/Copy/Paste/Select All work on the text instead.

---

## Clips

A track holds one or more **clips**: continuous pieces of audio. Each clip has a coloured header strip along its top. Imported files, recordings and generated audio each start as one clip.

| Command | Key | What happens |
|---|---|---|
| Split | <kbd>⌘I</kbd> | Splits clips at the cursor, or at both edges of the selection. |
| Split New | <kbd>⌥⌘I</kbd> | Moves the selection to a new track, leaving a gap behind. |
| Join | <kbd>⌘J</kbd> | Joins the clips in the selection into one, filling any gaps with silence. |

These are in **Edit ▸ Audio Clips**.

### Moving clips

**Drag a clip by its header** (the strip along the top) to move it in time. The pointer becomes an open hand over a header.

- Drag left or right to move the clip earlier or later.
- Drag up or down onto another audio track to move the clip there. A mono clip dropped on a stereo track is copied to both channels; a stereo clip dropped on a mono track is mixed down.
- Clips never overlap. Within a track, a clip stops when it meets its neighbour. Moving onto another track only works where there is room.
- The whole drag is one undo step: **Undo Moved clip**.

To move part of a clip, split it first (<kbd>⌘I</kbd>), then drag the piece.

---

## Labels

Labels mark points or regions in time with text: song titles, chapter markers, "fix this", or the parts of a long recording you want to export separately. They live on **label tracks**.

### Adding labels

| To add… | Do this |
|---|---|
| A label at the selection | **Edit ▸ Labels ▸ Add Label at Selection** (<kbd>⌘B</kbd>). A region selection makes a region label; a cursor makes a point label. |
| A label while listening | **Edit ▸ Labels ▸ Add Label at Playback Position** (<kbd>⌘.</kbd>) drops a point label where playback is. |
| An empty label track | **Tracks ▸ Add New ▸ Label Track**. |

If the project has no label track yet, Sonance creates one. If you have several, the new label goes on the selected label track (or the first one).

After adding a label, type its text straight away. Press <kbd>Return</kbd> to finish, or <kbd>Esc</kbd> to leave the text as it was.

### Working with labels

- **Click a label's tag** (the yellow box with the text) to select the label's time range. The selection covers every track, so you can then cut, copy, apply an effect or export just that part. The clicked label turns a deeper yellow.
- **Click the tag again**, or **double-click** it, to edit its text.
- **Drag the tag** to move the whole label.
- **Drag a label's left or right edge** (the vertical lines) to change where it starts or ends. Dragging the left edge of a point label stretches it into a region.
- **Previous Label / Next Label** (<kbd>⌥←</kbd> / <kbd>⌥→</kbd>) select the label before or after the cursor.
- To **delete a label**, click its tag and press <kbd>Delete</kbd>, or choose **Edit ▸ Labels ▸ Delete Label**. Only the label goes; the audio under it is untouched.

### Labels follow your edits

When the label track is part of the selection, edits keep labels in step with the audio:

- Cutting or deleting time removes labels that were entirely inside it, shortens labels that overlapped it, and moves later labels earlier.
- Pasting or inserting time moves later labels later.
- Copying a range that includes a label track copies its labels too, so they paste along with the audio.
- Trim keeps only the labels inside the selection.

If the label track is **not** selected, its labels stay where they are. Select All (<kbd>⌘A</kbd>) includes label tracks.

Label tracks are ignored by playback, effects, Mix and Render, and audio export.

### Label files

**File ▸ Export Labels…** writes every label to a plain text file with one label per line: start time, a tab, end time, a tab, then the text. Times are in seconds. **File ▸ Import Labels…** reads the same format into a new label track. Most audio editors read and write this format.

---

## Tracks

| Command | Where | Notes |
|---|---|---|
| New mono track | Tracks ▸ Add New ▸ Mono Track (<kbd>⇧⌘N</kbd>) | |
| New stereo track | Tracks ▸ Add New ▸ Stereo Track | |
| New label track | Tracks ▸ Add New ▸ Label Track | |
| Remove tracks | Tracks ▸ Remove Tracks, or ✕ on the track | Removes the selected tracks. |
| Mix and Render to New Track | Tracks menu | Mixes the selected tracks (with their gain, pan, mute and solo) into one new track. |
| Stereo to Mono | Tracks menu | Mixes each selected stereo track down to mono. |
| Mono to Stereo | Tracks menu | Copies each selected mono track to both channels. |
| Mute All / Unmute All | <kbd>⌘U</kbd> / <kbd>⇧⌘U</kbd> | |
| Move, rename, change view | Track menu (click the track name) | |
| Collapse / expand all | View menu (<kbd>⇧⌘C</kbd> / <kbd>⇧⌘X</kbd>) | |

### Gain, pan, mute and solo

These change how a track **plays and mixes**. They do not change the audio data, and changing them does not add undo steps. Mix and Render, Export and Export Multiple use them. To change the audio itself, use Effect ▸ Amplify.

Solo wins over mute: when any track is soloed, only soloed tracks are heard.

### Spectrogram view

Choose **Spectrogram** from the track menu to see frequency against time, from 0 Hz at the bottom to half the sample rate at the top. Brighter colours are louder. Editing and selecting work the same as in Waveform view.

---

## Zooming and Scrolling

| Action | Key or gesture |
|---|---|
| Zoom In | <kbd>⌘1</kbd> |
| Zoom Normal | <kbd>⌘2</kbd> |
| Zoom Out | <kbd>⌘3</kbd> |
| Zoom to Selection | <kbd>⌘E</kbd> |
| Fit to Width | <kbd>⌘F</kbd> |
| Zoom around the pointer | <kbd>⌘</kbd> + scroll (a Mac also accepts Control + scroll) |
| Scroll left/right | Scroll horizontally on a trackpad, or <kbd>⇧</kbd> + scroll |
| Scroll up/down through tracks | Scroll |

Zoom in far enough and the waveform turns into a line joining individual samples.

---

## Generating Audio

The **Generate** menu creates new audio. If audio is selected, the generated audio **replaces the selection** and takes its length. With only a cursor, it is **inserted** at the cursor, using the Duration you choose. If no track is selected, Sonance makes a new mono track for it.

| Generator | Settings |
|---|---|
| **Chirp** | Waveform (sine, square, sawtooth, triangle), start and end frequency, start and end amplitude, linear or logarithmic sweep, duration. |
| **Noise** | White, pink or Brownian noise; amplitude; duration. |
| **Silence** | Duration. |
| **Tone** | Waveform, frequency, amplitude, duration. |
| **DTMF Tones** | Telephone keypad tones for the digits 0–9: amplitude, tone length and gap length. |

---

## Effects

Effects change the **selected audio in the selected tracks**. Choose one from the **Effect** menu. If it has settings, a dialog opens:

- **Preview** plays up to 6 seconds of the selection with the effect, without changing anything.
- **Defaults** restores the factory settings.
- **Apply** runs the effect. It can be undone.

**Effect ▸ Repeat** (<kbd>⌘R</kbd>) runs the last effect again with the same settings, with no dialog.

### Volume and Compression

| Effect | What it does | Settings |
|---|---|---|
| **Amplify** | Makes the selection louder or quieter. The dialog suggests the gain that brings the loudest peak to 0 dB. | Amplification (dB) |
| **Compressor** | Reduces the difference between loud and quiet parts. | Threshold, ratio, attack, release, make-up gain |
| **Normalize** | Scales the audio so its peak is at the level you choose. | Peak level, remove DC offset, treat stereo channels independently |
| **Noise Gate** | Turns down audio that falls below a threshold, such as background hiss between phrases. | Threshold, level reduction, attack, decay |

### Fading

| Effect | What it does |
|---|---|
| **Fade In** | Linear fade from silence over the selection. |
| **Fade Out** | Linear fade to silence over the selection. |
| **Studio Fade Out** | An equal-power fade that sounds smoother and more natural than a straight line, especially on music. |

### Pitch and Tempo

| Effect | What it does | Settings |
|---|---|---|
| **Change Speed and Pitch** | Plays the selection faster or slower, changing both tempo and pitch (like a tape machine). The selection gets shorter or longer. | Percent change (−90% to +400%) |

### Special

| Effect | What it does | Settings |
|---|---|---|
| **Reverse** | Plays the selection backwards. | |
| **Invert** | Flips the waveform upside down (inverts the phase). | |
| **Repeat** | Repeats the selection; later audio moves right. | Number of repeats to add |
| **Truncate Silence** | Shortens silent passages. | Threshold, minimum silence length, length to shorten to |

### EQ and Filters

| Effect | What it does | Settings |
|---|---|---|
| **Bass and Treble** | Shelving EQ for lows and highs. | Bass, treble, volume (dB) |
| **High-Pass Filter** | Removes frequencies below the cutoff, such as rumble. | Frequency, rolloff (6–48 dB per octave) |
| **Low-Pass Filter** | Removes frequencies above the cutoff, such as hiss. | Frequency, rolloff |
| **Notch Filter** | Removes a narrow band, such as mains hum at 50 or 60 Hz. | Frequency, Q (higher is narrower) |

### Delay and Reverb

| Effect | What it does | Settings |
|---|---|---|
| **Echo** | Repeating, decaying echoes. | Delay time, decay factor |
| **Reverb** | Room reverberation. | Room size, damping, wet gain, dry gain |

### Distortion and Modulation

| Effect | What it does | Settings |
|---|---|---|
| **Distortion** | Overdrive and clipping. | Type (hard clip, soft clip, cubic), drive, output level |
| **Tremolo** | Regular rise and fall in volume. | Speed (Hz), depth |
| **Phaser** | Sweeping, swirling filter effect. | Stages, LFO speed, depth, feedback, dry/wet mix |

---

## Analysis

The **Analyze** menu measures audio without changing it. Chord and beat analysis adds label tracks; the audio itself is never changed.

- **Plot Spectrum** shows the average frequency content of the selection on a logarithmic frequency scale. Choose a larger *Size* for finer frequency detail. Hover over the plot to read the frequency and level.
- **Contrast / Measure Selection** reports, for each selected track, the peak level and RMS (average) level in dBFS, and the DC offset.
- **Find Clipping** lists the places where the audio hits full scale (±1.0), which usually means it was distorted when recorded.

### Chords, key and tempo

**Analyze ▸ Chords, Key and Tempo** listens to the audio and tells you the song's key and tempo. It also adds a **Chords** label track with one region label per chord, such as *Am*, *F*, *C* or *G7*. The new track is named after what was found, for example *Chords (A minor, 120 BPM)*.

**Analyze ▸ Beat Finder** adds a **Beats** label track with a point label on every beat it finds.

- It analyses the selected tracks, or every audio track if none is selected. It covers the selected time, or the whole project if no time is selected.
- Chord changes are lined up with the beat when the music has a steady pulse.
- Chords are named in the detected key, so a song in F major shows *Bb* rather than *A#*.
- Labels are ordinary labels. Fix any mistakes by editing the text, dragging the edges, or deleting them. **Export Multiple** splits the song by chord.
- Running the analysis is one step in **Undo History**.

Analysis is automatic and works best on clear harmonic material: piano, guitar, pads, or a full mix with a strong bass line. It recognises major, minor, dominant 7th and minor 7th chords. Other chords show up as the nearest of these, so a sus4 or add9 might read as a major chord. The key can come out as a closely related key: the relative major or minor, or the key a fifth away. Tempo detection needs a steady beat. With soft pads or rubato playing it may report half or double the felt tempo, or none at all.

---

### Chord sheet

**File ▸ Export Chord Sheet…** saves the chords as a plain-text chart. **File ▸ Copy Chord Sheet** puts the same chart on the clipboard, ready to paste into a message, a notes app or a lyric sheet.

```
Sunrise Keys
Key: F# minor    Tempo: 74 BPM    Time: 4/4

  1 | F#m7    | F#m7 Bm | Bm A    | A Bm    |
  5 | F#m7 A  | A Bm    | Bm D A  | A Bm    |
```

- The chart comes from the **Chords** label track. If there are several, select the one you want first. Edit the labels before you export, and the chart follows your edits.
- With a tempo, chords are laid out in 4/4 bars from the first chord, four bars to a line. A bar with two chords shows both, in order. `%` means "same as the bar before", and `N.C.` means no chord.
- Without a tempo (if the analysis found no steady beat), each chord is listed with its start time instead.
- The key and tempo come from the track's name, such as *Chords (F# minor, 74 BPM)*. Rename the track to correct them, for example to *Chords (A major, 148 BPM)*.

## Files and Projects

### Importing audio

**File ▸ Import Audio…** (<kbd>⇧⌘I</kbd>), or drag files onto the window. Each file becomes a new track starting at time zero.

Sonance reads **WAV, AIFF, FLAC, MP3, Ogg Vorbis, and AAC/ALAC in .m4a or .mp4**. Files with more than two channels are mixed down to stereo.

The first file imported into an empty project sets the project rate. Later files are converted to the project rate.

**File ▸ Import from HLS Stream…** downloads a live or on-demand HLS stream (an `.m3u8` playlist, from a file or a URL) and adds its audio as a new track. The stream is remuxed straight into M4A — no re-encoding — so quality matches the source. If the playlist offers several quality levels, the highest one is used.

### Projects

A project (`.sonance` file) keeps everything: all tracks, clips and labels, track names, gain, pan, mute, solo and view, at full 32-bit float quality.

- **File ▸ Save Project** (<kbd>⌘S</kbd>) and **Save Project As…** (<kbd>⇧⌘S</kbd>).
- **File ▸ Open…** (<kbd>⌘O</kbd>) opens a project. Choosing an audio file instead imports it into the current project.
- **File ▸ New** (<kbd>⌘N</kbd>) starts an empty project.

The title bar shows **Edited** when there are unsaved changes, and Sonance asks before closing anything unsaved. Undo history is not saved in the project file.

### Exporting audio

**File ▸ Export Audio…** (<kbd>⇧⌘E</kbd>) opens the Export Audio dialog. It mixes the project, using each track's gain, pan, mute and solo, into one file. **Export Selected Audio…** and **Export Multiple…** open the same dialog with a different export range already chosen.

- **File Name** and **Folder**: where the file goes. Click **Browse…** to choose another folder. The extension is added for you. Sonance asks before replacing a file that already exists.
- **Format**:

  | Format | Good for | Options |
  |---|---|---|
  | **WAV (Microsoft)** | Editing, mastering, anything that wants uncompressed audio | Encoding: 16-bit PCM (CD quality, most compatible), 24-bit PCM, 32-bit float (no loss at all), unsigned 8-bit |
  | **AIFF (Apple)** | The same, for apps that prefer AIFF | 16-bit or 24-bit PCM |
  | **FLAC Files** | Lossless archiving at about half the size of WAV | 16-bit or 24-bit |
  | **MP3 Files** | Sharing, uploading, players and phones | Quality: *Insane* (320 kbps constant), *Extreme* (V0, 220–260 kbps), *Standard* (V2, 170–210 kbps), *Medium* (V4, 145–185 kbps), any variable quality 0–9, or a constant bit rate from 32 to 320 kbps |
  | **Ogg Vorbis Files** | Games and open-source players | Quality 0–10 (5 is about 160 kbps) |

- **Channels**: **Mono** mixes left and right together; **Stereo** keeps them apart, so a mono project is copied to both sides.
- **Sample Rate**: keep the project rate, or convert to another, such as 44,100 Hz for CD and most streaming, or 48,000 Hz for video.
- **Export Range**:
  - **Entire Project** exports everything from the start of the timeline to the end of the last clip. Tick **Trim blank space before first clip** to start at the first clip instead of at 0:00.
  - **Multiple Files** writes one file per label (see below). It's only available when the project has labels.
  - **Current Selection** exports the selected tracks over the selected time. It's only available when audio is selected.
- **Mask (AI-detector fingerprint)**: decorrelates the exported audio from a pristine render with imperceptible, deterministic tweaks — a tiny pitch shift (+3 cents), per-channel detune (±1.5 cents) and a small gain trim (0.4 dB). AI copyright detectors then see varied fingerprints instead of an identical waveform signature. On by default; untick to export the plain mix.

The dialog remembers your choices for next time. MP3 files carry a LAME tag that records their exact length, so players that support gapless playback don't add silence at the start or end.

### Export Multiple

**File ▸ Export Multiple…** (<kbd>⇧⌘L</kbd>) opens Export Audio with **Multiple Files** chosen. It splits the project into one file per label, in the format you choose. Use it to split a long recording into songs, chapters or takes.

1. Add a label for each part you want, and type its name as the label text. Use region labels to choose exact start and end points. A point label runs to the next label, or the last one to the end of the project.
2. Choose **File ▸ Export Multiple…**, pick a folder, format and options, and click **Export**.

Each file is named after its label's text. Characters that are not allowed in file names are replaced, labels with no text are named `untitled-01` and so on, and duplicate names get `-2`, `-3` added. Export Multiple uses the first label track that has labels.

---

## Undo and History

Every change to the audio, tracks or labels can be undone, with up to 300 steps:

- **Edit ▸ Undo** (<kbd>⌘Z</kbd>) and **Redo** (<kbd>⇧⌘Z</kbd>). The menu names the step, for example *Undo Applied effect: Echo*.
- **Edit ▸ Undo History…** (<kbd>⇧⌘H</kbd>) lists every step. Click one to go straight back (or forward) to it.

Selection changes, zooming, and changing gain, pan, mute or solo are not undo steps.

---

## Keyboard Shortcuts

### Playback and recording

| Key | Action |
|---|---|
| <kbd>Space</kbd> | Play / Stop |
| <kbd>⇧Space</kbd> | Loop play |
| <kbd>X</kbd> | Play / Stop |
| <kbd>P</kbd> | Pause / Resume |
| <kbd>R</kbd> | Record / Stop recording |
| <kbd>L</kbd> | Toggle looping |
| <kbd>Esc</kbd> | Stop; when stopped, collapse the selection to its start |

### Cursor and selection

| Key | Action |
|---|---|
| <kbd>←</kbd> / <kbd>→</kbd> | Move the cursor |
| <kbd>⇧→</kbd> | Extend the selection right |
| <kbd>Home</kbd> / <kbd>End</kbd> | Skip to start / end |
| <kbd>J</kbd> / <kbd>K</kbd> | Cursor to start / end of project |
| <kbd>⇧J</kbd> / <kbd>⇧K</kbd> | Select to start / end of project |
| <kbd>⌘A</kbd> | Select all |
| <kbd>⇧⌘A</kbd> | Select none |
| <kbd>⌥←</kbd> / <kbd>⌥→</kbd> | Previous / next label |

### Editing

| Key | Action |
|---|---|
| <kbd>⌘Z</kbd> / <kbd>⇧⌘Z</kbd> | Undo / Redo |
| <kbd>⌘X</kbd> / <kbd>⌘C</kbd> / <kbd>⌘V</kbd> | Cut / Copy / Paste |
| <kbd>⌘K</kbd> or <kbd>Delete</kbd> | Delete |
| <kbd>⌥⌘X</kbd> / <kbd>⌥⌘K</kbd> | Split Cut / Split Delete |
| <kbd>⌘D</kbd> | Duplicate |
| <kbd>⌘L</kbd> | Silence Audio |
| <kbd>⌘T</kbd> | Trim Audio |
| <kbd>⌘I</kbd> | Split |
| <kbd>⌥⌘I</kbd> | Split New |
| <kbd>⌘J</kbd> | Join |
| <kbd>⌘B</kbd> | Add label at selection |
| <kbd>⌘.</kbd> | Add label at playback position |
| <kbd>⌘R</kbd> | Repeat last effect |
| <kbd>⇧⌘H</kbd> | Undo History |

### View

| Key | Action |
|---|---|
| <kbd>⌘1</kbd> / <kbd>⌘2</kbd> / <kbd>⌘3</kbd> | Zoom in / normal / out |
| <kbd>⌘E</kbd> | Zoom to selection |
| <kbd>⌘F</kbd> | Fit to width |
| <kbd>⇧⌘C</kbd> / <kbd>⇧⌘X</kbd> | Collapse / expand all tracks |
| <kbd>⌘</kbd> + scroll | Zoom around the pointer |
| <kbd>⇧</kbd> + scroll | Scroll left / right |

### Files and tracks

| Key | Action |
|---|---|
| <kbd>⌘N</kbd> | New project |
| <kbd>⌘O</kbd> | Open |
| <kbd>⌘S</kbd> / <kbd>⇧⌘S</kbd> | Save / Save As |
| <kbd>⇧⌘I</kbd> | Import audio |
| <kbd>⇧⌘E</kbd> | Export audio |
| <kbd>⇧⌘L</kbd> | Export Multiple |
| <kbd>⇧⌘N</kbd> | New mono track |
| <kbd>⌘U</kbd> / <kbd>⇧⌘U</kbd> | Mute all / Unmute all |
| <kbd>⌘?</kbd> | This manual |

### Mouse

| Gesture | Action |
|---|---|
| Drag in a track | Select a region (drag up/down for more tracks) |
| Click | Place the cursor |
| <kbd>⇧</kbd>-click | Extend the selection |
| <kbd>⌘</kbd>-click | Add or remove a track from the selection |
| Drag a selection edge | Adjust the selection |
| Double-click a clip | Select the clip |
| Drag a clip header | Move the clip, including to another track |
| Click / drag a label | Select / move the label |
| Drag a label edge | Change the label's start or end |
| Double-click a label | Edit its text |
| Click the timeline | Play from there |
| Drag the line under a track | Resize the track |

---

## Troubleshooting

**No sound when I press Play.** Check the speaker meter. If it moves, check the output device in **System Settings ▸ Sound** (Mac) or **Settings ▸ System ▸ Sound** (Windows). If it does not, check that the tracks are not muted, that another track is not soloed, and that the playback cursor is not past the end of the audio.

**Recording is silent or the microphone meter doesn't move.** Allow microphone access (Mac: **System Settings ▸ Privacy & Security ▸ Microphone**; Windows: **Settings ▸ Privacy & security ▸ Microphone**), then quit and reopen Sonance. Check the input device and its level in your system's sound settings.

**An effect says "Select some audio".** Effects need a time range selected on at least one audio track. Press <kbd>⌘A</kbd> to select everything.

**A file won't import.** Sonance can't read DRM-protected files (such as some purchased music), MIDI, or video-only files. Convert the file to WAV or FLAC first.

**"Sonance can't be opened because Apple cannot check it."** You have a copy that isn't notarized, such as one you built yourself or from a CI test build. Control-click it in Finder and choose **Open**, once. Release downloads are notarized and don't show this.

**Windows says "Windows protected your PC".** SmartScreen shows this for programs it hasn't seen often, especially ones that aren't code-signed. Choose **More info ▸ Run anyway** if the file came from the Sonance Releases page. You can check a download with `gh attestation verify <file> -R jgoodliffe/Sonance`.

**The Help window is blank on Windows.** Install the Microsoft Edge WebView2 Runtime from Microsoft, or read the manual on GitHub.

**Something went wrong.** Please [report a problem](https://github.com/jgoodliffe/Sonance/issues) (Help ▸ Report a Problem…) with what you did, what you expected and what happened.

---

## Not Yet Available

Sonance is young. These are planned but not in this version:

- Export to MP3, FLAC, Ogg and other compressed formats (WAV only for now).
- Choosing audio input and output devices, and a Preferences window.
- Envelope and Draw tools, and the Multi-tool.
- Noise Reduction, Change Tempo and Change Pitch (separately), Equalization curves, Auto Duck.
- Audio Unit, VST3 and LV2 plug-ins.
- Spectral selection and editing.
- Metadata (tags) editing.
- A Linux version (the engine already builds and passes its tests there; see [ARCHITECTURE.md](ARCHITECTURE.md)).

---

## About Sonance

Sonance is free software under the GNU General Public License, version 3 or later. You can use, study, share and change it. The source code is at [github.com/jgoodliffe/Sonance](https://github.com/jgoodliffe/Sonance).

It is built on these open-source libraries: cpal (audio input and output), Symphonia (decoding), hound (WAV writing), RustFFT and serde. The Windows version also uses the Windows App SDK (WinUI 3), Win2D and Markdig.

Sonance is an independent project. It is not affiliated with or endorsed by the makers of any other audio editor.
