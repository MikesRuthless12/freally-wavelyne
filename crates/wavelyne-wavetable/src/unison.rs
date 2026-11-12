//! ⛔⛔ **Unison: up to sixteen copies of an oscillator** (TASK-661) — detune by five spreads,
//! blend, width, stacking, and spreads of table position and warp.
//!
//! [`Layout::new`] lays the copies out once per control tick: each copy's pitch offset, its two
//! channel gains, and how far it moves the table position and the warps. Every kind reads the
//! same layout ([`crate::osc::OscFrame::unison`]), so a granular or sample oscillator's unison
//! behaves as the wavetable's does.
//!
//! - **Level is held as copies are added**: the gains are normalised to constant power, so
//!   unison at 16 is as loud as one copy.
//! - **Blend** is the side copies against the centre one (or two): at 0 only the centre sounds.
//! - **Width** spreads the copies across the stereo field, alternating sides so neighbouring
//!   detunes never pile up on one side.

use crate::MAX_UNISON;

/// How unison copies spread their detune.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    /// Evenly.
    Even,
    /// ⛔ Dense in the middle, with a few far out — the classic stacked-saw spread.
    Dense,
    /// Growing outward by equal ratios.
    Exponential,
    /// The outermost copies closest in: the even spread folded back on itself.
    Inverted,
    /// Seeded at each note — the same note at the same seed spreads the same way.
    Random,
}

impl Spread {
    /// The spread at a selector's index; past the end is [`Self::Even`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Dense,
            2 => Self::Exponential,
            3 => Self::Inverted,
            4 => Self::Random,
            _ => Self::Even,
        }
    }

    /// ⛔ Where a copy sits, `-1 ..= 1`, from its even position `x` (`-1 ..= 1`) and, for
    /// [`Self::Random`], its seeded draw `random` (`-1 ..= 1`).
    #[must_use]
    pub fn shape(self, x: f64, random: f64) -> f64 {
        match self {
            Self::Even => x,
            Self::Dense => x * 0.75f64.mul_add(x * x, 0.25),
            Self::Exponential => ((3.0 * x.abs()).exp2() - 1.0) / 7.0 * x.signum(),
            Self::Inverted => {
                if x == 0.0 {
                    0.0
                } else {
                    (1.0 - x.abs()).mul_add(0.75, 0.25).copysign(x)
                }
            }
            Self::Random => random.clamp(-1.0, 1.0),
        }
    }
}

/// How unison copies stack in pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stack {
    /// Every copy at the oscillator's pitch.
    Off,
    /// Every other copy an octave up.
    Octaves,
    /// Copies an octave and an octave and a fifth up, in turn.
    OctaveAndFifth,
    /// The centre copy an octave down.
    CentreDownOne,
    /// The centre copy two octaves down.
    CentreDownTwo,
}

impl Stack {
    /// The stack at a selector's index; past the end is [`Self::Off`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Octaves,
            2 => Self::OctaveAndFifth,
            3 => Self::CentreDownOne,
            4 => Self::CentreDownTwo,
            _ => Self::Off,
        }
    }

    /// ⛔ Copy `copy`'s offset in semitones, of `count`, whose centre is `centre`.
    #[must_use]
    pub const fn semitones(self, copy: usize, centre: usize) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Octaves => {
                if copy % 2 == 1 {
                    12.0
                } else {
                    0.0
                }
            }
            Self::OctaveAndFifth => match copy % 3 {
                1 => 12.0,
                2 => 19.0,
                _ => 0.0,
            },
            Self::CentreDownOne => {
                if copy == centre {
                    -12.0
                } else {
                    0.0
                }
            }
            Self::CentreDownTwo => {
                if copy == centre {
                    -24.0
                } else {
                    0.0
                }
            }
        }
    }
}

/// ⛔ The widest the detune reaches at 100 %, in semitones either way.
pub const MAX_DETUNE: f64 = 1.0;

/// What one oscillator's unison controls say, for one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// How many copies, 1 to 16.
    pub copies: usize,
    /// Detune, `0 ..= 1`.
    pub detune: f64,
    /// Blend, `0 ..= 1`.
    pub blend: f64,
    /// Width, `0 ..= 1`.
    pub width: f64,
    /// The spread.
    pub spread: Spread,
    /// The stack.
    pub stack: Stack,
    /// How far the copies spread the table position, `0 ..= 1`.
    pub position_spread: f64,
    /// How far they spread the warps, `0 ..= 1`.
    pub warp_spread: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            copies: 1,
            detune: 0.0,
            blend: 1.0,
            width: 0.0,
            spread: Spread::Even,
            stack: Stack::Off,
            position_spread: 0.0,
            warp_spread: 0.0,
        }
    }
}

/// ⛔ **Where every copy sits for one tick.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// How many copies sound.
    pub copies: usize,
    /// Each copy's pitch offset, as a ratio of the oscillator's frequency.
    pub ratio: [f64; MAX_UNISON],
    /// Each copy's left gain.
    pub left: [f64; MAX_UNISON],
    /// Each copy's right gain.
    pub right: [f64; MAX_UNISON],
    /// Each copy's table position offset.
    pub position: [f64; MAX_UNISON],
    /// Each copy's warp amount offset.
    pub warp: [f64; MAX_UNISON],
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(&Settings::default(), &[0.0; MAX_UNISON])
    }
}

/// ⛔ Equal-power pan, unity at the centre: the gains for `pan` in `-1 ..= 1`.
#[must_use]
pub fn pan_gains(pan: f64) -> (f64, f64) {
    let pan = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let angle = (pan + 1.0) * core::f64::consts::FRAC_PI_4;
    let (sin, cos) = angle.sin_cos();
    (
        cos * core::f64::consts::SQRT_2,
        sin * core::f64::consts::SQRT_2,
    )
}

impl Layout {
    /// ⛔ **Lay the copies out.** `random` is each copy's seeded draw at the voice's start,
    /// `-1 ..= 1`, read by [`Spread::Random`].
    #[must_use]
    pub fn new(settings: &Settings, random: &[f64; MAX_UNISON]) -> Self {
        let copies = settings.copies.clamp(1, MAX_UNISON);
        let mut layout = Self {
            copies,
            ratio: [1.0; MAX_UNISON],
            left: [0.0; MAX_UNISON],
            right: [0.0; MAX_UNISON],
            position: [0.0; MAX_UNISON],
            warp: [0.0; MAX_UNISON],
        };
        if copies == 1 {
            layout.left[0] = 1.0;
            layout.right[0] = 1.0;
            layout.ratio[0] = (settings.stack.semitones(0, 0) / 12.0).exp2();
            return layout;
        }
        let detune = settings.detune.clamp(0.0, 1.0);
        let reach = MAX_DETUNE * detune * detune;
        let blend = settings.blend.clamp(0.0, 1.0);
        let width = settings.width.clamp(0.0, 1.0);
        let centre_low = (copies - 1) / 2;
        let centre_high = copies / 2;
        let mut power = 0.0;
        let mut weights = [0.0; MAX_UNISON];
        for copy in 0..copies {
            let x = 2.0f64.mul_add(copy as f64 / (copies - 1) as f64, -1.0);
            let place = settings.spread.shape(x, random[copy]);
            let stacked = settings.stack.semitones(copy, centre_low);
            layout.ratio[copy] = (place.mul_add(reach, stacked) / 12.0).exp2();
            layout.position[copy] = 0.5 * place * settings.position_spread.clamp(0.0, 1.0);
            layout.warp[copy] = 0.5 * place * settings.warp_spread.clamp(0.0, 1.0);
            let centre = copy == centre_low || copy == centre_high;
            let weight = if centre { 1.0 } else { blend };
            weights[copy] = weight;
            power += weight * weight;
            // ⚠ Alternate sides so neighbouring detunes are never on one side.
            let side = if copy % 2 == 0 { -1.0 } else { 1.0 };
            let (left, right) = pan_gains(side * x.abs() * width);
            layout.left[copy] = left;
            layout.right[copy] = right;
        }
        let normal = if power > 0.0 {
            power.sqrt().recip()
        } else {
            0.0
        };
        for ((left, right), weight) in layout
            .left
            .iter_mut()
            .zip(layout.right.iter_mut())
            .zip(&weights)
            .take(copies)
        {
            *left *= weight * normal;
            *right *= weight * normal;
        }
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(copies: usize) -> Settings {
        Settings {
            copies,
            detune: 0.5,
            blend: 0.75,
            width: 1.0,
            ..Settings::default()
        }
    }

    #[test]
    fn one_copy_is_the_plain_oscillator() {
        let layout = Layout::new(&Settings::default(), &[0.0; MAX_UNISON]);
        assert_eq!(layout.copies, 1);
        assert_eq!(
            (layout.ratio[0], layout.left[0], layout.right[0]),
            (1.0, 1.0, 1.0)
        );
    }

    #[test]
    fn power_is_held_as_copies_are_added() {
        for copies in 2..=MAX_UNISON {
            let layout = Layout::new(&settings(copies), &[0.0; MAX_UNISON]);
            // Equal-power pans carry twice the power of one centred channel pair at unity.
            let power: f64 = (0..copies)
                .map(|c| 0.5 * (layout.left[c].powi(2) + layout.right[c].powi(2)))
                .sum();
            assert!((power - 1.0).abs() < 1e-9, "{copies}: {power}");
        }
    }

    #[test]
    fn detune_reaches_its_limit_symmetrically() {
        let full = Settings {
            detune: 1.0,
            ..settings(5)
        };
        let layout = Layout::new(&full, &[0.0; MAX_UNISON]);
        let semitones = |c: usize| 12.0 * layout.ratio[c].log2();
        assert!((semitones(0) + MAX_DETUNE).abs() < 1e-9);
        assert!((semitones(4) - MAX_DETUNE).abs() < 1e-9);
        assert!(semitones(2).abs() < 1e-12);
    }

    #[test]
    fn blend_at_zero_leaves_only_the_centre() {
        let layout = Layout::new(
            &Settings {
                blend: 0.0,
                ..settings(5)
            },
            &[0.0; MAX_UNISON],
        );
        for copy in [0, 1, 3, 4] {
            assert_eq!(layout.left[copy], 0.0);
        }
        assert!(layout.left[2] > 0.0);
    }

    #[test]
    fn width_alternates_sides() {
        let layout = Layout::new(&settings(4), &[0.0; MAX_UNISON]);
        assert!(layout.left[0] > layout.right[0]);
        assert!(layout.right[1] > layout.left[1]);
        let narrow = Layout::new(
            &Settings {
                width: 0.0,
                ..settings(4)
            },
            &[0.0; MAX_UNISON],
        );
        for copy in 0..4 {
            assert!((narrow.left[copy] - narrow.right[copy]).abs() < 1e-12);
        }
    }

    #[test]
    fn every_spread_keeps_its_ends_and_is_odd() {
        for spread in [
            Spread::Even,
            Spread::Dense,
            Spread::Exponential,
            Spread::Inverted,
        ] {
            assert!((spread.shape(0.0, 0.0)).abs() < 1e-12, "{spread:?}");
            for x in [0.2, 0.6, 1.0] {
                let a = spread.shape(x, 0.0);
                assert!((a + spread.shape(-x, 0.0)).abs() < 1e-12, "{spread:?}");
                assert!(a.abs() <= 1.0 + 1e-12);
            }
        }
        assert!((Spread::Dense.shape(1.0, 0.0) - 1.0).abs() < 1e-12);
        // Dense is tighter in the middle than even.
        assert!(Spread::Dense.shape(0.3, 0.0) < 0.3);
        assert!((Spread::Random.shape(0.5, -0.4) + 0.4).abs() < 1e-12);
    }

    #[test]
    fn stacks_put_copies_where_they_say() {
        let octaves = Layout::new(
            &Settings {
                detune: 0.0,
                stack: Stack::Octaves,
                ..settings(4)
            },
            &[0.0; MAX_UNISON],
        );
        assert!((octaves.ratio[1] - 2.0).abs() < 1e-12);
        assert!((octaves.ratio[2] - 1.0).abs() < 1e-12);
        let fifth = Stack::OctaveAndFifth;
        assert!((fifth.semitones(2, 0) - 19.0).abs() < 1e-12);
        let down = Layout::new(
            &Settings {
                detune: 0.0,
                stack: Stack::CentreDownTwo,
                ..settings(3)
            },
            &[0.0; MAX_UNISON],
        );
        assert!((down.ratio[1] - 0.25).abs() < 1e-12);
    }

    #[test]
    fn the_spreads_of_position_and_warp_follow_the_detune_places() {
        let layout = Layout::new(
            &Settings {
                position_spread: 1.0,
                warp_spread: 0.5,
                ..settings(3)
            },
            &[0.0; MAX_UNISON],
        );
        assert!((layout.position[0] + 0.5).abs() < 1e-12);
        assert!((layout.position[2] - 0.5).abs() < 1e-12);
        assert!((layout.warp[2] - 0.25).abs() < 1e-12);
    }
}
