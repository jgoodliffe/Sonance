//! Music analysis: tempo and beats, musical key, and chords.
//!
//! Everything works on a mono signal. It is first reduced to about 11 kHz,
//! which keeps all the pitch information chords need and makes the FFTs cheap.
//!
//! - **Tempo and beats**: a spectral-flux onset envelope, its autocorrelation
//!   (weighted towards common tempos) for the beat period, then dynamic
//!   programming (Ellis 2007) to place beats on strong onsets at that period.
//! - **Chroma**: energy per pitch class (C, C#, … B) from the strongest spectral peaks.
//! - **Key**: total chroma correlated with the Krumhansl–Kessler key profiles.
//! - **Chords**: per-beat chroma matched against major, minor, dominant 7th and
//!   minor 7th templates, smoothed with a Viterbi pass that penalises changes.

use rustfft::{num_complex::Complex, FftPlanner};

const TARGET_RATE: f64 = 11025.0;

const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

/// Krumhansl–Kessler probe-tone profiles, starting on the tonic.
const MAJOR_PROFILE: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR_PROFILE: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Major,
    Minor,
    Dom7,
    Min7,
}

impl Quality {
    const ALL: [Quality; 4] = [Quality::Major, Quality::Minor, Quality::Dom7, Quality::Min7];
    fn intervals(self) -> &'static [usize] {
        match self {
            Quality::Major => &[0, 4, 7],
            Quality::Minor => &[0, 3, 7],
            Quality::Dom7 => &[0, 4, 7, 10],
            Quality::Min7 => &[0, 3, 7, 10],
        }
    }
    fn suffix(self) -> &'static str {
        match self {
            Quality::Major => "",
            Quality::Minor => "m",
            Quality::Dom7 => "7",
            Quality::Min7 => "m7",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub root: usize,
    pub quality: Quality,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub tonic: usize,
    pub minor: bool,
}

impl Key {
    /// Keys conventionally written with flats.
    fn uses_flats(self) -> bool {
        if self.minor {
            matches!(self.tonic, 2 | 7 | 0 | 5 | 10 | 3) // D G C F Bb Eb minor
        } else {
            matches!(self.tonic, 5 | 10 | 3 | 8 | 1 | 6) // F Bb Eb Ab Db Gb major
        }
    }
    pub fn note_name(self, pc: usize) -> &'static str {
        if self.uses_flats() { FLATS[pc % 12] } else { SHARPS[pc % 12] }
    }
    pub fn name(self) -> String {
        format!("{} {}", self.note_name(self.tonic), if self.minor { "minor" } else { "major" })
    }
    pub fn chord_name(self, c: Chord) -> String {
        format!("{}{}", self.note_name(c.root), c.quality.suffix())
    }
}

/// A run of one chord, in seconds from the start of the analysed audio.
/// `chord` is `None` where the audio is silent or has no clear harmony.
#[derive(Clone, Debug, PartialEq)]
pub struct ChordSpan {
    pub t0: f64,
    pub t1: f64,
    pub chord: Option<Chord>,
}

#[derive(Clone, Debug)]
pub struct Analysis {
    /// Beats per minute, or 0 when no steady pulse was found.
    pub tempo: f64,
    pub beats: Vec<f64>,
    pub key: Option<Key>,
    /// How clearly the key stands out, 0–1.
    pub key_confidence: f64,
    pub chords: Vec<ChordSpan>,
}

/// Analyse `x` (mono, at `rate` Hz).
pub fn analyze(x: &[f32], rate: u32) -> Analysis {
    let (y, sr) = decimate(x, rate as f64);
    let empty = Analysis { tempo: 0.0, beats: vec![], key: None, key_confidence: 0.0, chords: vec![] };
    if y.len() < (sr * 1.0) as usize {
        return empty;
    }
    let duration = y.len() as f64 / sr;

    // Tempo and beats.
    let hop_o = 128usize;
    let onset = onset_envelope(&y, 1024, hop_o);
    let fps = sr / hop_o as f64;
    let (tempo, period) = estimate_tempo(&onset, fps);
    let beats: Vec<f64> = if period > 0.0 { track_beats(&onset, period).into_iter().map(|i| i as f64 / fps).collect() } else { vec![] };

    // Chroma frames.
    let (n_fft, hop_c) = (4096usize, 1024usize);
    let frames = chroma_frames(&y, sr, n_fft, hop_c);
    let frame_t = |i: usize| (i * hop_c + n_fft / 2) as f64 / sr;

    // Key from all the chroma, weighted by loudness.
    let mut total = [0.0f64; 12];
    for f in &frames {
        for k in 0..12 {
            total[k] += f.chroma[k] * f.energy;
        }
    }
    let (key, key_confidence) = estimate_key(&total);

    // Segments: between beats if we have a steady beat, otherwise ~0.5 s blocks.
    let mut bounds: Vec<f64> = vec![0.0];
    if beats.len() >= 4 {
        bounds.extend(beats.iter().copied().filter(|&b| b > 0.05 && b < duration - 0.05));
    } else {
        let mut t = 0.5;
        while t < duration - 0.05 {
            bounds.push(t);
            t += 0.5;
        }
    }
    bounds.push(duration);

    let mut seg_chroma = vec![[0.0f64; 12]; bounds.len() - 1];
    let mut seg_energy = vec![0.0f64; bounds.len() - 1];
    let mut seg_count = vec![0usize; bounds.len() - 1];
    let mut s = 0usize;
    for (i, f) in frames.iter().enumerate() {
        let t = frame_t(i);
        while s + 1 < bounds.len() - 1 && t >= bounds[s + 1] {
            s += 1;
        }
        for k in 0..12 {
            seg_chroma[s][k] += f.chroma[k] * f.energy;
        }
        seg_energy[s] += f.energy;
        seg_count[s] += 1;
    }
    let max_energy = seg_energy.iter().zip(&seg_count).map(|(e, &c)| if c > 0 { e / c as f64 } else { 0.0 }).fold(0.0, f64::max);

    let templates = chord_templates();
    let n_states = templates.len() + 1; // last state = no chord
    let mut scores: Vec<Vec<f64>> = Vec::with_capacity(seg_chroma.len());
    for (si, c) in seg_chroma.iter().enumerate() {
        let mean_energy = if seg_count[si] > 0 { seg_energy[si] / seg_count[si] as f64 } else { 0.0 };
        let quiet = max_energy <= 0.0 || mean_energy < max_energy * 0.02;
        let v = normalize(c);
        // Plain triads are far more common than 7ths, so a 7th has to fit clearly better.
        let mut row: Vec<f64> = templates
            .iter()
            .map(|(ch, t)| if quiet { 0.0 } else { dot(&v, t) - if matches!(ch.quality, Quality::Dom7 | Quality::Min7) { 0.04 } else { 0.0 } })
            .collect();
        row.push(if quiet { 1.0 } else { 0.55 });
        // Gentle preference for chords that belong to the key.
        if let (Some(k), false) = (key, quiet) {
            for (j, (ch, _)) in templates.iter().enumerate() {
                if diatonic(k, *ch) {
                    row[j] += 0.03;
                }
            }
        }
        scores.push(row);
    }
    let path = viterbi(&scores, n_states, 0.12);

    let mut chords: Vec<ChordSpan> = vec![];
    for (si, &state) in path.iter().enumerate() {
        let chord = if state < templates.len() { Some(templates[state].0) } else { None };
        let (t0, t1) = (bounds[si], bounds[si + 1]);
        match chords.last_mut() {
            Some(last) if last.chord == chord => last.t1 = t1,
            _ => chords.push(ChordSpan { t0, t1, chord }),
        }
    }

    Analysis { tempo, beats, key, key_confidence, chords }
}

/// Reduce the rate to about 11 kHz by averaging blocks (which also low-passes).
fn decimate(x: &[f32], rate: f64) -> (Vec<f32>, f64) {
    let d = (rate / TARGET_RATE).round().max(1.0) as usize;
    if d == 1 {
        return (x.to_vec(), rate);
    }
    let y = x.chunks(d).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    (y, rate / d as f64)
}

fn stft_mags(y: &[f32], n_fft: usize, hop: usize) -> Vec<Vec<f32>> {
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n_fft);
    let win = crate::dsp::hann(n_fft);
    let mut buf = vec![Complex::new(0.0f32, 0.0); n_fft];
    let mut out = vec![];
    let mut pos = 0usize;
    while pos + n_fft / 2 < y.len() {
        for i in 0..n_fft {
            let v = y.get(pos + i).copied().unwrap_or(0.0);
            buf[i] = Complex::new(v * win[i], 0.0);
        }
        fft.process(&mut buf);
        out.push(buf[..n_fft / 2 + 1].iter().map(|c| c.norm()).collect());
        pos += hop;
    }
    out
}

/// Half-wave-rectified spectral flux of the log spectrum, mean-removed.
fn onset_envelope(y: &[f32], n_fft: usize, hop: usize) -> Vec<f64> {
    let mags = stft_mags(y, n_fft, hop);
    let mut env = vec![0.0f64; mags.len()];
    for i in 1..mags.len() {
        env[i] = mags[i]
            .iter()
            .zip(&mags[i - 1])
            .map(|(a, b)| ((1.0 + 1000.0 * *a as f64).ln() - (1.0 + 1000.0 * *b as f64).ln()).max(0.0))
            .sum();
    }
    // Remove the slowly-varying part so loud passages don't dominate.
    let w = 16usize;
    let smooth: Vec<f64> = (0..env.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(w), (i + w + 1).min(env.len()));
            env[a..b].iter().sum::<f64>() / (b - a) as f64
        })
        .collect();
    let mut out: Vec<f64> = env.iter().zip(&smooth).map(|(e, s)| (e - s).max(0.0)).collect();
    let sd = (out.iter().map(|v| v * v).sum::<f64>() / out.len().max(1) as f64).sqrt();
    if sd > 0.0 {
        out.iter_mut().for_each(|v| *v /= sd);
    }
    out
}

/// Returns (bpm, period in envelope frames). Searches 60–200 BPM, weighted
/// towards ~120 BPM so the answer isn't half or double the felt tempo.
fn estimate_tempo(env: &[f64], fps: f64) -> (f64, f64) {
    let min_lag = (fps * 60.0 / 200.0).floor() as usize;
    let max_lag = (fps * 60.0 / 60.0).ceil() as usize;
    if env.len() < max_lag * 3 {
        return (0.0, 0.0);
    }
    let ac = |lag: usize| -> f64 { env.iter().zip(&env[lag..]).map(|(a, b)| a * b).sum::<f64>() / (env.len() - lag) as f64 };
    let zero = ac(0);
    if zero <= 0.0 {
        return (0.0, 0.0);
    }
    let acs: Vec<f64> = (0..=max_lag + 1).map(ac).collect();
    let mut best = (0usize, f64::MIN);
    for lag in min_lag.max(1)..=max_lag {
        let bpm = 60.0 * fps / lag as f64;
        let w = (-0.5 * ((bpm / 120.0).log2() / 0.9).powi(2)).exp();
        // Include the beat's multiples: a real beat period lines up with them too.
        let mut v = acs[lag];
        if 2 * lag <= max_lag + 1 {
            v += 0.5 * acs[2 * lag];
        }
        let score = v * w;
        if score > best.1 {
            best = (lag, score);
        }
    }
    let lag = best.0;
    if acs[lag] / zero < 0.05 {
        return (0.0, 0.0);
    }
    // Parabolic interpolation for a sub-frame period.
    let (a, b, c) = (acs[lag - 1], acs[lag], acs[lag + 1]);
    let denom = a - 2.0 * b + c;
    let off = if denom.abs() > 1e-12 { (0.5 * (a - c) / denom).clamp(-0.5, 0.5) } else { 0.0 };
    let period = lag as f64 + off;
    (60.0 * fps / period, period)
}

/// Dynamic-programming beat tracker: beat times (frame indices) that sit on
/// strong onsets and are spaced close to `period`.
fn track_beats(env: &[f64], period: f64) -> Vec<usize> {
    let n = env.len();
    let tightness = 100.0;
    let mut score = vec![0.0f64; n];
    let mut back = vec![usize::MAX; n];
    let lo = (period * 0.5).round() as usize;
    let hi = (period * 2.0).round() as usize;
    for i in 0..n {
        let mut best = (0.0f64, usize::MAX);
        if i >= lo.max(1) {
            for j in i.saturating_sub(hi)..=i - lo.max(1) {
                let d = (i - j) as f64;
                let v = score[j] - tightness * (d / period).ln().powi(2);
                if best.1 == usize::MAX || v > best.0 {
                    best = (v, j);
                }
            }
        }
        score[i] = env[i] + if best.1 == usize::MAX { 0.0 } else { best.0.max(0.0) };
        back[i] = if best.0 > 0.0 { best.1 } else { usize::MAX };
    }
    // Start from the best-scoring frame in the last beat period.
    let tail = n.saturating_sub(period.round() as usize).min(n - 1);
    let mut i = (tail..n).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(n - 1);
    let mut beats = vec![i];
    while back[i] != usize::MAX {
        i = back[i];
        beats.push(i);
    }
    beats.reverse();
    beats
}

struct ChromaFrame {
    chroma: [f64; 12],
    energy: f64,
}

fn chroma_frames(y: &[f32], sr: f64, n_fft: usize, hop: usize) -> Vec<ChromaFrame> {
    let mags = stft_mags(y, n_fft, hop);
    let bin_hz = sr / n_fft as f64;
    // Bin → pitch class (C2 ≈ 65 Hz up to about C7 ≈ 2100 Hz), weighted by how
    // close the bin is to a semitone centre.
    let map: Vec<Option<(usize, f64)>> = (0..=n_fft / 2)
        .map(|k| {
            let f = k as f64 * bin_hz;
            if !(60.0..=2200.0).contains(&f) {
                return None;
            }
            let midi = 69.0 + 12.0 * (f / 440.0).log2();
            let pc = (midi.round() as i64).rem_euclid(12) as usize;
            let dist = (midi - midi.round()).abs();
            let w = (1.0 - 2.0 * dist).max(0.0) * if f < 100.0 { 0.6 } else { 1.0 };
            Some((pc, w))
        })
        .collect();
    mags.iter()
        .map(|m| {
            let mut chroma = [0.0f64; 12];
            let mut energy = 0.0;
            let peak = m.iter().enumerate().filter(|(k, _)| map[*k].is_some()).map(|(_, v)| *v as f64).fold(0.0, f64::max);
            for (k, v) in m.iter().enumerate() {
                if let Some((pc, w)) = map[k] {
                    let v = *v as f64;
                    energy += v * v;
                    // Ignore window leakage and noise well below the strongest partial;
                    // compress the rest so the bass doesn't drown the upper voices.
                    let rel = if peak > 0.0 { v / peak } else { 0.0 };
                    if rel > 0.06 {
                        chroma[pc] += w * rel.sqrt();
                    }
                }
            }
            let max = chroma.iter().cloned().fold(0.0, f64::max);
            if max > 0.0 {
                chroma.iter_mut().for_each(|c| *c /= max);
            }
            ChromaFrame { chroma, energy: energy.sqrt() }
        })
        .collect()
}

fn estimate_key(chroma: &[f64; 12]) -> (Option<Key>, f64) {
    if chroma.iter().all(|&c| c <= 0.0) {
        return (None, 0.0);
    }
    let mut scored: Vec<(Key, f64)> = vec![];
    for tonic in 0..12 {
        for minor in [false, true] {
            let p = if minor { &MINOR_PROFILE } else { &MAJOR_PROFILE };
            let rotated: Vec<f64> = (0..12).map(|i| p[(i + 12 - tonic) % 12]).collect();
            scored.push((Key { tonic, minor }, pearson(chroma, &rotated)));
        }
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (best, r1) = scored[0];
    let r2 = scored[1].1;
    let confidence = ((r1 - r2) * 4.0 + (r1 - 0.5).max(0.0)).clamp(0.0, 1.0);
    (Some(best), confidence)
}

fn chord_templates() -> Vec<(Chord, [f64; 12])> {
    let mut out = vec![];
    for quality in Quality::ALL {
        for root in 0..12 {
            let mut t = [0.0f64; 12];
            for (i, iv) in quality.intervals().iter().enumerate() {
                // Root and fifth weigh slightly more; the 7th slightly less.
                t[(root + iv) % 12] = match i {
                    0 => 1.0,
                    3 => 0.7,
                    _ => 0.9,
                };
            }
            out.push((Chord { root, quality }, normalize(&t)));
        }
    }
    out
}

fn diatonic(k: Key, c: Chord) -> bool {
    let scale: [usize; 7] = if k.minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
    c.quality.intervals().iter().all(|iv| scale.contains(&((c.root + iv + 12 - k.tonic) % 12)))
}

/// Most likely state sequence when each state change costs `switch`.
fn viterbi(scores: &[Vec<f64>], n: usize, switch: f64) -> Vec<usize> {
    if scores.is_empty() {
        return vec![];
    }
    let mut cost = scores[0].clone();
    let mut back: Vec<Vec<usize>> = vec![vec![0; n]];
    for row in &scores[1..] {
        let (bi, bv) = cost.iter().enumerate().fold((0, f64::MIN), |m, (i, &v)| if v > m.1 { (i, v) } else { m });
        let mut next = vec![0.0; n];
        let mut b = vec![0usize; n];
        for s in 0..n {
            let (src, v) = if cost[s] >= bv - switch { (s, cost[s]) } else { (bi, bv - switch) };
            next[s] = v + row[s];
            b[s] = src;
        }
        cost = next;
        back.push(b);
    }
    let mut s = cost.iter().enumerate().fold((0, f64::MIN), |m, (i, &v)| if v > m.1 { (i, v) } else { m }).0;
    let mut path = vec![s; scores.len()];
    for t in (1..scores.len()).rev() {
        s = back[t][s];
        path[t - 1] = s;
    }
    path
}

fn normalize(v: &[f64; 12]) -> [f64; 12] {
    let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n <= 0.0 {
        return [0.0; 12];
    }
    let mut o = *v;
    o.iter_mut().for_each(|x| *x /= n);
    o
}

fn dot(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
    let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
    if va <= 0.0 || vb <= 0.0 { 0.0 } else { cov / (va * vb).sqrt() }
}

// ---------------------------------------------------------------------------
// Chord sheet: a plain-text chart from chord labels.
// ---------------------------------------------------------------------------

/// Reads the key and tempo back out of a chord track name such as
/// "Chords (F# minor, 74 BPM)". Either may be missing.
pub fn parse_track_info(name: &str) -> (Option<String>, Option<f64>) {
    let inner = match (name.find('('), name.rfind(')')) {
        (Some(a), Some(b)) if b > a => &name[a + 1..b],
        _ => return (None, None),
    };
    let mut key = None;
    let mut tempo = None;
    for part in inner.split(',').map(str::trim) {
        if let Some(n) = part.strip_suffix("BPM").map(str::trim) {
            tempo = n.parse::<f64>().ok().filter(|t| *t > 0.0);
        } else if part.ends_with("major") || part.ends_with("minor") {
            key = Some(part.to_string());
        }
    }
    (key, tempo)
}

fn clock(t: f64) -> String {
    let t = t.max(0.0);
    format!("{}:{:04.1}", (t / 60.0).floor() as u64, t % 60.0)
}

/// Formats chord labels `(start, end, name)` in seconds as a chord sheet.
/// With a tempo, the chords are laid out in 4/4 bars from the first chord,
/// four bars to a line, with `%` for a bar that repeats the one before.
/// Without one, each chord is listed with its time.
pub fn chord_sheet(title: &str, key: Option<&str>, tempo: Option<f64>, chords: &[(f64, f64, String)]) -> String {
    let mut chords: Vec<(f64, f64, String)> = chords.iter().filter(|c| !c.2.trim().is_empty()).cloned().collect();
    chords.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = String::new();
    if !title.is_empty() {
        out.push_str(title);
        out.push('\n');
    }
    let mut info = vec![];
    if let Some(k) = key {
        info.push(format!("Key: {k}"));
    }
    if let Some(t) = tempo {
        info.push(format!("Tempo: {t:.0} BPM"));
        info.push("Time: 4/4".into());
    }
    if !info.is_empty() {
        out.push_str(&info.join("    "));
        out.push('\n');
    }
    out.push('\n');
    if chords.is_empty() {
        out.push_str("(no chords)\n");
        return out;
    }

    let Some(tempo) = tempo else {
        for (t0, _, name) in &chords {
            out.push_str(&format!("{:>7}  {}\n", clock(*t0), name.trim()));
        }
        return out;
    };

    // Which chord sounds at time t (the latest one started, if it hasn't ended).
    let at = |t: f64| -> Option<&str> {
        chords.iter().rev().find(|c| c.0 <= t + 1e-6).filter(|c| t < c.1.max(c.0) + 1e-6).map(|c| c.2.trim())
    };
    let beat = 60.0 / tempo;
    let start = chords[0].0;
    let end = chords.iter().map(|c| c.1.max(c.0)).fold(0.0, f64::max);
    let nbars = (((end - start) / (4.0 * beat)) - 0.05).ceil().max(1.0) as usize;

    let mut bars: Vec<String> = Vec::with_capacity(nbars);
    let mut prev = String::new();
    for bar in 0..nbars {
        let mut names: Vec<&str> = vec![];
        for b in 0..4 {
            let name = at(start + (bar * 4 + b) as f64 * beat + beat * 0.5).unwrap_or("N.C.");
            if names.last() != Some(&name) {
                names.push(name);
            }
        }
        let text = names.join(" ");
        bars.push(if text == prev && names.len() == 1 { "%".into() } else { text.clone() });
        prev = text;
    }
    while bars.len() > 1 && bars.last().is_some_and(|b| b == "N.C.") {
        bars.pop();
    }
    let width = bars.iter().map(|b| b.chars().count()).max().unwrap_or(1).max(6);
    for (line, row) in bars.chunks(4).enumerate() {
        out.push_str(&format!("{:>3} |", line * 4 + 1));
        for b in row {
            out.push_str(&format!(" {b:<width$} |"));
        }
        out.push('\n');
    }
    out.push_str(&format!("\nStarts at {}. Bar numbers on the left.\n", clock(start)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midi_hz(m: f64) -> f64 {
        440.0 * 2f64.powf((m - 69.0) / 12.0)
    }

    /// A piano-ish render: each beat re-strikes the chord's notes (plus a bass
    /// note an octave down) with a few harmonics and a decaying envelope.
    fn render(progression: &[(&[i32], usize)], bpm: f64, rate: u32) -> Vec<f32> {
        let beat = 60.0 / bpm;
        let total_beats: usize = progression.iter().map(|p| p.1).sum();
        let n = (total_beats as f64 * beat * rate as f64) as usize;
        let mut x = vec![0.0f32; n];
        let mut b = 0usize;
        for (notes, beats) in progression {
            for _ in 0..*beats {
                let start = (b as f64 * beat * rate as f64) as usize;
                let len = (beat * rate as f64) as usize;
                let mut voices: Vec<f64> = notes.iter().map(|&m| midi_hz(m as f64)).collect();
                voices.push(midi_hz((notes[0] - 12) as f64));
                for i in 0..len.min(n - start) {
                    let t = i as f64 / rate as f64;
                    let env = (-t * 3.0).exp() * (1.0 - (-t * 400.0).exp());
                    let mut v = 0.0;
                    for f in &voices {
                        for h in 1..=4 {
                            v += (2.0 * std::f64::consts::PI * f * h as f64 * t).sin() / (h * h) as f64;
                        }
                    }
                    x[start + i] += (0.08 * env * v) as f32;
                }
                b += 1;
            }
        }
        x
    }

    #[test]
    fn finds_chords_key_and_tempo() {
        // C – G – Am – F, one bar each at 120 BPM, twice.
        let c: &[i32] = &[60, 64, 67];
        let g: &[i32] = &[55, 59, 62];
        let am: &[i32] = &[57, 60, 64];
        let f: &[i32] = &[53, 57, 60];
        let prog = [(c, 4), (g, 4), (am, 4), (f, 4), (c, 4), (g, 4), (am, 4), (f, 4)];
        let x = render(&prog, 120.0, 44100);
        let a = analyze(&x, 44100);

        assert!((a.tempo - 120.0).abs() < 4.0, "tempo {}", a.tempo);
        let key = a.key.expect("key");
        assert_eq!(key.name(), "C major");

        let names: Vec<String> = a.chords.iter().filter(|s| s.t1 - s.t0 > 1.0).map(|s| s.chord.map(|c| key.chord_name(c)).unwrap_or("N".into())).collect();
        assert_eq!(names, ["C", "G", "Am", "F", "C", "G", "Am", "F"], "{:?}", a.chords);
        // Changes land within a beat of the true bar lines (every 2 s).
        for s in a.chords.iter().filter(|s| s.t1 - s.t0 > 1.0).skip(1) {
            let off = (s.t0 / 2.0 - (s.t0 / 2.0).round()).abs() * 2.0;
            assert!(off < 0.3, "chord change at {}", s.t0);
        }
    }

    #[test]
    fn minor_key_and_flats() {
        // Dm – Bb – C – A7 at 100 BPM: D minor, so Bb not A#.
        let dm: &[i32] = &[62, 65, 69];
        let bb: &[i32] = &[58, 62, 65];
        let c: &[i32] = &[60, 64, 67];
        let a7: &[i32] = &[57, 61, 64, 67];
        let prog = [(dm, 4), (bb, 4), (c, 4), (a7, 4), (dm, 4), (bb, 4), (c, 4), (dm, 4)];
        let x = render(&prog, 100.0, 48000);
        let a = analyze(&x, 48000);
        let key = a.key.expect("key");
        assert_eq!(key.name(), "D minor");
        let names: Vec<String> = a.chords.iter().filter(|s| s.t1 - s.t0 > 1.0).map(|s| s.chord.map(|c| key.chord_name(c)).unwrap_or("N".into())).collect();
        assert!(names.contains(&"Bb".to_string()), "{names:?}");
        assert!(names.contains(&"A7".to_string()) || names.contains(&"A".to_string()), "{names:?}");
        assert!((a.tempo - 100.0).abs() < 4.0, "tempo {}", a.tempo);
    }

    /// Adds a kick on every beat, a snare (noise) on 2 and 4 and closed hats
    /// (noise) on the off-beats, as loud as the chords.
    fn add_drums(x: &mut [f32], bpm: f64, rate: u32) {
        let beat = (60.0 / bpm * rate as f64) as usize;
        let mut rng = crate::dsp::Rng(7);
        let mut b = 0usize;
        while b * beat < x.len() {
            let s = b * beat;
            for i in 0..(rate as usize / 5).min(x.len() - s) {
                let t = i as f64 / rate as f64;
                let f = 50.0 + 100.0 * (-t * 30.0).exp();
                x[s + i] += (0.5 * (-t * 12.0).exp() * (2.0 * std::f64::consts::PI * f * t).sin()) as f32;
            }
            if b % 2 == 1 {
                for i in 0..(rate as usize / 6).min(x.len() - s) {
                    let t = i as f64 / rate as f64;
                    x[s + i] += 0.35 * (-t * 25.0).exp() as f32 * rng.next();
                }
            }
            let h = s + beat / 2;
            for i in 0..(rate as usize / 25).min(x.len().saturating_sub(h)) {
                let t = i as f64 / rate as f64;
                x[h + i] += 0.12 * (-t * 80.0).exp() as f32 * rng.next();
            }
            b += 1;
        }
    }

    #[test]
    fn survives_drums() {
        let c: &[i32] = &[60, 64, 67];
        let g: &[i32] = &[55, 59, 62];
        let am: &[i32] = &[57, 60, 64];
        let f: &[i32] = &[53, 57, 60];
        let prog = [(c, 4), (g, 4), (am, 4), (f, 4), (c, 4), (g, 4), (am, 4), (f, 4)];
        let mut x = render(&prog, 110.0, 44100);
        add_drums(&mut x, 110.0, 44100);
        let a = analyze(&x, 44100);
        assert!((a.tempo - 110.0).abs() < 4.0, "tempo {}", a.tempo);
        let key = a.key.expect("key");
        assert_eq!(key.name(), "C major");
        let names: Vec<String> = a.chords.iter().filter(|s| s.t1 - s.t0 > 1.0).map(|s| s.chord.map(|c| key.chord_name(c)).unwrap_or("N".into())).collect();
        assert_eq!(names, ["C", "G", "Am", "F", "C", "G", "Am", "F"], "{:?}", a.chords);
    }

    #[test]
    fn silence_and_short_input() {
        let a = analyze(&vec![0.0; 44100 * 3], 44100);
        assert!(a.chords.iter().all(|c| c.chord.is_none()));
        assert_eq!(a.tempo, 0.0);
        let a = analyze(&[0.1; 100], 44100);
        assert!(a.chords.is_empty());
    }

    #[test]
    fn chord_sheet_bars_and_repeats() {
        assert_eq!(parse_track_info("Chords (F# minor, 74 BPM)"), (Some("F# minor".into()), Some(74.0)));
        assert_eq!(parse_track_info("Chords (C major)"), (Some("C major".into()), None));
        assert_eq!(parse_track_info("Chords"), (None, None));
        // 120 BPM: a bar is 2 s. C for two bars, then G and Am sharing a bar, then F.
        let c = |a: f64, b: f64, n: &str| (a, b, n.to_string());
        let chords = vec![c(1.0, 5.0, "C"), c(5.0, 6.0, "G"), c(6.0, 7.0, "Am"), c(7.0, 9.0, "F")];
        let s = chord_sheet("Song", Some("C major"), Some(120.0), &chords);
        assert!(s.starts_with("Song\nKey: C major    Tempo: 120 BPM    Time: 4/4\n"), "{s}");
        let line = s.lines().find(|l| l.trim_start().starts_with("1 |")).unwrap();
        let cells: Vec<&str> = line.split('|').skip(1).map(str::trim).filter(|c| !c.is_empty()).collect();
        assert_eq!(cells, vec!["C", "%", "G Am", "F"], "{s}");
        assert!(s.contains("Starts at 0:01.0"), "{s}");
        // Without a tempo it lists times.
        let s = chord_sheet("", None, None, &chords);
        assert!(s.contains("0:05.0  G"), "{s}");
        assert!(chord_sheet("", None, Some(100.0), &[]).contains("(no chords)"));
    }
}
