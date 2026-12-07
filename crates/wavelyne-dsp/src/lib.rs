//! # `wavelyne-dsp`
//!
//! Wavelyne's own instruments and effects — the stock device rack.
//!
//! Written against the same device interface hosted plugins use, which is why
//! Phase 6 (plugin hosting) comes before Phase 7: the interface has to be
//! proven against somebody else's code before ours is written to it.
//!
//! ## ⛔ The audio-thread rules, and there is no exception for an interesting
//! device
//!
//! Build Philosophy §3, restated here because this crate is where it will be
//! broken first: **no allocation, no lock, no blocking, no `String`** in
//! anything reachable from `process`. Look-ahead is a bounded ring sized at
//! load. Anything that has to *think* — a spectral profile, a render of the
//! next four bars, a scan of five thousand files — happens on a worker and
//! arrives through a lock-free handoff.
//!
//! ## ⛔ AM-A1 before anything that draws a panel
//!
//! `docs/build-stock-plugins-prompts.md` § 4: *"a device batch that starts
//! before them will build its own oversampler and its own analyser — and then
//! there are two of each, and they will disagree."* These are those:
//!
//! | Module | What every device gets from it |
//! |---|---|
//! | [`rng`] | Seeded streams, one per domain, so a re-roll of one device cannot move another |
//! | [`complex`] | Two `f64` and four operations, so nothing here is a dependency |
//! | [`filter`] | One TPT SVF core, eight shapes, and **the response function the panel draws from** |
//! | [`oversample`] | One polyphase half-band cascade at 2/4/8/16× |
//! | [`shaper`] | Antiderivative anti-aliased nonlinearities |
//! | [`delay`] | Fractional delay lines and windowed-sinc read heads |
//! | [`envelope`] | Peak, RMS and hybrid detection with stated ballistics |
//! | [`fft`] | One transform, one window, one set of ballistics for every analyser |
//! | [`ring`] | The lock-free handoff from the audio thread to the worker |
//! | [`level`] | Decibels, true peak and K-weighting, in one place |
//!
//! ## ⛔ And the roster
//!
//! [`device`] is the interface all 75 are written to, [`registry`] is the
//! roster and the one door a device is built through, and [`testing`] is the
//! measurements the gate suite makes — which ships rather than hiding behind
//! `#[cfg(test)]` because `tests/` is a separate crate and twenty-three checks
//! written twice would be twenty-three chances to disagree.

/// ⛔ Watching the mix rather than changing it — the radar and the meters.
pub mod analysis;
pub mod audition;
pub mod complex;
/// ⛔ Freally Handscore's envelopes — `Wavelyne Modelled Synth`'s four (TASK-378).
pub mod contour;
/// ⛔ The convolver at zero latency and its impulses, written once (TASK-671).
pub mod convolve;
/// ⛔ Band splitting three ways — `Wavelyne Multiband`'s crossovers (TASK-625).
pub(crate) mod crossover;
pub mod delay;
pub mod device;
pub mod devices;
/// ⛔ Requantisation with dither and published noise shaping — `Wavelyne Limiter`'s (TASK-624).
pub mod dither;
/// ⛔ The drum machine's own kits, rendered once — TASK-380.
pub mod drumkits;
pub mod envelope;
/// ⛔ `Wavelyne EQ`'s filter design: every shape at every slope, classic or matched — TASK-621.
pub mod eqdesign;
/// ⛔ `Wavelyne EQ`'s pure helpers for its face: sketch, match, grab, collisions, the piano.
pub mod eqfit;
/// ⛔ What a device LOOKS like, declared by the device — TASK-101.
pub mod face;
pub mod factory;
pub mod fdn;
pub mod fft;
pub mod filter;
/// ⛔ The frequency shifter, written once — TASK-671's rack and TASK-668's filter types.
pub mod freqshift;
pub mod granular;
pub mod kits;
pub mod level;
pub mod modal;
pub mod oversample;
pub mod preset;
pub mod registry;
pub mod renamed;
pub mod ring;
pub mod rng;
pub mod sample;
pub mod secretarium;
pub mod shaper;
pub(crate) mod shift;
pub mod stft;
/// ⛔ The mixer strip's own seven effects — Flipcopy's knob grid.
pub mod strip;
pub mod testing;
/// ⛔ Freally Handscore's voice layer — `Wavelyne Modelled Synth`'s per-voice path (TASK-378).
pub mod voicelayer;
/// ⛔ The stock controls whose travel changed, and how an old lane on one is read (2026-11-14).
pub mod widened;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-dsp";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-dsp");
    }
}
