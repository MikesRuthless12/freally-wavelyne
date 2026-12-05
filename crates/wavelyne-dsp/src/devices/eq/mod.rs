//! `Wavelyne EQ`, `Wavelyne Channel Strip` and `Wavelyne Program EQ` — the three equalisers.
//!
//! ## ⛔⛔ `Wavelyne EQ` — 24 bands, its own design (TASK-621)
//!
//! ▶ Raised to the flagship standard in Phase M12: 24 bands; ten shapes at any slope to 96 dB/oct
//! and a brickwall; each band on both channels, the left, the right, the mid or the side;
//! zero-latency, analog-match and linear-phase modes; dynamic and spectral bands, character, solo
//! and delta. Its design is [`crate::eqdesign`] (maximally flat and published higher-order shelving prototypes, the
//! bilinear and matched transforms), its chain `eq_bands`, its frames `eq_frames`. ⛔ At 12 dB/oct
//! every band is the RBJ cookbook's section it ran below, so an old project keeps its curve; the
//! studio's EQ could not hold 24 bands or any of the new shapes, so `Wavelyne EQ` no longer runs
//! it — `Wavelyne Channel Strip` still does, as below.
//!
//! ## ⛔⛔ `Wavelyne EQ` and `Wavelyne Channel Strip` ran the studio's EQ — TASK-411
//!
//! ▶ *"The name stays, the better DSP goes inside"* (the owner, 2026-11-04).
//! The merge brought Freally Handscore's parametric EQ
//! ([`wavelyne_studio::eq`]: RBJ cookbook sections in transposed direct form
//! II, `f64` state, each band's frequency, gain and Q gliding over the mixer's
//! 30 ms and redesigned every 16 samples while they move, a band at 0 dB left
//! out of the path) beside these two, which ran [`crate::filter::Svf`] and took
//! a knob's new value at the next block's edge. Measured
//! (`tests/never_two_of_the_same.rs`): both land on the cookbook's response to
//! the ten-thousandth of a decibel and both sit under −180 dB of THD+N, so the
//! sound was decided by a knob moved while a tone plays — the studio's left
//! 64 dB and 70 dB under the tone above 8 kHz for a gain jump of 12 dB and a
//! frequency jump of an octave, `Wavelyne EQ` 36 dB and 60 dB, a click — and the
//! studio's cost a fifth as much a block. So both devices keep their names,
//! faces, controls and presets, and the studio's EQ is what they run: every
//! preset lands on the same curve it always drew, and a knob turned now glides.
//! The SVF bands they ran are gone from here (the SVF stays the core of every
//! other filter in the crate).

mod channel_strip;
mod correction;
mod eq_bands;
mod eq_device;
mod eq_frames;
mod eq_layout;
mod program_eq;

pub(crate) use channel_strip::ChannelStrip;
pub use correction::{
    correction_controls, correction_device, CorrectionBand, CorrectionShape, CORRECTION_BANDS,
};
pub(crate) use eq_device::EqDevice;
pub use eq_device::{curve_from_params, unpack_movement};
pub(crate) use program_eq::ProgramEq;

use crate::devices::Narrowed;
use wavelyne_studio::eq::{EqBand, EqKind, EqSettings, Equalizer};
use wavelyne_studio::Processor;

/// ⛔⛔ **Proportional Q — the one law** (M12; *never two of the same*): a bell that narrows as
/// its gain rises, boost and cut mirror images — `q · 10^(|g| / 40)`, the set Q at 0 dB, twice it
/// at 12 dB and √10 times it at 20. `Wavelyne EQ`'s *Bell Q: Proportional*
/// (`eq_bands`, TASK-621), `Wavelyne Channel Strip`'s console, discrete and graphic families and
/// `Wavelyne Program EQ`'s tone mid all run this one (TASK-629's Verify:
/// `proportional_q_narrows_its_bandwidth_as_the_gain_rises`). ⚠ The Channel Strip's branch
/// brought a second law (`base · (0.4 + 1.6·min(|g| / full, 1))`); the integration kept the EQ's
/// (the coordinator's decision, 2026-11-14) — both new this phase, so no project moves.
pub(super) fn proportional_q(q: f64, gain_db: f64) -> f64 {
    q * 10f64.powf(gain_db.abs() / 40.0)
}

/// ⛔ **The studio's EQ on a stereo block of `f64` lanes**, a piece at a time
/// ([`Narrowed`]).
///
/// ⚠ Narrowed and widened exactly for anything that arrived as `f32`, which is
/// every sample the render graph hands a device; with every band left out and
/// the output at 0 dB the core does not touch the piece, so the lanes come back
/// bit for bit.
struct Core {
    eq: Equalizer,
    lanes: Narrowed,
}

impl Core {
    fn new(sample_rate: f64, max_block: usize) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        Self {
            eq: Equalizer::new(rate, max_block),
            lanes: Narrowed::new(),
        }
    }

    /// Straight to `settings`, its filters emptied — a build, a rate change, a
    /// transport stop.
    fn jump(&mut self, settings: &EqSettings) {
        self.eq.set(settings);
        self.eq.reset();
    }
}

/// The core's eight bands, the first `bands` as given and the rest off.
fn core_settings(bands: &[EqBand], output_db: f64) -> EqSettings {
    let mut settings = EqSettings::default();
    for (index, slot) in settings.bands.iter_mut().enumerate() {
        match bands.get(index) {
            Some(band) => *slot = *band,
            None => slot.on = false,
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    {
        settings.output_db = output_db as f32;
    }
    settings
}

/// One band as the core takes it.
#[allow(clippy::cast_possible_truncation)]
fn band(kind: EqKind, freq_hz: f64, gain_db: f64, q: f64) -> EqBand {
    EqBand {
        on: true,
        kind,
        hz: freq_hz as f32,
        gain_db: gain_db as f32,
        q: q as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::eq_layout::{PARAMS, W_AUTO_GAIN, W_OUTPUT};
    use super::*;
    use crate::registry;
    use crate::testing::silence_in_silence_out;

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        // ⛔ Two answers to one question. Reordering the panel without moving
        // these would point the frequency knob at the gain — a device that
        // works and is wrong.
        let spec = registry::find("eq").expect("in the roster");
        assert_eq!(spec.params[0].id, "shape1");
        assert_eq!(spec.params[1].id, "freq1");
        assert_eq!(spec.params[2].id, "gain1");
        assert_eq!(spec.params[3].id, "q1");
        assert_eq!(spec.params[W_AUTO_GAIN].id, "auto_gain");
        assert_eq!(spec.params[W_OUTPUT].id, "output");
        // ⚠ TASK-621 appended the rest after these; `eq_layout` holds every one.
        assert_eq!(spec.params.len(), PARAMS);

        let channel_strip = registry::find("channel_strip").expect("in the roster");
        assert_eq!(
            channel_strip.params[channel_strip::HIGH_PASS].id,
            "high_pass"
        );
        assert_eq!(channel_strip.params[channel_strip::LOW_GAIN].id, "low_gain");
        assert_eq!(channel_strip.params[channel_strip::LOW_FREQ].id, "low_freq");
        assert_eq!(
            channel_strip.params[channel_strip::LOW_MID_GAIN].id,
            "low_mid_gain"
        );
        assert_eq!(
            channel_strip.params[channel_strip::LOW_MID_FREQ].id,
            "low_mid_freq"
        );
        assert_eq!(
            channel_strip.params[channel_strip::HIGH_MID_GAIN].id,
            "high_mid_gain"
        );
        assert_eq!(
            channel_strip.params[channel_strip::HIGH_MID_FREQ].id,
            "high_mid_freq"
        );
        assert_eq!(channel_strip.params[channel_strip::MID_Q].id, "mid_q");
        assert_eq!(
            channel_strip.params[channel_strip::HIGH_GAIN].id,
            "high_gain"
        );
        assert_eq!(
            channel_strip.params[channel_strip::HIGH_FREQ].id,
            "high_freq"
        );
        assert_eq!(channel_strip.params[channel_strip::OUTPUT].id, "output");
        assert_eq!(channel_strip.params.len(), channel_strip::COUNT);
    }

    #[test]
    fn no_equaliser_makes_a_sound_out_of_silence() {
        for type_id in ["eq", "channel_strip", "program_eq"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
