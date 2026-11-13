//! ⛔⛔ **`Wavelyne Limiter`'s ONE GAIN PATH** — design-around D6 (the patents check, M12–M14).
//!
//! Per channel, and per band in the multiband mode, and nothing else:
//!
//! 1. the needed gain, `min(1, target ÷ true peak)` (through the one gain computer's knee where an
//!    algorithm has one), from the detector on the input;
//! 2. **one sliding-window minimum** over the look-ahead (and an algorithm's hold);
//! 3. **one envelope** with its two recoveries inside it — a transient recovery and a release
//!    recovery, both driven by that same held gain, the deeper of the two applied;
//! 4. **one attack ramp** spanning the look-ahead;
//! 5. that single gain applied once, to the delayed input (in `limiter.rs`).
//!
//! ⛔ Never a gain applied to the input whose delayed result is searched again for what is still
//! over, to make a second, faster gain: no leveller in front of a look-ahead limiter here. The
//! two recoveries both read the held gain of step 2 and neither reads the other's output.
//!
//! ⛔ D7: the eight algorithms ([`VOICINGS`]) are fixed envelope laws the producer chooses among.
//! Nothing here makes several candidate envelopes and scores them.

use crate::device::CHANNELS;

/// ⛔ **The smallest of the last `window` values**, per sample, in constant amortised time and
/// without allocating after [`Self::prepare`].
///
/// ▶ A monotonic queue: every value that can never be the minimum again — one with a smaller value
/// arriving after it — is dropped as it is overtaken, so the front is always the answer.
#[derive(Clone, Debug, Default)]
pub(super) struct WindowMin {
    /// The queue's values, a ring.
    values: Vec<f64>,
    /// When each arrived, by [`Self::clock`].
    stamps: Vec<u64>,
    /// The front of the queue — increasing, masked into the ring.
    head: usize,
    /// One past the back.
    tail: usize,
    /// The ring's length less one.
    mask: usize,
    /// How many values have been pushed.
    clock: u64,
}

impl WindowMin {
    /// Room for a window of up to `capacity`.
    pub(super) fn prepare(&mut self, capacity: usize) {
        let size = (capacity + 2).next_power_of_two();
        self.values = vec![1.0; size];
        self.stamps = vec![0; size];
        self.mask = size - 1;
        self.reset();
    }

    /// Empty it.
    pub(super) fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.clock = 0;
    }

    /// Push `value` and answer the smallest of the last `window` pushed.
    pub(super) fn push(&mut self, value: f64, window: usize) -> f64 {
        if self.values.is_empty() {
            return value;
        }
        while self.tail > self.head && self.values[(self.tail - 1) & self.mask] >= value {
            self.tail -= 1;
        }
        self.values[self.tail & self.mask] = value;
        self.stamps[self.tail & self.mask] = self.clock;
        self.tail += 1;
        // ⚠ The queue holds at most `window` entries, and the ring one more.
        let window = window.clamp(1, self.mask) as u64;
        while self.clock - self.stamps[self.head & self.mask] >= window {
            self.head += 1;
        }
        self.clock += 1;
        self.values[self.head & self.mask]
    }
}

/// ⛔ **The attack ramp's shape**: the gain is the power mean of the envelope over the ramp's
/// window, at the power named here.
///
/// ⚠ Every power mean of values that are all `r` is `r`, so whatever the shape the gain is fully
/// down once every value in the window is — the ceiling holds at every shape; only how the ramp
/// gets there differs. A higher power stays nearer unity longer and drops late (less of the signal
/// before a peak is turned down, so its attack is kept); a lower one drops early and smoothly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shape {
    /// The power ½: down early and smoothly, the ramp heard as a swell.
    Early,
    /// ⛔ The arithmetic mean — a straight line in gain, the shape the limiter always had.
    #[default]
    Linear,
    /// The power 2.
    Soft,
    /// The power 4: down late and steeply.
    Late,
}

impl Shape {
    /// A value into the mean's domain.
    #[inline]
    fn lift(self, x: f64) -> f64 {
        match self {
            Self::Early => x.max(0.0).sqrt(),
            Self::Linear => x,
            Self::Soft => x * x,
            Self::Late => {
                let square = x * x;
                square * square
            }
        }
    }

    /// The mean back out of it.
    #[inline]
    fn lower(self, mean: f64) -> f64 {
        match self {
            Self::Early => mean * mean,
            Self::Linear => mean,
            Self::Soft => mean.max(0.0).sqrt(),
            Self::Late => mean.max(0.0).sqrt().sqrt(),
        }
    }
}

/// ⛔ **The ramp: the power mean of the last `window` values**, per sample. Values before the
/// first push count as one: unity gain.
///
/// ⚠ At [`Shape::Linear`] this is the arithmetic the limiter's ramp always ran, operation for
/// operation, so a project saved before the algorithms came sounds as it did.
#[derive(Clone, Debug, Default)]
pub(super) struct Ramp {
    /// The last values (not lifted), a ring.
    values: Vec<f64>,
    /// Where the next is written.
    cursor: usize,
    /// The ring's length less one.
    mask: usize,
    /// The window it averages over.
    window: usize,
    /// The shape the running sum is in.
    shape: Shape,
    /// The running sum of the window, lifted.
    sum: f64,
}

impl Ramp {
    /// Room for a window of up to `capacity`.
    pub(super) fn prepare(&mut self, capacity: usize) {
        let size = (capacity + 1).next_power_of_two();
        self.values = vec![1.0; size];
        self.mask = size - 1;
        self.window = 1;
        self.reset();
    }

    /// Back to unity.
    pub(super) fn reset(&mut self) {
        self.values.fill(1.0);
        self.cursor = 0;
        #[allow(clippy::cast_precision_loss)]
        let sum = self.window as f64;
        self.sum = sum;
    }

    /// The lifted sum of the last `window` values, from scratch.
    fn resum(&self, window: usize) -> f64 {
        (1..=window)
            .map(|back| {
                self.shape
                    .lift(self.values[(self.cursor + self.values.len() - back) & self.mask])
            })
            .sum()
    }

    /// Push `value` and answer the power mean of the last `window` pushed, never over one.
    pub(super) fn push(&mut self, value: f64, window: usize, shape: Shape) -> f64 {
        if self.values.is_empty() {
            return value;
        }
        let window = window.clamp(1, self.values.len());
        if window != self.window || shape != self.shape {
            // ⚠ The look-ahead or the algorithm moved: re-sum once rather than carry a sum of
            // the wrong length or in the wrong domain.
            self.window = window;
            self.shape = shape;
            self.sum = self.resum(window);
        }
        let leaving = self.values[(self.cursor + self.values.len() - window) & self.mask];
        self.values[self.cursor] = value;
        self.sum += shape.lift(value) - shape.lift(leaving);
        self.cursor = (self.cursor + 1) & self.mask;
        if self.cursor == 0 {
            // ⚠ Once a lap, from scratch — so rounding in the running sum cannot drift for the
            // length of a session.
            self.sum = self.resum(window);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = self.sum / window as f64;
        shape.lower(mean).min(1.0)
    }
}

/// ⛔ **One of the eight algorithms, as numbers** — how its one envelope is voiced. Every time is
/// relative to the panel's Release (and the release stage's attack to its Attack), so the panel
/// moves every algorithm the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Voicing {
    /// The transient recovery's release, × Release.
    pub(super) fast: f64,
    /// The release recovery's release, × Release.
    pub(super) slow: f64,
    /// The release recovery's own attack, ms, added to the panel's Attack.
    pub(super) attack_ms: f64,
    /// The attack ramp's shape.
    pub(super) shape: Shape,
    /// The knee under the ceiling, dB (the one gain computer's, at an infinite ratio).
    pub(super) knee_db: f64,
    /// How long the held gain is held past the look-ahead, ms.
    pub(super) hold_ms: f64,
    /// ⚠ How far the transient recovery slows as the reduction deepens: at full depth its
    /// release is `1 + 4·adaptive` times as long — light reduction lets go fast, heavy reduction
    /// slowly.
    pub(super) adaptive: f64,
    /// Whether the gained input is soft-clipped, oversampled, before the detector and the line
    /// sees it — the near-clipping algorithm's density.
    pub(super) pre_clip: bool,
}

/// The algorithms that are as they always were: one recovery, timed by the panel alone.
const fn classic(scale: f64) -> Voicing {
    Voicing {
        fast: scale,
        slow: scale,
        attack_ms: 0.0,
        shape: Shape::Linear,
        knee_db: 0.0,
        hold_ms: 0.0,
        adaptive: 0.0,
        pre_clip: false,
    }
}

/// ⛔⛔ **THE EIGHT ALGORITHMS, in the selector's order** (D7: the producer picks one).
///
/// ⚠ The first three are the three the limiter always had, at their old indices and with their
/// old law exactly: a project saved with any of them sounds as it did. Each is described by what
/// it does (`builderNotes.pro-l`, the behaviours, named ours):
///
/// 0. **Clear** — the source's own character first: one recovery at the panel's release.
/// 1. **Snap** — keeps the punch: a quick recovery, so a hard push pumps rather than distorts.
/// 2. **Hold** — no audible distortion: a long recovery that grabs and stays, for dynamic material
///    that would rather give up loudness than be coloured.
/// 3. **Crisp** — keeps the attack: the ramp drops late, so the start of a transient is not
///    turned down before it, and short reductions let go at once.
/// 4. **Balanced** — loudness against transparency for anything: a soft knee and a release that
///    slows only for sustained reduction.
/// 5. **Dense** — near clipping: the peaks over the ceiling soft-clipped first (oversampled),
///    then a very fast envelope. Loudest of the set, a little distortion traded for density.
/// 6. **Adaptive** — clean at very high loudness on any material: the recovery slows as the
///    reduction deepens, the release stage engages only for what is sustained.
/// 7. **Glue** — for a bus or a track: an early, smooth ramp, a hold and a slow release, the
///    pump heard when it is pushed.
pub(super) const VOICINGS: [Voicing; 8] = [
    classic(1.0),
    classic(0.4),
    classic(2.5),
    Voicing {
        fast: 0.2,
        slow: 1.2,
        attack_ms: 6.0,
        shape: Shape::Late,
        knee_db: 0.0,
        hold_ms: 0.0,
        adaptive: 0.2,
        pre_clip: false,
    },
    Voicing {
        fast: 0.5,
        slow: 1.5,
        attack_ms: 15.0,
        shape: Shape::Soft,
        knee_db: 1.0,
        hold_ms: 0.0,
        adaptive: 0.4,
        pre_clip: false,
    },
    Voicing {
        fast: 0.15,
        slow: 0.6,
        attack_ms: 3.0,
        shape: Shape::Late,
        knee_db: 0.0,
        hold_ms: 0.0,
        adaptive: 0.0,
        pre_clip: true,
    },
    Voicing {
        fast: 0.4,
        slow: 2.0,
        attack_ms: 25.0,
        shape: Shape::Soft,
        knee_db: 1.5,
        hold_ms: 0.0,
        adaptive: 0.8,
        pre_clip: false,
    },
    Voicing {
        fast: 1.2,
        slow: 3.0,
        attack_ms: 40.0,
        shape: Shape::Early,
        knee_db: 2.0,
        hold_ms: 8.0,
        adaptive: 0.0,
        pre_clip: false,
    },
];

/// The longest hold any algorithm has, ms — the window minimum is reserved for it.
pub(super) const MAX_HOLD_MS: f64 = 8.0;

/// ⛔ **The law the envelope runs this block**, worked out once from the panel and the algorithm.
#[derive(Clone, Copy, Debug)]
pub(super) struct Law {
    /// The window minimum's length: the look-ahead, one, and the hold.
    pub(super) hold_window: usize,
    /// The ramp's length: the look-ahead less the interpolator's span.
    pub(super) ramp_window: usize,
    /// The ramp's shape.
    pub(super) shape: Shape,
    /// The transient recovery's coefficient at no reduction, and at full reduction.
    pub(super) fast_light: f64,
    pub(super) fast_deep: f64,
    /// The release recovery's attack and release coefficients.
    pub(super) slow_attack: f64,
    pub(super) slow_release: f64,
    /// How much of the other channel each stage hears, `0 ..= 1`.
    pub(super) transient_link: f64,
    pub(super) release_link: f64,
}

/// A one-pole's coefficient for a time constant of `seconds` at `rate`; an instant one at zero.
pub(super) fn coefficient(seconds: f64, rate: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        (-1.0 / (seconds * rate)).exp()
    }
}

/// ⛔ `own` moved `amount` of the way to `linked`, exact at both ends — so a full link is the
/// linked value to the bit, as the always-linked limiter's was.
#[inline]
pub(super) fn toward(own: f64, linked: f64, amount: f64) -> f64 {
    if amount >= 1.0 {
        linked
    } else if amount <= 0.0 {
        own
    } else {
        amount.mul_add(linked - own, own)
    }
}

/// One channel's envelope.
#[derive(Clone, Debug, Default)]
pub(super) struct Stage {
    /// The look-ahead hold.
    hold: WindowMin,
    /// The transient recovery.
    fast: f64,
    /// The release recovery.
    slow: f64,
    /// The attack ramp.
    ramp: Ramp,
}

impl Stage {
    fn prepare(&mut self, hold_capacity: usize, ramp_capacity: usize) {
        self.hold.prepare(hold_capacity);
        self.ramp.prepare(ramp_capacity);
        self.reset();
    }

    fn reset(&mut self) {
        self.hold.reset();
        self.ramp.reset();
        self.fast = 1.0;
        self.slow = 1.0;
    }
}

/// ⛔ **A stereo pair's envelopes**, linked as the law says.
#[derive(Clone, Debug, Default)]
pub(super) struct Pair {
    stages: [Stage; CHANNELS],
}

impl Pair {
    /// Room for the longest hold and ramp.
    pub(super) fn prepare(&mut self, hold_capacity: usize, ramp_capacity: usize) {
        for stage in &mut self.stages {
            stage.prepare(hold_capacity, ramp_capacity);
        }
    }

    /// Back to unity.
    pub(super) fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    /// ⛔ **One sample**: each channel's needed gain in, each channel's applied gain out.
    ///
    /// ⚠ With both links full (the default) the two channels run identical arithmetic on the
    /// same linked value, which is the always-linked limiter's single gain, bit for bit.
    pub(super) fn step(&mut self, required: [f64; CHANNELS], law: &Law) -> [f64; CHANNELS] {
        let lowest = required[0].min(required[1]);
        for (stage, needed) in self.stages.iter_mut().zip(required) {
            let held = stage
                .hold
                .push(toward(needed, lowest, law.transient_link), law.hold_window);
            // ⚠ The transient recovery: instant down, its release slowing with the depth.
            let release = if law.fast_deep > law.fast_light {
                (law.fast_deep - law.fast_light).mul_add(1.0 - stage.fast, law.fast_light)
            } else {
                law.fast_light
            };
            stage.fast = if held < stage.fast {
                held
            } else {
                release.mul_add(stage.fast - held, held)
            };
            // ⚠ The release recovery: from the same held gain, engaging at its attack.
            stage.slow = if held < stage.slow {
                law.slow_attack.mul_add(stage.slow - held, held)
            } else {
                law.slow_release.mul_add(stage.slow - held, held)
            };
        }
        let deepest_release = self.stages[0].slow.min(self.stages[1].slow);
        let mut gains = [1.0; CHANNELS];
        for (gain, stage) in gains.iter_mut().zip(&mut self.stages) {
            let release = toward(stage.slow, deepest_release, law.release_link);
            *gain = stage
                .ramp
                .push(stage.fast.min(release), law.ramp_window, law.shape)
                .min(1.0);
        }
        gains
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law(shape: Shape) -> Law {
        Law {
            hold_window: 21,
            ramp_window: 9,
            shape,
            fast_light: coefficient(0.01, 48_000.0),
            fast_deep: coefficient(0.01, 48_000.0),
            slow_attack: 0.0,
            slow_release: coefficient(0.01, 48_000.0),
            transient_link: 1.0,
            release_link: 1.0,
        }
    }

    #[test]
    fn every_shape_is_fully_down_once_the_whole_window_is() {
        // ⛔ The ceiling's guarantee does not depend on the shape: a needed gain held across the
        // window comes out exactly.
        for shape in [Shape::Early, Shape::Linear, Shape::Soft, Shape::Late] {
            let mut pair = Pair::default();
            pair.prepare(64, 64);
            let law = law(shape);
            let mut out = [1.0; 2];
            for _ in 0..law.ramp_window + 2 {
                out = pair.step([0.25, 0.25], &law);
            }
            assert!((out[0] - 0.25).abs() < 1e-12, "{shape:?}: {}", out[0]);
        }
    }

    #[test]
    fn a_late_ramp_turns_down_less_before_the_peak_than_an_early_one() {
        let ramp = |shape: Shape| -> Vec<f64> {
            let mut pair = Pair::default();
            pair.prepare(64, 64);
            let law = law(shape);
            (0..law.ramp_window)
                .map(|_| pair.step([0.25, 0.25], &law)[0])
                .collect()
        };
        let (early, linear, late) = (ramp(Shape::Early), ramp(Shape::Linear), ramp(Shape::Late));
        for at in 1..early.len() - 1 {
            assert!(early[at] < linear[at] && linear[at] < late[at], "at {at}");
        }
    }

    #[test]
    fn the_release_stage_holds_what_was_sustained_and_lets_a_transient_go() {
        // ⛔ The two recoveries inside one envelope: a 1 ms dip comes back at the transient rate;
        // a 300 ms dip, which the release stage had time to engage on, comes back at its rate.
        let rate = 48_000.0;
        let law = Law {
            hold_window: 1,
            ramp_window: 1,
            shape: Shape::Linear,
            fast_light: coefficient(0.005, rate),
            fast_deep: coefficient(0.005, rate),
            slow_attack: coefficient(0.05, rate),
            slow_release: coefficient(0.5, rate),
            transient_link: 1.0,
            release_link: 1.0,
        };
        let recovered_after = |dip: usize| -> f64 {
            let mut pair = Pair::default();
            pair.prepare(8, 8);
            for _ in 0..dip {
                pair.step([0.5, 0.5], &law);
            }
            let mut gain = 0.0;
            for _ in 0..4_800 {
                gain = pair.step([1.0, 1.0], &law)[0];
            }
            gain
        };
        let after_transient = recovered_after(48);
        let after_sustained = recovered_after(14_400);
        assert!(after_transient > 0.97, "a transient left {after_transient}");
        assert!(
            after_sustained < 0.75,
            "a sustained dip came back to {after_sustained}"
        );
    }

    #[test]
    fn the_links_are_apart() {
        // ⚠ A dip on the left only. No transient link: the right's transient recovery stays at
        // unity; a full release link then pulls it down only as far as the left's release stage.
        let rate = 48_000.0;
        let mut law = law(Shape::Linear);
        law.hold_window = 1;
        law.ramp_window = 1;
        law.slow_attack = coefficient(0.02, rate);
        law.transient_link = 0.0;
        let right_after = |release_link: f64, dip: usize| -> f64 {
            let mut law = law;
            law.release_link = release_link;
            let mut pair = Pair::default();
            pair.prepare(8, 8);
            let mut right = 1.0;
            for _ in 0..dip {
                right = pair.step([0.5, 1.0], &law)[1];
            }
            right
        };
        assert_eq!(right_after(0.0, 4_800), 1.0, "unlinked, the right moved");
        // A short dip: the left's release stage has barely engaged, so the right barely moves.
        assert!(right_after(1.0, 10) > 0.95);
        // A long one: it has, and the right follows it.
        assert!(right_after(1.0, 4_800) < 0.55);
    }
}
