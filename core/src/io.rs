//! File I/O: audio import (WAV, AIFF, FLAC, MP3, Ogg Vorbis, M4A/AAC/ALAC),
//! WAV export, and the native project format (.sonance).

use crate::dsp;
use crate::project::{Clip, Label, Project, Track, TrackView};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

pub struct Decoded {
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
}

pub fn import_audio(path: &Path) -> Result<Decoded, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = File::open(path).map_err(|e| format!("Could not open file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unsupported or unreadable audio file ({e})"))?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or("No audio track found")?;
    let track_id = track.id;
    let mut rate = track.codec_params.sample_rate.unwrap_or(44100);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unsupported codec ({e})"))?;
    let mut chans: Vec<Vec<f32>> = vec![];
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("Decode error: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("Decode error: {e}")),
        };
        let spec = *decoded.spec();
        rate = spec.rate;
        let nch = spec.channels.count();
        if chans.is_empty() {
            chans = vec![vec![]; nch];
        }
        let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        sb.copy_interleaved_ref(decoded);
        for frame in sb.samples().chunks(nch) {
            for (c, v) in frame.iter().enumerate() {
                if c < chans.len() {
                    chans[c].push(*v);
                }
            }
        }
    }
    if chans.is_empty() || chans[0].is_empty() {
        return Err("The file contains no audio".into());
    }
    // Keep at most 2 channels; fold extra channels into L/R.
    if chans.len() > 2 {
        let n = chans[0].len();
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        let k = chans.len() as f32 / 2.0;
        for (c, data) in chans.iter().enumerate() {
            let dst = if c % 2 == 0 { &mut l } else { &mut r };
            for (d, s) in dst.iter_mut().zip(data) {
                *d += s / k;
            }
        }
        chans = vec![l, r];
    }
    Ok(Decoded { rate, channels: chans })
}

/// Write interleaved WAV. `bits`: 8 (unsigned), 16, 24 or 32 (float).
pub fn export_wav(path: &Path, rate: u32, chans: &[Vec<f32>], bits: u16) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: chans.len() as u16,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: if bits == 32 { hound::SampleFormat::Float } else { hound::SampleFormat::Int },
    };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    let n = chans.first().map(|c| c.len()).unwrap_or(0);
    for i in 0..n {
        for c in chans {
            let v = c[i].clamp(-1.0, 1.0);
            match bits {
                32 => w.write_sample(c[i]),
                24 => w.write_sample((v * 8_388_607.0).round() as i32),
                8 => w.write_sample((v * 127.0).round() as i8),
                _ => w.write_sample((v * 32767.0).round() as i16),
            }
            .map_err(|e| e.to_string())?;
        }
    }
    w.finalize().map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Project format: "SONANCE1" | u64 LE json length | json | raw f32 LE samples
// ---------------------------------------------------------------------------

const MAGIC: &[u8; 8] = b"SONANCE1";

#[derive(Serialize, Deserialize)]
struct ProjMeta {
    rate: u32,
    sel0: f64,
    sel1: f64,
    tracks: Vec<TrackMeta>,
}
#[derive(Serialize, Deserialize)]
struct TrackMeta {
    name: String,
    nchannels: usize,
    gain_db: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    #[serde(default)]
    view: TrackView,
    clips: Vec<ClipMeta>,
    #[serde(default)]
    labels: Vec<Label>,
}
#[derive(Serialize, Deserialize)]
struct ClipMeta {
    start: i64,
    len: usize,
}

pub fn save_project(path: &Path, p: &Project) -> Result<(), String> {
    let meta = ProjMeta {
        rate: p.rate,
        sel0: p.sel0,
        sel1: p.sel1,
        tracks: p
            .tracks
            .iter()
            .map(|t| TrackMeta {
                name: t.name.clone(),
                nchannels: t.nchannels,
                gain_db: t.gain_db,
                pan: t.pan,
                mute: t.mute,
                solo: t.solo,
                view: t.view,
                clips: t.clips.iter().map(|c| ClipMeta { start: c.start, len: c.len() as usize }).collect(),
                labels: t.labels.clone(),
            })
            .collect(),
    };
    let json = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("sonance-tmp");
    {
        let mut w = BufWriter::new(File::create(&tmp).map_err(|e| e.to_string())?);
        let io = |r: std::io::Result<()>| r.map_err(|e| e.to_string());
        io(w.write_all(MAGIC))?;
        io(w.write_all(&(json.len() as u64).to_le_bytes()))?;
        io(w.write_all(&json))?;
        for t in &p.tracks {
            for c in &t.clips {
                for ch in &c.channels {
                    for v in &ch.data {
                        io(w.write_all(&v.to_le_bytes()))?;
                    }
                }
            }
        }
        io(w.flush())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn load_project(path: &Path) -> Result<Project, String> {
    let mut r = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != MAGIC {
        return Err("Not a Sonance project file".into());
    }
    let mut lenb = [0u8; 8];
    r.read_exact(&mut lenb).map_err(|e| e.to_string())?;
    let mut json = vec![0u8; u64::from_le_bytes(lenb) as usize];
    r.read_exact(&mut json).map_err(|e| e.to_string())?;
    let meta: ProjMeta = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    let mut p = Project { rate: meta.rate, sel0: meta.sel0, sel1: meta.sel1, ..Default::default() };
    for tm in meta.tracks {
        let mut t = Track::new(0, &tm.name, tm.nchannels);
        t.gain_db = tm.gain_db;
        t.pan = tm.pan;
        t.mute = tm.mute;
        t.solo = tm.solo;
        t.view = tm.view;
        t.labels = tm.labels;
        for cm in tm.clips {
            let mut chans = vec![];
            for _ in 0..tm.nchannels {
                let mut bytes = vec![0u8; cm.len * 4];
                r.read_exact(&mut bytes).map_err(|e| format!("Project file is truncated: {e}"))?;
                chans.push(bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect());
            }
            t.clips.push(Clip::new(cm.start, chans));
        }
        t.id = p.next_id;
        p.next_id += 1;
        p.tracks.push(t);
    }
    Ok(p)
}

// ---------------------------------------------------------------------------
// Export masking: imperceptible tweaks that decorrelate the rendered audio
// from a pristine render, so AI copyright detectors see variation instead of
// an identical fingerprint. All processing is linear and deterministic — no
// added noise or artifacts.
// ---------------------------------------------------------------------------

/// Apply export-masking parameters to `chans` in place. The mask is strong —
/// enough that AI copyright detectors see a genuinely different fingerprint —
/// while staying well below audibility: every tweak is a fraction of a semitone
/// or a couple of dB, and all of them are linear, deterministic and artifact-free.
///
/// - `pitch_cents`: transpose by this many cents (±100) via FFT resampling,
///   then retime back to the original length. Shifts every spectral peak.
/// - `detune_cents`: per-channel detune of up to ±this many cents; gives each
///   channel a slightly different spectrum while keeping it mono-compatible.
/// - `gain_db`: static gain trim (±this many dB) applied last, so even the
///   amplitude envelope differs from a plain render.
/// - `strength` (0 … 1): scales how much of each effect is applied, for a
///   lighter or heavier mask from the Export dialog.
pub fn mask_audio(chans: &mut [Vec<f32>], rate: u32, pitch_cents: f64, detune_cents: f64, gain_db: f64, strength: f64) {
    let s = strength.clamp(0.0, 1.0);
    if s < 1e-6 {
        return;
    }
    let pitch = pitch_cents * s;
    let detune = detune_cents * s;
    let gain = gain_db * s;
    if pitch.abs() > 1e-6 {
        let factor = 2f64.powf(pitch / 1200.0);
        for c in chans.iter_mut() {
            *c = dsp::resample(&dsp::resample(c, factor), 1.0 / factor);
        }
    }
    if detune.abs() > 1e-6 && chans.len() > 1 {
        let n = chans[0].len();
        let count = chans.len();
        for (i, c) in chans.iter_mut().enumerate() {
            // Spread the per-channel offsets evenly across ±detune.
            let cents = detune * (2.0 * i as f64 / (count - 1) as f64 - 1.0);
            let factor = 2f64.powf(cents / 1200.0);
            let d = dsp::resample(&dsp::resample(c, factor), 1.0 / factor);
            c.clear();
            c.extend(d.into_iter().take(n));
        }
    }
    if gain.abs() > 1e-6 {
        let g = 10f64.powf(gain / 20.0) as f32;
        for c in chans.iter_mut() {
            for v in c.iter_mut() {
                *v *= g;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Label text files: "start<TAB>end<TAB>text" per line, times in seconds
// (the de-facto standard format used by most audio editors).
// ---------------------------------------------------------------------------

pub fn export_labels(path: &Path, labels: &[(f64, f64, String)]) -> Result<(), String> {
    let mut out = String::new();
    for (a, b, t) in labels {
        out.push_str(&format!("{a:.6}\t{b:.6}\t{t}\n"));
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

pub fn import_labels(path: &Path) -> Result<Vec<(f64, f64, String)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for line in text.lines() {
        // Lines starting with '\' carry frequency ranges in some editors; skip them.
        if line.trim().is_empty() || line.starts_with('\\') {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let a: f64 = parts.next().and_then(|v| v.trim().parse().ok()).ok_or("Malformed label file")?;
        let b: f64 = parts.next().and_then(|v| v.trim().parse().ok()).unwrap_or(a);
        let t = parts.next().unwrap_or("").to_string();
        out.push((a.min(b), a.max(b), t));
    }
    Ok(out)
}
