//! Small DSP building blocks shared by effects, playback and analysis.

use std::f64::consts::PI;

/// Resample by `factor` (>1 = faster/shorter) with cubic Hermite interpolation.
pub fn resample(x: &[f32], factor: f64) -> Vec<f32> {
    if x.is_empty() {
        return vec![];
    }
    let n = ((x.len() as f64) / factor).round() as usize;
    let at = |i: isize| -> f32 { x[i.clamp(0, x.len() as isize - 1) as usize] };
    (0..n)
        .map(|i| {
            let pos = i as f64 * factor;
            let k = pos.floor() as isize;
            let t = (pos - k as f64) as f32;
            let (y0, y1, y2, y3) = (at(k - 1), at(k), at(k + 1), at(k + 2));
            let c0 = y1;
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            ((c3 * t + c2) * t + c1) * t + c0
        })
        .collect()
}

/// Resample from one sample rate to another.
pub fn resample_rate(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return x.to_vec();
    }
    resample(x, from as f64 / to as f64)
}

#[derive(Clone)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Biquad {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    pub fn lowpass(f: f64, q: f64, sr: f64) -> Biquad {
        let w = 2.0 * PI * f / sr;
        let (c, al) = (w.cos(), w.sin() / (2.0 * q));
        Self::norm((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn highpass(f: f64, q: f64, sr: f64) -> Biquad {
        let w = 2.0 * PI * f / sr;
        let (c, al) = (w.cos(), w.sin() / (2.0 * q));
        Self::norm((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn notch(f: f64, q: f64, sr: f64) -> Biquad {
        let w = 2.0 * PI * f / sr;
        let (c, al) = (w.cos(), w.sin() / (2.0 * q));
        Self::norm(1.0, -2.0 * c, 1.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn low_shelf(f: f64, gain_db: f64, sr: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f / sr;
        let (c, s) = (w.cos(), w.sin());
        let al = s / 2.0 * 2f64.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Self::norm(
            a * ((a + 1.0) - (a - 1.0) * c + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - sa),
            (a + 1.0) + (a - 1.0) * c + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - sa,
        )
    }
    pub fn high_shelf(f: f64, gain_db: f64, sr: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f / sr;
        let (c, s) = (w.cos(), w.sin());
        let al = s / 2.0 * 2f64.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Self::norm(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let x = x as f64;
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y as f32
    }
}

pub struct OnePole {
    a: f32,
    z: f32,
    hp: bool,
}
impl OnePole {
    pub fn new(f: f64, sr: f64, hp: bool) -> OnePole {
        OnePole { a: (-2.0 * PI * f / sr).exp() as f32, z: 0.0, hp }
    }
    pub fn tick(&mut self, x: f32) -> f32 {
        self.z = (1.0 - self.a) * x + self.a * self.z;
        if self.hp {
            x - self.z
        } else {
            self.z
        }
    }
}

/// Freeverb-style reverb (8 damped combs + 4 allpasses).
pub struct Freeverb {
    combs: Vec<(Vec<f32>, usize, f32)>,
    alls: Vec<(Vec<f32>, usize)>,
    fb: f32,
    damp: f32,
}
impl Freeverb {
    pub fn new(sr: f64, room: f32, damp: f32, spread: usize) -> Freeverb {
        let k = sr / 44100.0;
        let sz = |n: usize| (((n + spread) as f64 * k) as usize).max(1);
        Freeverb {
            combs: [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].iter().map(|&n| (vec![0.0; sz(n)], 0, 0.0)).collect(),
            alls: [556, 441, 341, 225].iter().map(|&n| (vec![0.0; sz(n)], 0)).collect(),
            fb: 0.7 + 0.28 * room,
            damp: damp * 0.4,
        }
    }
    pub fn tick(&mut self, x: f32) -> f32 {
        let input = x * 0.015;
        let mut out = 0.0;
        for (buf, i, store) in self.combs.iter_mut() {
            let y = buf[*i];
            *store = y * (1.0 - self.damp) + *store * self.damp;
            buf[*i] = input + *store * self.fb;
            *i = (*i + 1) % buf.len();
            out += y;
        }
        for (buf, i) in self.alls.iter_mut() {
            let b = buf[*i];
            buf[*i] = out + b * 0.5;
            out = b - out;
            *i = (*i + 1) % buf.len();
        }
        out
    }
}

pub struct Rng(pub u64);
impl Rng {
    /// Uniform in [-1, 1).
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

/// Paul Kellet's pink noise filter.
#[derive(Default)]
pub struct Pink([f32; 7]);
impl Pink {
    pub fn tick(&mut self, w: f32) -> f32 {
        let b = &mut self.0;
        b[0] = 0.99886 * b[0] + w * 0.0555179;
        b[1] = 0.99332 * b[1] + w * 0.0750759;
        b[2] = 0.96900 * b[2] + w * 0.1538520;
        b[3] = 0.86650 * b[3] + w * 0.3104856;
        b[4] = 0.55000 * b[4] + w * 0.5329522;
        b[5] = -0.7616 * b[5] - w * 0.0168980;
        let v = b.iter().take(6).sum::<f32>() + b[6] + w * 0.5362;
        b[6] = w * 0.115926;
        v * 0.11
    }
}

pub fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()) as f32).collect()
}

/// Averaged power spectrum (dB) of `x` using Hann-windowed FFT frames.
pub fn spectrum(x: &[f32], size: usize) -> Vec<f32> {
    use rustfft::{num_complex::Complex, FftPlanner};
    let fft = FftPlanner::<f32>::new().plan_fft_forward(size);
    let win = hann(size);
    let mut acc = vec![0.0f64; size / 2 + 1];
    let mut frames = 0;
    let hop = size / 2;
    let mut buf = vec![Complex::new(0.0, 0.0); size];
    let mut pos = 0;
    loop {
        for i in 0..size {
            let v = x.get(pos + i).copied().unwrap_or(0.0);
            buf[i] = Complex::new(v * win[i], 0.0);
        }
        fft.process(&mut buf);
        for (k, a) in acc.iter_mut().enumerate() {
            *a += buf[k].norm_sqr() as f64;
        }
        frames += 1;
        pos += hop;
        if pos + size > x.len() {
            break;
        }
    }
    let wsum: f32 = win.iter().sum();
    acc.iter()
        .map(|&p| {
            let mag = (p / frames as f64).sqrt() as f32 * 2.0 / wsum;
            20.0 * mag.max(1e-10).log10()
        })
        .collect()
}
