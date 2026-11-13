//! ⛔ **The drive shaper** — the drawn curve drives the signal into one of twelve transfer curves
//! (TASK-649): three clips (soft, smooth, hard) and a round one, two squaring laws, two
//! rectifiers, three folders and a triple fold.
//!
//! The curve's top drives in with the Drive Gain (−12 → +36 dB), its bottom with none; a push off
//! centre for even harmonics (its resting value taken off, and a DC blocker after, so silence
//! stays silence); a tilt mixed in with the drive; an expander that pulls the quiet parts down
//! before the drive; and the accent — how much louder the driven peaks come out (none: the level
//! held as the drive rises).
//!
//! ⛔ **Anti-aliased by the crate's one antiderivative shaper** (`crate::shaper`), every law with
//! its antiderivative — no oversampler, so no latency.

use super::state::BANDS;
use crate::device::CHANNELS;
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, DcBlocker, Svf};
use crate::shaper::{Curve, Shaper};

/// ⛔ **The transfer curve a selector's position names** — the twelve, in its order.
#[must_use]
pub(crate) const fn law_of(index: usize) -> Curve {
    match index {
        1 => Curve::Cubic,
        2 => Curve::HardClip,
        3 => Curve::Arctan,
        4 => Curve::SquareLaw,
        5 => Curve::Parabola,
        6 => Curve::HalfRectify,
        7 => Curve::FullRectify,
        8 => Curve::Fold,
        9 => Curve::SineFold,
        10 => Curve::Wrap,
        11 => Curve::TripleFold,
        _ => Curve::Tanh,
    }
}

/// ⛔ The drive's settings for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DriveSettings {
    /// Which law.
    pub(crate) law: Curve,
    /// The drive at the curve's top, dB.
    pub(crate) gain_db: f64,
    /// The output, linear.
    pub(crate) output: f64,
    /// The push, −1 → 1.
    pub(crate) bias: f64,
    /// The tilt, −1 (dark) → 1 (bright).
    pub(crate) tone: f64,
    /// The peaks' lift, 0 → 1.
    pub(crate) accent: f64,
    /// The quiet parts' pull, 0 → 1.
    pub(crate) expand: f64,
}

/// One channel of one band.
#[derive(Clone, Copy, Debug)]
struct Channel {
    /// The anti-aliased shaper.
    shaper: Shaper,
    /// What the push and the rectifiers leave.
    dc: DcBlocker,
    /// The tilt's low shelf.
    low: Svf,
    /// The tilt's high shelf.
    high: Svf,
    /// The expander's ear.
    level: Follower,
}

/// ⛔ **The drive shaper's state.**
#[derive(Clone, Debug)]
pub(crate) struct Drive {
    /// `[band][channel]`.
    channels: [[Channel; CHANNELS]; BANDS],
    /// The push every shaper's history was put at — see [`Shaper::prime`].
    primed: f64,
    /// The rate.
    rate: f64,
}

impl Drive {
    /// A drive at `rate`.
    pub(crate) fn new(rate: f64) -> Self {
        let channel = Channel {
            shaper: Shaper::new(Curve::Tanh),
            dc: DcBlocker::new(5.0, rate),
            low: Svf::default(),
            high: Svf::default(),
            level: Follower::new(Detection::Peak, 0.002, 0.08, rate),
        };
        Self {
            channels: [[channel; CHANNELS]; BANDS],
            primed: 0.0,
            rate,
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        for channel in self.channels.iter_mut().flatten() {
            channel.shaper.reset();
            channel.dc.reset();
            channel.low.reset();
            channel.high.reset();
            channel.level.reset();
        }
        self.primed = 0.0;
    }

    /// ⛔ **Every shaper's history at the push `bias`** — once per block, when the push has moved:
    /// without it the first sample after a push is the average of the curve across the jump to it,
    /// a click, and from silence a sound out of nothing.
    pub(crate) fn prime(&mut self, law: Curve, bias: f64) {
        if bias == self.primed {
            return;
        }
        self.primed = bias;
        for channel in self.channels.iter_mut().flatten() {
            channel.shaper.set_curve(law);
            channel.shaper.prime(bias);
        }
    }

    /// ⛔ **One band's frame driven** — `a` the drive lane.
    pub(crate) fn process(
        &mut self,
        settings: &DriveSettings,
        band: usize,
        input: [f64; CHANNELS],
        a: f64,
        depth: f64,
    ) -> [f64; CHANNELS] {
        let amount = depth.mul_add(a - 1.0, 1.0).clamp(0.0, 1.0);
        let gain = 10f64.powf(settings.gain_db * amount / 20.0);
        // ⚠ Accent 0 holds the level as the drive rises; 1 lets the driven peaks out louder.
        let compensation = gain.powf(settings.accent - 1.0).min(4.0);
        let tilt_db = 6.0 * settings.tone * amount;
        let Some(pair) = self.channels.get_mut(band) else {
            return input;
        };
        let mut out = [0.0; CHANNELS];
        for (channel, state) in pair.iter_mut().enumerate() {
            state.shaper.set_curve(settings.law);
            let mut x = input[channel];
            if settings.expand > 0.0 {
                // ⚠ Under −26 dBFS the input is pulled down, by up to two orders of its level.
                let heard = state.level.process(x);
                let under = (heard / 0.05).clamp(0.0, 1.0);
                x *= under.powf(settings.expand * 2.0);
            }
            let driven = state.shaper.process(x * gain + settings.bias)
                - settings.law.evaluate(settings.bias);
            let mut y = if settings.bias != 0.0
                || matches!(settings.law, Curve::HalfRectify | Curve::FullRectify)
            {
                state.dc.process(driven)
            } else {
                driven
            };
            if tilt_db.abs() > 1e-6 {
                state
                    .low
                    .set(Band::low_shelf(800.0, 0.707, -tilt_db), self.rate);
                state
                    .high
                    .set(Band::high_shelf(800.0, 0.707, tilt_db), self.rate);
                y = state.high.process(state.low.process(y));
            }
            out[channel] = y * compensation * settings.output;
        }
        out
    }
}
