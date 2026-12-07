//! # `wavelyne-wavetable` — Wavelyne Wavetable's engine
//!
//! ⛔⛔ **Phase M14** (TASK-661, TASK-662, TASK-667; `build-prompts-guide.md` § F-44): the engine
//! of Wavelyne's flagship synth. `wavelyne_dsp::devices::wavetable` is the stock device that
//! hosts it; this crate is everything that does not need the rest of the DSP crate.
//!
//! ## What it is
//!
//! - **A fixed pool of [`MAX_VOICES`] voices** sized at [`Engine::prepare`] (and [`TAIL_SLOTS`]
//!   more where a stolen voice fades out under the note that took its place), playing **poly,
//!   mono or legato**, with **portamento on a curve**, always or only between overlapping notes.
//!   A voice is stolen **quietest released voice first**, then the oldest held one.
//! - **Three main oscillators, a sub and a noise source** ([`osc`]). Each main oscillator is one
//!   of five kinds ([`osc::KindId`]); this crate builds the wavetable kind, and the other four
//!   are a seam each. Every oscillator runs **unison to [`MAX_UNISON`]** ([`unison`]): detune
//!   by five spreads, blend, width, stacking, and spreads of table position and warp.
//! - **Wavetables of 2,048-sample frames** ([`table`]) with band-limited mip levels built off
//!   the audio thread, read between frames smoothly, through **two warp slots** per oscillator
//!   ([`warp`]): sync, bends, pulse width, skews, flip, mirror, four remaps, quantize, odd/even,
//!   phase distortion, FM / PM / AM / ring from another source, two filters and fourteen
//!   distortions — each a small pure function.
//! - **The mixer** ([`mixer`]): every source's level and pan to filter 1, filter 2 (series or
//!   parallel), straight to the main path or direct; two effect buses and the master, each an
//!   [`mixer::EffectChain`] the rack fills.
//! - **Modulation** ([`modulation`]): sources and a matrix applied at a fixed control rate
//!   ([`TICK`]) counted in each voice's own samples, so the sound never depends on how the host
//!   splits the stream.
//! - **The seams** later builders fill, each a trait or a registry in its own module with a
//!   placeholder that works: [`osc::OscKind`], [`filter::FilterModel`], the modulation sources,
//!   [`note_stage::NoteStage`], [`tuning::Tuning`], [`mixer::EffectChain`], the state blob's
//!   sections ([`state`]) and the parameter blocks ([`params`]). `SEAMS.md` beside this crate's
//!   manifest is the builders' map.
//!
//! ## ⛔ The audio thread
//!
//! [`Engine::render`] allocates nothing, frees nothing, locks nothing and cannot panic on its
//! input. Tables arrive as `Arc`s through [`Engine::set_table`] off the audio thread, and the old
//! one leaves on the caller's thread (`wavelyne-audio`'s `audio_thread.rs` counts both).
//!
//! ## ⛔ The clean-room rule
//!
//! Features and behaviour matched from public manuals only; every mode, warp and shape is named
//! here in our own plain English; no table, preset or code of any other product.

#![forbid(unsafe_code)]

pub mod event;
pub mod face;
pub mod filter;
pub mod halfband;
pub mod layers;
pub mod mixer;
pub mod modulation;
pub mod noise;
pub mod note_stage;
pub mod osc;
pub mod params;
pub mod state;
pub mod table;
pub mod tuning;
pub mod unison;
pub mod warp;

mod engine;
mod voice;

#[cfg(test)]
mod testing;

#[cfg(test)]
mod playing_tests;

pub use engine::{Engine, Glance};

/// ⛔ **How many notes can sound at once** — the owner's answer to TASK-660 (2026-11-12).
pub const MAX_VOICES: usize = 32;

/// ⛔ **The slots a stolen voice fades out in**, beyond [`MAX_VOICES`].
///
/// ▶ A stolen voice cut dead clicks. So it keeps its slot and fades over [`STEAL_FADE_S`] while
/// the note that took its place starts in another; these are the spare slots that makes room
/// for. ⚠ They never count against the voice limit, and when every one is busy the oldest fade is
/// cut — the click a producer only meets stealing eight voices inside three milliseconds.
pub const TAIL_SLOTS: usize = 8;

/// Every slot a voice can sound in: [`MAX_VOICES`] plus [`TAIL_SLOTS`].
pub const SLOTS: usize = MAX_VOICES + TAIL_SLOTS;

/// ⛔ **The most unison copies one oscillator plays** — the owner's answer to TASK-660.
pub const MAX_UNISON: usize = 16;

/// How many main oscillators a voice has.
pub const OSCILLATORS: usize = 3;

/// ⛔ **The control rate, in samples** — how often a voice re-reads its modulation.
///
/// ▶ Counted from each voice's own first sample, never from the host's block, so a modulated
/// sound is the same at one frame a block and at 512 (`instruments_hold_their_shape`). Values
/// move in a straight line across each tick, so nothing steps.
pub const TICK: usize = 32;

/// How long a stolen voice takes to fade, in seconds.
pub const STEAL_FADE_S: f64 = 0.003;
