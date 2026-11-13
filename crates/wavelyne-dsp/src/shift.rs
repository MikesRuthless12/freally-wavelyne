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

/// ⛔ **The ring `delay` samples behind `write`**, by a four-point Hermite. ⚠ The ring is a
/// power of two long, so a tap wraps by a mask rather than a division — four a tap, twenty taps
/// a sample at eight voices (TASK-450).
#[inline]
pub(crate) fn hermite(ring: &[f64], write: usize, delay: f64) -> f64 {
    let length = ring.len();
    if length < 4 || !length.is_power_of_two() {
        return 0.0;
    }
    let mask = length - 1;
    let whole = delay.floor();
    let t = delay - whole;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let back = whole as usize;
    let at = |behind: usize| ring[write.wrapping_sub(behind) & mask];
    // ⚠ Reading backwards: `y1` is `back` behind, `y2` one nearer the past.
    let (y0, y1, y2, y3) = (at(back), at(back + 1), at(back + 2), at(back + 3));
    // ⚠ `y0` the newest, so the fraction runs from `y1` toward `y2`... reversed into time order.
    let (p0, p1, p2, p3) = (y3, y2, y1, y0);
    let u = 1.0 - t;
    let c1 = 0.5 * (p2 - p0);
    let c2 = 2.5f64.mul_add(-p1, p0) + 2.0f64.mul_add(p2, -0.5 * p3);
    let c3 = 0.5 * (p3 - p0) + 1.5 * (p1 - p2);
    ((c3 * u + c2) * u + c1).mul_add(u, p1)
}
