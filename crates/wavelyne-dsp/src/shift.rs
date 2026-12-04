//! ⛔⛔ **THE ONE REAL-TIME PITCH SHIFTER** — two Hann-windowed taps on a ring, half a grain
//! apart, read with a four-point Hermite: written for `Wavelyne Bass Unison` (TASK-443) and
//! moved here, unchanged, when `Wavelyne Sub`'s band sub needed one (TASK-606). ⛔ *Never a
//! second pitch tracker or pitch shifter* (`build-prompts-guide.md` § F-41): the voices and the
//! sub share this one.
//!
//! The taps sweep a grain around its middle, so a shifter reading a ring is centred
//! `grain / 2 + 2` samples late — the latency a device built on it declares.

/// ⛔⛔ **ONE VOICE'S PITCH SHIFTER** — two taps on a shared ring, half a grain apart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shifter {
    /// Where the first tap is in its sweep, `0.0 .. 1.0`; the second is half a turn on.
    phase: f64,
    /// How far the phase moves per sample.
    step: f64,
    /// Up or down.
    up: bool,
}

impl Shifter {
    /// ⛔ At the middle of its sweep — so the voice is centred on the declared latency.
    pub(crate) const fn new() -> Self {
        Self {
            phase: 0.5,
            step: 0.0,
            up: true,
        }
    }

    /// ⛔ Back to the middle of its sweep, its tuning kept.
    pub(crate) const fn restart(&mut self) {
        self.phase = 0.5;
    }

    /// Set to `cents` for a grain of `grain` samples.
    pub(crate) fn tune(&mut self, cents: f64, grain: f64) {
        let ratio = 2f64.powf(cents / 1_200.0);
        self.step = (1.0 - ratio).abs() / grain.max(1.0);
        self.up = cents >= 0.0;
    }

    /// ⛔⛔ **Set to `cents` with every grain read BACKWARDS** — TASK-651, `Wavelyne Echo
    /// Reverb`'s smooth shimmer: each grain played reversed at the interval, which blurs the
    /// shift's flutter into a wash. ⚠ The same two taps and the same windows, no second engine:
    /// a tap reading backwards at `ratio` moves away from the head by `1 + ratio` a sample, so
    /// it is a falling sweep ([`Self::read`]'s `up = false`) at that rate — the read itself is
    /// untouched.
    pub(crate) fn tune_reversed(&mut self, cents: f64, grain: f64) {
        let ratio = 2f64.powf(cents / 1_200.0);
        self.step = (1.0 + ratio) / grain.max(1.0);
        self.up = false;
    }

    /// ⛔ **One sample out of `ring`** (written up to `write`, exclusive), the phase moved on.
    #[inline]
    pub(crate) fn read(&mut self, ring: &[f64], write: usize, grain: f64) -> f64 {
        self.read_behind(ring, write, grain, 0.0, 1.0)
    }

    /// ⛔ **[`Self::read`], `behind` samples further back and spliced `hardness` times as
    /// steeply** — the same two taps, swept the same way (TASK-644: `Wavelyne Chorus`'s
    /// doubler sits each shifted voice its own delay behind, drifts that delay without a click,
    /// and its third style splices harder).
    ///
    /// ⚠ The hardness steepens the crossfade about its middle (`½ + (w − ½)·hardness`, held to
    /// `0 ..= 1`), so the two weights still sum to one at every hardness. At a `behind` of zero
    /// and a hardness of one it is [`Self::read`] exactly; the ring must hold
    /// `grain + behind + 4` samples.
    #[inline]
    pub(crate) fn read_behind(
        &mut self,
        ring: &[f64],
        write: usize,
        grain: f64,
        behind: f64,
        hardness: f64,
    ) -> f64 {
        // ⚠ The taps are half a turn apart, so their Hann weights are `sin²` and `cos²` of one
        // angle and sum to one: a sine a read, not two (TASK-450).
        let hann = (core::f64::consts::PI * self.phase).sin().powi(2);
        let first = if hardness > 1.0 {
            (hann - 0.5).mul_add(hardness, 0.5).clamp(0.0, 1.0)
        } else {
            hann
        };
        let mut sum = 0.0;
        for (offset, weight) in [(0.0, first), (0.5, 1.0 - first)] {
            let phase = (self.phase + offset).fract();
            let sweep = if self.up { 1.0 - phase } else { phase };
            // ⚠ Two samples clear of the head, which a Hermite reads one past its point.
            let delay = sweep.mul_add(grain, 2.0) + behind;
            if weight > 0.0 {
                sum += weight * hermite(ring, write, delay);
            }
        }
        self.phase = (self.phase + self.step).fract();
        sum
    }
}

/// ⛔ **The ring `delay` samples behind `write`**, by a four-point Hermite. ⚠ A ring a power of
/// two long wraps a tap by a mask rather than a division — four a tap, twenty taps a sample at
/// eight voices (TASK-450); a ring of any other length (a `DelayLine` exactly as long as it was
/// asked for, TASK-679F) by one compare for its newest tap and a step back for each older one,
/// no division either.
#[inline]
pub(crate) fn hermite(ring: &[f64], write: usize, delay: f64) -> f64 {
    let length = ring.len();
    if length < 4 {
        return 0.0;
    }
    let whole = delay.floor();
    let t = delay - whole;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let back = whole as usize;
    // ⚠ Reading backwards: `y1` is `back` behind, `y2` one nearer the past.
    let (y0, y1, y2, y3) = if length.is_power_of_two() {
        let at = |behind: usize| ring[write.wrapping_sub(behind) & (length - 1)];
        (at(back), at(back + 1), at(back + 2), at(back + 3))
    } else {
        // The newest tap folded once (a delay is clamped inside the ring; the `min` keeps a
        // stray caller in bounds), each older one a step back that wraps at the start.
        let mut at = write.min(length - 1) + length - back.min(length - 4);
        if at >= length {
            at -= length;
        }
        if at >= 3 {
            // ⚠ Clear of the start (nearly always): the four read straight.
            (ring[at], ring[at - 1], ring[at - 2], ring[at - 3])
        } else {
            let older = |index: usize| if index == 0 { length - 1 } else { index - 1 };
            let (i1, i2) = (older(at), older(older(at)));
            (ring[at], ring[i1], ring[i2], ring[older(i2)])
        }
    };
    // ⚠ `y0` the newest, so the fraction runs from `y1` toward `y2`... reversed into time order.
    let (p0, p1, p2, p3) = (y3, y2, y1, y0);
    let u = 1.0 - t;
    let c1 = 0.5 * (p2 - p0);
    let c2 = 2.5f64.mul_add(-p1, p0) + 2.0f64.mul_add(p2, -0.5 * p3);
    let c3 = 0.5 * (p3 - p0) + 1.5 * (p1 - p2);
    ((c3 * u + c2) * u + c1).mul_add(u, p1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::magnitude_at;

    const RATE: f64 = 48_000.0;
    const GRAIN: f64 = 2_048.0;

    /// A second of a 600 Hz sine through one shifter, after a settling second.
    fn shifted(cents: f64, reversed: bool) -> Vec<f64> {
        let mut ring = vec![0.0_f64; 4_096];
        let mut write = 0;
        let mut shifter = Shifter::new();
        if reversed {
            shifter.tune_reversed(cents, GRAIN);
        } else {
            shifter.tune(cents, GRAIN);
        }
        let mut out = Vec::new();
        for n in 0..96_000 {
            let phase = core::f64::consts::TAU * 600.0 * f64::from(n) / RATE;
            ring[write] = phase.sin();
            write = (write + 1) & (ring.len() - 1);
            let sample = shifter.read(&ring, write, GRAIN);
            if n >= 48_000 {
                out.push(sample);
            }
        }
        out
    }

    /// ⛔ The energy of `signal` within ±15 % of `centre`, probed every 0.75 %. ⚠ A granular
    /// shift lands its energy on sidebands a grain's rate apart around the interval, not on
    /// one exact frequency, so the band is what is measured.
    fn band(signal: &[f64], centre: f64) -> f64 {
        (-20..=20)
            .map(|step| {
                let at = centre * f64::from(step).mul_add(0.0075, 1.0);
                magnitude_at(signal, at, RATE).powi(2)
            })
            .sum()
    }

    #[test]
    fn a_reversed_grain_lands_on_its_interval() {
        // ⛔ TASK-651: the smooth shimmer reads every grain backwards — and still
        // lands on the interval asked for. A sine reversed is a sine at the same
        // pitch, so the shift's own interval is what is measured.
        for cents in [1_200.0, -1_200.0, 2_400.0, -2_400.0, 700.0, 0.0] {
            let out = shifted(cents, true);
            let target = 600.0 * 2f64.powf(cents / 1_200.0);
            let at_target = band(&out, target);
            // ⚠ A third either side: past the target's band, never overlapping it.
            for other in [target * 0.75, target * 1.33] {
                let elsewhere = band(&out, other);
                assert!(
                    at_target > elsewhere * 4.0,
                    "{cents} cents reversed: {at_target:.4} around {target:.0} Hz against \
                     {elsewhere:.4} around {other:.0} Hz"
                );
            }
        }
    }

    /// How many samples of a rising ramp, read through a shifter at `cents`, come out LOWER
    /// than the sample before — from the fourth grain on.
    fn falls(cents: f64, reversed: bool) -> usize {
        let mut ring = vec![0.0_f64; 4_096];
        let mut write = 0;
        let mut shifter = Shifter::new();
        if reversed {
            shifter.tune_reversed(cents, GRAIN);
        } else {
            shifter.tune(cents, GRAIN);
        }
        let mut last = 0.0;
        let mut falling = 0;
        for n in 0..20_000_u32 {
            ring[write] = f64::from(n);
            write = (write + 1) & (ring.len() - 1);
            let sample = shifter.read(&ring, write, GRAIN);
            if n > 8_000 && sample < last {
                falling += 1;
            }
            last = sample;
        }
        falling
    }

    #[test]
    fn a_reversed_grain_runs_the_other_way() {
        // ⚠ And it IS reversed, not the forward shift by another name. A rising ramp read
        // forward an octave up only ever rises; read a grain at a time backwards it FALLS
        // wherever one grain has the windows to itself — its own slope, `−ratio`, outweighing
        // the crossfade to the other.
        assert_eq!(falls(1_200.0, false), 0, "the forward read fell");
        for cents in [0.0, 1_200.0] {
            let falling = falls(cents, true);
            assert!(
                falling > 1_800,
                "the reversed read at {cents} cents fell on only {falling} of 12,000 samples"
            );
        }
    }
}
