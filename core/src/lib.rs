//! sonance-core: the portable heart of Sonance, an open-source audio editor.
//! Platform front ends (SwiftUI on macOS, WinUI on Windows) link this crate
//! through the C ABI in `ffi.rs` / `include/sonance.h`.

pub mod audio;
pub mod buffer;
pub mod dsp;
pub mod effects;
pub mod engine;
pub mod ffi;
pub mod io;
pub mod export;
pub mod music;
pub mod project;

pub use engine::Engine;
