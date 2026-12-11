//! Immutable sample buffers with a precomputed min/max/RMS summary used for
//! fast waveform drawing at any zoom level. Buffers are shared via `Arc`, so
//! cloning a project (for undo history or the audio thread) is cheap.

use std::sync::Arc;

/// Samples per summary block.
pub const BLOCK: usize = 256;

#[derive(Debug, Clone, Copy, Default)]
pub struct Summary {
    pub min: f32,
    pub max: f32,
    /// Sum of squares across the block (for RMS).
    pub sumsq: f32,
}

#[derive(Debug)]
pub struct SampleBuf {
    pub data: Vec<f32>,
    pub summary: Vec<Summary>,
}

impl SampleBuf {
    pub fn new(data: Vec<f32>) -> Arc<SampleBuf> {
        let summary = data
            .chunks(BLOCK)
            .map(|c| {
                let mut s = Summary { min: f32::MAX, max: f32::MIN, sumsq: 0.0 };
                for &v in c {
                    s.min = s.min.min(v);
                    s.max = s.max.max(v);
                    s.sumsq += v * v;
                }
                s
            })
            .collect();
        Arc::new(SampleBuf { data, summary })
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Min, max and sum of squares over `[a, b)`, using the block summary for
    /// whole blocks and raw samples for the ragged ends.
    pub fn range_stats(&self, a: usize, b: usize) -> (f32, f32, f32, usize) {
        let b = b.min(self.data.len());
        if a >= b {
            return (0.0, 0.0, 0.0, 0);
        }
        let (mut mn, mut mx, mut sq) = (f32::MAX, f32::MIN, 0.0f32);
        let first_full = a.div_ceil(BLOCK);
        let last_full = b / BLOCK;
        if b - a < BLOCK * 2 || first_full >= last_full {
            for &v in &self.data[a..b] {
                mn = mn.min(v);
                mx = mx.max(v);
                sq += v * v;
            }
        } else {
            for &v in &self.data[a..first_full * BLOCK] {
                mn = mn.min(v);
                mx = mx.max(v);
                sq += v * v;
            }
            for s in &self.summary[first_full..last_full] {
                mn = mn.min(s.min);
                mx = mx.max(s.max);
                sq += s.sumsq;
            }
            for &v in &self.data[last_full * BLOCK..b] {
                mn = mn.min(v);
                mx = mx.max(v);
                sq += v * v;
            }
        }
        (mn, mx, sq, b - a)
    }
}
