//! Project model: tracks made of clips placed on a sample timeline, plus all
//! the structural edit operations (delete, insert, split, trim, ...).
//! All positions in this module are in project samples.

use crate::buffer::SampleBuf;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Clip {
    pub start: i64,
    pub channels: Vec<Arc<SampleBuf>>,
}

impl Clip {
    pub fn new(start: i64, data: Vec<Vec<f32>>) -> Clip {
        Clip { start, channels: data.into_iter().map(SampleBuf::new).collect() }
    }
    pub fn len(&self) -> i64 {
        self.channels.first().map(|c| c.len() as i64).unwrap_or(0)
    }
    pub fn end(&self) -> i64 {
        self.start + self.len()
    }
    /// The part of this clip inside `[a, b)` as a new clip (keeps absolute position).
    pub fn slice(&self, a: i64, b: i64) -> Option<Clip> {
        let s = a.max(self.start);
        let e = b.min(self.end());
        if e <= s {
            return None;
        }
        if s == self.start && e == self.end() {
            return Some(self.clone());
        }
        let (ra, rb) = ((s - self.start) as usize, (e - self.start) as usize);
        Some(Clip::new(s, self.channels.iter().map(|c| c.data[ra..rb].to_vec()).collect()))
    }
    pub fn concat(parts: &[&Clip]) -> Clip {
        let nch = parts[0].channels.len();
        let data = (0..nch)
            .map(|ch| {
                let mut v = Vec::with_capacity(parts.iter().map(|p| p.len() as usize).sum());
                for p in parts {
                    v.extend_from_slice(&p.channels[ch].data);
                }
                v
            })
            .collect();
        Clip::new(parts[0].start, data)
    }
    pub fn shifted(mut self, by: i64) -> Clip {
        self.start += by;
        self
    }
    /// Convert to a different channel count (mono<->stereo).
    pub fn adapt(&self, nch: usize) -> Clip {
        let have = self.channels.len();
        if have == nch {
            return self.clone();
        }
        let chans = if nch < have {
            let n = self.len() as usize;
            let mixed: Vec<f32> = (0..n)
                .map(|i| self.channels.iter().map(|c| c.data[i]).sum::<f32>() / have as f32)
                .collect();
            vec![SampleBuf::new(mixed); nch]
        } else {
            (0..nch).map(|i| self.channels[i.min(have - 1)].clone()).collect()
        };
        Clip { start: self.start, channels: chans }
    }
}

/// A text label on a label track: a point (s0 == s1) or a region, in samples.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub s0: i64,
    pub s1: i64,
    pub text: String,
}

/// Material copied out of one track: clips (or labels) positioned relative
/// to 0, plus the overall length of the copied region (which may include gaps).
/// `nchannels == 0` means it came from a label track.
#[derive(Clone, Debug)]
pub struct ClipSet {
    pub len: i64,
    pub nchannels: usize,
    pub clips: Vec<Clip>,
    pub labels: Vec<Label>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TrackView {
    #[default]
    Waveform,
    Spectrogram,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub id: u64,
    pub name: String,
    /// 1 = mono, 2 = stereo, 0 = label track.
    pub nchannels: usize,
    pub clips: Vec<Clip>,
    pub labels: Vec<Label>,
    pub gain_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub selected: bool,
    pub view: TrackView,
}

impl Track {
    pub fn new(id: u64, name: &str, nchannels: usize) -> Track {
        Track {
            id,
            name: name.to_string(),
            nchannels,
            clips: vec![],
            labels: vec![],
            gain_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            selected: false,
            view: TrackView::Waveform,
        }
    }

    pub fn is_label(&self) -> bool {
        self.nchannels == 0
    }

    pub fn start(&self) -> i64 {
        self.clips.iter().map(|c| c.start).min().unwrap_or(0)
    }
    pub fn end(&self) -> i64 {
        self.clips.iter().map(|c| c.end()).max().unwrap_or(0)
    }

    pub fn sort(&mut self) {
        self.clips.retain(|c| c.len() > 0);
        self.clips.sort_by_key(|c| c.start);
        self.labels.sort_by_key(|l| (l.s0, l.s1));
    }

    /// End of the last label (label tracks have no clips).
    pub fn labels_end(&self) -> i64 {
        self.labels.iter().map(|l| l.s1).max().unwrap_or(0)
    }

    /// Remove `[a, b)` and close the gap (later audio shifts left).
    pub fn delete(&mut self, a: i64, b: i64) {
        if b <= a {
            return;
        }
        let d = b - a;
        let mut out = Vec::with_capacity(self.clips.len());
        for c in self.clips.drain(..) {
            if c.end() <= a {
                out.push(c);
            } else if c.start >= b {
                out.push(c.shifted(-d));
            } else {
                let pre = c.slice(c.start, a);
                let post = c.slice(b, c.end()).map(|p| p.shifted(-d));
                match (pre, post) {
                    (Some(p), Some(q)) => out.push(Clip::concat(&[&p, &q])),
                    (Some(p), None) => out.push(p),
                    (None, Some(q)) => out.push(q),
                    _ => {}
                }
            }
        }
        self.clips = out;
        let mut labels = vec![];
        for mut l in self.labels.drain(..) {
            let point = l.s0 == l.s1;
            if l.s1 <= a && !(point && l.s0 > a) {
                labels.push(l);
            } else if l.s0 >= b {
                l.s0 -= d;
                l.s1 -= d;
                labels.push(l);
            } else if l.s0 >= a && l.s1 <= b && !(point && l.s0 == a) {
                // wholly inside the deleted region: removed
            } else {
                l.s0 = if l.s0 < a { l.s0 } else { a };
                l.s1 = if l.s1 > b { l.s1 - d } else { a.max(l.s0) };
                labels.push(l);
            }
        }
        self.labels = labels;
        self.sort();
    }

    /// Remove `[a, b)` leaving a gap (no shifting). "Split Delete".
    pub fn split_delete(&mut self, a: i64, b: i64) {
        let mut out = vec![];
        for c in self.clips.drain(..) {
            if c.end() <= a || c.start >= b {
                out.push(c);
            } else {
                out.extend(c.slice(c.start, a));
                out.extend(c.slice(b, c.end()));
            }
        }
        self.clips = out;
        self.labels.retain(|l| !(l.s0 >= a && l.s1 <= b && l.s1 > l.s0) && !(l.s0 == l.s1 && l.s0 > a && l.s0 < b));
        self.sort();
    }

    /// Keep only audio (and labels) inside `[a, b)`, in place.
    pub fn trim(&mut self, a: i64, b: i64) {
        self.clips = self.clips.iter().filter_map(|c| c.slice(a, b)).collect();
        self.labels = self.labels.iter().filter_map(|l| clamp_label(l, a, b)).collect();
        self.sort();
    }

    /// Split any clip that straddles `t` into two clips.
    pub fn split_at(&mut self, t: i64) {
        let mut out = vec![];
        for c in self.clips.drain(..) {
            if c.start < t && c.end() > t {
                out.extend(c.slice(c.start, t));
                out.extend(c.slice(t, c.end()));
            } else {
                out.push(c);
            }
        }
        self.clips = out;
        self.sort();
    }

    /// Join all clips overlapping `[a, b)` into one, filling gaps with silence.
    pub fn join(&mut self, a: i64, b: i64) {
        let (inside, mut rest): (Vec<Clip>, Vec<Clip>) =
            self.clips.drain(..).partition(|c| c.end() > a && c.start < b);
        if inside.len() > 1 {
            let s = inside[0].start;
            let e = inside.iter().map(|c| c.end()).max().unwrap();
            let mut data = vec![vec![0.0f32; (e - s) as usize]; self.nchannels];
            for c in &inside {
                for (ch, buf) in c.channels.iter().enumerate() {
                    let off = (c.start - s) as usize;
                    data[ch][off..off + buf.len()].copy_from_slice(&buf.data);
                }
            }
            rest.push(Clip::new(s, data));
        } else {
            rest.extend(inside);
        }
        self.clips = rest;
        self.sort();
    }

    pub fn copy(&self, a: i64, b: i64) -> ClipSet {
        ClipSet {
            len: (b - a).max(0),
            nchannels: self.nchannels,
            clips: self
                .clips
                .iter()
                .filter_map(|c| c.slice(a, b))
                .map(|c| c.shifted(-a))
                .collect(),
            labels: self
                .labels
                .iter()
                .filter_map(|l| clamp_label(l, a, b))
                .map(|mut l| {
                    l.s0 -= a;
                    l.s1 -= a;
                    l
                })
                .collect(),
        }
    }

    /// Insert a clip set at `at`, shifting later audio right. When pasting a
    /// single contiguous block into the middle of a clip, the result stays one clip.
    pub fn insert(&mut self, at: i64, set: &ClipSet) {
        let len = set.len;
        if len <= 0 {
            return;
        }
        for l in self.labels.iter_mut() {
            if l.s0 >= at && !(l.s0 == at && l.s1 == at && at > 0) {
                l.s0 += len;
                l.s1 += len;
            } else if l.s1 > at {
                l.s1 += len;
            }
        }
        if self.is_label() {
            self.labels.extend(set.labels.iter().map(|l| Label { s0: l.s0 + at, s1: l.s1 + at, text: l.text.clone() }));
            self.sort();
            return;
        }
        let incoming: Vec<Clip> =
            set.clips.iter().map(|c| c.adapt(self.nchannels).shifted(at)).collect();
        let contiguous = incoming.len() == 1 && incoming[0].len() == len;
        let mut out = vec![];
        let mut merged = false;
        for c in self.clips.drain(..) {
            if c.end() <= at {
                out.push(c);
            } else if c.start >= at {
                out.push(c.shifted(len));
            } else {
                let pre = c.slice(c.start, at).unwrap();
                let post = c.slice(at, c.end()).unwrap().shifted(len);
                if contiguous {
                    out.push(Clip::concat(&[&pre, &incoming[0], &post]));
                    merged = true;
                } else {
                    out.push(pre);
                    out.push(post);
                }
            }
        }
        if !merged {
            out.extend(incoming);
        }
        self.clips = out;
        self.sort();
    }

    /// Apply an in-place sample processor to the part of every clip inside
    /// `[a, b)`. The callback gets (samples, channel, offset of slice from `a`).
    pub fn process<F: FnMut(&mut [f32], usize, i64)>(&mut self, a: i64, b: i64, mut f: F) {
        for c in self.clips.iter_mut() {
            let s = a.max(c.start);
            let e = b.min(c.end());
            if e <= s {
                continue;
            }
            let (ra, rb) = ((s - c.start) as usize, (e - c.start) as usize);
            for ch in 0..c.channels.len() {
                let mut data = c.channels[ch].data.clone();
                f(&mut data[ra..rb], ch, s - a);
                c.channels[ch] = SampleBuf::new(data);
            }
        }
    }

    /// Render `[a, b)` into contiguous per-channel buffers (gaps are silence).
    pub fn render(&self, a: i64, b: i64) -> Vec<Vec<f32>> {
        let n = (b - a).max(0) as usize;
        let mut out = vec![vec![0.0f32; n]; self.nchannels];
        for c in &self.clips {
            if let Some(s) = c.slice(a, b) {
                let off = (s.start - a) as usize;
                for (ch, buf) in s.channels.iter().enumerate() {
                    out[ch][off..off + buf.len()].copy_from_slice(&buf.data);
                }
            }
        }
        out
    }

    /// Replace `[a, b)` with new audio (possibly of different length).
    pub fn replace(&mut self, a: i64, b: i64, data: Vec<Vec<f32>>) {
        self.delete(a, b);
        let len = data.first().map(|d| d.len()).unwrap_or(0) as i64;
        let set = ClipSet { len, nchannels: data.len(), clips: vec![Clip::new(0, data)], labels: vec![] };
        self.insert(a, &set);
    }

    pub fn gain_lin(&self) -> f32 {
        10f32.powf(self.gain_db / 20.0)
    }

    pub fn peak(&self, a: i64, b: i64) -> f32 {
        let mut p = 0.0f32;
        for c in &self.clips {
            let s = a.max(c.start);
            let e = b.min(c.end());
            if e <= s {
                continue;
            }
            for ch in &c.channels {
                let (mn, mx, _, _) = ch.range_stats((s - c.start) as usize, (e - c.start) as usize);
                p = p.max(mn.abs()).max(mx.abs());
            }
        }
        p
    }
}

fn clamp_label(l: &Label, a: i64, b: i64) -> Option<Label> {
    let point = l.s0 == l.s1;
    if (point && (l.s0 < a || l.s0 > b)) || (!point && (l.s1 <= a || l.s0 >= b)) {
        return None;
    }
    Some(Label { s0: l.s0.max(a), s1: l.s1.min(b), text: l.text.clone() })
}

#[derive(Clone, Debug)]
pub struct Project {
    pub rate: u32,
    pub tracks: Vec<Track>,
    pub sel0: f64,
    pub sel1: f64,
    pub next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        Project { rate: 44100, tracks: vec![], sel0: 0.0, sel1: 0.0, next_id: 1 }
    }
}

impl Project {
    pub fn to_samples(&self, t: f64) -> i64 {
        (t * self.rate as f64).round() as i64
    }
    pub fn to_secs(&self, s: i64) -> f64 {
        s as f64 / self.rate as f64
    }
    pub fn sel_samples(&self) -> (i64, i64) {
        (self.to_samples(self.sel0), self.to_samples(self.sel1))
    }
    pub fn end_samples(&self) -> i64 {
        self.tracks.iter().map(|t| t.end().max(t.labels_end())).max().unwrap_or(0)
    }
    /// End of audio only (what playback and export use).
    pub fn audio_end(&self) -> i64 {
        self.tracks.iter().map(|t| t.end()).max().unwrap_or(0)
    }
    pub fn duration(&self) -> f64 {
        self.to_secs(self.end_samples())
    }
    pub fn add_track(&mut self, name: &str, nch: usize) -> &mut Track {
        let id = self.next_id;
        self.next_id += 1;
        self.tracks.push(Track::new(id, name, nch));
        self.tracks.last_mut().unwrap()
    }
    pub fn track_mut(&mut self, id: u64) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }
    pub fn track(&self, id: u64) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }
    pub fn selected_mut(&mut self) -> impl Iterator<Item = &mut Track> {
        self.tracks.iter_mut().filter(|t| t.selected)
    }
    pub fn has_selected(&self) -> bool {
        self.tracks.iter().any(|t| t.selected)
    }
    pub fn selected_audio_mut(&mut self) -> impl Iterator<Item = &mut Track> {
        self.tracks.iter_mut().filter(|t| t.selected && !t.is_label())
    }
    pub fn has_selected_audio(&self) -> bool {
        self.tracks.iter().any(|t| t.selected && !t.is_label())
    }
    pub fn unique_name(&self, base: &str) -> String {
        if !self.tracks.iter().any(|t| t.name == base) {
            return base.to_string();
        }
        (2..).map(|i| format!("{base} {i}")).find(|n| !self.tracks.iter().any(|t| &t.name == n)).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(n: usize) -> Vec<f32> {
        (0..n).map(|i| i as f32).collect()
    }
    fn flat(t: &Track) -> Vec<f32> {
        t.render(0, t.end()).remove(0)
    }

    #[test]
    fn delete_closes_gap() {
        let mut t = Track::new(1, "t", 1);
        t.clips.push(Clip::new(0, vec![ramp(10)]));
        t.delete(2, 5);
        assert_eq!(flat(&t), vec![0., 1., 5., 6., 7., 8., 9.]);
        assert_eq!(t.clips.len(), 1);
    }

    #[test]
    fn copy_insert_roundtrip() {
        let mut t = Track::new(1, "t", 1);
        t.clips.push(Clip::new(0, vec![ramp(6)]));
        let set = t.copy(1, 3);
        t.insert(4, &set);
        assert_eq!(flat(&t), vec![0., 1., 2., 3., 1., 2., 4., 5.]);
        assert_eq!(t.clips.len(), 1);
    }

    #[test]
    fn split_and_join() {
        let mut t = Track::new(1, "t", 2);
        t.clips.push(Clip::new(0, vec![ramp(8), ramp(8)]));
        t.split_at(3);
        assert_eq!(t.clips.len(), 2);
        t.split_delete(3, 5);
        assert_eq!(t.clips.len(), 2);
        t.join(0, 8);
        assert_eq!(t.clips.len(), 1);
        assert_eq!(flat(&t), vec![0., 1., 2., 0., 0., 5., 6., 7.]);
    }

    fn lab(s0: i64, s1: i64) -> Label {
        Label { s0, s1, text: String::new() }
    }

    #[test]
    fn labels_follow_edits() {
        let mut t = Track::new(1, "L", 0);
        t.labels = vec![lab(1, 1), lab(3, 4), lab(6, 9), lab(12, 12)];
        t.delete(2, 5); // removes [3,4], shifts later ones by 3
        assert_eq!(t.labels, vec![lab(1, 1), lab(3, 6), lab(9, 9)]);
        let set = t.copy(0, 4);
        assert_eq!(set.labels, vec![lab(1, 1), lab(3, 4)]);
        t.insert(0, &set); // shifts everything by 4, adds copies
        assert_eq!(t.labels, vec![lab(1, 1), lab(3, 4), lab(5, 5), lab(7, 10), lab(13, 13)]);
        t.trim(4, 8);
        assert_eq!(t.labels, vec![lab(5, 5), lab(7, 8)]);
    }

    #[test]
    fn trim_keeps_position() {
        let mut t = Track::new(1, "t", 1);
        t.clips.push(Clip::new(10, vec![ramp(10)]));
        t.trim(12, 15);
        assert_eq!(t.start(), 12);
        assert_eq!(t.end(), 15);
    }
}
