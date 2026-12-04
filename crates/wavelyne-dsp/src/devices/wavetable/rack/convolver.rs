//! ⛔ **The rack's convolver** (TASK-671): an impulse made in code or the producer's own, played
//! by `crate::convolve` at zero latency, with the shaping a convolver offers.
//!
//! - **The impulse**: one of the producer's four own files (the synth's `fx_impulse` slots, kept
//!   in the project as files, never in the patch's data), or one of `convolve::GENERATED`.
//! - **Shaped once, when the rack is built** (off the audio thread): stretched, normalised,
//!   turned minimum phase, its tail shortened (*Decay*), darkened as it goes (*Damping*), faded in
//!   (*Attack*). ⚠ So these are not modulation targets: an impulse is not rebuilt while it plays.
//! - **Played live**: a pre-delay, free or synced to the song; a low and a high cut on the wet;
//!   the mix. These move while it plays, and a route may move them.

use crate::convolve::{generated, Convolver, Impulse};
use crate::device::Context;
use crate::devices::DIVISIONS;
use crate::filter::{Band, Shape, Svf};

use super::units::{convolver, CONVOLVER_PARAMS, IMPULSE_SLOTS};
use super::{control, Build, Moment, RackUnit};
use wavelyne_wavetable::state::rack::Module;

/// The longest pre-delay, in seconds (a synced one is held to it).
const MAX_PRE_DELAY_S: f64 = 2.0;

/// ⛔ A convolver in a rack.
pub(crate) struct ConvolverUnit {
    /// The convolution.
    convolver: Convolver,
    /// The wet lanes.
    wet: [Vec<f64>; 2],
    /// The pre-delay's ring, each side.
    ring: [Vec<f64>; 2],
    /// Where the next wet sample goes in the ring.
    cursor: usize,
    /// The free pre-delay, in milliseconds.
    pre_delay_ms: f64,
    /// The sync division's index.
    sync: usize,
    /// The wet's low cut, each side, and whether it is on.
    low_cut: ([Svf; 2], bool),
    /// The wet's high cut, each side, and whether it is on.
    high_cut: ([Svf; 2], bool),
    /// The mix now, `0 ..= 1`.
    mix: f64,
    /// The mix asked for.
    mix_target: f64,
    /// The rate.
    rate: f64,
}

/// The cut at `hz`, its shape, and whether it does anything.
fn cut(shape: Shape, hz: f64, rate: f64) -> (Band, bool) {
    let on = match shape {
        Shape::HighPass => hz > 20.5,
        _ => hz < 19_999.0 && hz < 0.45 * rate,
    };
    (
        Band {
            shape,
            freq_hz: hz.clamp(10.0, 0.45 * rate),
            q: core::f64::consts::FRAC_1_SQRT_2,
            gain_db: 0.0,
        },
        on,
    )
}

impl ConvolverUnit {
    /// ⛔ Built from its module: its impulse found, shaped and transformed. Off the audio thread.
    pub(crate) fn new(module: &Module, build: &Build<'_>) -> Self {
        let params = CONVOLVER_PARAMS;
        let rate = build.rate;
        let value = |index| control(module, params, index);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let choice = value(convolver::IMPULSE) as usize;
        let source = if choice < IMPULSE_SLOTS {
            build.files.impulses[choice]
                .as_ref()
                .and_then(|file| Impulse::from_sample(file, rate))
        } else {
            Some(generated(choice - IMPULSE_SLOTS, rate))
        };
        let convolver = source.map_or_else(Convolver::default, |impulse| {
            let mut impulse = impulse.stretched(
                value(convolver::STRETCH) / 100.0,
                crate::convolve::max_taps(rate),
            );
            impulse.normalise(rate);
            if value(convolver::MINIMUM_PHASE) >= 0.5 {
                impulse.minimum_phase();
            }
            impulse.shorten(value(convolver::DECAY) / 100.0);
            impulse.damp(value(convolver::DAMPING) / 100.0, rate);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let attack = (value(convolver::ATTACK) / 1_000.0 * rate) as usize;
            impulse.fade_in(attack);
            Convolver::new(&impulse)
        });
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ring = ((MAX_PRE_DELAY_S * rate) as usize + 1).next_power_of_two();
        let (low, low_on) = cut(Shape::HighPass, value(convolver::LOW_CUT), rate);
        let (high, high_on) = cut(Shape::LowPass, value(convolver::HIGH_CUT), rate);
        let mix = value(convolver::MIX) / 100.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let sync = value(convolver::SYNC) as usize;
        Self {
            convolver,
            wet: [vec![0.0; build.max_block], vec![0.0; build.max_block]],
            ring: [vec![0.0; ring], vec![0.0; ring]],
            cursor: 0,
            pre_delay_ms: value(convolver::PRE_DELAY),
            sync,
            low_cut: ([Svf::new(low, rate), Svf::new(low, rate)], low_on),
            high_cut: ([Svf::new(high, rate), Svf::new(high, rate)], high_on),
            mix,
            mix_target: mix,
            rate,
        }
    }

    /// The pre-delay in samples, at `tempo_bpm`.
    fn pre_delay(&self, tempo_bpm: f64) -> usize {
        let seconds = match DIVISIONS.get(self.sync).copied() {
            Some(division) if division > 0.0 => 60.0 / tempo_bpm.clamp(20.0, 400.0) * division,
            _ => self.pre_delay_ms / 1_000.0,
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (seconds.clamp(0.0, MAX_PRE_DELAY_S) * self.rate).round() as usize;
        samples.min(self.ring[0].len() - 1)
    }

    /// One piece of at most the block the wet lanes hold.
    fn piece(&mut self, left: &mut [f64], right: &mut [f64], delay: usize) {
        let n = left.len().min(right.len());
        let [wet_left, wet_right] = &mut self.wet;
        wet_left[..n].copy_from_slice(&left[..n]);
        wet_right[..n].copy_from_slice(&right[..n]);
        self.convolver
            .process(&mut wet_left[..n], &mut wet_right[..n]);
        let mask = self.ring[0].len() - 1;
        #[allow(clippy::cast_precision_loss)]
        let step = (self.mix_target - self.mix) / n.max(1) as f64;
        for i in 0..n {
            let mut wet = [wet_left[i], wet_right[i]];
            // ⚠ Written every sample, so a pre-delay turned up mid-song reads the wet as it was,
            // not a ring left stale.
            let read = (self.cursor + self.ring[0].len() - delay) & mask;
            for (side, sample) in wet.iter_mut().enumerate() {
                self.ring[side][self.cursor] = *sample;
                *sample = self.ring[side][read];
            }
            self.cursor = (self.cursor + 1) & mask;
            for (side, sample) in wet.iter_mut().enumerate() {
                if self.low_cut.1 {
                    *sample = self.low_cut.0[side].process(*sample);
                }
                if self.high_cut.1 {
                    *sample = self.high_cut.0[side].process(*sample);
                }
            }
            self.mix += step;
            let mix = self.mix;
            left[i] = left[i] * (1.0 - mix) + wet[0] * mix;
            right[i] = right[i] * (1.0 - mix) + wet[1] * mix;
        }
        self.mix = self.mix_target;
    }
}

impl RackUnit for ConvolverUnit {
    fn latency(&self) -> u32 {
        self.convolver.latency()
    }

    fn reset(&mut self) {
        self.convolver.reset();
        for side in &mut self.ring {
            side.fill(0.0);
        }
        self.cursor = 0;
        for filter in self.low_cut.0.iter_mut().chain(self.high_cut.0.iter_mut()) {
            filter.reset();
        }
        self.mix = self.mix_target;
    }

    fn is_live(&self, index: usize) -> bool {
        matches!(
            index,
            convolver::MIX | convolver::PRE_DELAY | convolver::LOW_CUT | convolver::HIGH_CUT
        )
    }

    fn set_control(&mut self, index: usize, value: f64) {
        match index {
            convolver::MIX => self.mix_target = (value / 100.0).clamp(0.0, 1.0),
            convolver::PRE_DELAY => self.pre_delay_ms = value,
            convolver::LOW_CUT => {
                let (band, on) = cut(Shape::HighPass, value, self.rate);
                for filter in &mut self.low_cut.0 {
                    filter.set(band, self.rate);
                }
                self.low_cut.1 = on;
            }
            convolver::HIGH_CUT => {
                let (band, on) = cut(Shape::LowPass, value, self.rate);
                for filter in &mut self.high_cut.0 {
                    filter.set(band, self.rate);
                }
                self.high_cut.1 = on;
            }
            _ => {}
        }
    }

    fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        _moment: &Moment,
        context: &Context<'_>,
    ) {
        let delay = self.pre_delay(context.tempo_bpm);
        let frames = left.len().min(right.len());
        let block = self.wet[0].len().max(1);
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            self.piece(&mut left[at..at + take], &mut right[at..at + take], delay);
            at += take;
        }
    }
}
