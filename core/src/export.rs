//! Audio export: WAV, AIFF, FLAC, MP3 and Ogg Vorbis.
//!
//! [`formats`] describes every format and its options for the front ends'
//! Export dialogs (like the effect catalog); [`Options::from_json`] reads the
//! choices back, and [`write`] encodes planar `f32` channels to a file.

use serde_json::{json, Value};
use std::num::{NonZeroU32, NonZeroU8};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Wav,
    Aiff,
    Flac,
    Mp3,
    Ogg,
}

impl Format {
    pub const ALL: [Format; 5] = [Format::Wav, Format::Aiff, Format::Flac, Format::Mp3, Format::Ogg];

    pub fn id(self) -> &'static str {
        match self {
            Format::Wav => "wav",
            Format::Aiff => "aiff",
            Format::Flac => "flac",
            Format::Mp3 => "mp3",
            Format::Ogg => "ogg",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Format::Aiff => "aif",
            f => f.id(),
        }
    }

    pub fn from_id(id: &str) -> Option<Format> {
        let id = id.trim().trim_start_matches('.').to_ascii_lowercase();
        match id.as_str() {
            "aif" | "aiff" | "aifc" => Some(Format::Aiff),
            "oga" | "ogg" | "vorbis" => Some(Format::Ogg),
            _ => Format::ALL.into_iter().find(|f| f.id() == id),
        }
    }

    /// The format a file name asks for by its extension.
    pub fn from_path(path: &Path) -> Option<Format> {
        path.extension().and_then(|e| e.to_str()).and_then(Format::from_id)
    }
}

/// MP3 quality: LAME's presets, VBR levels, or a constant bit rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mp3Quality {
    /// VBR quality 0 (best) … 9.
    Vbr(u8),
    /// Constant bit rate in kbps.
    Cbr(u16),
}

impl Mp3Quality {
    fn parse(s: &str) -> Option<Mp3Quality> {
        if let Some(q) = s.strip_prefix('v') {
            return q.parse().ok().filter(|q| *q <= 9).map(Mp3Quality::Vbr);
        }
        let k: u16 = s.strip_prefix("cbr").unwrap_or(s).parse().ok()?;
        MP3_RATES.contains(&k).then_some(Mp3Quality::Cbr(k))
    }
}

const MP3_RATES: [u16; 11] = [32, 48, 64, 80, 96, 112, 128, 160, 192, 256, 320];

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub format: Format,
    /// WAV: 8 (unsigned), 16, 24 or 32 (float). AIFF and FLAC: 16 or 24.
    pub bits: u16,
    pub mp3: Mp3Quality,
    /// Ogg Vorbis quality, 0 … 10 (like oggenc's -q).
    pub ogg_quality: f32,
}

impl Default for Options {
    fn default() -> Self {
        Options { format: Format::Wav, bits: 16, mp3: Mp3Quality::Cbr(320), ogg_quality: 5.0 }
    }
}

impl Options {
    /// Reads `format` (or the path's extension), `bits`, `mp3` and
    /// `ogg_quality`. Values may be numbers or strings, as the dialogs send them.
    pub fn from_json(a: &Value, path: Option<&Path>) -> Result<Options, String> {
        let text = |k: &str| a.get(k).map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string()));
        let format = match text("format") {
            Some(f) => Format::from_id(&f).ok_or_else(|| format!("Unknown export format '{f}'."))?,
            None => path.and_then(Format::from_path).unwrap_or(Format::Wav),
        };
        let mut o = Options { format, ..Options::default() };
        if let Some(b) = text("bits") {
            let b: u16 = b.trim_end_matches('f').parse().map_err(|_| format!("Bad bit depth '{b}'."))?;
            let ok: &[u16] = match format {
                Format::Wav => &[8, 16, 24, 32],
                Format::Aiff | Format::Flac => &[16, 24],
                _ => &[16, 24, 32],
            };
            if !ok.contains(&b) {
                return Err(format!("{} can't be saved with {b}-bit samples.", format.id().to_uppercase()));
            }
            o.bits = b;
        }
        if let Some(q) = text("mp3") {
            o.mp3 = Mp3Quality::parse(&q).ok_or_else(|| format!("Bad MP3 quality '{q}'."))?;
        }
        if let Some(q) = text("ogg_quality") {
            let q: f32 = q.parse().map_err(|_| format!("Bad Ogg quality '{q}'."))?;
            o.ogg_quality = q.clamp(0.0, 10.0);
        }
        Ok(o)
    }
}

/// The formats and their options, for the Export dialogs:
/// `[{id, name, ext, options: [{key, label, default, choices: [{value, label}]}]}]`.
pub fn formats() -> Value {
    let choice = |v: &str, l: &str| json!({"value": v, "label": l});
    let bits = |choices: Vec<Value>, label: &str| json!({"key": "bits", "label": label, "default": "16", "choices": choices});
    let mut mp3 = vec![
        choice("cbr320", "Insane, 320 kbps"),
        choice("v0", "Extreme, 220–260 kbps"),
        choice("v2", "Standard, 170–210 kbps"),
        choice("v4", "Medium, 145–185 kbps"),
    ];
    for q in 0..=9 {
        mp3.push(choice(&format!("v{q}"), &format!("Variable, quality {q}{}", if q == 0 { " (best)" } else { "" })));
    }
    for k in MP3_RATES.iter().rev() {
        mp3.push(choice(&format!("cbr{k}"), &format!("Constant, {k} kbps")));
    }
    // The preset list repeats V0/V2/V4 under friendlier names; keep values unique.
    let mut seen = std::collections::HashSet::new();
    mp3.retain(|c| seen.insert(c["value"].as_str().unwrap().to_string()));
    let ogg: Vec<Value> = (0..=10)
        .rev()
        .map(|q| {
            let note = match q {
                10 => " (best)",
                5 => " (default, about 160 kbps)",
                0 => " (smallest)",
                _ => "",
            };
            choice(&q.to_string(), &format!("{q}{note}"))
        })
        .collect();
    json!([
        {"id": "wav", "name": "WAV (Microsoft)", "ext": "wav", "options": [bits(vec![
            choice("16", "Signed 16-bit PCM"), choice("24", "Signed 24-bit PCM"),
            choice("32", "32-bit float"), choice("8", "Unsigned 8-bit PCM")], "Encoding")]},
        {"id": "aiff", "name": "AIFF (Apple)", "ext": "aif", "options": [bits(vec![
            choice("16", "Signed 16-bit PCM"), choice("24", "Signed 24-bit PCM")], "Encoding")]},
        {"id": "flac", "name": "FLAC Files", "ext": "flac", "options": [bits(vec![
            choice("16", "16-bit"), choice("24", "24-bit")], "Bit Depth")]},
        {"id": "mp3", "name": "MP3 Files", "ext": "mp3", "options": [
            {"key": "mp3", "label": "Quality", "default": "cbr320", "choices": mp3}]},
        {"id": "ogg", "name": "Ogg Vorbis Files", "ext": "ogg", "options": [
            {"key": "ogg_quality", "label": "Quality", "default": "5", "choices": ogg}]},
    ])
}

/// Encodes planar channels (1 or 2, equal lengths) to `path`.
pub fn write(path: &Path, rate: u32, chans: &[Vec<f32>], o: &Options) -> Result<(), String> {
    if chans.is_empty() || chans.len() > 2 {
        return Err("Export needs one or two channels.".into());
    }
    match o.format {
        Format::Wav => crate::io::export_wav(path, rate, chans, o.bits),
        Format::Aiff => write_aiff(path, rate, chans, o.bits),
        Format::Flac => write_flac(path, rate, chans, o.bits),
        Format::Mp3 => write_mp3(path, rate, chans, o.mp3),
        Format::Ogg => write_ogg(path, rate, chans, o.ogg_quality),
    }
}

fn to_int(v: f32, bits: u16) -> i32 {
    let max = ((1i64 << (bits - 1)) - 1) as f32;
    (v.clamp(-1.0, 1.0) * max).round() as i32
}

// ---------------------------------------------------------------------------
// AIFF: big-endian PCM with the rate as an 80-bit extended float.
// ---------------------------------------------------------------------------

fn ext80(rate: u32) -> [u8; 10] {
    let mut out = [0u8; 10];
    if rate == 0 {
        return out;
    }
    let e = 31 - rate.leading_zeros(); // floor(log2(rate))
    let exp = 16383 + e as u16;
    let mant = (rate as u64) << (63 - e);
    out[0..2].copy_from_slice(&exp.to_be_bytes());
    out[2..10].copy_from_slice(&mant.to_be_bytes());
    out
}

fn write_aiff(path: &Path, rate: u32, chans: &[Vec<f32>], bits: u16) -> Result<(), String> {
    let n = chans[0].len();
    let bytes = (bits / 8) as usize;
    let data_len = n * chans.len() * bytes;
    let mut out = Vec::with_capacity(54 + data_len + 1);
    let ssnd_len = 8 + data_len;
    let form_len = 4 + (8 + 18) + (8 + ssnd_len) + (ssnd_len & 1);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&(form_len as u32).to_be_bytes());
    out.extend_from_slice(b"AIFF");
    out.extend_from_slice(b"COMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&(chans.len() as u16).to_be_bytes());
    out.extend_from_slice(&(n as u32).to_be_bytes());
    out.extend_from_slice(&bits.to_be_bytes());
    out.extend_from_slice(&ext80(rate));
    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&(ssnd_len as u32).to_be_bytes());
    out.extend_from_slice(&[0; 8]); // offset, block size
    for i in 0..n {
        for c in chans {
            let v = to_int(c[i], bits).to_be_bytes();
            out.extend_from_slice(&v[4 - bytes..]);
        }
    }
    if ssnd_len & 1 == 1 {
        out.push(0);
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// FLAC (flacenc, pure Rust).
// ---------------------------------------------------------------------------

fn write_flac(path: &Path, rate: u32, chans: &[Vec<f32>], bits: u16) -> Result<(), String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let n = chans[0].len();
    let mut samples = Vec::with_capacity(n * chans.len());
    for i in 0..n {
        for c in chans {
            samples.push(to_int(c[i], bits));
        }
    }
    let config = flacenc::config::Encoder::default().into_verified().map_err(|e| format!("FLAC settings: {e:?}"))?;
    let source = flacenc::source::MemSource::from_samples(&samples, chans.len(), bits as usize, rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| format!("FLAC encoding failed: {e:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).map_err(|e| format!("FLAC encoding failed: {e:?}"))?;
    let mut bytes = sink.as_slice().to_vec();
    // flacenc records the short last block as the minimum block size, which
    // marks the stream as variable-block-size and confuses some decoders. The
    // spec excludes the last block, so in a fixed-size stream min = max.
    if bytes.len() > 12 && &bytes[0..4] == b"fLaC" && bytes[4] & 0x7f == 0 {
        let (lo, hi) = bytes.split_at_mut(10);
        lo[8..10].copy_from_slice(&hi[0..2]);
    }
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// MP3 (LAME).
// ---------------------------------------------------------------------------

fn write_mp3(path: &Path, rate: u32, chans: &[Vec<f32>], q: Mp3Quality) -> Result<(), String> {
    use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushGap, MonoPcm, Quality, VbrMode};
    let err = |e: &dyn std::fmt::Debug| format!("MP3 encoding failed: {e:?}");
    let mut b = Builder::new().ok_or("MP3 encoder could not start.")?;
    b.set_num_channels(chans.len() as u8).map_err(|e| err(&e))?;
    b.set_sample_rate(rate).map_err(|e| err(&e))?;
    b.set_quality(Quality::Best).map_err(|e| err(&e))?;
    match q {
        Mp3Quality::Cbr(k) => {
            let br = match k {
                32 => Bitrate::Kbps32,
                48 => Bitrate::Kbps48,
                64 => Bitrate::Kbps64,
                80 => Bitrate::Kbps80,
                96 => Bitrate::Kbps96,
                112 => Bitrate::Kbps112,
                128 => Bitrate::Kbps128,
                160 => Bitrate::Kbps160,
                192 => Bitrate::Kbps192,
                256 => Bitrate::Kbps256,
                _ => Bitrate::Kbps320,
            };
            b.set_vbr_mode(VbrMode::Off).map_err(|e| err(&e))?;
            b.set_brate(br).map_err(|e| err(&e))?;
            b.set_to_write_vbr_tag(true).map_err(|e| err(&e))?;
        }
        Mp3Quality::Vbr(v) => {
            let vq = [
                Quality::Best,
                Quality::SecondBest,
                Quality::NearBest,
                Quality::VeryNice,
                Quality::Nice,
                Quality::Good,
                Quality::Decent,
                Quality::Ok,
                Quality::SecondWorst,
                Quality::Worst,
            ][v.min(9) as usize];
            b.set_vbr_mode(VbrMode::Mtrh).map_err(|e| err(&e))?;
            b.set_vbr_quality(vq).map_err(|e| err(&e))?;
            b.set_to_write_vbr_tag(true).map_err(|e| err(&e))?;
        }
    }
    let mut enc = b.build().map_err(|e| err(&e))?;
    let mut out: Vec<u8> = Vec::new();
    // Feed in blocks so the output buffer stays modest.
    let block = 1 << 16;
    let n = chans[0].len();
    let mut i = 0;
    while i < n {
        let j = (i + block).min(n);
        out.reserve(mp3lame_encoder::max_required_buffer_size(j - i));
        if chans.len() == 2 {
            enc.encode_to_vec(DualPcm { left: &chans[0][i..j], right: &chans[1][i..j] }, &mut out).map_err(|e| err(&e))?;
        } else {
            enc.encode_to_vec(MonoPcm(&chans[0][i..j]), &mut out).map_err(|e| err(&e))?;
        }
        i = j;
    }
    out.reserve(7200);
    enc.flush_to_vec::<FlushGap>(&mut out).map_err(|e| err(&e))?;
    // The first frame holds the Xing/Info LAME tag: the length, seek table and
    // encoder delay (for gapless playback). LAME can only fill it in now.
    {
        let mut tag = Vec::with_capacity(enc.lame_tag_size().max(1));
        if let Some(len) = enc.lame_tag_encode_to_vec(&mut tag) {
            let len = len.get();
            if len <= out.len() {
                out[..len].copy_from_slice(&tag[..len]);
            }
        }
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Ogg Vorbis (libvorbis, aoTuV).
// ---------------------------------------------------------------------------

fn write_ogg(path: &Path, rate: u32, chans: &[Vec<f32>], quality: f32) -> Result<(), String> {
    use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};
    let err = |e: vorbis_rs::VorbisError| format!("Ogg Vorbis encoding failed: {e}");
    let file = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    let serial = rate ^ (chans[0].len() as u32).rotate_left(13) ^ 0x5341_4e43;
    let mut b = VorbisEncoderBuilder::new_with_serial(
        NonZeroU32::new(rate).ok_or("Bad sample rate")?,
        NonZeroU8::new(chans.len() as u8).ok_or("No channels")?,
        file,
        serial as i32,
    );
    b.bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
        // libvorbis takes -0.1 … 1.0; the dialog uses oggenc's 0 … 10.
        target_quality: (quality / 10.0).clamp(-0.1, 1.0),
    });
    let mut enc = b.build().map_err(err)?;
    let n = chans[0].len();
    let block = 4096;
    let mut i = 0;
    while i < n {
        let j = (i + block).min(n);
        let blocks: Vec<&[f32]> = chans.iter().map(|c| &c[i..j]).collect();
        enc.encode_audio_block(&blocks).map_err(err)?;
        i = j;
    }
    let mut w = enc.finish().map_err(err)?;
    std::io::Write::flush(&mut w).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, secs: f32, stereo: bool) -> Vec<Vec<f32>> {
        let n = (rate as f32 * secs) as usize;
        let l: Vec<f32> = (0..n).map(|i| 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin()).collect();
        let r: Vec<f32> = (0..n).map(|i| 0.3 * (i as f32 * 660.0 * std::f32::consts::TAU / rate as f32).sin()).collect();
        if stereo {
            vec![l, r]
        } else {
            vec![l]
        }
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    #[test]
    fn every_format_round_trips() {
        let dir = std::env::temp_dir().join(format!("sonance-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cases: Vec<(Options, bool, u32)> = vec![
            (Options { format: Format::Wav, bits: 24, ..Default::default() }, true, 48_000),
            (Options { format: Format::Wav, bits: 8, ..Default::default() }, false, 22_050),
            (Options { format: Format::Aiff, bits: 16, ..Default::default() }, true, 44_100),
            (Options { format: Format::Aiff, bits: 24, ..Default::default() }, false, 96_000),
            (Options { format: Format::Flac, bits: 16, ..Default::default() }, true, 44_100),
            (Options { format: Format::Flac, bits: 24, ..Default::default() }, false, 48_000),
            (Options { format: Format::Mp3, mp3: Mp3Quality::Cbr(192), ..Default::default() }, true, 44_100),
            (Options { format: Format::Mp3, mp3: Mp3Quality::Vbr(2), ..Default::default() }, false, 48_000),
            (Options { format: Format::Ogg, ogg_quality: 5.0, ..Default::default() }, true, 44_100),
        ];
        for (i, (o, stereo, rate)) in cases.into_iter().enumerate() {
            let src = tone(rate, 1.0, stereo);
            let path = dir.join(format!("t{i}.{}", o.format.ext()));
            write(&path, rate, &src, &o).unwrap_or_else(|e| panic!("{:?}: {e}", o.format));
            let d = crate::io::import_audio(&path).unwrap_or_else(|e| panic!("{:?} {} bits: {e}", o.format, o.bits));
            assert_eq!(d.rate, rate, "{:?}", o.format);
            assert_eq!(d.channels.len(), src.len(), "{:?}", o.format);
            let lossy = matches!(o.format, Format::Mp3 | Format::Ogg);
            let n = d.channels[0].len() as i64;
            let slack = if lossy { 3000 } else { 0 };
            assert!((n - src[0].len() as i64).abs() <= slack, "{:?}: {n} vs {}", o.format, src[0].len());
            for (c, s) in d.channels.iter().zip(&src) {
                let (a, b) = (rms(c), rms(s));
                assert!((a - b).abs() < 0.03, "{:?} level {a} vs {b}", o.format);
                if !lossy {
                    let tol = if o.bits == 8 { 0.01 } else { 1e-3 };
                    let err = c.iter().zip(s).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
                    assert!(err < tol, "{:?} {} bits: max error {err}", o.format, o.bits);
                }
            }
        }
        // SONANCE_KEEP_EXPORTS=1 keeps the files to check with other decoders.
        if std::env::var_os("SONANCE_KEEP_EXPORTS").is_none() {
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn options_from_dialog_json() {
        let o = Options::from_json(&json!({"format": "mp3", "mp3": "v2"}), None).unwrap();
        assert_eq!((o.format, o.mp3), (Format::Mp3, Mp3Quality::Vbr(2)));
        let o = Options::from_json(&json!({"bits": 24}), Some(Path::new("a.FLAC"))).unwrap();
        assert_eq!((o.format, o.bits), (Format::Flac, 24));
        assert!(Options::from_json(&json!({"format": "aiff", "bits": "32"}), None).is_err());
        assert!(Options::from_json(&json!({"format": "opus"}), None).is_err());
        assert_eq!(Options::from_json(&json!({}), Some(Path::new("x.aif"))).unwrap().format, Format::Aiff);
        let f = formats();
        assert_eq!(f.as_array().unwrap().len(), Format::ALL.len());
        for fmt in f.as_array().unwrap() {
            for opt in fmt["options"].as_array().unwrap() {
                let d = opt["default"].as_str().unwrap();
                assert!(opt["choices"].as_array().unwrap().iter().any(|c| c["value"] == d), "{opt}");
                let mut a = json!({"format": fmt["id"]});
                a[opt["key"].as_str().unwrap()] = json!(d);
                Options::from_json(&a, None).unwrap();
            }
        }
    }
}
