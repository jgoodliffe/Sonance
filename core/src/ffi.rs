//! C ABI. Deliberately small: every edit/effect/transport action goes through
//! `sn_command` (name + JSON args), state comes back as JSON from `sn_query`,
//! and only the per-frame hot paths (waveform, spectrogram, playhead, meters)
//! have dedicated functions. Usable from Swift, C# (P/Invoke for WinUI), C++.
//!
//! Strings returned by this API must be released with `sn_string_free`.

use crate::engine::Engine;
use serde_json::Value;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub struct SnEngine(Engine);

fn cstr<'a>(p: *const c_char) -> &'a str {
    if p.is_null() {
        return "";
    }
    unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("")
}

fn owned(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).unwrap().into_raw()
}

fn args(p: *const c_char) -> Value {
    let s = cstr(p);
    if s.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(s).unwrap_or(Value::Null)
    }
}

#[no_mangle]
pub extern "C" fn sn_engine_new() -> *mut SnEngine {
    Box::into_raw(Box::new(SnEngine(Engine::new())))
}

/// # Safety
/// `e` must come from `sn_engine_new` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn sn_engine_free(e: *mut SnEngine) {
    if !e.is_null() {
        drop(Box::from_raw(e));
    }
}

/// Run a command. Returns 0 on success; on failure returns -1 and the error
/// message is available from `sn_last_error`. If `result` is non-null and the
/// command produced a value, it receives a JSON string to free.
///
/// # Safety
/// `e` must be a live engine; strings must be NUL-terminated UTF-8.
#[no_mangle]
pub unsafe extern "C" fn sn_command(e: *mut SnEngine, name: *const c_char, json: *const c_char, result: *mut *mut c_char) -> i32 {
    let eng = &mut (*e).0;
    let r = catch_unwind(AssertUnwindSafe(|| eng.command(cstr(name), &args(json))));
    finish(eng, r, result)
}

/// Run a read-only query (e.g. "state", "catalog", "history", "spectrum").
///
/// # Safety
/// As for `sn_command`.
#[no_mangle]
pub unsafe extern "C" fn sn_query(e: *mut SnEngine, name: *const c_char, json: *const c_char, result: *mut *mut c_char) -> i32 {
    let eng = &mut (*e).0;
    let r = catch_unwind(AssertUnwindSafe(|| eng.query(cstr(name), &args(json))));
    finish(eng, r, result)
}

unsafe fn finish(eng: &mut Engine, r: std::thread::Result<Result<Value, String>>, result: *mut *mut c_char) -> i32 {
    match r {
        Ok(Ok(v)) => {
            if !result.is_null() {
                *result = owned(v.to_string());
            }
            0
        }
        Ok(Err(msg)) => {
            eng.last_error = msg;
            -1
        }
        Err(_) => {
            eng.last_error = "Internal error".into();
            -1
        }
    }
}

/// # Safety
/// `e` must be a live engine.
#[no_mangle]
pub unsafe extern "C" fn sn_last_error(e: *mut SnEngine) -> *mut c_char {
    owned((*e).0.last_error.clone())
}

/// # Safety
/// `s` must come from this library.
#[no_mangle]
pub unsafe extern "C" fn sn_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

/// Per-pixel waveform columns for one channel. Arrays must hold `width` floats.
/// Columns without audio are NaN.
///
/// # Safety
/// `e` live; output pointers valid for `width` floats.
#[no_mangle]
pub unsafe extern "C" fn sn_waveform(
    e: *mut SnEngine,
    track_id: u64,
    channel: i32,
    t0: f64,
    seconds_per_pixel: f64,
    width: i32,
    out_min: *mut f32,
    out_max: *mut f32,
    out_rms: *mut f32,
) {
    let w = width.max(0) as usize;
    if w == 0 {
        return;
    }
    let (mn, mx, rm) = (
        std::slice::from_raw_parts_mut(out_min, w),
        std::slice::from_raw_parts_mut(out_max, w),
        std::slice::from_raw_parts_mut(out_rms, w),
    );
    (*e).0.waveform(track_id, channel.max(0) as usize, t0, seconds_per_pixel.max(1e-9), mn, mx, rm);
}

/// Spectrogram magnitudes in dB, `width*height` floats, row 0 = Nyquist.
///
/// # Safety
/// `e` live; `out` valid for `width*height` floats.
#[no_mangle]
pub unsafe extern "C" fn sn_spectrogram(e: *mut SnEngine, track_id: u64, channel: i32, t0: f64, seconds_per_pixel: f64, width: i32, height: i32, out: *mut f32) {
    let (w, h) = (width.max(0) as usize, height.max(0) as usize);
    if w == 0 || h == 0 {
        return;
    }
    let o = std::slice::from_raw_parts_mut(out, w * h);
    (*e).0.spectrogram(track_id, channel.max(0) as usize, t0, seconds_per_pixel.max(1e-9), w, h, o);
}

/// Transport status for the UI timer. Fills `out[0..6]` with:
/// playhead seconds, playing (0/1), paused, recording, recorded seconds, reserved.
/// `meters[0..4]` = output L, R, input L, R peaks (linear).
///
/// # Safety
/// `e` live; `out` holds 6 doubles; `meters` holds 4 floats.
#[no_mangle]
pub unsafe extern "C" fn sn_transport(e: *mut SnEngine, out: *mut f64, meters: *mut f32) {
    use std::sync::atomic::Ordering::Relaxed;
    let eng = &mut (*e).0;
    eng.poll();
    let sh = &eng.audio.shared;
    let o = std::slice::from_raw_parts_mut(out, 6);
    o[0] = eng.audio.position();
    o[1] = sh.playing.load(Relaxed) as i32 as f64;
    o[2] = sh.paused.load(Relaxed) as i32 as f64;
    o[3] = sh.recording.load(Relaxed) as i32 as f64;
    o[4] = eng.recorded_secs();
    o[5] = 0.0;
    let m = std::slice::from_raw_parts_mut(meters, 4);
    m.copy_from_slice(&eng.audio.meters());
}
