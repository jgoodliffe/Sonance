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

pub struct AudioIo {
    pub shared: Arc<Shared>,
    out: Option<cpal::Stream>,
    input: Option<cpal::Stream>,
}

impl Default for AudioIo {
    fn default() -> Self {
        AudioIo { shared: Arc::new(Shared::default()), out: None, input: None }
    }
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
            (p.rate as f64, p.end_samples() as f64)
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

        let host = cpal::default_host();
        let dev = host.default_output_device().ok_or("No audio output device")?;
        let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => build_out::<f32>(&dev, &cfg.config(), s.clone()),
            cpal::SampleFormat::I16 => build_out::<i16>(&dev, &cfg.config(), s.clone()),
            cpal::SampleFormat::I32 => build_out::<i32>(&dev, &cfg.config(), s.clone()),
            cpal::SampleFormat::U16 => build_out::<u16>(&dev, &cfg.config(), s.clone()),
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
        let host = cpal::default_host();
        let dev = host.default_input_device().ok_or("No audio input device")?;
        let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
        let s = self.shared.clone();
        s.rec.lock().unwrap().clear();
        s.rec_channels.store(cfg.channels() as u32, Relaxed);
        s.rec_rate.store(cfg.sample_rate().0, Relaxed);
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => build_in::<f32>(&dev, &cfg.config(), s.clone()),
            cpal::SampleFormat::I16 => build_in::<i16>(&dev, &cfg.config(), s.clone()),
            cpal::SampleFormat::I32 => build_in::<i32>(&dev, &cfg.config(), s.clone()),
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

    /// Stop recording; returns (device rate, de-interleaved channels, max 2).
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
        Some((self.shared.rec_rate.load(Relaxed), out))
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
