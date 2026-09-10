//! ⛔⛔ **CAN WAVELYNE'S DSP RUN IN A BROWSER, AND DOES IT SOUND THE SAME?**
//!
//! TASK-098A. ▶ **Two questions, and the second one is the one that decides.**
//! A voice count is a performance answer and can be worked on. Output that
//! differs from native is a **different instrument under the same name** — the
//! failure the `synth/` fork gate exists to prevent, arriving through a door
//! nobody was watching.
//!
//! ⚠ **No `wasm-bindgen`, and that is deliberate.** The exports below are raw
//! `extern "C"` over linear memory, which is what an `AudioWorklet` can use
//! directly — `WebAssembly.instantiate` and a `Float32Array` over
//! `instance.exports.memory.buffer`. A binding generator would add a dependency
//! and a JS glue layer to a spike whose whole job is to be measured.
//!
//! ⛔ **One source, two worlds.** The same `render_into` is called by the WASM
//! export and by the native parity check, so a difference between them is a
//! difference in the *platform*, never in the harness.

#![allow(unsafe_code)]

use wavelyne_dsp::device::{Block, Context, NoteMessage, TimedNote};

/// ⛔ **The instrument under test.**
///
/// ⚠ **A modelled `Crucible` instrument, not a sampler**, because the question
/// is whether the *synthesis* runs — a sampler would mostly measure memory
/// bandwidth. `factory.grandpiano` is one of the two most expensive engines on
/// the roster, which is the honest test.
pub const INSTRUMENT: &str = "factory.grandpiano";

/// The rate everything here runs at.
pub const RATE: f64 = 48_000.0;

/// ⛔ **128 frames**, which is the block an `AudioWorklet` gets. Not a choice.
pub const BLOCK: usize = 128;

/// Planar stereo, so a block is this long.
pub const SAMPLES: usize = BLOCK * 2;

/// ⛔ **Render `voices` notes for `blocks` blocks**, and answer the last block.
///
/// ⚠ **The same function on both sides**, so a difference is the platform's.
#[must_use]
pub fn render_into(voices: usize, blocks: usize, out: &mut [f64]) -> bool {
    let Some(mut device) = wavelyne_dsp::registry::build(INSTRUMENT, RATE, BLOCK) else {
        return false;
    };

    // ⚠ A chord walking up from middle C, so every voice is a different
    // pitch — `voices` copies of one note would let a synth collapse them.
    let notes: Vec<TimedNote> = (0..voices)
        .map(|index| TimedNote {
            frame: 0,
            #[allow(clippy::cast_possible_truncation)]
            message: NoteMessage::On {
                note: 60 + (index % 40) as u8,
                velocity: 0.8,
            },
        })
        .collect();

    let mut scratch = [0.0_f64; SAMPLES];
    for block in 0..blocks {
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            ..Context::default()
        };
        // ⛔ Notes on the FIRST block only. A synth re-triggered every block is
        // measuring its attack, not its voices.
        let arriving: &[TimedNote] = if block == 0 { &notes } else { &[] };
        let mut split = Block::split_with_notes(&mut scratch, arriving, context);
        device.process(&mut split);
    }

    let room = out.len().min(SAMPLES);
    out[..room].copy_from_slice(&scratch[..room]);
    true
}

// ─────────────────────────────────────────────────────────────────────────────
// The WASM face
// ─────────────────────────────────────────────────────────────────────────────

/// Where a rendered block is left, for JavaScript to read.
static mut OUTPUT: [f64; SAMPLES] = [0.0; SAMPLES];

/// ⛔ **Where the block is.** A byte offset into linear memory.
///
/// # Safety
/// Reading `SAMPLES` `f64`s from here is what this address is for.
#[no_mangle]
pub extern "C" fn output_ptr() -> u32 {
    // ⚠ `addr_of` rather than a reference: a `&mut` to a `static mut` is UB even
    // for one instant, and this only needs the address.
    core::ptr::addr_of!(OUTPUT) as u32
}

/// How many `f64`s are there.
#[no_mangle]
pub extern "C" fn output_len() -> u32 {
    SAMPLES as u32
}

/// ⛔ **Render, and answer 1 for success.**
///
/// # Safety
/// Single-threaded by construction: an `AudioWorklet` has one thread and calls
/// this from it. Nothing else touches `OUTPUT`.
#[no_mangle]
pub extern "C" fn render(voices: u32, blocks: u32) -> u32 {
    let out = unsafe { &mut *core::ptr::addr_of_mut!(OUTPUT) };
    u32::from(render_into(voices as usize, blocks as usize, out))
}

/// ⛔ **Is the instrument even in this build?** For a harness that wants to fail
/// with a sentence rather than with zeros.
#[no_mangle]
pub extern "C" fn instrument_exists() -> u32 {
    u32::from(wavelyne_dsp::registry::build(INSTRUMENT, RATE, BLOCK).is_some())
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ THE VOICE COUNT — build once, render many
// ─────────────────────────────────────────────────────────────────────────────
//
// ⚠ **`render_into` rebuilds the instrument every call**, which is right for the
// parity check — one function, two worlds, no state carried between them — and
// completely wrong for a performance measurement. `registry::build` allocates
// wavetables; timing it would be timing the constructor.

/// The instrument, built once.
static mut VOICE: Option<Box<dyn wavelyne_dsp::device::StockDevice>> = None;
/// Its scratch block.
static mut SCRATCH: [f64; SAMPLES] = [0.0; SAMPLES];

/// ⛔ **Build the instrument and sound `voices` notes.** Answers 1 for success.
///
/// # Safety
/// Single-threaded by construction — an `AudioWorklet` has one thread.
#[no_mangle]
pub extern "C" fn prepare(voices: u32) -> u32 {
    let Some(mut device) = wavelyne_dsp::registry::build(INSTRUMENT, RATE, BLOCK) else {
        return 0;
    };

    let notes: Vec<TimedNote> = (0..voices as usize)
        .map(|index| TimedNote {
            frame: 0,
            #[allow(clippy::cast_possible_truncation)]
            message: NoteMessage::On {
                note: 60 + (index % 40) as u8,
                velocity: 0.8,
            },
        })
        .collect();

    let scratch = unsafe { &mut *core::ptr::addr_of_mut!(SCRATCH) };
    scratch.fill(0.0);
    let context = Context {
        sample_rate: RATE,
        ..Context::default()
    };
    let mut split = Block::split_with_notes(scratch, &notes, context);
    device.process(&mut split);

    unsafe {
        *core::ptr::addr_of_mut!(VOICE) = Some(device);
    }
    1
}

/// ⛔ **One block through the prepared instrument.** The thing being timed.
///
/// # Safety
/// See [`prepare`].
#[no_mangle]
pub extern "C" fn render_block() -> u32 {
    let held = unsafe { &mut *core::ptr::addr_of_mut!(VOICE) };
    let Some(device) = held.as_mut() else {
        return 0;
    };
    let scratch = unsafe { &mut *core::ptr::addr_of_mut!(SCRATCH) };
    scratch.fill(0.0);
    let context = Context {
        sample_rate: RATE,
        ..Context::default()
    };
    let mut split = Block::split_with_notes(scratch, &[], context);
    device.process(&mut split);
    1
}

/// ⚠ The peak of the last block, so a harness can prove it rendered SOUND —
/// a benchmark over silence measures an early return.
///
/// # Safety
/// See [`prepare`].
#[no_mangle]
pub extern "C" fn last_peak() -> f64 {
    let scratch = unsafe { &*core::ptr::addr_of!(SCRATCH) };
    scratch.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()))
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ THE MATHS PROBE — TASK-098D
// ─────────────────────────────────────────────────────────────────────────────
//
// ▶ **`parity.mjs` says the two builds disagree; this says WHY, and whether the
// proposed remedy actually works.** Two sweeps over the same inputs: one
// through `std`'s inherent `f32` methods, one through the `libm` crate. Run the
// same way native and as WASM.
//
// ⚠ **The prediction, stated before the run**: the `std` sweep differs across
// the two targets — because `wasm32-unknown-unknown` has Rust's own port and
// Windows calls the MSVC CRT — and the `libm` sweep is bit-identical, because
// it is the same Rust source compiled twice.
//
// ⛔ **If the `libm` sweep also differs, TASK-098D's whole premise is wrong**
// and the remedy would not have worked. That is the point of measuring it
// rather than assuming.

/// The inputs, chosen to cover the ranges the DSP actually uses: phase for the
/// oscillators, decibels for the gain maths, ratios for the filters.
fn probe_inputs() -> [f32; 16] {
    [
        0.1, 0.5, 1.0, 1.5, 2.0, 3.14159, 6.28318, 12.5, 0.001, 0.017_453, 440.0, 0.707_106_8,
        1e-4, 0.25, 0.75, 20_000.0,
    ]
}

/// ⛔⛔ **RAW BIT PATTERNS, NOT VALUES.**
///
/// ▶ **"Bit-identical" is the claim, so the comparison is on bits.** A `u32`
/// fits in an `f64` exactly, so the answer crosses to JavaScript unchanged — and
/// `inf` and `NaN`, which the sweep does produce at its extremes, carry across
/// as ordinary integers instead of tokens no JSON parser accepts.
fn probe_into(use_libm: bool, out: &mut [f64]) -> usize {
    let mut n = 0;
    let put = |value: f32, out: &mut [f64], n: &mut usize| {
        if *n < out.len() {
            out[*n] = f64::from(value.to_bits());
            *n += 1;
        }
    };
    for x in probe_inputs() {
        if use_libm {
            put(libm::sinf(x), out, &mut n);
            put(libm::cosf(x), out, &mut n);
            put(libm::expf(x), out, &mut n);
            put(libm::powf(x, 1.5), out, &mut n);
            put(libm::log10f(x), out, &mut n);
            put(libm::tanhf(x), out, &mut n);
            put(libm::logf(x), out, &mut n);
            put(libm::exp2f(x), out, &mut n);
        } else {
            put(x.sin(), out, &mut n);
            put(x.cos(), out, &mut n);
            put(x.exp(), out, &mut n);
            put(x.powf(1.5), out, &mut n);
            put(x.log10(), out, &mut n);
            put(x.tanh(), out, &mut n);
            put(x.ln(), out, &mut n);
            put(x.exp2(), out, &mut n);
        }
    }
    n
}

/// ⛔ **Run one sweep into `OUTPUT`.** `0` = `std`, `1` = `libm`. Answers how
/// many values were written.
///
/// # Safety
/// Single-threaded, like `render`. Nothing else touches `OUTPUT`.
#[no_mangle]
pub extern "C" fn probe(use_libm: u32) -> u32 {
    let out = unsafe { &mut *core::ptr::addr_of_mut!(OUTPUT) };
    probe_into(use_libm == 1, out) as u32
}

/// The native half, for the harness to compare against.
#[must_use]
pub fn probe_native(use_libm: bool) -> Vec<f64> {
    let mut out = vec![0.0_f64; SAMPLES];
    let n = probe_into(use_libm, &mut out);
    out.truncate(n);
    out
}
