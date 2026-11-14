//! `Wavelyne EQ`, `Wavelyne Channel Strip` and `Wavelyne Program EQ` — the three equalisers.
//!
//! ⚠ **The honest limit, per `build-audio-midi-prompts.md` § 5.** The spec's
//! `Wavelyne EQ` row asks for **twelve** bands, cascaded cuts to 96 dB/oct and a
//! 32768-tap linear-phase path beside the minimum-phase one. What is built is
//! **four** fully parametric bands on the minimum-phase path. The band count
//! and the phase mode are the two things a producer would notice, so they are
//! written here and in the CHANGELOG rather than left for one to find: the
//! panel shows four bands and no phase switch, so nothing on screen claims
//! otherwise.
//!
//! ## ⛔⛔ `Wavelyne EQ` and `Wavelyne Channel Strip` run the studio's EQ — TASK-411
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
mod eq_device;
mod program_eq;

pub(crate) use channel_strip::ChannelStrip;
pub(crate) use eq_device::EqDevice;
pub(crate) use program_eq::ProgramEq;

use crate::device::Block;
use crate::devices::Narrowed;
use wavelyne_studio::eq::{EqBand, EqKind, EqSettings, Equalizer};
use wavelyne_studio::Processor;

/// ⛔⛔ **Proportional Q — the one law** (M12; *never two of the same*): a bell wide at small
/// gains and narrowing as the gain rises, boost and cut mirror images —
/// `base · (0.4 + 1.6·min(|g| / full, 1))`, 0.4 of the base near 0 dB and twice it at `full_db`.
/// `Wavelyne Channel Strip`'s console, discrete and graphic families and `Wavelyne Program
/// EQ`'s tone mid all run this one (TASK-629's Verify: `proportional_q_narrows_its_bandwidth_as_
/// the_gain_rises`).
pub(super) fn proportional_q(base: f64, gain_db: f64, full_db: f64) -> f64 {
    base * (0.4 + 1.6 * (gain_db.abs() / full_db).min(1.0))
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

    fn process(&mut self, settings: &EqSettings, block: &mut Block<'_>) {
        // ⚠ Set every block: a value that moved glides from where it is; one
        // that did not is a comparison and nothing more.
        self.eq.set(settings);
        let [left, right] = &mut block.lanes;
        let eq = &mut self.eq;
        self.lanes
            .run(left, right, |left, right| eq.process(left, right));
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
    use super::eq_device::{W_AUTO_GAIN, W_OUTPUT};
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
        assert_eq!(spec.params.len(), W_OUTPUT + 1);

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
