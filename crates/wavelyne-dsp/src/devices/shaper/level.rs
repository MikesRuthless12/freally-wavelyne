//! ⛔ **The volume, pan and width shapers** — the kinds that move a level or a place (TASK-649).
//!
//! - **Volume**: gain = `1 − depth·(1 − y)`, so the graph is linear amplitude (its middle −6 dB)
//!   and the top is unity; then the trim (±24 dB) for lifting what the curve leaves.
//! - **Pan**: the curve is the place, −1 (left) to 1 (right), moved by depth, an offset and a
//!   seeded random place each cycle; level-panned by one of four laws, or both channels moved
//!   together, and blended with a short delay that pans by time (the earlier side is heard as the
//!   nearer one) up to 40 ms.
//! - **Width**: the side signal scaled from nothing to twice itself, the mid untouched — mono-safe
//!   until the level compensation is turned on.

use super::state::BANDS;
use crate::delay::DelayLine;
use crate::device::CHANNELS;

/// ⛔ **The volume's gain at curve value `y`**, depth `depth` and a trim of `trim` (linear).
#[inline]
#[must_use]
pub(crate) fn volume_gain(y: f64, depth: f64, trim: f64) -> f64 {
    depth.mul_add(y - 1.0, 1.0) * trim
}

/// ⛔⛔ **The volume's rises and falls slowed** — an attack for a step up of the curve, a release
/// for a step down, each along a bow of its tension (the crate's one segment law,
/// [`super::curve::fraction`]): a gate opening over 100 ms with a straight bow is half open at
/// 50 ms and open at 100. ⚠ A curve that moves every frame re-aims every frame, so it lags its
/// curve the way a smoother would rather than stepping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Glide {
    /// Where the glide started.
    start: f64,
    /// Where it is going.
    goal: f64,
    /// How far along it is, 0 → 1.
    progress: f64,
    /// Where it is.
    out: f64,
    /// Whether it has a place to glide from: not until its first frame.
    primed: bool,
}

impl Glide {
    /// Back to unprimed — the next frame starts where its curve is.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// ⛔ **One frame towards `target`**: `attack` frames for a rise, `release` for a fall, along a
    /// bow of `tension` (−1 → 1).
    pub(crate) fn next(&mut self, target: f64, attack: f64, release: f64, tension: f32) -> f64 {
        if !self.primed {
            *self = Self {
                start: target,
                goal: target,
                progress: 1.0,
                out: target,
                primed: true,
            };
            return target;
        }
        if (target - self.goal).abs() > 1e-12 {
            self.start = self.out;
            self.goal = target;
            self.progress = 0.0;
        }
        let span = if self.goal >= self.start {
            attack
        } else {
            release
        };
        if span <= 1.0 {
            self.progress = 1.0;
            self.out = self.goal;
            return self.out;
        }
        self.progress = (self.progress + 1.0 / span).min(1.0);
        let along = super::curve::fraction(super::curve::Segment::Curve, tension, self.progress);
        self.out = (self.goal - self.start).mul_add(along, self.start);
        self.out
    }
}

/// The pan laws, in the selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PanLaw {
    /// −3 dB at the centre, unity there here, +3 dB at the side.
    #[default]
    EqualPower,
    /// −4.5 dB at the centre.
    Compromise,
    /// −6 dB at the centre.
    Linear,
    /// The far side turned down, the near one never up.
    Balance,
    /// Both channels moved together, the far one folded into the near.
    Rotate,
}

impl PanLaw {
    /// The law a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Compromise,
            2 => Self::Linear,
            3 => Self::Balance,
            4 => Self::Rotate,
            _ => Self::EqualPower,
        }
    }
}

/// ⛔ **`(left, right)` panned to `place`** (−1 → 1) by `law` — unity at the centre in every law.
#[must_use]
pub(crate) fn pan_level(left: f64, right: f64, place: f64, law: PanLaw) -> (f64, f64) {
    let place = place.clamp(-1.0, 1.0);
    match law {
        PanLaw::EqualPower | PanLaw::Compromise => {
            let angle = (place + 1.0) * core::f64::consts::FRAC_PI_4;
            let (gl, gr) = (angle.cos(), angle.sin());
            if law == PanLaw::EqualPower {
                let unity = core::f64::consts::SQRT_2;
                (left * gl * unity, right * gr * unity)
            } else {
                // `cos^1.5`, normalised at the centre: −4.5 dB there, +4.5 dB at the side.
                let centre = core::f64::consts::FRAC_1_SQRT_2.powf(1.5);
                (
                    left * gl.max(0.0).powf(1.5) / centre,
                    right * gr.max(0.0).powf(1.5) / centre,
                )
            }
        }
        PanLaw::Linear => (left * (1.0 - place), right * (1.0 + place)),
        PanLaw::Balance => (
            left * (1.0 - place).min(1.0),
            right * (1.0 + place).min(1.0),
        ),
        PanLaw::Rotate => {
            if place >= 0.0 {
                (left * (1.0 - place), place.mul_add(left, right))
            } else {
                ((-place).mul_add(right, left), right * (1.0 + place))
            }
        }
    }
}

/// ⛔ **The pan shaper's delay lines** — one per channel per band, for the panning by time.
#[derive(Clone, Debug)]
pub(crate) struct PanDelay {
    /// `[band][channel]`.
    lines: Vec<[DelayLine; CHANNELS]>,
    /// The rate.
    rate: f64,
}

/// The longest pan delay, ms.
const MAX_PAN_DELAY_MS: f64 = 40.0;

impl PanDelay {
    /// Lines for 40 ms at `rate`. Allocates.
    pub(crate) fn new(rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = (MAX_PAN_DELAY_MS / 1_000.0 * rate) as usize + 16;
        Self {
            lines: (0..BANDS)
                .map(|_| [DelayLine::new(length), DelayLine::new(length)])
                .collect(),
            rate,
        }
    }

    /// Empty every line.
    pub(crate) fn reset(&mut self) {
        for pair in &mut self.lines {
            for line in pair {
                line.reset();
            }
        }
    }

    /// ⛔ **`(left, right)` of band `band` panned by time** to `place`: the far side delayed by
    /// `delay_ms × |place|`. ⚠ Writes both lines every frame, so a place that moves reads a line
    /// that has been listening all along.
    pub(crate) fn pan(
        &mut self,
        band: usize,
        left: f64,
        right: f64,
        place: f64,
        delay_ms: f64,
    ) -> (f64, f64) {
        let Some(pair) = self.lines.get_mut(band) else {
            return (left, right);
        };
        pair[0].write(left);
        pair[1].write(right);
        let delay =
            (delay_ms.clamp(0.0, MAX_PAN_DELAY_MS) / 1_000.0 * self.rate) * place.abs().min(1.0);
        if place >= 0.0 {
            (super::common::read_past(&pair[0], delay), right)
        } else {
            (left, super::common::read_past(&pair[1], delay))
        }
    }
}

/// ⛔ **`(left, right)` at width `width`** (0 → 2): the side scaled, the mid kept; with
/// `compensate`, the whole held to the level an even mix of mid and side would have had.
#[inline]
#[must_use]
pub(crate) fn widen(left: f64, right: f64, width: f64, compensate: bool) -> (f64, f64) {
    let mid = 0.5 * (left + right);
    let side = 0.5 * (left - right) * width;
    let gain = if compensate {
        (2.0 / width.mul_add(width, 1.0)).sqrt()
    } else {
        1.0
    };
    ((mid + side) * gain, (mid - side) * gain)
}
