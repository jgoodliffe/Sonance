//! Real-time playback and recording via cpal (CoreAudio on macOS, WASAPI on
//! Windows, ALSA/Pulse on Linux). The audio thread reads an `Arc<Project>`
//! snapshot, so edits on the UI thread never block or tear playback.

use crate::project::Project;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Shared {
    pub project: Mutex<Arc<Project>>,
    pos: AtomicU64,
    start: AtomicU64,
    end: AtomicU64,
    pub looping: AtomicBool,
    pub playing: AtomicBool,
    pub paused: AtomicBool,
    peaks: [AtomicU32; 2],
    in_peaks: [AtomicU32; 2],
    pub recording: AtomicBool,
    rec: Mutex<Vec<f32>>,
    rec_channels: AtomicU32,
    rec_rate: AtomicU32,
    /// Seconds into the project to stop at; f64 bits. Used by preview.
    _reserved: AtomicU64,
}

fn setf(a: &AtomicU64, v: f64) {
    a.store(v.to_bits(), Relaxed)
}
fn getf(a: &AtomicU64) -> f64 {
    f64::from_bits(a.load(Relaxed))
}
fn setp(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Relaxed)
}
fn getp(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}

/// Audio preferences (Preferences ▸ Audio in the front ends).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioPrefs {
    /// Device names; None = the system default.
    pub output: Option<String>,
    pub input: Option<String>,
    /// Frames per buffer; 0 = the device default.
    pub buffer: u32,
    /// 0 = as the device delivers (up to 2), 1 = mono, 2 = stereo.
    pub record_channels: u32,
    /// Milliseconds cut from the start of each recording, to line it up with
    /// the tracks heard while recording. Negative values shift it later.
    pub latency_ms: f64,
    /// Play the other tracks while recording.
    pub overdub: bool,
}

pub struct AudioIo {
    pub shared: Arc<Shared>,
    out: Option<cpal::Stream>,
    input: Option<cpal::Stream>,
    pub prefs: AudioPrefs,
}

impl Default for AudioIo {
    fn default() -> Self {
        AudioIo {
            shared: Arc::new(Shared::default()),
            out: None,
            input: None,
            prefs: AudioPrefs { overdub: true, ..Default::default() },
        }
    }
}

/// Names of the output and input devices, and the defaults.
pub fn devices() -> serde_json::Value {
    let host = cpal::default_host();
    fn names<I: Iterator<Item = cpal::Device>>(it: Result<I, cpal::DevicesError>) -> Vec<String> {
        let mut v: Vec<String> = it.map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
        v.dedup();
        v
    }
    serde_json::json!({
        "outputs": names(host.output_devices()),
        "inputs": names(host.input_devices()),
        "default_output": host.default_output_device().and_then(|d| d.name().ok()),
        "default_input": host.default_input_device().and_then(|d| d.name().ok()),
    })
}

/// The named device, or the default when it is unset or no longer connected.
fn pick(name: &Option<String>, output: bool) -> Option<cpal::Device> {
    let host = cpal::default_host();
    if let Some(n) = name {
        let found = if output { host.output_devices().ok() } else { host.input_devices().ok() }
            .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(n.as_str())));
        if found.is_some() {
            return found;
        }
    }
    if output { host.default_output_device() } else { host.default_input_device() }
}

/// The device's default config with the preferred buffer size, when the
/// device supports it.
fn with_buffer(cfg: &cpal::SupportedStreamConfig, frames: u32) -> cpal::StreamConfig {
    let mut c = cfg.config();
    if frames > 0 {
        let ok = match cfg.buffer_size() {
            cpal::SupportedBufferSize::Range { min, max } => (*min..=*max).contains(&frames),
            cpal::SupportedBufferSize::Unknown => true,
        };
        if ok {
            c.buffer_size = cpal::BufferSize::Fixed(frames);
        }
    }
    c
}

/// Mix all audible tracks of `p` for project samples `[start, start+n)`.
pub fn mix(p: &Project, start: i64, n: usize, l: &mut [f32], r: &mut [f32]) {
    l[..n].iter_mut().for_each(|x| *x = 0.0);
    r[..n].iter_mut().for_each(|x| *x = 0.0);
    let any_solo = p.tracks.iter().any(|t| t.solo);
    let end = start + n as i64;
    for t in &p.tracks {
        if t.mute || (any_solo && !t.solo) {
            continue;
        }
        let g = t.gain_lin();
        let lg = g * if t.pan > 0.0 { 1.0 - t.pan } else { 1.0 };
        let rg = g * if t.pan < 0.0 { 1.0 + t.pan } else { 1.0 };
        for c in &t.clips {
            let s = start.max(c.start);
            let e = end.min(c.end());
            if e <= s {
                continue;
            }
            let c0 = &c.channels[0].data;
            let c1 = &c.channels[c.channels.len() - 1].data;
            for i in s..e {
                let idx = (i - c.start) as usize;
                let o = (i - start) as usize;
                l[o] += c0[idx] * lg;
                r[o] += c1[idx] * rg;
            }
        }
    }
}

impl AudioIo {
    pub fn set_project(&self, p: Arc<Project>) {
        *self.shared.project.lock().unwrap() = p;
    }

    pub fn position(&self) -> f64 {
        let p = self.shared.project.lock().unwrap().rate as f64;
        getf(&self.shared.pos) / p
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Relaxed)
    }

    pub fn meters(&self) -> [f32; 4] {
        let s = &self.shared;
        [getp(&s.peaks[0]), getp(&s.peaks[1]), getp(&s.in_peaks[0]), getp(&s.in_peaks[1])]
    }

    /// Start playback of `[t0, t1)` seconds. `t1 <= t0` plays to project end.
    pub fn play(&mut self, t0: f64, t1: f64, looping: bool) -> Result<(), String> {
        self.stop_playback();
        let (rate, end_s) = {
            let p = self.shared.project.lock().unwrap();
            (p.rate as f64, p.audio_end() as f64)
        };
        let s = &self.shared;
        let start = (t0 * rate).max(0.0);
        let end = if t1 > t0 { t1 * rate } else { end_s };
        if end <= start && !s.recording.load(Relaxed) {
            return Ok(());
        }
        setf(&s.pos, start);
        setf(&s.start, start);
        setf(&s.end, if s.recording.load(Relaxed) { f64::MAX } else { end });
        s.looping.store(looping, Relaxed);
        s.paused.store(false, Relaxed);
        s.playing.store(true, Relaxed);

        let dev = pick(&self.prefs.output, true).ok_or("No audio output device")?;
        let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
        let sc = with_buffer(&cfg, self.prefs.buffer);
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => build_out::<f32>(&dev, &sc, s.clone()),
            cpal::SampleFormat::I16 => build_out::<i16>(&dev, &sc, s.clone()),
            cpal::SampleFormat::I32 => build_out::<i32>(&dev, &sc, s.clone()),
            cpal::SampleFormat::U16 => build_out::<u16>(&dev, &sc, s.clone()),
            f => return Err(format!("Unsupported output sample format {f:?}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        self.out = Some(stream);
        Ok(())
    }

    pub fn stop_playback(&mut self) {
        self.shared.playing.store(false, Relaxed);
        self.out = None;
        setp(&self.shared.peaks[0], 0.0);
        setp(&self.shared.peaks[1], 0.0);
    }

    /// Called periodically by the UI: drop the stream once playback ended.
    pub fn reap(&mut self) {
        if !self.shared.playing.load(Relaxed) && self.out.is_some() {
            self.out = None;
            setp(&self.shared.peaks[0], 0.0);
            setp(&self.shared.peaks[1], 0.0);
        }
    }

    pub fn start_recording(&mut self) -> Result<(), String> {
        let dev = pick(&self.prefs.input, false).ok_or("No audio input device")?;
        let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
        let sc = with_buffer(&cfg, self.prefs.buffer);
        let s = self.shared.clone();
        s.rec.lock().unwrap().clear();
        s.rec_channels.store(cfg.channels() as u32, Relaxed);
        s.rec_rate.store(cfg.sample_rate().0, Relaxed);
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => build_in::<f32>(&dev, &sc, s.clone()),
            cpal::SampleFormat::I16 => build_in::<i16>(&dev, &sc, s.clone()),
            cpal::SampleFormat::I32 => build_in::<i32>(&dev, &sc, s.clone()),
            f => return Err(format!("Unsupported input sample format {f:?}")),
        }?;
        s.recording.store(true, Relaxed);
        stream.play().map_err(|e| e.to_string())?;
        self.input = Some(stream);
        Ok(())
    }

    /// Seconds recorded so far.
    pub fn recorded_secs(&self) -> f64 {
        let s = &self.shared;
        let ch = s.rec_channels.load(Relaxed).max(1) as f64;
        let rate = s.rec_rate.load(Relaxed).max(1) as f64;
        s.rec.lock().unwrap().len() as f64 / ch / rate
    }

    /// Stop recording; returns (device rate, de-interleaved channels, max 2),
    /// with the latency compensation and channel preference applied.
    pub fn stop_recording(&mut self) -> Option<(u32, Vec<Vec<f32>>)> {
        if self.input.is_none() {
            return None;
        }
        self.shared.recording.store(false, Relaxed);
        self.input = None;
        setp(&self.shared.in_peaks[0], 0.0);
        setp(&self.shared.in_peaks[1], 0.0);
        let data = std::mem::take(&mut *self.shared.rec.lock().unwrap());
        let ch = self.shared.rec_channels.load(Relaxed).max(1) as usize;
        let keep = ch.min(2);
        let mut out = vec![Vec::with_capacity(data.len() / ch); keep];
        for frame in data.chunks_exact(ch) {
            for c in 0..keep {
                out[c].push(frame[c]);
            }
        }
        let rate = self.shared.rec_rate.load(Relaxed);
        Some((rate, shape_recording(out, rate, &self.prefs)))
    }
}

fn build_out<T>(dev: &cpal::Device, cfg: &cpal::StreamConfig, s: Arc<Shared>) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let out_rate = cfg.sample_rate.0 as f64;
    let chs = cfg.channels as usize;
    let mut proj = s.project.lock().unwrap().clone();
    let (mut bl, mut br) = (vec![0.0f32; 16384], vec![0.0f32; 16384]);
    dev.build_output_stream(
        cfg,
        move |out: &mut [T], _| {
            if let Ok(p) = s.project.try_lock() {
                proj = p.clone();
            }
            let frames = out.len() / chs;
            let silence = T::from_sample(0.0f32);
            if !s.playing.load(Relaxed) || s.paused.load(Relaxed) {
                out.iter_mut().for_each(|x| *x = silence);
                setp(&s.peaks[0], 0.0);
                setp(&s.peaks[1], 0.0);
                return;
            }
            let ratio = proj.rate as f64 / out_rate;
            let mut pos = getf(&s.pos);
            let (start, end) = (getf(&s.start), getf(&s.end));
            let (mut pl, mut pr) = (0.0f32, 0.0f32);
            let mut written = 0;
            while written < frames {
                let remain = ((end - pos) / ratio).floor().max(0.0) as usize;
                let can = (frames - written).min(remain);
                if can == 0 {
                    if s.looping.load(Relaxed) && end - start >= 1.0 {
                        pos = start;
                        continue;
                    }
                    for x in out[written * chs..].iter_mut() {
                        *x = silence;
                    }
                    s.playing.store(false, Relaxed);
                    break;
                }
                let base = pos.floor();
                let need = ((can as f64 * ratio).ceil() as usize + 2).min(bl.len());
                let can = can.min(((need - 2) as f64 / ratio).floor() as usize).max(1);
                mix(&proj, base as i64, need, &mut bl, &mut br);
                for f in 0..can {
                    let p = pos - base + f as f64 * ratio;
                    let i = p as usize;
                    let fr = (p - i as f64) as f32;
                    let l = bl[i] + (bl[i + 1] - bl[i]) * fr;
                    let r = br[i] + (br[i + 1] - br[i]) * fr;
                    pl = pl.max(l.abs());
                    pr = pr.max(r.abs());
                    let o = &mut out[(written + f) * chs..(written + f + 1) * chs];
                    if chs == 1 {
                        o[0] = T::from_sample((l + r) * 0.5);
                    } else {
                        o[0] = T::from_sample(l);
                        o[1] = T::from_sample(r);
                        for x in o[2..].iter_mut() {
                            *x = silence;
                        }
                    }
                }
                pos += can as f64 * ratio;
                written += can;
            }
            setf(&s.pos, pos);
            setp(&s.peaks[0], pl);
            setp(&s.peaks[1], pr);
        },
        |e| eprintln!("output stream error: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}

fn build_in<T>(dev: &cpal::Device, cfg: &cpal::StreamConfig, s: Arc<Shared>) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let chs = cfg.channels as usize;
    dev.build_input_stream(
        cfg,
        move |data: &[T], _| {
            if !s.recording.load(Relaxed) {
                return;
            }
            let (mut pl, mut pr) = (0.0f32, 0.0f32);
            let mut buf = s.rec.lock().unwrap();
            for (i, x) in data.iter().enumerate() {
                let v: f32 = cpal::Sample::to_sample(*x);
                buf.push(v);
                if i % chs == 0 {
                    pl = pl.max(v.abs());
                    if chs == 1 {
                        pr = pl;
                    }
                } else if i % chs == 1 {
                    pr = pr.max(v.abs());
                }
            }
            setp(&s.in_peaks[0], pl);
            setp(&s.in_peaks[1], pr);
        },
        |e| eprintln!("input stream error: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}

/// Applies the recording preferences: latency compensation (cut from the start
/// when positive, silence added when negative) and mono/stereo.
pub fn shape_recording(mut chans: Vec<Vec<f32>>, rate: u32, p: &AudioPrefs) -> Vec<Vec<f32>> {
    let shift = (p.latency_ms.abs() / 1000.0 * rate as f64).round() as usize;
    for c in chans.iter_mut() {
        if p.latency_ms > 0.0 {
            c.drain(..shift.min(c.len()));
        } else if shift > 0 {
            c.splice(0..0, std::iter::repeat(0.0).take(shift));
        }
    }
    match (p.record_channels, chans.len()) {
        (1, 2) => {
            let (l, r) = (&chans[0], &chans[1]);
            vec![l.iter().zip(r).map(|(a, b)| (a + b) * 0.5).collect()]
        }
        (2, 1) => vec![chans[0].clone(), chans[0].clone()],
        _ => chans,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_latency_and_channels() {
        let p = AudioPrefs { latency_ms: 10.0, record_channels: 1, ..Default::default() };
        let out = shape_recording(vec![vec![1.0; 1000], vec![0.0; 1000]], 1000, &p);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), 990);
        assert_eq!(out[0][0], 0.5);
        let p = AudioPrefs { latency_ms: -5.0, record_channels: 2, ..Default::default() };
        let out = shape_recording(vec![vec![1.0; 100]], 1000, &p);
        assert_eq!((out.len(), out[0].len(), out[1][0], out[1][5]), (2, 105, 0.0, 1.0));
    }
}
