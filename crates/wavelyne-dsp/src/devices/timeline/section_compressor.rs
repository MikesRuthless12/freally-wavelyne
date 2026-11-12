// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Section Compressor
// ─────────────────────────────────────────────────────────────────────────────

use super::{approach, beats_away, section_compressor, BEATS_PER_BAR};
use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::dynamics::gain_reduction_db;
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::level;

// `Wavelyne Section Compressor`'s control indices, in panel order.
/// Where it starts working now.
pub(super) const THRESHOLD: usize = 0;
/// How hard it holds now.
pub(super) const RATIO: usize = 1;
/// How fast it grabs.
pub(super) const ATTACK: usize = 2;
/// How fast it lets go.
pub(super) const RELEASE: usize = 3;
/// How far ahead it looks, in bars.
pub(super) const LOOK_AHEAD: usize = 4;
/// How much of the move is done before the boundary.
pub(super) const APPROACH: usize = 5;
/// Where the threshold lands at the boundary.
pub(super) const LANDING: usize = 6;
/// How soft the corner is.
pub(super) const KNEE: usize = 7;
/// Make-up.
pub(super) const MAKEUP: usize = 8;
/// Dry/wet.
pub(super) const MIX: usize = 9;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ How long `Wavelyne Section Compressor`'s threshold takes to slide to where the approach
/// has put it, in seconds — per SAMPLE (CRD16), so the slide is the same at
/// every period. ⚠ What eight blocks of 480 frames used to be.
const SECTION_COMPRESSOR_THRESHOLD_GLIDE_S: f64 = 0.08;

/// `Wavelyne Section Compressor` — the compressor that moves before the section does.
pub(crate) struct SectionCompressor {
    /// Its controls.
    params: Params,
    /// ⛔ One detector, both channels — the rule every dynamics device follows.
    follower: Follower,
    /// The threshold, smoothed so the approach is a slide and not a staircase.
    threshold: Smoothed,
    /// Make-up, smoothed.
    makeup: Smoothed,
    /// What it last took off, for the meter.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl SectionCompressor {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            follower: Follower::new(Detection::Rms, 0.01, 0.15, 48_000.0),
            threshold: Smoothed::seconds(-18.0, SECTION_COMPRESSOR_THRESHOLD_GLIDE_S),
            makeup: Smoothed::glide(1.0),
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **Where the threshold should be right now.**
    ///
    /// ▶ **The whole device.** With no section in range it is where the panel
    /// says. Inside the window it slides toward the landing along a raised
    /// cosine, so by the time the chorus arrives the compressor is already
    /// holding it — rather than reacting to it a few milliseconds late, which
    /// is what every other compressor in the world does.
    ///
    /// ⚠ `away` is the section's distance in beats at THIS sample — see
    /// `SectionCompressor::process`.
    fn target_threshold(&self, away: Option<f64>) -> f64 {
        let here = self.params.get(section_compressor::THRESHOLD);
        let landing = self.params.get(section_compressor::LANDING);
        let window = self.params.get(section_compressor::LOOK_AHEAD) * BEATS_PER_BAR;
        let Some(away) = away else {
            return here;
        };
        // ⚠ A boundary already passed inside the block is the next block's
        // business — its context names the section after it — so it reads as
        // nothing in range, as the engine will say it is.
        if away < 0.0 || away > window || window <= 0.0 {
            return here;
        }
        // ⚠ `0` is the far edge of the window and `1` is the boundary.
        let travel = 1.0 - away / window;
        let shaped = approach(travel) * (self.params.get(section_compressor::APPROACH) / 100.0);
        here + (landing - here) * shaped
    }
}

impl StockDevice for SectionCompressor {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.follower = Follower::new(
            Detection::Rms,
            self.params.get(section_compressor::ATTACK) / 1_000.0,
            self.params.get(section_compressor::RELEASE) / 1_000.0,
            sample_rate,
        );
        self.threshold.prepare(sample_rate);
        self.makeup.prepare(sample_rate);
        self.settle();
        self.last_reduction_db = 0.0;
    }

    fn settle(&mut self) {
        self.threshold
            .jump(self.params.get(section_compressor::THRESHOLD));
        self.makeup
            .jump(level::from_db(self.params.get(section_compressor::MAKEUP)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔⛔ **ZERO, and that is the entire point.** Reading the arrangement
        // ahead of the playhead costs nothing; reading the audio ahead would
        // cost every producer in the session. See the module header.
        0
    }

    fn reset(&mut self) {
        self.follower.reset();
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.follower.set_times(
            self.params.get(section_compressor::ATTACK) / 1_000.0,
            self.params.get(section_compressor::RELEASE) / 1_000.0,
            self.sample_rate,
        );
        // ⛔⛔ **The target moves per SAMPLE.** It was solved once a block from
        // the block's first frame, so the approach was a staircase under the
        // glide — a different staircase at every host period. The context
        // says how far the section is at the block's start; every frame after
        // it is that much closer.
        let section_ticks = block.context.lookahead.next_section_ticks;
        let context = block.context;
        self.makeup
            .set(level::from_db(self.params.get(section_compressor::MAKEUP)));
        let ratio = self.params.get(section_compressor::RATIO);
        let knee = self.params.get(section_compressor::KNEE);
        let mix = self.params.get(section_compressor::MIX) / 100.0;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let away = beats_away(section_ticks, index, &context, self.sample_rate);
            self.threshold.set(self.target_threshold(away));
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let threshold = self.threshold.advance();
            let makeup = self.makeup.advance();
            let dry = [left[index], right[index]];
            // ⛔ One detector, fed by the louder side — `dynamics/mod.rs`'s rule.
            let loudest = dry[0].abs().max(dry[1].abs());
            let envelope = self.follower.process(loudest);
            let reduction = gain_reduction_db(level::to_db(envelope), threshold, ratio, knee);
            self.last_reduction_db = reduction;
            let gain = level::from_db(reduction) * makeup;
            left[index] = mix.mul_add(dry[0] * gain - dry[0], dry[0]);
            right[index] = mix.mul_add(dry[1] * gain - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Lookahead;
    use crate::devices::timeline::test_util::{device, render_with};
    use crate::testing::{sine, GATE_RATE};

    #[test]
    fn a_compressor_moves_before_the_section_does() {
        // ⛔⛔ **THE GATE THAT SEPARATES A TIMELINE DEVICE FROM A PLUGIN.** The
        // *same samples* go in twice; the only difference is that a section
        // boundary is coming. If the output is identical, the device is not
        // reading the arrangement — which is what every other compressor in the
        // world cannot do.
        let signal = sine(220.0, 0.35, 24_000, GATE_RATE);

        let mut far = device("section_compressor");
        far.set_param(section_compressor::THRESHOLD, -6.0);
        far.set_param(section_compressor::LANDING, -40.0);
        far.set_param(section_compressor::RATIO, 8.0);
        far.set_param(section_compressor::LOOK_AHEAD, 2.0);
        let quiet = render_with(far.as_mut(), &signal, Lookahead::default());

        let mut near = device("section_compressor");
        near.set_param(section_compressor::THRESHOLD, -6.0);
        near.set_param(section_compressor::LANDING, -40.0);
        near.set_param(section_compressor::RATIO, 8.0);
        near.set_param(section_compressor::LOOK_AHEAD, 2.0);
        let held = render_with(
            near.as_mut(),
            &signal,
            Lookahead {
                // ⚠ Half a bar out, well inside a two-bar window.
                next_section_ticks: Some(1_920),
                ..Lookahead::default()
            },
        );

        let peak = |out: &[f64]| out[12_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()));
        let without = peak(&quiet);
        let with = peak(&held);
        assert!(without > 0.05, "the compressor silenced everything");
        assert!(
            with < without * 0.5,
            "an approaching section changed the level from {without:.4} to {with:.4}"
        );
    }
}
