//! # `wavelyne-studio`
//!
//! ⛔ **Imported from Freally Handscore's `studio/` WORKING TREE in Phase M1 (TASK-317)** — it
//! was never committed there — renamed, its lints brought to this workspace's, its tests run for
//! the first time, and wired to nothing until Phase M6, which compares each processor with
//! Wavelyne's own device of the same kind and keeps the better. ⚠ The *owner instructions*,
//! *TASK* and *FR* numbers below are **Handscore's** roadmap's and PRD's, not this one's.
//!
//! Freally Handscore's studio (owner instructions 150–157; roadmap Phase 7A, PRD FR-167–FR-190):
//! the processors behind every effect card on a strip's rack, the master's loudness meter, a
//! vocal's pitch moves, the spectra and readings the cards draw, and the master's car and phone
//! checks (what of it Wavelyne kept is below, *Never two of the same*).
//!
//! ## The contract every processor keeps
//!
//! - **Built, then run.** `new(sample_rate, max_block)` allocates everything; [`Processor::process`]
//!   takes any block length (longer than `max_block` in chunks), **never allocates, locks, blocks
//!   or logs**, and is plain arithmetic. `tests/no_alloc.rs` holds every one to zero allocations.
//! - **Settings, glided.** Each has a `…Settings` struct (`Copy`, `Default` = the card's starting
//!   point, `clamped()` holding every field to its range and replacing what is not a finite number
//!   with its default) and `set(&settings)`; a change glides (about 30 ms, the mixer's own) or is
//!   taken at a block's edge where a glide makes no sense (a filter type, a ratio step), so a knob
//!   turned never clicks.
//! - **Deterministic.** The same input and settings give the same bits every time: any modulation
//!   is seeded, nothing reads a clock. No state decays into subnormal numbers.
//! - **Bypass is exact.** A setting documented as neutral (an EQ band at 0 dB, a width of 100 %, a
//!   send at −∞) passes the input bit for bit.
//! - **Its latency told.** [`Processor::latency`] is the samples it delays the sound by
//!   (look-ahead, oversampling); the mixer delays the other strips to match.
//! - **Readings for its card.** What the card draws besides the spectrum (gain reduction, the
//!   detector's level, a gate's state) is a cheap getter read after a block.
//!
//! ⛔ No AI or ML anywhere (the charter): filters, envelopes and written rules.
//!
//! ## ⛔⛔ Never two of the same (Wavelyne's Phase M6, TASK-411)
//!
//! Every processor here that had a device of its kind on Wavelyne's roster was measured against
//! it — aliasing, THD, the standard's test cases, CPU per block, latency — and the owner's rule
//! (2026-11-04) applied: *the name stays, the better DSP goes inside*. The table and the tests
//! that keep each verdict are `wavelyne-dsp/tests/never_two_of_the_same.rs`.
//!
//! - **Kept, and now inside the roster's device:** [`eq`] runs `Wavelyne EQ` (`eq`) and
//!   `Wavelyne Channel Strip` (`channel_strip`); [`width`] runs `Wavelyne Utility`'s (`utility`) width and bass mono;
//!   [`loudness`] is the Mixer's LUFS meter as well as every print's.
//! - **Gone, the roster's device kept:** the de-esser (`Wavelyne De-Esser` kept its detector and took this
//!   one's split band), the gate (`Wavelyne Gate`), the glue compressor (`Wavelyne Bus Compressor`), the
//!   saturation and its oversampler (`Wavelyne Tube Saturator`, `Wavelyne Tape`, `Wavelyne Drive`), the
//!   limiter (`Wavelyne Limiter`, which the masters now use), the delay (`Wavelyne Delay`) and the
//!   reverb (`Wavelyne Reverb`).

#![forbid(unsafe_code)]

pub mod biquad;
pub mod util;

pub mod analysis;
pub mod checks;
pub mod doubler;
pub mod ducker;
pub mod eq;
/// ⛔ What the explorer's Kick and Bass Match ranks by (Wavelyne's TASK-444): a kick and a
/// bass measured, scored out of 100, and the retune in cents. Offline.
pub mod kickbass;
pub mod lens;
pub mod loudness;
/// ⛔ The low-end core (Wavelyne's TASK-441): the 24-band filterbank, its T20 decays, the
/// onset and the low pitch — what Kick Carve and the explorer's Kick and Bass Match read.
pub mod lowend;
pub mod pitch;
/// ⛔ Pitch-preserving stretch (Wavelyne's TASK-413): WSOLA, offline.
pub mod stretch;
/// ⛔ What a card's suggestion and *Mix it for me* hear, and the rules they read it by
/// (Wavelyne's TASK-420): offline, by rule and measurement, no model.
pub mod suggest;
pub mod widen;
pub mod width;
pub mod yin;

/// A stereo processor on a strip's rack (or the master's).
pub trait Processor {
    /// Rebuilt for a new sample rate. ⚠ May allocate: never called on the audio thread.
    fn set_sample_rate(&mut self, sample_rate: f32);
    /// Forget every sound held (a transport jump, a song replaced). Never allocates.
    fn reset(&mut self);
    /// The samples it delays the sound by (look-ahead, oversampling); 0 for most.
    fn latency(&self) -> usize {
        0
    }
    /// **Audio thread.** `left` and `right` in place, the same length, any length. Never
    /// allocates, locks or blocks.
    fn process(&mut self, left: &mut [f32], right: &mut [f32]);
}
