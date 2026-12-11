//! Print the key, tempo and chords that Sonance detects in WAV files.
//!
//!     cargo run --release --example analyze -- song.wav [more.wav …]

fn main() {
    for path in std::env::args().skip(1) {
        let mut r = match hound::WavReader::open(&path) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{path}: {e}");
                continue;
            }
        };
        let spec = r.spec();
        let ch = spec.channels as usize;
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap_or(0.0)).collect(),
            hound::SampleFormat::Int => {
                let scale = (1i64 << (spec.bits_per_sample - 1)) as f32;
                r.samples::<i32>().map(|s| s.unwrap_or(0) as f32 / scale).collect()
            }
        };
        let mono: Vec<f32> = samples.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
        let a = sonance_core::music::analyze(&mono, spec.sample_rate);
        let key = a.key.unwrap_or(sonance_core::music::Key { tonic: 0, minor: false });
        let chords: Vec<String> = a
            .chords
            .iter()
            .map(|c| format!("{}@{:.1}", c.chord.map(|x| key.chord_name(x)).unwrap_or("N".into()), c.t0))
            .collect();
        println!(
            "{}\t{}\t{:.1}\t{:.2}\t{}",
            std::path::Path::new(&path).file_stem().unwrap().to_string_lossy(),
            a.key.map(|k| k.name()).unwrap_or("-".into()),
            a.tempo,
            a.key_confidence,
            chords.join(" ")
        );
    }
}
