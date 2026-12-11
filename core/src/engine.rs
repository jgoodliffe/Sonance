//! The engine: one open project, its undo history, the clipboard and audio
//! I/O. Front ends drive it entirely through string-named commands with JSON
//! arguments (see `command`) and a few hot-path queries (waveform, playhead,
//! meters), which keeps the C ABI tiny and identical for every platform.

use crate::audio::{mix, AudioIo};
use crate::dsp;
use crate::effects;
use crate::io;
use crate::music;
use crate::project::{Clip, ClipSet, Label, Project, Track, TrackView};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

const MAX_HISTORY: usize = 300;

pub struct Engine {
    pub project: Project,
    history: Vec<(Project, String)>,
    idx: usize,
    saved_idx: Option<usize>,
    clipboard: Vec<ClipSet>,
    clipboard_rate: u32,
    pub audio: AudioIo,
    version: u64,
    rec_start: f64,
    pub last_error: String,
    /// Sample rate for new projects (Preferences ▸ Audio).
    default_rate: u32,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

type R = Result<Value, String>;

fn s(v: &Value, k: &str) -> Result<String, String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from).ok_or_else(|| format!("missing '{k}'"))
}
fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_f64())
}
fn u(v: &Value, k: &str) -> Result<u64, String> {
    v.get(k).and_then(|x| x.as_u64()).ok_or_else(|| format!("missing '{k}'"))
}
fn b(v: &Value, k: &str) -> Option<bool> {
    v.get(k).and_then(|x| x.as_bool())
}

impl Engine {
    pub fn new() -> Engine {
        let project = Project::default();
        Engine {
            history: vec![(project.clone(), "Created new project".into())],
            project,
            idx: 0,
            saved_idx: Some(0),
            clipboard: vec![],
            clipboard_rate: 44100,
            audio: AudioIo::default(),
            version: 1,
            rec_start: 0.0,
            last_error: String::new(),
            default_rate: 44100,
        }
    }

    // ----- history -------------------------------------------------------

    fn sync(&mut self) {
        self.version += 1;
        self.audio.set_project(Arc::new(self.project.clone()));
    }

    /// Record the current project as a new undoable state.
    fn push(&mut self, desc: impl Into<String>) {
        self.history.truncate(self.idx + 1);
        self.history.push((self.project.clone(), desc.into()));
        if self.history.len() > MAX_HISTORY {
            self.history.remove(0);
            self.saved_idx = self.saved_idx.and_then(|i| i.checked_sub(1));
        }
        self.idx = self.history.len() - 1;
        self.sync();
    }

    /// Fold a non-undoable change (selection, mute, gain...) into the current state.
    fn amend(&mut self) {
        self.history[self.idx].0 = self.project.clone();
        self.sync();
    }

    fn reset(&mut self, p: Project, desc: &str) {
        self.audio.stop_playback();
        self.project = p;
        self.history = vec![(self.project.clone(), desc.into())];
        self.idx = 0;
        self.saved_idx = Some(0);
        self.sync();
    }

    // ----- dispatch ------------------------------------------------------

    pub fn command(&mut self, name: &str, a: &Value) -> R {
        match name {
            // project / files
            "new" => {
                let p = Project { rate: self.default_rate, ..Project::default() };
                self.reset(p, "Created new project");
                Ok(Value::Null)
            }
            "open" => {
                let p = io::load_project(Path::new(&s(a, "path")?))?;
                self.reset(p, "Opened project");
                Ok(Value::Null)
            }
            "save" => {
                io::save_project(Path::new(&s(a, "path")?), &self.project)?;
                self.saved_idx = Some(self.idx);
                self.version += 1;
                Ok(Value::Null)
            }
            "import" => self.import(&s(a, "path")?),
            "export" => self.export(a),
            "set_rate" => {
                // Convert all audio (and label/selection times stay the same in
                // seconds) so the project sounds identical at the new rate.
                let to = u(a, "rate")?.clamp(1000, 384_000) as u32;
                let from = self.project.rate;
                if to == from {
                    return Ok(Value::Null);
                }
                let sc = |v: i64| (v as f64 * to as f64 / from as f64).round() as i64;
                for t in self.project.tracks.iter_mut() {
                    for c in t.clips.iter_mut() {
                        let data = c.channels.iter().map(|ch| dsp::resample_rate(&ch.data, from, to)).collect();
                        *c = Clip::new(sc(c.start), data);
                    }
                    for l in t.labels.iter_mut() {
                        l.s0 = sc(l.s0);
                        l.s1 = sc(l.s1);
                    }
                }
                self.project.rate = to;
                self.push(format!("Changed project rate to {to} Hz"));
                Ok(Value::Null)
            }

            // history
            "undo" => {
                if self.idx > 0 {
                    self.idx -= 1;
                    self.project = self.history[self.idx].0.clone();
                    self.sync();
                }
                Ok(Value::Null)
            }
            "redo" => {
                if self.idx + 1 < self.history.len() {
                    self.idx += 1;
                    self.project = self.history[self.idx].0.clone();
                    self.sync();
                }
                Ok(Value::Null)
            }
            "goto_history" => {
                let i = u(a, "index")? as usize;
                if i < self.history.len() {
                    self.idx = i;
                    self.project = self.history[i].0.clone();
                    self.sync();
                }
                Ok(Value::Null)
            }

            // selection
            "set_selection" => {
                let t0 = f(a, "t0").unwrap_or(self.project.sel0).max(0.0);
                let t1 = f(a, "t1").unwrap_or(self.project.sel1).max(0.0);
                self.project.sel0 = t0.min(t1);
                self.project.sel1 = t0.max(t1);
                self.amend();
                Ok(Value::Null)
            }
            "select_tracks" => {
                // {ids: [..], exclusive: bool}
                let ids: Vec<u64> =
                    a.get("ids").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
                let excl = b(a, "exclusive").unwrap_or(true);
                let toggle = b(a, "toggle").unwrap_or(false);
                for t in self.project.tracks.iter_mut() {
                    let hit = ids.contains(&t.id);
                    if toggle {
                        if hit {
                            t.selected = !t.selected;
                        }
                    } else if hit {
                        t.selected = true;
                    } else if excl {
                        t.selected = false;
                    }
                }
                self.amend();
                Ok(Value::Null)
            }
            "select_all" => {
                self.project.tracks.iter_mut().for_each(|t| t.selected = true);
                self.project.sel0 = 0.0;
                self.project.sel1 = self.project.duration();
                self.amend();
                Ok(Value::Null)
            }
            "select_none" => {
                self.project.tracks.iter_mut().for_each(|t| t.selected = false);
                self.project.sel1 = self.project.sel0;
                self.amend();
                Ok(Value::Null)
            }

            // editing
            "cut" => self.edit_cut(false),
            "split_cut" => self.edit_cut(true),
            "copy" => {
                self.copy_sel();
                Ok(Value::Null)
            }
            "paste" => self.paste(),
            "delete" => self.each_sel("Deleted", |t, a, b| t.delete(a, b), true),
            "split_delete" => self.each_sel("Split-deleted", |t, a, b| t.split_delete(a, b), false),
            "silence" => self.each_sel("Silenced", |t, a, b| t.process(a, b, |d, _, _| d.fill(0.0)), false),
            "trim" => self.each_sel("Trimmed", |t, a, b| t.trim(a, b), false),
            "split" => self.each_sel_any("Split", |t, a, b| {
                t.split_at(a);
                if b > a {
                    t.split_at(b);
                }
            }),
            "join" => self.each_sel("Joined", |t, a, b| t.join(a, b), false),
            "duplicate" => self.duplicate(false),
            "split_new" => self.duplicate(true),

            // tracks
            "add_track" => {
                let label = a.get("kind").and_then(|v| v.as_str()) == Some("label");
                let ch = if label { 0 } else { u(a, "channels").unwrap_or(1).clamp(1, 2) as usize };
                let name = self.project.unique_name(if label { "Labels" } else { "Audio" });
                self.project.tracks.iter_mut().for_each(|t| t.selected = false);
                let t = self.project.add_track(&name, ch);
                t.selected = true;
                let id = t.id;
                self.push(format!("Added new {} track", ["label", "mono", "stereo"][ch]));
                Ok(json!({ "id": id }))
            }
            "remove_tracks" => {
                let ids: Vec<u64> = match a.get("id").and_then(|v| v.as_u64()) {
                    Some(id) => vec![id],
                    None => self.project.tracks.iter().filter(|t| t.selected).map(|t| t.id).collect(),
                };
                if ids.is_empty() {
                    return Ok(Value::Null);
                }
                self.project.tracks.retain(|t| !ids.contains(&t.id));
                self.push("Removed track");
                Ok(Value::Null)
            }
            "set_track" => self.set_track(a),
            "move_track" => {
                let id = u(a, "id")?;
                let to = a.get("to").and_then(|v| v.as_str()).unwrap_or("down");
                let n = self.project.tracks.len();
                if let Some(i) = self.project.tracks.iter().position(|t| t.id == id) {
                    let j = match to {
                        "up" => i.saturating_sub(1),
                        "top" => 0,
                        "bottom" => n - 1,
                        _ => (i + 1).min(n - 1),
                    };
                    let t = self.project.tracks.remove(i);
                    self.project.tracks.insert(j, t);
                    self.push("Moved track");
                }
                Ok(Value::Null)
            }
            "mix_and_render" => self.mix_and_render(),
            "stereo_to_mono" => {
                let mut any = false;
                for t in self.project.selected_mut().filter(|t| t.nchannels == 2) {
                    t.clips = t.clips.iter().map(|c| c.adapt(1)).collect();
                    t.nchannels = 1;
                    any = true;
                }
                if any {
                    self.push("Converted stereo to mono");
                }
                Ok(Value::Null)
            }
            "make_stereo" => {
                let mut any = false;
                for t in self.project.selected_mut().filter(|t| t.nchannels == 1) {
                    t.clips = t.clips.iter().map(|c| c.adapt(2)).collect();
                    t.nchannels = 2;
                    any = true;
                }
                if any {
                    self.push("Converted mono to stereo");
                }
                Ok(Value::Null)
            }

            "analyze_music" => self.analyze_music(a),

            // labels
            "add_label" => self.add_label(a),
            "set_label" => self.set_label(a),
            "remove_label" => {
                let (tid, idx) = (u(a, "track")?, u(a, "index")? as usize);
                let t = self.project.track_mut(tid).ok_or("No such track")?;
                if idx < t.labels.len() {
                    t.labels.remove(idx);
                    self.push("Deleted label");
                }
                Ok(Value::Null)
            }
            "export_labels" => {
                let r = self.project.rate as f64;
                let labels: Vec<(f64, f64, String)> = self
                    .project
                    .tracks
                    .iter()
                    .filter(|t| t.is_label())
                    .flat_map(|t| t.labels.iter().map(|l| (l.s0 as f64 / r, l.s1 as f64 / r, l.text.clone())))
                    .collect();
                if labels.is_empty() {
                    return Err("There are no labels to export.".into());
                }
                io::export_labels(Path::new(&s(a, "path")?), &labels)?;
                Ok(Value::Null)
            }
            "chord_sheet" => self.chord_sheet(a),
            "import_labels" => {
                let path = s(a, "path")?;
                let items = io::import_labels(Path::new(&path))?;
                let stem = Path::new(&path).file_stem().and_then(|s| s.to_str()).unwrap_or("Labels").to_string();
                let name = self.project.unique_name(&stem);
                let rate = self.project.rate as f64;
                let t = self.project.add_track(&name, 0);
                t.labels = items
                    .into_iter()
                    .map(|(a, b, text)| Label { s0: (a * rate).round() as i64, s1: (b * rate).round() as i64, text })
                    .collect();
                t.sort();
                self.push(format!("Imported labels from '{stem}'"));
                Ok(Value::Null)
            }
            "export_multiple" => self.export_multiple(a),

            // clips
            "move_clip" => self.move_clip(a),

            // effects
            "effect" => {
                let id = s(a, "id")?;
                let args = a.get("args").cloned().unwrap_or(Value::Null);
                let mut p = self.project.clone();
                let desc = effects::apply(&mut p, &id, &args)?;
                self.project = p;
                self.push(desc);
                Ok(Value::Null)
            }
            "preview" => {
                let id = s(a, "id")?;
                let args = a.get("args").cloned().unwrap_or(Value::Null);
                let mut p = self.project.clone();
                let t0 = p.sel0;
                // Only process the first few seconds, like a typical preview.
                if p.sel1 - p.sel0 > 6.0 {
                    p.sel1 = p.sel0 + 6.0;
                }
                effects::apply(&mut p, &id, &args)?;
                let t1 = if p.sel1 > t0 { p.sel1 } else { t0 + 6.0 };
                self.audio.set_project(Arc::new(p));
                self.audio.play(t0, t1, false)?;
                Ok(Value::Null)
            }

            // transport
            "play" => {
                self.audio.set_project(Arc::new(self.project.clone()));
                let t0 = f(a, "t0").unwrap_or(self.project.sel0);
                let t1 = f(a, "t1").unwrap_or(0.0);
                self.audio.play(t0, t1, b(a, "loop").unwrap_or(false))?;
                Ok(Value::Null)
            }
            "stop" => {
                if self.audio.shared.recording.load(std::sync::atomic::Ordering::Relaxed) {
                    return self.stop_record();
                }
                self.audio.stop_playback();
                self.audio.set_project(Arc::new(self.project.clone()));
                Ok(Value::Null)
            }
            "pause" => {
                let p = &self.audio.shared.paused;
                p.store(!p.load(std::sync::atomic::Ordering::Relaxed), std::sync::atomic::Ordering::Relaxed);
                Ok(Value::Null)
            }
            "record" => {
                self.rec_start = f(a, "t0").unwrap_or(self.project.sel0);
                self.audio.start_recording()?;
                // Play existing tracks while recording (overdub), or just run
                // the clock with nothing audible.
                let mut p = self.project.clone();
                if !self.audio.prefs.overdub {
                    p.tracks.iter_mut().for_each(|t| t.mute = true);
                }
                self.audio.set_project(Arc::new(p));
                let _ = self.audio.play(self.rec_start, 0.0, false);
                Ok(Value::Null)
            }
            "audio_settings" => {
                // Every key is optional; an empty device name means the default.
                let p = &mut self.audio.prefs;
                let dev = |k: &str| a.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from);
                if a.get("output").is_some() {
                    p.output = dev("output");
                }
                if a.get("input").is_some() {
                    p.input = dev("input");
                }
                if let Some(v) = a.get("buffer").and_then(|v| v.as_u64()) {
                    p.buffer = v.min(16384) as u32;
                }
                if let Some(v) = a.get("record_channels").and_then(|v| v.as_u64()) {
                    p.record_channels = v.min(2) as u32;
                }
                if let Some(v) = f(a, "latency_ms") {
                    p.latency_ms = v.clamp(-1000.0, 1000.0);
                }
                if let Some(v) = b(a, "overdub") {
                    p.overdub = v;
                }
                if let Some(v) = a.get("default_rate").and_then(|v| v.as_u64()) {
                    self.default_rate = (v as u32).clamp(8000, 384_000);
                    // An untouched empty project takes the new rate too.
                    if self.project.tracks.is_empty() && self.history.len() == 1 && self.project.rate != self.default_rate {
                        self.project.rate = self.default_rate;
                        self.history[0].0.rate = self.default_rate;
                        self.version += 1;
                    }
                }
                Ok(Value::Null)
            }

            other => Err(format!("Unknown command '{other}'")),
        }
    }

    pub fn query(&mut self, name: &str, a: &Value) -> R {
        match name {
            "state" => Ok(self.state()),
            "catalog" => Ok(serde_json::to_value(effects::catalog()).unwrap()),
            "export_formats" => Ok(crate::export::formats()),
            "audio_devices" => Ok(crate::audio::devices()),
            "audio_settings" => {
                let p = &self.audio.prefs;
                Ok(json!({
                    "output": p.output, "input": p.input, "buffer": p.buffer,
                    "record_channels": p.record_channels, "latency_ms": p.latency_ms,
                    "overdub": p.overdub, "default_rate": self.default_rate,
                }))
            }
            "history" => Ok(json!({
                "index": self.idx,
                "entries": self.history.iter().map(|(_, d)| d).collect::<Vec<_>>(),
            })),
            "selection_peak" => {
                let (a0, b0) = self.project.sel_samples();
                let pk = self.project.tracks.iter().filter(|t| t.selected && !t.is_label()).map(|t| t.peak(a0, b0)).fold(0.0f32, f32::max);
                Ok(json!({ "peak": pk }))
            }
            "spectrum" => {
                let size = a.get("size").and_then(|v| v.as_u64()).unwrap_or(4096).clamp(128, 65536) as usize;
                let (a0, b0) = self.project.sel_samples();
                let tr: Vec<&Track> = self.project.tracks.iter().filter(|t| t.selected && !t.is_label()).collect();
                if tr.is_empty() || b0 <= a0 {
                    return Err("Select some audio to analyze.".into());
                }
                let n = (b0 - a0) as usize;
                let mut mono = vec![0.0f32; n];
                let mut k = 0.0;
                for t in &tr {
                    for c in t.render(a0, b0) {
                        mono.iter_mut().zip(&c).for_each(|(m, v)| *m += v);
                        k += 1.0;
                    }
                }
                mono.iter_mut().for_each(|m| *m /= k);
                Ok(json!({ "rate": self.project.rate, "size": size, "db": dsp::spectrum(&mono, size) }))
            }
            "measure" => {
                let (a0, b0) = self.project.sel_samples();
                let mut out = vec![];
                for t in self.project.tracks.iter().filter(|t| t.selected && !t.is_label()) {
                    let data = t.render(a0.max(t.start()), b0.min(t.end()));
                    let n: usize = data.iter().map(|c| c.len()).sum();
                    if n == 0 {
                        continue;
                    }
                    let pk = data.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
                    let rms = (data.iter().flatten().map(|v| (*v as f64).powi(2)).sum::<f64>() / n as f64).sqrt();
                    let dc = data.iter().flatten().map(|v| *v as f64).sum::<f64>() / n as f64;
                    out.push(json!({
                        "track": t.name,
                        "peak_db": 20.0 * (pk.max(1e-10) as f64).log10(),
                        "rms_db": 20.0 * rms.max(1e-10).log10(),
                        "dc": dc,
                    }));
                }
                Ok(Value::Array(out))
            }
            "find_clipping" => {
                let rate = self.project.rate as f64;
                let (a0, b0) = self.project.sel_samples();
                let mut out = vec![];
                for t in self.project.tracks.iter().filter(|t| t.selected) {
                    for c in &t.clips {
                        let s = a0.max(c.start);
                        let e = b0.min(c.end());
                        let mut run = 0usize;
                        for i in s..e {
                            let clip = c.channels.iter().any(|ch| ch.data[(i - c.start) as usize].abs() >= 0.9999);
                            run = if clip { run + 1 } else { 0 };
                            if run == 3 {
                                out.push(json!({ "track": t.name, "time": (i - 2) as f64 / rate }));
                            }
                        }
                    }
                }
                Ok(Value::Array(out))
            }
            other => Err(format!("Unknown query '{other}'")),
        }
    }

    pub fn state(&self) -> Value {
        let p = &self.project;
        let r = p.rate as f64;
        let sh = &self.audio.shared;
        use std::sync::atomic::Ordering::Relaxed;
        json!({
            "rate": p.rate,
            "sel0": p.sel0,
            "sel1": p.sel1,
            "duration": p.duration(),
            "version": self.version,
            "can_undo": self.idx > 0,
            "can_redo": self.idx + 1 < self.history.len(),
            "undo_desc": self.history[self.idx].1,
            "redo_desc": self.history.get(self.idx + 1).map(|h| h.1.clone()).unwrap_or_default(),
            "dirty": self.saved_idx != Some(self.idx),
            "playing": sh.playing.load(Relaxed),
            "paused": sh.paused.load(Relaxed),
            "recording": sh.recording.load(Relaxed),
            "clipboard": !self.clipboard.is_empty(),
            "tracks": p.tracks.iter().map(|t| json!({
                "id": t.id,
                "name": t.name,
                "channels": t.nchannels,
                "gain_db": t.gain_db,
                "pan": t.pan,
                "mute": t.mute,
                "solo": t.solo,
                "selected": t.selected,
                "view": t.view,
                "kind": if t.is_label() { "label" } else { "audio" },
                "labels": t.labels.iter().map(|l| json!({"t0": l.s0 as f64 / r, "t1": l.s1 as f64 / r, "text": l.text})).collect::<Vec<_>>(),
                "clips": t.clips.iter().map(|c| json!({"start": c.start as f64 / r, "end": c.end() as f64 / r})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }

    // ----- helpers -------------------------------------------------------

    fn import(&mut self, path: &str) -> R {
        let dec = io::import_audio(Path::new(path))?;
        if self.project.tracks.is_empty() {
            self.project.rate = dec.rate;
        }
        let chans: Vec<Vec<f32>> =
            dec.channels.iter().map(|c| dsp::resample_rate(c, dec.rate, self.project.rate)).collect();
        let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("Imported").to_string();
        let name = self.project.unique_name(&stem);
        let nch = chans.len();
        let t = self.project.add_track(&name, nch);
        t.clips.push(Clip::new(0, chans));
        let id = t.id;
        self.push(format!("Imported '{stem}'"));
        Ok(json!({ "id": id }))
    }

    /// Mixes `src` from `a0` for `n` samples into the channel count and rate
    /// an export asked for (`channels`: 1, 2, or 0/absent for "as the
    /// project is"; `rate`: Hz, or 0/absent for the project rate).
    fn render_for_export(&self, src: &Project, a0: i64, n: usize, a: &Value) -> (u32, Vec<Vec<f32>>) {
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        mix(src, a0, n, &mut l, &mut r);
        let stereo = src.tracks.iter().any(|t| t.nchannels == 2 || t.pan != 0.0);
        let mut chans = match a.get("channels").and_then(|v| v.as_u64()).unwrap_or(0) {
            1 => vec![if stereo { l.iter().zip(&r).map(|(x, y)| 0.5 * (x + y)).collect() } else { l }],
            2 => vec![l, r],
            _ if stereo => vec![l, r],
            _ => vec![l],
        };
        let from = self.project.rate;
        let to = a.get("rate").and_then(|v| v.as_u64()).filter(|r| *r > 0).map(|r| r.clamp(1000, 384_000) as u32).unwrap_or(from);
        if to != from {
            chans = chans.iter().map(|c| dsp::resample_rate(c, from, to)).collect();
        }
        (to, chans)
    }

    /// Exports the mix. `range`: "project" (default) or "selection" (selected
    /// tracks over the selected time; the older `selection: true` means the
    /// same). `trim`: for the whole project, start at the first clip instead
    /// of at zero. Format options as in `export::Options::from_json`.
    fn export(&mut self, a: &Value) -> R {
        let path = s(a, "path")?;
        let opts = crate::export::Options::from_json(a, Some(Path::new(&path)))?;
        let sel_only = match a.get("range").and_then(|v| v.as_str()) {
            Some("selection") => true,
            Some(_) => false,
            None => b(a, "selection").unwrap_or(false),
        };
        let p = &self.project;
        let mut src = p.clone();
        src.tracks.retain(|t| !t.is_label() && (!sel_only || t.selected));
        let (mut a0, b0) = if sel_only { p.sel_samples() } else { (0, p.audio_end()) };
        if !sel_only && b(a, "trim").unwrap_or(false) {
            a0 = src.tracks.iter().filter(|t| !t.clips.is_empty()).map(|t| t.start()).min().unwrap_or(0).max(0);
        }
        if b0 <= a0 || src.tracks.is_empty() {
            return Err(if sel_only {
                "There is no audio to export. Select part of a track first, or export the entire project.".into()
            } else {
                "There is no audio to export.".into()
            });
        }
        let (rate, mut chans) = self.render_for_export(&src, a0, (b0 - a0) as usize, a);
        if b(a, "mask").unwrap_or(false) {
            // Strong mask: ±20-cent pitch shift, ±8-cent per-channel detune and
            // a 2 dB gain trim — still inaudible, but a real fingerprint change.
            let strength = f(a, "mask_strength").unwrap_or(1.0);
            io::mask_audio(&mut chans, rate, 20.0, 8.0, 2.0, strength);
        }
        crate::export::write(Path::new(&path), rate, &chans, &opts)?;
        Ok(json!({"path": path, "rate": rate, "channels": chans.len(), "seconds": chans[0].len() as f64 / rate as f64}))
    }

    fn copy_sel(&mut self) -> bool {
        let (a, b) = self.project.sel_samples();
        if b <= a || !self.project.has_selected() {
            return false;
        }
        self.clipboard = self.project.tracks.iter().filter(|t| t.selected).map(|t| t.copy(a, b)).collect();
        self.clipboard_rate = self.project.rate;
        true
    }

    fn edit_cut(&mut self, split: bool) -> R {
        if !self.copy_sel() {
            return Ok(Value::Null);
        }
        let (a, b) = self.project.sel_samples();
        for t in self.project.selected_mut() {
            if split {
                t.split_delete(a, b)
            } else {
                t.delete(a, b)
            }
        }
        if !split {
            self.project.sel1 = self.project.sel0;
        }
        self.push(if split { "Split-cut to the clipboard" } else { "Cut to the clipboard" });
        Ok(Value::Null)
    }

    fn each_sel(&mut self, desc: &str, mut op: impl FnMut(&mut Track, i64, i64), collapse: bool) -> R {
        let (a, b) = self.project.sel_samples();
        if b <= a || !self.project.has_selected() {
            return Ok(Value::Null);
        }
        for t in self.project.selected_mut() {
            op(t, a, b);
        }
        if collapse {
            self.project.sel1 = self.project.sel0;
        }
        self.push(format!("{desc} {:.2} seconds", (b - a) as f64 / self.project.rate as f64));
        Ok(Value::Null)
    }

    fn each_sel_any(&mut self, desc: &str, mut op: impl FnMut(&mut Track, i64, i64)) -> R {
        let (a, b) = self.project.sel_samples();
        if !self.project.has_selected() {
            return Ok(Value::Null);
        }
        for t in self.project.selected_mut() {
            op(t, a, b);
        }
        self.push(desc);
        Ok(Value::Null)
    }

    fn paste(&mut self) -> R {
        if self.clipboard.is_empty() {
            return Ok(Value::Null);
        }
        let mut sets = self.clipboard.clone();
        if self.clipboard_rate != self.project.rate {
            let (from, to) = (self.clipboard_rate as f64, self.project.rate as f64);
            let sc = |v: i64| (v as f64 * to / from).round() as i64;
            for s in sets.iter_mut() {
                s.len = sc(s.len);
                for c in s.clips.iter_mut() {
                    let data =
                        c.channels.iter().map(|ch| dsp::resample_rate(&ch.data, from as u32, to as u32)).collect();
                    *c = Clip::new(sc(c.start), data);
                }
                for l in s.labels.iter_mut() {
                    l.s0 = sc(l.s0);
                    l.s1 = sc(l.s1);
                }
            }
        }
        let (a, b) = self.project.sel_samples();
        let len = sets.iter().map(|s| s.len).max().unwrap_or(0);
        // Audio goes to selected audio tracks, labels to selected label tracks,
        // in order; leftovers become new tracks.
        for want_labels in [false, true] {
            let kind_sets: Vec<&ClipSet> = sets.iter().filter(|s| (s.nchannels == 0) == want_labels).collect();
            let ids: Vec<u64> =
                self.project.tracks.iter().filter(|t| t.selected && t.is_label() == want_labels).map(|t| t.id).collect();
            for (i, id) in ids.iter().enumerate() {
                let t = self.project.track_mut(*id).unwrap();
                if b > a {
                    t.delete(a, b);
                }
                match kind_sets.get(i).or(kind_sets.last()) {
                    Some(set) => t.insert(a, set),
                    // Label tracks without labels to paste still make room.
                    None if want_labels => t.insert(a, &ClipSet { len, nchannels: 0, clips: vec![], labels: vec![] }),
                    None => {}
                }
            }
            for set in kind_sets.iter().skip(ids.len()) {
                let name = self.project.unique_name(if want_labels { "Labels" } else { "Audio" });
                let t = self.project.add_track(&name, set.nchannels);
                t.clips = set.clips.iter().map(|c| c.clone().shifted(a)).collect();
                t.labels = set.labels.iter().map(|l| Label { s0: l.s0 + a, s1: l.s1 + a, text: l.text.clone() }).collect();
                t.selected = true;
            }
        }
        self.project.sel1 = self.project.to_secs(a + len);
        self.push("Pasted from the clipboard");
        Ok(Value::Null)
    }

    fn duplicate(&mut self, remove: bool) -> R {
        let (a, b) = self.project.sel_samples();
        if b <= a {
            return Ok(Value::Null);
        }
        let srcs: Vec<(String, usize, ClipSet)> =
            self.project.tracks.iter().filter(|t| t.selected).map(|t| (t.name.clone(), t.nchannels, t.copy(a, b))).collect();
        if remove {
            for t in self.project.selected_mut() {
                t.split_delete(a, b);
            }
        }
        for (name, nch, set) in srcs {
            let t = self.project.add_track(&name, nch);
            t.clips = set.clips.into_iter().map(|c| c.shifted(a)).collect();
            t.labels = set.labels.into_iter().map(|l| Label { s0: l.s0 + a, s1: l.s1 + a, text: l.text }).collect();
        }
        self.push(if remove { "Split to new track" } else { "Duplicated" });
        Ok(Value::Null)
    }

    /// Detect key, tempo, chords and beats in the selected audio (all audio
    /// tracks if none is selected; the whole project if no time is selected).
    /// Adds a "Chords" label track (`chords`, default true) and/or a "Beats"
    /// label track (`beats`, default false). One undo step.
    /// Builds a text chord chart from a chord label track: the one given by
    /// `track`, else a selected label track, else the first track named
    /// "Chords…". Key and tempo come from the track name the analysis gave it.
    /// Writes the sheet to `path` when given; always returns `{text, track}`.
    fn chord_sheet(&mut self, a: &Value) -> R {
        let labels: Vec<&crate::project::Track> = self.project.tracks.iter().filter(|t| t.is_label() && !t.labels.is_empty()).collect();
        let t = match a.get("track").and_then(|v| v.as_u64()) {
            Some(id) => labels.iter().find(|t| t.id == id).copied(),
            None => labels
                .iter()
                .find(|t| t.selected && t.name.starts_with("Chords"))
                .or_else(|| labels.iter().find(|t| t.selected))
                .or_else(|| labels.iter().find(|t| t.name.starts_with("Chords")))
                .copied(),
        }
        .ok_or("There are no chords to export. Use Analyze ▸ Chords, Key and Tempo first.")?;
        let r = self.project.rate as f64;
        let chords: Vec<(f64, f64, String)> = t.labels.iter().map(|l| (l.s0 as f64 / r, l.s1 as f64 / r, l.text.clone())).collect();
        let (key, tempo) = music::parse_track_info(&t.name);
        let title = a
            .get("title")
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| self.project.tracks.iter().find(|t| !t.is_label()).map(|t| t.name.clone()))
            .unwrap_or_default();
        let text = music::chord_sheet(&title, key.as_deref(), tempo, &chords);
        if let Some(p) = a.get("path").and_then(|v| v.as_str()) {
            std::fs::write(p, &text).map_err(|e| e.to_string())?;
        }
        Ok(json!({"text": text, "track": t.id}))
    }

    fn analyze_music(&mut self, a: &Value) -> R {
        let want_chords = b(a, "chords").unwrap_or(true);
        let want_beats = b(a, "beats").unwrap_or(false);
        let rate = self.project.rate;
        let (mut a0, mut b0) = self.project.sel_samples();
        if b0 <= a0 {
            (a0, b0) = (0, self.project.audio_end());
        }
        let any_sel = self.project.has_selected_audio();
        let tracks: Vec<&Track> = self.project.tracks.iter().filter(|t| !t.is_label() && (t.selected || !any_sel)).collect();
        if tracks.is_empty() || b0 <= a0 {
            return Err("There is no audio to analyze.".into());
        }
        let n = (b0 - a0) as usize;
        let mut mono = vec![0.0f32; n];
        for t in &tracks {
            for c in t.render(a0, b0) {
                mono.iter_mut().zip(&c).for_each(|(m, v)| *m += v);
            }
        }
        let res = music::analyze(&mono, rate);
        let off = a0 as f64 / rate as f64;
        let to_s = |t: f64| ((t + off) * rate as f64).round() as i64;
        let key_name = res.key.map(|k| k.name());
        let mut added = 0usize;
        let mut chords_track = None;
        if want_chords {
            let key = res.key.unwrap_or(music::Key { tonic: 0, minor: false });
            let labels: Vec<Label> = res
                .chords
                .iter()
                .filter_map(|c| c.chord.map(|ch| Label { s0: to_s(c.t0), s1: to_s(c.t1), text: key.chord_name(ch) }))
                .collect();
            let mut name = String::from("Chords");
            let mut info = vec![];
            if let Some(k) = &key_name {
                info.push(k.clone());
            }
            if res.tempo > 0.0 {
                info.push(format!("{:.0} BPM", res.tempo));
            }
            if !info.is_empty() {
                name = format!("{name} ({})", info.join(", "));
            }
            let name = self.project.unique_name(&name);
            added += labels.len();
            let t = self.project.add_track(&name, 0);
            t.labels = labels;
            t.sort();
            chords_track = Some(t.id);
        }
        let mut beats_track = None;
        if want_beats && !res.beats.is_empty() {
            let name = self.project.unique_name("Beats");
            let t = self.project.add_track(&name, 0);
            t.labels = res.beats.iter().map(|&b| Label { s0: to_s(b), s1: to_s(b), text: "B".into() }).collect();
            added += t.labels.len();
            beats_track = Some(t.id);
        }
        if chords_track.is_some() || beats_track.is_some() {
            self.push(match (want_chords, want_beats) {
                (true, true) => "Analyzed chords and beats",
                (true, false) => "Analyzed chords",
                _ => "Found beats",
            });
        }
        Ok(json!({
            "key": key_name,
            "key_confidence": res.key_confidence,
            "tempo": (res.tempo * 10.0).round() / 10.0,
            "chords": res.chords.iter().filter(|c| c.chord.is_some()).count(),
            "beats": res.beats.len(),
            "labels": added,
            "chords_track": chords_track,
            "beats_track": beats_track,
        }))
    }

    /// Add a label at the selection to the first selected label track
    /// (creating a label track if there is none). Returns {track, index}.
    fn add_label(&mut self, a: &Value) -> R {
        let (s0, s1) = self.project.sel_samples();
        let text = a.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let tid = match self
            .project
            .tracks
            .iter()
            .find(|t| t.is_label() && t.selected)
            .or_else(|| self.project.tracks.iter().find(|t| t.is_label()))
        {
            Some(t) => t.id,
            None => {
                let name = self.project.unique_name("Labels");
                self.project.add_track(&name, 0).id
            }
        };
        let t = self.project.track_mut(tid).unwrap();
        let label = Label { s0, s1, text };
        t.labels.push(label.clone());
        t.sort();
        let idx = t.labels.iter().rposition(|l| *l == label).unwrap();
        self.push("Added label");
        Ok(json!({ "track": tid, "index": idx }))
    }

    /// Change a label's text and/or times. Returns its new {track, index}.
    fn set_label(&mut self, a: &Value) -> R {
        let (tid, idx) = (u(a, "track")?, u(a, "index")? as usize);
        let rate = self.project.rate as f64;
        let commit = b(a, "commit").unwrap_or(true);
        let t = self.project.track_mut(tid).ok_or("No such track")?;
        let l = t.labels.get_mut(idx).ok_or("No such label")?;
        let mut desc = "Moved label";
        if let Some(text) = a.get("text").and_then(|v| v.as_str()) {
            if text == l.text && f(a, "t0").is_none() && f(a, "t1").is_none() {
                return Ok(json!({ "track": tid, "index": idx }));
            }
            l.text = text.to_string();
            desc = "Edited label";
        }
        if let Some(v) = f(a, "t0") {
            l.s0 = (v.max(0.0) * rate).round() as i64;
        }
        if let Some(v) = f(a, "t1") {
            l.s1 = (v.max(0.0) * rate).round() as i64;
        }
        if l.s1 < l.s0 {
            std::mem::swap(&mut l.s0, &mut l.s1);
        }
        let moved = l.clone();
        t.sort();
        let idx = t.labels.iter().position(|x| *x == moved).unwrap();
        if commit {
            self.push(desc);
        } else {
            self.sync();
        }
        Ok(json!({ "track": tid, "index": idx }))
    }

    /// Move a clip to start at `start` seconds, optionally onto another track
    /// (`to_track`). Clips never overlap: within a track the clip stops at its
    /// neighbours; a move onto another track that would overlap is refused.
    /// With `commit: false` (live dragging) no undo state is recorded; the
    /// final call of a drag passes `commit: true`.
    fn move_clip(&mut self, a: &Value) -> R {
        let (tid, idx) = (u(a, "track")?, u(a, "index")? as usize);
        let to = a.get("to_track").and_then(|v| v.as_u64()).unwrap_or(tid);
        let commit = b(a, "commit").unwrap_or(true);
        let rate = self.project.rate as f64;
        let src = self.project.track(tid).ok_or("No such track")?;
        let clip = src.clips.get(idx).ok_or("No such clip")?.clone();
        let want = f(a, "start").map(|t| (t.max(0.0) * rate).round() as i64).unwrap_or(clip.start);
        let len = clip.len();
        let (mut rt, mut ri) = (tid, idx);
        if to == tid {
            let lo = if idx > 0 { src.clips[idx - 1].end() } else { 0 };
            let hi = src.clips.get(idx + 1).map(|c| c.start).unwrap_or(i64::MAX / 4) - len;
            if hi >= lo {
                self.project.track_mut(tid).unwrap().clips[idx].start = want.clamp(lo, hi);
            }
        } else {
            let dst = self.project.track(to).ok_or("No such track")?;
            let free = !dst.is_label() && dst.clips.iter().all(|c| c.end() <= want || c.start >= want + len);
            if free {
                let nch = dst.nchannels;
                self.project.track_mut(tid).unwrap().clips.remove(idx);
                let d = self.project.track_mut(to).unwrap();
                d.clips.push(Clip { start: want, ..clip.adapt(nch) });
                d.sort();
                ri = d.clips.iter().position(|c| c.start == want).unwrap();
                rt = to;
            }
        }
        if commit {
            self.push("Moved clip");
        } else {
            self.sync();
        }
        Ok(json!({ "track": rt, "index": ri }))
    }

    /// Export one WAV per label region of the first label track (point labels
    /// run to the next label or the end), named after the label text.
    fn export_multiple(&mut self, a: &Value) -> R {
        let dir = std::path::PathBuf::from(s(a, "dir")?);
        let opts = crate::export::Options::from_json(a, None)?;
        let p = &self.project;
        let lt = p.tracks.iter().find(|t| t.is_label() && !t.labels.is_empty()).ok_or("Add some labels first: each label becomes one exported file.")?;
        let mut src = p.clone();
        src.tracks.retain(|t| !t.is_label());
        let end = p.audio_end();
        let mut used = std::collections::HashSet::new();
        let mut written = vec![];
        for (i, l) in lt.labels.iter().enumerate() {
            let s0 = l.s0;
            let s1 = if l.s1 > l.s0 { l.s1 } else { lt.labels.get(i + 1).map(|n| n.s0).unwrap_or(end) };
            if s1 <= s0 {
                continue;
            }
            let mut base: String = l.text.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
            base = base.trim().to_string();
            if base.is_empty() {
                base = format!("untitled-{:02}", i + 1);
            }
            let mut name = base.clone();
            let mut k = 2;
            while !used.insert(name.clone()) {
                name = format!("{base}-{k}");
                k += 1;
            }
            let (rate, mut chans) = self.render_for_export(&src, s0, (s1 - s0) as usize, a);
            if b(a, "mask").unwrap_or(false) {
                let strength = f(a, "mask_strength").unwrap_or(1.0);
                io::mask_audio(&mut chans, rate, 20.0, 8.0, 2.0, strength);
            }
            let path = dir.join(format!("{name}.{}", opts.format.ext()));
            crate::export::write(&path, rate, &chans, &opts)?;
            written.push(path.to_string_lossy().to_string());
        }
        Ok(json!({ "files": written }))
    }

    fn set_track(&mut self, a: &Value) -> R {
        let id = u(a, "id")?;
        let t = self.project.track_mut(id).ok_or("No such track")?;
        let mut undoable = None;
        if let Some(n) = a.get("name").and_then(|v| v.as_str()) {
            t.name = n.to_string();
            undoable = Some("Renamed track");
        }
        if let Some(v) = f(a, "gain_db") {
            t.gain_db = v.clamp(-36.0, 36.0) as f32;
        }
        if let Some(v) = f(a, "pan") {
            t.pan = v.clamp(-1.0, 1.0) as f32;
        }
        if let Some(v) = b(a, "mute") {
            t.mute = v;
        }
        if let Some(v) = b(a, "solo") {
            t.solo = v;
        }
        if let Some(v) = a.get("view").and_then(|v| v.as_str()) {
            t.view = if v == "spectrogram" { TrackView::Spectrogram } else { TrackView::Waveform };
        }
        if let Some(d) = undoable {
            self.push(d);
        } else {
            self.amend();
        }
        Ok(Value::Null)
    }

    fn mix_and_render(&mut self) -> R {
        let mut src = self.project.clone();
        src.tracks.retain(|t| t.selected && !t.is_label());
        if src.tracks.is_empty() {
            return Ok(Value::Null);
        }
        src.tracks.iter_mut().for_each(|t| {
            t.mute = false;
            t.solo = false;
        });
        let start = src.tracks.iter().map(|t| t.start()).min().unwrap_or(0);
        let end = src.end_samples();
        let n = (end - start).max(0) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        mix(&src, start, n, &mut l, &mut r);
        let stereo = src.tracks.iter().any(|t| t.nchannels == 2 || t.pan != 0.0);
        let pos = self.project.tracks.iter().position(|t| t.selected && !t.is_label()).unwrap();
        self.project.tracks.retain(|t| !(t.selected && !t.is_label()));
        let id = self.project.next_id;
        self.project.next_id += 1;
        let mut t = Track::new(id, "Mix", if stereo { 2 } else { 1 });
        t.clips.push(Clip::new(start, if stereo { vec![l, r] } else { vec![l] }));
        t.selected = true;
        self.project.tracks.insert(pos.min(self.project.tracks.len()), t);
        self.push("Rendered all tracks into new track");
        Ok(Value::Null)
    }

    fn stop_record(&mut self) -> R {
        self.audio.stop_playback();
        let Some((rate, chans)) = self.audio.stop_recording() else { return Ok(Value::Null) };
        if chans.is_empty() || chans[0].is_empty() {
            return Ok(Value::Null);
        }
        if self.project.tracks.is_empty() {
            self.project.rate = rate;
        }
        let chans: Vec<Vec<f32>> = chans.iter().map(|c| dsp::resample_rate(c, rate, self.project.rate)).collect();
        let start = self.project.to_samples(self.rec_start);
        let name = self.project.unique_name("Recording");
        let nch = chans.len();
        self.project.tracks.iter_mut().for_each(|t| t.selected = false);
        let t = self.project.add_track(&name, nch);
        t.clips.push(Clip::new(start, chans));
        t.selected = true;
        let len = t.end() - start;
        self.project.sel0 = self.rec_start;
        self.project.sel1 = self.project.to_secs(start + len);
        self.push("Recorded audio");
        Ok(Value::Null)
    }

    // ----- drawing -------------------------------------------------------

    /// Fill per-pixel min/max/rms for one channel of a track. Columns with no
    /// audio get NaN. `spp` = seconds per pixel.
    pub fn waveform(&self, id: u64, ch: usize, t0: f64, spp: f64, out_min: &mut [f32], out_max: &mut [f32], out_rms: &mut [f32]) {
        out_min.fill(f32::NAN);
        out_max.fill(f32::NAN);
        out_rms.fill(f32::NAN);
        let Some(t) = self.project.track(id) else { return };
        let rate = self.project.rate as f64;
        let width = out_min.len();
        for c in &t.clips {
            let buf = &c.channels[ch.min(c.channels.len() - 1)];
            let (cs, ce) = (c.start as f64 / rate, c.end() as f64 / rate);
            let x0 = (((cs - t0) / spp).floor().max(0.0)) as usize;
            let x1 = (((ce - t0) / spp).ceil().max(0.0) as usize).min(width);
            for x in x0..x1 {
                let ta = t0 + x as f64 * spp;
                let fa = ta * rate - c.start as f64;
                let fb = fa + spp * rate;
                if fb <= 0.0 || fa >= buf.len() as f64 {
                    continue;
                }
                if spp * rate < 1.0 {
                    // Zoomed in past 1 sample per pixel: interpolate.
                    let p = fa.max(0.0);
                    let i = p as usize;
                    if i + 1 >= buf.len() {
                        let v = buf.data[buf.len() - 1];
                        (out_min[x], out_max[x], out_rms[x]) = (v, v, 0.0);
                        continue;
                    }
                    let v = buf.data[i] + (buf.data[i + 1] - buf.data[i]) * (p - i as f64) as f32;
                    (out_min[x], out_max[x], out_rms[x]) = (v, v, 0.0);
                } else {
                    let (mn, mx, sq, n) = buf.range_stats(fa.max(0.0) as usize, fb.ceil() as usize);
                    if n > 0 {
                        out_min[x] = if out_min[x].is_nan() { mn } else { out_min[x].min(mn) };
                        out_max[x] = if out_max[x].is_nan() { mx } else { out_max[x].max(mx) };
                        out_rms[x] = (sq / n as f32).sqrt();
                    }
                }
            }
        }
    }

    /// Spectrogram: `out` is height*width dB values, row-major, top row = highest freq.
    pub fn spectrogram(&self, id: u64, ch: usize, t0: f64, spp: f64, width: usize, height: usize, out: &mut [f32]) {
        use rustfft::{num_complex::Complex, FftPlanner};
        out.fill(-120.0);
        let Some(t) = self.project.track(id) else { return };
        let rate = self.project.rate as f64;
        let size = 1024usize;
        let fft = FftPlanner::<f32>::new().plan_fft_forward(size);
        let win = dsp::hann(size);
        let wsum: f32 = win.iter().sum();
        let mut buf = vec![Complex::new(0.0f32, 0.0); size];
        let (ts, te) = (t.start(), t.end());
        for x in 0..width {
            let center = ((t0 + (x as f64 + 0.5) * spp) * rate) as i64;
            if center < ts || center >= te {
                continue;
            }
            let a = center - size as i64 / 2;
            let data = t.render(a, a + size as i64);
            let d = &data[ch.min(data.len() - 1)];
            for i in 0..size {
                buf[i] = Complex::new(d[i] * win[i], 0.0);
            }
            fft.process(&mut buf);
            for y in 0..height {
                let frac = 1.0 - (y as f64 + 0.5) / height as f64;
                let bin = ((frac * (size / 2) as f64) as usize).min(size / 2);
                let mag = buf[bin].norm() * 2.0 / wsum;
                out[y * width + x] = 20.0 * mag.max(1e-7).log10();
            }
        }
    }

    pub fn poll(&mut self) {
        self.audio.reap();
    }

    pub fn recorded_secs(&self) -> f64 {
        self.audio.recorded_secs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_cut_paste_undo() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 1})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 1.0})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {"freq": 440.0}})).unwrap();
        assert!((e.project.duration() - 1.0).abs() < 1e-3);
        e.command("set_selection", &json!({"t0": 0.25, "t1": 0.5})).unwrap();
        e.command("cut", &json!({})).unwrap();
        assert!((e.project.duration() - 0.75).abs() < 1e-3);
        e.command("paste", &json!({})).unwrap();
        assert!((e.project.duration() - 1.0).abs() < 1e-3);
        e.command("undo", &json!({})).unwrap();
        e.command("undo", &json!({})).unwrap();
        assert!((e.project.duration() - 1.0).abs() < 1e-3);
        e.command("redo", &json!({})).unwrap();
        assert!((e.project.duration() - 0.75).abs() < 1e-3);
    }

    #[test]
    fn analyze_music_adds_label_tracks() {
        let mut e = Engine::new();
        assert!(e.command("analyze_music", &json!({})).is_err());
        e.command("add_track", &json!({"channels": 1})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 4.0})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {"freq": 261.63}})).unwrap();
        e.command("set_selection", &json!({"t0": 1.0, "t1": 3.0})).unwrap();
        let r = e.command("analyze_music", &json!({"chords": true, "beats": true})).unwrap();
        assert!(r["key"].is_string(), "{r}");
        let chords = e.project.tracks.iter().find(|t| t.name.starts_with("Chords")).expect("chords track");
        assert!(!chords.labels.is_empty());
        // Labels are placed relative to the project, inside the analysed range.
        let rate = e.project.rate as i64;
        assert!(chords.labels.iter().all(|l| l.s0 >= rate && l.s1 <= 3 * rate + 1), "{:?}", chords.labels);
        assert!(chords.labels.iter().all(|l| l.text.starts_with('C')), "{:?}", chords.labels);
        e.command("undo", &json!({})).unwrap();
        assert!(e.project.tracks.iter().all(|t| !t.is_label()));
    }

    #[test]
    fn every_effect_runs() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 2})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 0.5})).unwrap();
        e.command("effect", &json!({"id": "noise", "args": {}})).unwrap();
        for spec in effects::catalog().iter().filter(|s| s.category == "effect") {
            e.command("set_selection", &json!({"t0": 0.0, "t1": 0.4})).unwrap();
            e.command("effect", &json!({"id": spec.id, "args": {}})).unwrap_or_else(|err| panic!("{}: {err}", spec.id));
            for t in &e.project.tracks {
                for c in &t.clips {
                    for ch in &c.channels {
                        assert!(ch.data.iter().all(|v| v.is_finite()), "{} produced non-finite", spec.id);
                    }
                }
            }
        }
        e.query("spectrum", &json!({})).unwrap();
        e.query("measure", &json!({})).unwrap();
    }

    #[test]
    fn drawing_queries() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 1})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 1.0})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {"amplitude": 0.5}})).unwrap();
        let id = e.project.tracks[0].id;
        let (mut mn, mut mx, mut rm) = (vec![0.0; 200], vec![0.0; 200], vec![0.0; 200]);
        e.waveform(id, 0, 0.0, 0.01, &mut mn, &mut mx, &mut rm);
        assert!((mx[10] - 0.5).abs() < 0.01 && (mn[10] + 0.5).abs() < 0.01);
        assert!(mx[150].is_nan(), "no audio past 1s");
        let mut spec = vec![0.0; 100 * 64];
        e.spectrogram(id, 0, 0.0, 0.01, 100, 64, &mut spec);
        // 440 Hz energy sits near the bottom rows (row 0 = Nyquist).
        let col: Vec<f32> = (0..64).map(|y| spec[y * 100 + 50]).collect();
        let peak_row = col.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert!(peak_row > 55, "peak row {peak_row}");
    }

    #[test]
    fn labels_and_clip_moves() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 1})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 2.0})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {}})).unwrap();
        // Labels: one region, one point.
        e.command("set_selection", &json!({"t0": 0.0, "t1": 1.0})).unwrap();
        let r = e.command("add_label", &json!({"text": "intro"})).unwrap();
        let lt = r["track"].as_u64().unwrap();
        e.command("set_selection", &json!({"t0": 1.5, "t1": 1.5})).unwrap();
        e.command("add_label", &json!({"text": "outro"})).unwrap();
        assert_eq!(e.project.track(lt).unwrap().labels.len(), 2);
        // Cutting across both tracks shifts the later label left.
        e.command("select_all", &json!({})).unwrap();
        e.command("set_selection", &json!({"t0": 1.0, "t1": 1.25})).unwrap();
        e.command("cut", &json!({})).unwrap();
        let l = &e.project.track(lt).unwrap().labels[1];
        assert_eq!(l.s0, (1.25 * 44100.0) as i64);
        // Export Multiple writes one file per label.
        let dir = std::env::temp_dir().join("sonance_multi");
        let _ = std::fs::create_dir_all(&dir);
        let r = e.command("export_multiple", &json!({"dir": dir.to_str().unwrap()})).unwrap();
        assert_eq!(r["files"].as_array().unwrap().len(), 2);
        // Label file round trip.
        let lf = std::env::temp_dir().join("sonance_labels.txt");
        e.command("export_labels", &json!({"path": lf.to_str().unwrap()})).unwrap();
        e.command("import_labels", &json!({"path": lf.to_str().unwrap()})).unwrap();
        assert_eq!(e.project.tracks.last().unwrap().labels, e.project.track(lt).unwrap().labels);
        // Split the audio and move the second clip; it cannot overlap the first.
        let at = e.project.tracks[0].id;
        e.command("select_tracks", &json!({"ids": [at]})).unwrap();
        e.command("set_selection", &json!({"t0": 1.0, "t1": 1.0})).unwrap();
        e.command("split", &json!({})).unwrap();
        e.command("move_clip", &json!({"track": at, "index": 1, "start": 3.0})).unwrap();
        assert_eq!(e.project.tracks[0].clips[1].start, 3 * 44100);
        e.command("move_clip", &json!({"track": at, "index": 1, "start": 0.2})).unwrap();
        assert_eq!(e.project.tracks[0].clips[1].start, 44100, "stops at the neighbour");
        // Move it onto a new stereo track.
        let r = e.command("add_track", &json!({"channels": 2})).unwrap();
        let st = r["id"].as_u64().unwrap();
        let r = e.command("move_clip", &json!({"track": at, "index": 1, "to_track": st, "start": 5.0})).unwrap();
        assert_eq!(r["track"].as_u64().unwrap(), st);
        assert_eq!(e.project.track(st).unwrap().clips[0].channels.len(), 2);
        e.command("undo", &json!({})).unwrap();
        assert!(e.project.track(st).unwrap().clips.is_empty());
    }

    #[test]
    fn set_rate_keeps_duration() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 1})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 2.0})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {}})).unwrap();
        e.command("set_rate", &json!({"rate": 48000})).unwrap();
        assert_eq!(e.project.rate, 48000);
        let d = e.project.duration();
        assert!((d - 2.0).abs() < 1e-3, "duration {d}");
    }

    #[test]
    fn save_load_roundtrip() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 2})).unwrap();
        e.command("set_selection", &json!({"t0": 0.0, "t1": 0.2})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {}})).unwrap();
        let dir = std::env::temp_dir().join("sonance_test.sonance");
        e.command("save", &json!({"path": dir.to_str().unwrap()})).unwrap();
        let wav = std::env::temp_dir().join("sonance_test.wav");
        e.command("export", &json!({"path": wav.to_str().unwrap(), "bits": 24})).unwrap();
        let mut e2 = Engine::new();
        e2.command("open", &json!({"path": dir.to_str().unwrap()})).unwrap();
        assert_eq!(e2.project.tracks.len(), 1);
        assert_eq!(e2.project.end_samples(), e.project.end_samples());
        e2.command("import", &json!({"path": wav.to_str().unwrap()})).unwrap();
        assert_eq!(e2.project.tracks.len(), 2);
        assert_eq!(e2.project.tracks[1].end(), e.project.end_samples());
    }

    #[test]
    fn chord_sheet_from_analysis_track() {
        let mut e = Engine::new();
        assert!(e.command("chord_sheet", &json!({})).is_err());
        e.command("add_track", &json!({"channels": 0})).ok();
        let id = e.project.add_track("Chords (C major, 120 BPM)", 0).id;
        let r = e.project.rate as i64;
        let t = e.project.track_mut(id).unwrap();
        t.labels.push(Label { s0: 0, s1: 4 * r, text: "C".into() });
        t.labels.push(Label { s0: 4 * r, s1: 6 * r, text: "G".into() });
        let dir = std::env::temp_dir().join(format!("sonance-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sheet.txt");
        let v = e.command("chord_sheet", &json!({"path": path.to_str().unwrap(), "title": "Demo"})).unwrap();
        let text = v["text"].as_str().unwrap();
        assert!(text.starts_with("Demo\nKey: C major"), "{text}");
        assert!(text.contains("| C      | %      | G      |"), "{text}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn audio_settings_round_trip_and_default_rate() {
        let mut e = Engine::new();
        e.command("audio_settings", &json!({"output": "Nope", "buffer": 256, "record_channels": 1, "latency_ms": 12.5, "overdub": false, "default_rate": 48000})).unwrap();
        let q = e.query("audio_settings", &json!({})).unwrap();
        assert_eq!(q["output"], "Nope");
        assert_eq!(q["buffer"], 256);
        assert_eq!(q["overdub"], false);
        assert_eq!(e.project.rate, 48000, "an empty new project follows the default rate");
        e.command("audio_settings", &json!({"output": ""})).unwrap();
        assert!(e.query("audio_settings", &json!({})).unwrap()["output"].is_null());
        e.command("new", &json!({})).unwrap();
        assert_eq!(e.project.rate, 48000);
        assert!(e.query("audio_devices", &json!({})).unwrap()["outputs"].is_array());
    }

    #[test]
    fn export_range_trim_channels_rate_and_formats() {
        let mut e = Engine::new();
        e.command("add_track", &json!({"channels": 1})).unwrap();
        e.command("set_selection", &json!({"t0": 1.0, "t1": 3.0})).unwrap();
        e.command("effect", &json!({"id": "tone", "args": {"freq": 440.0}})).unwrap();
        let dir = std::env::temp_dir().join(format!("sonance-exp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = |n: &str| dir.join(n).to_str().unwrap().to_string();
        let secs = |v: &Value| v["seconds"].as_f64().unwrap();

        let r = e.command("export", &json!({"path": p("a.wav")})).unwrap();
        assert!((secs(&r) - 3.0).abs() < 1e-3 && r["channels"] == 1, "{r}");
        let r = e.command("export", &json!({"path": p("b.flac"), "trim": true, "channels": 2, "rate": 22050})).unwrap();
        assert!((secs(&r) - 2.0).abs() < 1e-3 && r["channels"] == 2 && r["rate"] == 22050, "{r}");
        let d = io::import_audio(Path::new(&p("b.flac"))).unwrap();
        assert_eq!((d.rate, d.channels.len()), (22050, 2));
        e.command("set_selection", &json!({"t0": 1.5, "t1": 2.0})).unwrap();
        let r = e.command("export", &json!({"path": p("c.mp3"), "range": "selection", "mp3": "v4"})).unwrap();
        assert!((secs(&r) - 0.5).abs() < 1e-3, "{r}");
        assert!(io::import_audio(Path::new(&p("c.mp3"))).is_ok());
        assert!(e.command("export", &json!({"path": p("d.ogg"), "format": "aiff", "bits": 32})).is_err());
        let f = e.query("export_formats", &json!({})).unwrap();
        assert_eq!(f[3]["id"], "mp3");
        std::fs::remove_dir_all(&dir).ok();
    }
}
