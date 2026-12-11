//! Built-in generators and effects. The catalog is data-driven: front ends
//! read `catalog()` (as JSON) to build their menus and parameter dialogs, so a
//! new effect added here shows up in every UI with no UI code.

use crate::dsp::*;
use crate::project::{Project, Track};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone)]
pub struct ParamSpec {
    pub key: &'static str,
    pub label: &'static str,
    /// "float" | "int" | "choice" | "bool"
    pub kind: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub unit: &'static str,
    pub choices: Vec<&'static str>,
}

#[derive(Serialize, Clone)]
pub struct EffectSpec {
    pub id: &'static str,
    pub name: &'static str,
    /// "generate" | "effect" | "analyze"
    pub category: &'static str,
    /// Sub-group used for menu separators.
    pub group: &'static str,
    pub params: Vec<ParamSpec>,
}

fn fp(key: &'static str, label: &'static str, min: f64, max: f64, default: f64, unit: &'static str) -> ParamSpec {
    ParamSpec { key, label, kind: "float", min, max, default, unit, choices: vec![] }
}
fn ip(key: &'static str, label: &'static str, min: f64, max: f64, default: f64) -> ParamSpec {
    ParamSpec { key, label, kind: "int", min, max, default, unit: "", choices: vec![] }
}
fn cp(key: &'static str, label: &'static str, choices: Vec<&'static str>, default: usize) -> ParamSpec {
    ParamSpec { key, label, kind: "choice", min: 0.0, max: (choices.len() - 1) as f64, default: default as f64, unit: "", choices }
}
fn bp(key: &'static str, label: &'static str, default: bool) -> ParamSpec {
    ParamSpec { key, label, kind: "bool", min: 0.0, max: 1.0, default: if default { 1.0 } else { 0.0 }, unit: "", choices: vec![] }
}
fn e(id: &'static str, name: &'static str, category: &'static str, group: &'static str, params: Vec<ParamSpec>) -> EffectSpec {
    EffectSpec { id, name, category, group, params }
}

const WAVES: [&str; 4] = ["Sine", "Square", "Sawtooth", "Triangle"];

pub fn catalog() -> Vec<EffectSpec> {
    vec![
        // Generators
        e("chirp", "Chirp…", "generate", "tones", vec![
            cp("waveform", "Waveform", WAVES.to_vec(), 0),
            fp("f0", "Start frequency", 1.0, 22000.0, 440.0, "Hz"),
            fp("f1", "End frequency", 1.0, 22000.0, 1320.0, "Hz"),
            fp("a0", "Start amplitude", 0.0, 1.0, 0.8, ""),
            fp("a1", "End amplitude", 0.0, 1.0, 0.1, ""),
            cp("interp", "Interpolation", vec!["Linear", "Logarithmic"], 0),
            fp("duration", "Duration", 0.0, 36000.0, 30.0, "s"),
        ]),
        e("noise", "Noise…", "generate", "tones", vec![
            cp("type", "Noise type", vec!["White", "Pink", "Brownian"], 0),
            fp("amplitude", "Amplitude", 0.0, 1.0, 0.8, ""),
            fp("duration", "Duration", 0.0, 36000.0, 30.0, "s"),
        ]),
        e("silence", "Silence…", "generate", "tones", vec![fp("duration", "Duration", 0.0, 36000.0, 30.0, "s")]),
        e("tone", "Tone…", "generate", "tones", vec![
            cp("waveform", "Waveform", WAVES.to_vec(), 0),
            fp("freq", "Frequency", 1.0, 22000.0, 440.0, "Hz"),
            fp("amplitude", "Amplitude", 0.0, 1.0, 0.8, ""),
            fp("duration", "Duration", 0.0, 36000.0, 30.0, "s"),
        ]),
        e("dtmf", "DTMF Tones…", "generate", "tones", vec![
            fp("amplitude", "Amplitude", 0.0, 1.0, 0.8, ""),
            fp("tone", "Tone duration", 0.01, 5.0, 0.1, "s"),
            fp("gap", "Silence between tones", 0.0, 5.0, 0.1, "s"),
        ]),
        // Volume and compression
        e("amplify", "Amplify…", "effect", "Volume and Compression", vec![fp("gain_db", "Amplification", -50.0, 50.0, 0.0, "dB")]),
        e("compressor", "Compressor…", "effect", "Volume and Compression", vec![
            fp("threshold_db", "Threshold", -60.0, 0.0, -12.0, "dB"),
            fp("ratio", "Ratio", 1.1, 20.0, 2.0, ":1"),
            fp("attack", "Attack time", 0.001, 1.0, 0.2, "s"),
            fp("release", "Release time", 0.01, 5.0, 1.0, "s"),
            bp("makeup", "Make-up gain for 0 dB after compressing", true),
        ]),
        e("normalize", "Normalize…", "effect", "Volume and Compression", vec![
            fp("peak_db", "Normalize peak amplitude to", -40.0, 0.0, -1.0, "dB"),
            bp("remove_dc", "Remove DC offset", true),
            bp("independent", "Normalize stereo channels independently", false),
        ]),
        e("noise_gate", "Noise Gate…", "effect", "Volume and Compression", vec![
            fp("threshold_db", "Gate threshold", -96.0, 0.0, -40.0, "dB"),
            fp("reduction_db", "Level reduction", -100.0, 0.0, -24.0, "dB"),
            fp("attack", "Attack", 0.0001, 1.0, 0.01, "s"),
            fp("decay", "Decay", 0.001, 4.0, 0.1, "s"),
        ]),
        // Fading
        e("fade_in", "Fade In", "effect", "Fading", vec![]),
        e("fade_out", "Fade Out", "effect", "Fading", vec![]),
        e("studio_fade_out", "Studio Fade Out", "effect", "Fading", vec![]),
        // Pitch and tempo
        e("change_speed", "Change Speed and Pitch…", "effect", "Pitch and Tempo", vec![fp("percent", "Percent change", -90.0, 400.0, 0.0, "%")]),
        e("reverse", "Reverse", "effect", "Special", vec![]),
        e("invert", "Invert", "effect", "Special", vec![]),
        e("repeat", "Repeat…", "effect", "Special", vec![ip("count", "Number of repeats to add", 1.0, 1000.0, 1.0)]),
        e("truncate_silence", "Truncate Silence…", "effect", "Special", vec![
            fp("threshold_db", "Threshold", -80.0, -20.0, -20.0, "dB"),
            fp("min_duration", "Duration", 0.001, 10000.0, 0.5, "s"),
            fp("truncate_to", "Truncate to", 0.0, 10000.0, 0.5, "s"),
        ]),
        // EQ and filters
        e("bass_treble", "Bass and Treble…", "effect", "EQ and Filters", vec![
            fp("bass_db", "Bass", -30.0, 30.0, 0.0, "dB"),
            fp("treble_db", "Treble", -30.0, 30.0, 0.0, "dB"),
            fp("gain_db", "Volume", -30.0, 30.0, 0.0, "dB"),
        ]),
        e("high_pass", "High-Pass Filter…", "effect", "EQ and Filters", vec![
            fp("freq", "Frequency", 1.0, 20000.0, 1000.0, "Hz"),
            cp("rolloff", "Rolloff", vec!["6 dB per octave", "12 dB per octave", "24 dB per octave", "36 dB per octave", "48 dB per octave"], 1),
        ]),
        e("low_pass", "Low-Pass Filter…", "effect", "EQ and Filters", vec![
            fp("freq", "Frequency", 1.0, 20000.0, 1000.0, "Hz"),
            cp("rolloff", "Rolloff", vec!["6 dB per octave", "12 dB per octave", "24 dB per octave", "36 dB per octave", "48 dB per octave"], 1),
        ]),
        e("notch", "Notch Filter…", "effect", "EQ and Filters", vec![
            fp("freq", "Frequency", 1.0, 20000.0, 60.0, "Hz"),
            fp("q", "Q (higher is narrower)", 0.1, 1000.0, 1.0, ""),
        ]),
        e("vocal_removal", "Vocal Removal…", "effect", "EQ and Filters", vec![
            cp("method", "Method", vec!["Mid/Side Split", "Center Notch"], 0),
            fp("strength", "Strength", 0.0, 100.0, 85.0, "%"),
        ]),
        // Delay and reverb
        e("echo", "Echo…", "effect", "Delay and Reverb", vec![
            fp("delay", "Delay time", 0.001, 30.0, 1.0, "s"),
            fp("decay", "Decay factor", 0.0, 1.0, 0.5, ""),
        ]),
        e("reverb", "Reverb…", "effect", "Delay and Reverb", vec![
            fp("room", "Room size", 0.0, 100.0, 75.0, "%"),
            fp("damping", "Damping", 0.0, 100.0, 50.0, "%"),
            fp("wet_db", "Wet gain", -20.0, 10.0, -1.0, "dB"),
            fp("dry_db", "Dry gain", -20.0, 10.0, -1.0, "dB"),
        ]),
        // Distortion and modulation
        e("distortion", "Distortion…", "effect", "Distortion and Modulation", vec![
            cp("type", "Distortion type", vec!["Hard Clipping", "Soft Clipping", "Cubic Curve"], 1),
            fp("drive", "Drive", 0.0, 100.0, 50.0, "%"),
            fp("output_db", "Output level", -48.0, 0.0, -6.0, "dB"),
        ]),
        e("tremolo", "Tremolo…", "effect", "Distortion and Modulation", vec![
            fp("freq", "Frequency", 0.1, 100.0, 4.0, "Hz"),
            fp("depth", "Wet level", 0.0, 100.0, 40.0, "%"),
        ]),
        e("phaser", "Phaser…", "effect", "Distortion and Modulation", vec![
            ip("stages", "Stages", 2.0, 24.0, 4.0),
            fp("freq", "LFO frequency", 0.001, 4.0, 0.4, "Hz"),
            fp("depth", "Depth", 0.0, 100.0, 70.0, "%"),
            fp("feedback", "Feedback", -100.0, 100.0, 0.0, "%"),
            fp("mix", "Dry/Wet", 0.0, 100.0, 50.0, "%"),
        ]),
        // Analyzers (run via query, not apply)
        e("plot_spectrum", "Plot Spectrum…", "analyze", "analyze", vec![]),
        e("measure", "Contrast / Measure Selection…", "analyze", "analyze", vec![]),
        e("find_clipping", "Find Clipping…", "analyze", "analyze", vec![]),
        e("analyze_chords", "Chords, Key and Tempo", "analyze", "music", vec![]),
        e("beat_finder", "Beat Finder", "analyze", "music", vec![]),
    ]
}

struct Args<'a>(&'a Value);
impl Args<'_> {
    fn f(&self, k: &str, d: f64) -> f64 {
        self.0.get(k).and_then(|v| v.as_f64().or_else(|| v.as_bool().map(|b| b as i32 as f64))).unwrap_or(d)
    }
    fn b(&self, k: &str, d: bool) -> bool {
        self.0.get(k).and_then(|v| v.as_bool().or_else(|| v.as_f64().map(|f| f != 0.0))).unwrap_or(d)
    }
    fn i(&self, k: &str, d: i64) -> i64 {
        self.f(k, d as f64).round() as i64
    }
}

fn db(x: f64) -> f32 {
    10f64.powf(x / 20.0) as f32
}

/// Run a generator or effect on the project's selection. Returns the undo
/// history description.
pub fn apply(p: &mut Project, id: &str, args: &Value) -> Result<String, String> {
    let spec = catalog().into_iter().find(|s| s.id == id).ok_or_else(|| format!("Unknown effect '{id}'"))?;
    let a = Args(args);
    let rate = p.rate as f64;
    if spec.category == "generate" {
        return generate(p, id, &a).map(|_| format!("Generated {}", spec.name.trim_end_matches('…')));
    }
    if !p.has_selected_audio() {
        return Err("Select some audio for the effect to act on.".into());
    }
    let (s0, s1) = p.sel_samples();
    if s1 <= s0 {
        return Err("Select some audio for the effect to act on.".into());
    }
    let len = s1 - s0;
    let name = spec.name.trim_end_matches('…');

    // Length-changing / whole-range effects: render, process, replace.
    let whole: Option<Box<dyn Fn(Vec<Vec<f32>>) -> Vec<Vec<f32>>>> = match id {
        "reverse" => Some(Box::new(|mut d| {
            d.iter_mut().for_each(|c| c.reverse());
            d
        })),
        "change_speed" => {
            let factor = 1.0 + a.f("percent", 0.0) / 100.0;
            if factor <= 0.0 {
                return Err("Invalid speed".into());
            }
            Some(Box::new(move |d| d.into_iter().map(|c| resample(&c, factor)).collect()))
        }
        "repeat" => {
            let n = a.i("count", 1).max(1) as usize;
            Some(Box::new(move |d| d.into_iter().map(|c| c.repeat(n + 1)).collect()))
        }
        "truncate_silence" => {
            let th = db(a.f("threshold_db", -20.0));
            let min_d = (a.f("min_duration", 0.5) * rate) as usize;
            let to = (a.f("truncate_to", 0.5) * rate) as usize;
            Some(Box::new(move |d| truncate_silence(d, th, min_d, to)))
        }
        _ => None,
    };
    if let Some(f) = whole {
        let mut new_end = s0;
        for t in p.selected_audio_mut() {
            let a0 = s0.max(t.start());
            let b0 = s1.min(t.end());
            if b0 <= a0 {
                continue;
            }
            let out = f(t.render(a0, b0));
            let nl = out[0].len() as i64;
            t.replace(a0, b0, out);
            new_end = new_end.max(a0 + nl);
        }
        p.sel1 = p.to_secs(new_end.max(s0));
        return Ok(format!("Applied effect: {name}"));
    }

    let ids: Vec<u64> = p.tracks.iter().filter(|t| t.selected && !t.is_label()).map(|t| t.id).collect();
    for tid in ids {
        let t = p.track_mut(tid).unwrap();
        in_place(t, id, &a, s0, s1, len, rate)?;
    }
    Ok(format!("Applied effect: {name}"))
}

fn in_place(t: &mut Track, id: &str, a: &Args, s0: i64, s1: i64, len: i64, rate: f64) -> Result<(), String> {
    let lenf = len as f32;
    match id {
        "amplify" => {
            let g = db(a.f("gain_db", 0.0));
            t.process(s0, s1, |d, _, _| d.iter_mut().for_each(|x| *x *= g));
        }
        "invert" => t.process(s0, s1, |d, _, _| d.iter_mut().for_each(|x| *x = -*x)),
        "fade_in" => t.process(s0, s1, |d, _, off| {
            for (i, x) in d.iter_mut().enumerate() {
                *x *= (off + i as i64) as f32 / lenf;
            }
        }),
        "fade_out" => t.process(s0, s1, |d, _, off| {
            for (i, x) in d.iter_mut().enumerate() {
                *x *= 1.0 - (off + i as i64) as f32 / lenf;
            }
        }),
        "studio_fade_out" => t.process(s0, s1, |d, _, off| {
            // Equal-power curve, similar in spirit to a "studio" fade.
            for (i, x) in d.iter_mut().enumerate() {
                let p = (off + i as i64) as f32 / lenf;
                *x *= ((1.0 - p) * std::f32::consts::FRAC_PI_2).sin().powi(2);
            }
        }),
        "normalize" => {
            let target = db(a.f("peak_db", -1.0));
            let remove_dc = a.b("remove_dc", true);
            let indep = a.b("independent", false);
            let data = t.render(s0.max(t.start()), s1.min(t.end()));
            let dcs: Vec<f32> = data
                .iter()
                .map(|c| if remove_dc && !c.is_empty() { (c.iter().map(|&x| x as f64).sum::<f64>() / c.len() as f64) as f32 } else { 0.0 })
                .collect();
            let peaks: Vec<f32> =
                data.iter().zip(&dcs).map(|(c, dc)| c.iter().fold(0.0f32, |m, &x| m.max((x - dc).abs()))).collect();
            let all = peaks.iter().cloned().fold(0.0, f32::max);
            t.process(s0, s1, |d, ch, _| {
                let pk = if indep { peaks[ch] } else { all };
                let g = if pk > 0.0 { target / pk } else { 1.0 };
                d.iter_mut().for_each(|x| *x = (*x - dcs[ch]) * g);
            });
        }
        "compressor" => {
            let th = a.f("threshold_db", -12.0) as f32;
            let ratio = a.f("ratio", 2.0) as f32;
            let att = (-1.0 / (a.f("attack", 0.2) * rate)).exp() as f32;
            let rel = (-1.0 / (a.f("release", 1.0) * rate)).exp() as f32;
            let makeup = if a.b("makeup", true) { -(th - th / ratio) } else { 0.0 };
            t.process(s0, s1, |d, _, _| {
                let mut env = 0.0f32;
                for x in d.iter_mut() {
                    let lvl = x.abs();
                    env = if lvl > env { att * env + (1.0 - att) * lvl } else { rel * env + (1.0 - rel) * lvl };
                    let edb = 20.0 * env.max(1e-9).log10();
                    let gr = if edb > th { (th + (edb - th) / ratio) - edb } else { 0.0 };
                    *x *= 10f32.powf((gr + makeup) / 20.0);
                }
            });
        }
        "noise_gate" => {
            let th = db(a.f("threshold_db", -40.0));
            let floor = db(a.f("reduction_db", -24.0));
            let att = 1.0 / (a.f("attack", 0.01) * rate).max(1.0) as f32;
            let dec = 1.0 / (a.f("decay", 0.1) * rate).max(1.0) as f32;
            let env_c = (-1.0 / (0.005 * rate)).exp() as f32;
            t.process(s0, s1, |d, _, _| {
                let (mut env, mut g) = (0.0f32, 1.0f32);
                for x in d.iter_mut() {
                    env = env.max(x.abs()) * env_c + x.abs() * (1.0 - env_c);
                    let target = if env >= th { 1.0 } else { floor };
                    g = if target > g { (g + att).min(target) } else { (g - dec).max(target) };
                    *x *= g;
                }
            });
        }
        "echo" => {
            let delay = (a.f("delay", 1.0) * rate) as usize;
            let decay = a.f("decay", 0.5) as f32;
            t.process(s0, s1, |d, _, _| {
                let mut hist = vec![0.0f32; delay.max(1)];
                let mut pos = 0;
                for x in d.iter_mut() {
                    *x += hist[pos] * decay;
                    hist[pos] = *x;
                    pos = (pos + 1) % hist.len();
                }
            });
        }
        "reverb" => {
            let room = a.f("room", 75.0) as f32 / 100.0;
            let damp = a.f("damping", 50.0) as f32 / 100.0;
            let wet = db(a.f("wet_db", -1.0));
            let dry = db(a.f("dry_db", -1.0));
            t.process(s0, s1, |d, ch, _| {
                let mut r = Freeverb::new(rate, room, damp, ch * 23);
                for x in d.iter_mut() {
                    *x = *x * dry + r.tick(*x) * wet;
                }
            });
        }
        "low_pass" | "high_pass" => {
            let f = a.f("freq", 1000.0).min(rate * 0.49);
            let ro = a.i("rolloff", 1).clamp(0, 4) as usize;
            let hp = id == "high_pass";
            t.process(s0, s1, |d, _, _| {
                if ro == 0 {
                    let mut op = OnePole::new(f, rate, hp);
                    d.iter_mut().for_each(|x| *x = op.tick(*x));
                } else {
                    let stages = [0, 1, 2, 3, 4][ro];
                    let mut bs: Vec<Biquad> = (0..stages)
                        .map(|_| if hp { Biquad::highpass(f, 0.7071, rate) } else { Biquad::lowpass(f, 0.7071, rate) })
                        .collect();
                    for x in d.iter_mut() {
                        *x = bs.iter_mut().fold(*x, |v, b| b.tick(v));
                    }
                }
            });
        }
        "notch" => {
            let f = a.f("freq", 60.0).min(rate * 0.49);
            let q = a.f("q", 1.0);
            t.process(s0, s1, |d, _, _| {
                let mut b = Biquad::notch(f, q, rate);
                d.iter_mut().for_each(|x| *x = b.tick(*x));
            });
        }
        "vocal_removal" => {
            // Vocals are mixed to the centre of a stereo track. Mid/Side keeps
            // the difference (L − R) and drops the shared middle; Center Notch
            // instead carves a narrow notch out of the centre of the spectrum,
            // where vocal formants live. Mono tracks get the notch treatment.
            let mid_side = a.i("method", 0) == 0;
            let strength = (a.f("strength", 85.0) / 100.0) as f32;
            if mid_side && t.nchannels >= 2 {
                // process() visits one channel at a time: buffer L, then mix.
                let mut left: Vec<f32> = vec![];
                t.process(s0, s1, |d, ch, _| {
                    if ch == 0 {
                        left = d.to_vec();
                    } else {
                        for (x, y) in left.iter_mut().zip(d.iter_mut()) {
                            let mid = (*x + *y) * 0.5;
                            let side = (*x - *y) * 0.5;
                            *x = mid * (1.0 - strength) + side * strength;
                            *y = mid * (1.0 - strength) + side * strength;
                        }
                    }
                });
            } else {
                // Centre notch: ~1 kHz, narrow Q — the heart of the vocal band.
                let mut b = Biquad::notch(1000.0, 30.0, rate);
                t.process(s0, s1, |d, _, _| {
                    for x in d.iter_mut() {
                        let n = b.tick(*x);
                        *x = *x * (1.0 - strength) + n * strength;
                    }
                });
            }
        }
        "bass_treble" => {
            let (bd, td, g) = (a.f("bass_db", 0.0), a.f("treble_db", 0.0), db(a.f("gain_db", 0.0)));
            t.process(s0, s1, |d, _, _| {
                let mut lo = Biquad::low_shelf(250.0, bd, rate);
                let mut hi = Biquad::high_shelf(4000.0f64.min(rate * 0.45), td, rate);
                d.iter_mut().for_each(|x| *x = hi.tick(lo.tick(*x)) * g);
            });
        }
        "distortion" => {
            let ty = a.i("type", 1);
            let drive = a.f("drive", 50.0) as f32 / 100.0;
            let out = db(a.f("output_db", -6.0));
            let pre = 1.0 + drive * 20.0;
            t.process(s0, s1, |d, _, _| {
                for x in d.iter_mut() {
                    let v = *x * pre;
                    let y = match ty {
                        0 => v.clamp(-1.0, 1.0),
                        1 => v.tanh(),
                        _ => {
                            let c = v.clamp(-1.0, 1.0);
                            1.5 * c - 0.5 * c * c * c
                        }
                    };
                    *x = y * out;
                }
            });
        }
        "tremolo" => {
            let fr = a.f("freq", 4.0);
            let depth = a.f("depth", 40.0) as f32 / 100.0;
            t.process(s0, s1, |d, _, off| {
                for (i, x) in d.iter_mut().enumerate() {
                    let ph = 2.0 * std::f64::consts::PI * fr * (off + i as i64) as f64 / rate;
                    let m = 1.0 - depth * 0.5 * (1.0 - ph.cos() as f32);
                    *x *= m;
                }
            });
        }
        "phaser" => {
            let stages = (a.i("stages", 4).clamp(2, 24) / 2 * 2) as usize;
            let fr = a.f("freq", 0.4);
            let depth = a.f("depth", 70.0) / 100.0;
            let fb = a.f("feedback", 0.0) as f32 / 100.0;
            let mix = a.f("mix", 50.0) as f32 / 100.0;
            t.process(s0, s1, |d, _, off| {
                let mut ap = vec![0.0f32; stages];
                let mut last = 0.0f32;
                for (i, x) in d.iter_mut().enumerate() {
                    let ph = 2.0 * std::f64::consts::PI * fr * (off + i as i64) as f64 / rate;
                    let fc = 200.0 + (1.0 + ph.sin()) * 0.5 * depth * 3800.0;
                    let k = ((std::f64::consts::PI * fc / rate).tan() as f32 - 1.0) / ((std::f64::consts::PI * fc / rate).tan() as f32 + 1.0);
                    let mut v = *x + last * fb;
                    for s in ap.iter_mut() {
                        let y = k * v + *s;
                        *s = v - k * y;
                        v = y;
                    }
                    last = v;
                    *x = *x * (1.0 - mix) + v * mix;
                }
            });
        }
        other => return Err(format!("Effect '{other}' is not applicable")),
    }
    Ok(())
}

fn generate(p: &mut Project, id: &str, a: &Args) -> Result<(), String> {
    let rate = p.rate as f64;
    let (s0, s1) = p.sel_samples();
    let dur = if s1 > s0 && id != "dtmf" { (s1 - s0) as f64 / rate } else { a.f("duration", 30.0) };
    let n = (dur * rate).round().max(0.0) as usize;
    let mono: Vec<f32> = match id {
        "silence" => vec![0.0; n],
        "tone" => {
            let (w, f, amp) = (a.i("waveform", 0), a.f("freq", 440.0), a.f("amplitude", 0.8) as f32);
            let mut ph = 0.0f64;
            (0..n)
                .map(|_| {
                    let v = wave(w, ph) * amp;
                    ph = (ph + f / rate).fract();
                    v
                })
                .collect()
        }
        "chirp" => {
            let w = a.i("waveform", 0);
            let (f0, f1, a0, a1) = (a.f("f0", 440.0), a.f("f1", 1320.0), a.f("a0", 0.8), a.f("a1", 0.1));
            let log = a.i("interp", 0) == 1;
            let mut ph = 0.0f64;
            (0..n)
                .map(|i| {
                    let t = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
                    let (f, amp) = if log {
                        (f0 * (f1 / f0).powf(t), a0.max(1e-6) * (a1.max(1e-6) / a0.max(1e-6)).powf(t))
                    } else {
                        (f0 + (f1 - f0) * t, a0 + (a1 - a0) * t)
                    };
                    let v = wave(w, ph) * amp as f32;
                    ph = (ph + f / rate).fract();
                    v
                })
                .collect()
        }
        "noise" => {
            let amp = a.f("amplitude", 0.8) as f32;
            let mut rng = Rng(0x9E3779B97F4A7C15 ^ n as u64);
            match a.i("type", 0) {
                1 => {
                    let mut pk = Pink::default();
                    (0..n).map(|_| pk.tick(rng.next()) * amp).collect()
                }
                2 => {
                    let mut last = 0.0f32;
                    (0..n)
                        .map(|_| {
                            last = ((last + rng.next() * 0.02) / 1.02).clamp(-1.0, 1.0);
                            last * 3.5 * amp
                        })
                        .collect()
                }
                _ => (0..n).map(|_| rng.next() * amp).collect(),
            }
        }
        "dtmf" => {
            // Uses the selection-independent sequence "0123456789*#" style
            // keypad sweep; front ends pass "sequence" as a string.
            let seq = a.0.get("sequence").and_then(|v| v.as_str()).unwrap_or("0123456789").to_string();
            let amp = a.f("amplitude", 0.8) as f32;
            let tone = (a.f("tone", 0.1) * rate) as usize;
            let gap = (a.f("gap", 0.1) * rate) as usize;
            let mut out = vec![];
            for (k, ch) in seq.chars().enumerate() {
                if let Some((lo, hi)) = dtmf_pair(ch) {
                    if k > 0 {
                        out.extend(std::iter::repeat_n(0.0, gap));
                    }
                    for i in 0..tone {
                        let t = i as f64 / rate;
                        let v = ((2.0 * std::f64::consts::PI * lo * t).sin() + (2.0 * std::f64::consts::PI * hi * t).sin()) * 0.5;
                        out.push(v as f32 * amp);
                    }
                }
            }
            out
        }
        _ => return Err(format!("Unknown generator '{id}'")),
    };
    let len = mono.len() as i64;
    if !p.has_selected_audio() {
        let name = p.unique_name(match id {
            "tone" => "Tone",
            "chirp" => "Chirp",
            "noise" => "Noise",
            "dtmf" => "DTMF",
            _ => "Audio",
        });
        p.add_track(&name, 1).selected = true;
    }
    for t in p.selected_audio_mut() {
        let data = vec![mono.clone(); t.nchannels];
        if s1 > s0 {
            t.replace(s0, s1, data);
        } else {
            t.replace(s0, s0, data);
        }
    }
    p.sel1 = p.to_secs(s0 + len);
    Ok(())
}

fn wave(w: i64, ph: f64) -> f32 {
    use std::f64::consts::PI;
    (match w {
        1 => {
            if ph < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        2 => 2.0 * ph - 1.0,
        3 => 1.0 - 4.0 * (ph - 0.5).abs(),
        _ => (2.0 * PI * ph).sin(),
    }) as f32
}

fn dtmf_pair(c: char) -> Option<(f64, f64)> {
    let rows = [697.0, 770.0, 852.0, 941.0];
    let cols = [1209.0, 1336.0, 1477.0, 1633.0];
    let keys = ["123A", "456B", "789C", "*0#D"];
    for (r, row) in keys.iter().enumerate() {
        if let Some(cidx) = row.find(c.to_ascii_uppercase()) {
            return Some((rows[r], cols[cidx]));
        }
    }
    None
}

fn truncate_silence(d: Vec<Vec<f32>>, th: f32, min_d: usize, to: usize) -> Vec<Vec<f32>> {
    let n = d[0].len();
    let quiet: Vec<bool> = (0..n).map(|i| d.iter().all(|c| c[i].abs() < th)).collect();
    let mut keep = vec![true; n];
    let mut i = 0;
    while i < n {
        if quiet[i] {
            let s = i;
            while i < n && quiet[i] {
                i += 1;
            }
            if i - s >= min_d && i - s > to {
                // drop the middle of the silent run, keeping `to` samples
                let drop_from = s + to / 2;
                let drop_to = i - (to - to / 2);
                keep[drop_from..drop_to].iter_mut().for_each(|k| *k = false);
            }
        } else {
            i += 1;
        }
    }
    d.into_iter().map(|c| c.into_iter().zip(&keep).filter(|(_, k)| **k).map(|(v, _)| v).collect()).collect()
}
