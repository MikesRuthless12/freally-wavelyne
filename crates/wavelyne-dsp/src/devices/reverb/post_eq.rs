//! ⛔⛔ **The post EQ** — the wet signal's own equaliser, after the tank
//! (TASK-643): `Wavelyne Reverb`'s six bands and `Wavelyne Plate`'s two.
//!
//! ▶ **On the crate's one filter core** ([`crate::filter::Svf`], and
//! [`crate::filter::butterworth_q`] for a cut's steep slopes), never a second:
//! a band is a bell, a shelf, a notch, or a low or high cut from 6 to
//! 96 dB/oct, placed on both channels, one of them, the mid or the side. With
//! Auto Gain on, the level the bands add or take away is given back, so
//! shaping the tail does not move the send's level.

use crate::filter::{butterworth_q, Band, OnePole, Shape, Svf};

/// ⛔ How many bands the post EQ has at most.
pub(super) const POST_BANDS: usize = 6;

/// The most second-order sections one cut runs: 96 dB/oct.
const MAX_SECTIONS: usize = 8;

/// ⛔ **What a band does**, in the Shape selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum PostShape {
    /// Nothing.
    #[default]
    Off,
    /// A lift or a dip at a frequency.
    Bell,
    /// Below a frequency.
    LowShelf,
    /// Above a frequency.
    HighShelf,
    /// Everything below goes.
    LowCut,
    /// Everything above goes.
    HighCut,
    /// One frequency goes.
    Notch,
}

impl PostShape {
    /// The shape at a selector's index.
    pub(super) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Bell,
            2 => Self::LowShelf,
            3 => Self::HighShelf,
            4 => Self::LowCut,
            5 => Self::HighCut,
            6 => Self::Notch,
            _ => Self::Off,
        }
    }
}

/// Each slope's order (6 dB/oct each).
const SLOPE_ORDERS: [usize; 7] = [1, 2, 4, 6, 8, 12, 16];

/// ⛔ **Where a band acts**, in the Placement selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Placement {
    /// Both channels.
    #[default]
    Stereo,
    /// The left only.
    Left,
    /// The right only.
    Right,
    /// The sum.
    Mid,
    /// The difference.
    Side,
}

impl Placement {
    /// The placement at a selector's index.
    pub(super) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Left,
            2 => Self::Right,
            3 => Self::Mid,
            4 => Self::Side,
            _ => Self::Stereo,
        }
    }
}

/// ⛔ **One band, as its controls say.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PostBand {
    /// What it does.
    pub(super) shape: PostShape,
    /// Where, in hertz.
    pub(super) freq_hz: f64,
    /// By how much, in decibels.
    pub(super) gain_db: f64,
    /// How wide.
    pub(super) q: f64,
    /// A cut's slope, as an index into the Slope selector (6 to 96 dB/oct).
    pub(super) slope: usize,
    /// Where it acts.
    pub(super) placement: Placement,
}

impl PostBand {
    /// Whether it changes anything.
    fn acts(&self) -> bool {
        match self.shape {
            PostShape::Off => false,
            PostShape::Bell | PostShape::LowShelf | PostShape::HighShelf => {
                self.gain_db.abs() > 1e-9
            }
            PostShape::LowCut | PostShape::HighCut | PostShape::Notch => true,
        }
    }
}

/// ⛔ **The post EQ.**
#[derive(Clone, Debug)]
pub(super) struct PostEq {
    /// The bands as last set.
    bands: [PostBand; POST_BANDS],
    /// Each band's sections, per channel of what it acts on.
    sections: [[[Svf; MAX_SECTIONS]; 2]; POST_BANDS],
    /// A 6 dB/oct cut's pole, per channel.
    poles: [[OnePole; 2]; POST_BANDS],
    /// How many sections each band runs.
    count: [usize; POST_BANDS],
    /// Whether the band runs a one-pole rather than sections.
    first_order: [bool; POST_BANDS],
    /// Which bands act.
    active: [bool; POST_BANDS],
    /// Whether any does.
    any: bool,
    /// ⛔ The level Auto Gain gives back, linear.
    makeup: f64,
    /// What the filters were last solved for.
    solved: Option<([PostBand; POST_BANDS], bool, u64)>,
    /// The rate.
    sample_rate: f64,
}

impl PostEq {
    /// Flat.
    pub(super) fn new() -> Self {
        Self {
            bands: [PostBand::default(); POST_BANDS],
            sections: [[[Svf::default(); MAX_SECTIONS]; 2]; POST_BANDS],
            poles: [[OnePole::default(); 2]; POST_BANDS],
            count: [0; POST_BANDS],
            first_order: [false; POST_BANDS],
            active: [false; POST_BANDS],
            any: false,
            makeup: 1.0,
            solved: None,
            sample_rate: 48_000.0,
        }
    }

    /// Whether it changes anything at all.
    pub(super) const fn is_flat(&self) -> bool {
        !self.any
    }

    /// ⛔ **The bands, solved** — only when one moved. Allocates nothing.
    pub(super) fn set(&mut self, bands: &[PostBand; POST_BANDS], auto_gain: bool, rate: f64) {
        let key = (*bands, auto_gain, rate.to_bits());
        if self.solved == Some(key) {
            return;
        }
        self.solved = Some(key);
        self.bands = *bands;
        self.sample_rate = rate;
        let nyquist = rate * 0.5;
        self.any = false;
        for (index, band) in bands.iter().enumerate() {
            self.active[index] = band.acts();
            self.any |= self.active[index];
            if !self.active[index] {
                continue;
            }
            let freq = band.freq_hz.clamp(10.0, nyquist * 0.98);
            let q = band.q.clamp(0.1, 40.0);
            self.first_order[index] = false;
            let (shape, sections) = match band.shape {
                PostShape::LowCut | PostShape::HighCut => {
                    let order = SLOPE_ORDERS[band.slope.min(SLOPE_ORDERS.len() - 1)];
                    let shape = if band.shape == PostShape::LowCut {
                        Shape::HighPass
                    } else {
                        Shape::LowPass
                    };
                    if order == 1 {
                        self.first_order[index] = true;
                        for pole in &mut self.poles[index] {
                            pole.set_frequency(freq, rate);
                        }
                        self.count[index] = 0;
                        continue;
                    }
                    (shape, order / 2)
                }
                _ => (Shape::Bell, 1),
            };
            self.count[index] = sections.min(MAX_SECTIONS);
            for channel in 0..2 {
                for section in 0..self.count[index] {
                    let design = match band.shape {
                        PostShape::Bell => Band::bell(freq, q, band.gain_db),
                        PostShape::LowShelf => Band::low_shelf(freq, q.min(2.0), band.gain_db),
                        PostShape::HighShelf => Band::high_shelf(freq, q.min(2.0), band.gain_db),
                        PostShape::Notch => Band {
                            shape: Shape::Notch,
                            freq_hz: freq,
                            q,
                            gain_db: 0.0,
                        },
                        PostShape::LowCut | PostShape::HighCut | PostShape::Off => Band {
                            shape,
                            freq_hz: freq,
                            q: butterworth_q(section, self.count[index]),
                            gain_db: 0.0,
                        },
                    };
                    self.sections[index][channel][section].set(design, rate);
                }
            }
        }
        self.makeup = if auto_gain && self.any {
            crate::level::from_db(-self.mean_db())
        } else {
            1.0
        };
    }

    /// ⛔ TASK-654: **the level Auto Gain gives back**, in decibels (0 with it off) — the face
    /// draws the curve the tail hears.
    pub(super) fn makeup_db(&self) -> f64 {
        crate::level::to_db(self.makeup)
    }

    /// Empty every filter.
    pub(super) fn reset(&mut self) {
        for filter in self.sections.iter_mut().flatten().flatten() {
            filter.reset();
        }
        for pole in self.poles.iter_mut().flatten() {
            pole.reset();
        }
    }

    /// ⛔ **The curve the bands draw at `freq_hz`**, in decibels, as a
    /// channel placed on Stereo hears it — what Auto Gain levels and what a
    /// face would draw.
    pub(super) fn response_db(&self, freq_hz: f64) -> f64 {
        let mut total = 0.0;
        for (index, band) in self.bands.iter().enumerate() {
            if !self.active[index] {
                continue;
            }
            // ⚠ A band on one channel, the mid or the side moves a stereo
            // signal's level by about half its own.
            let weight = if band.placement == Placement::Stereo {
                1.0
            } else {
                0.5
            };
            let db = if self.first_order[index] {
                let a = (-core::f64::consts::TAU
                    * band.freq_hz.clamp(10.0, self.sample_rate * 0.49)
                    / self.sample_rate)
                    .exp();
                let omega = core::f64::consts::TAU * freq_hz / self.sample_rate;
                let low = (1.0 - a) / (a * a - 2.0 * a * omega.cos() + 1.0).max(1e-300).sqrt();
                let gain = if band.shape == PostShape::LowCut {
                    // ⚠ `x − low(x)`, whose magnitude is `|1 − H|`.
                    let real = 1.0
                        - (1.0 - a) * (1.0 - a * omega.cos())
                            / (a * a - 2.0 * a * omega.cos() + 1.0);
                    let imag = (1.0 - a) * a * omega.sin() / (a * a - 2.0 * a * omega.cos() + 1.0);
                    real.hypot(imag)
                } else {
                    low
                };
                20.0 * gain.max(1e-10).log10()
            } else {
                self.sections[index][0][..self.count[index]]
                    .iter()
                    .map(|filter| {
                        filter
                            .coefficients()
                            .magnitude_db_at(freq_hz, self.sample_rate)
                    })
                    .sum()
            };
            total += weight * db;
        }
        total
    }

    /// ⛔ The mean of the curve across the band a mix lives in, 40 Hz to
    /// 16 kHz on a third-octave grid — what Auto Gain gives back.
    fn mean_db(&self) -> f64 {
        let mut sum = 0.0;
        let mut count = 0.0;
        let mut freq = 40.0_f64;
        while freq <= 16_000.0 {
            // ⚠ Floored, so a steep cut's −200 dB stop band does not swing the
            // makeup to the sky.
            sum += self.response_db(freq).max(-24.0);
            count += 1.0;
            freq *= 2.0_f64.powf(1.0 / 3.0);
        }
        (sum / count).clamp(-24.0, 24.0)
    }

    /// One band, one channel, one sample.
    fn run(&mut self, index: usize, channel: usize, input: f64) -> f64 {
        if self.first_order[index] {
            let low = self.poles[index][channel].process(input);
            return if self.bands[index].shape == PostShape::LowCut {
                input - low
            } else {
                low
            };
        }
        let count = self.count[index];
        self.sections[index][channel][..count]
            .iter_mut()
            .fold(input, |signal, filter| filter.process(signal))
    }

    /// ⛔ **One frame through every band**, in order.
    pub(super) fn process(&mut self, pair: [f64; 2]) -> [f64; 2] {
        if !self.any {
            return pair;
        }
        let [mut left, mut right] = pair;
        for index in 0..POST_BANDS {
            if !self.active[index] {
                continue;
            }
            match self.bands[index].placement {
                Placement::Stereo => {
                    left = self.run(index, 0, left);
                    right = self.run(index, 1, right);
                }
                Placement::Left => left = self.run(index, 0, left),
                Placement::Right => right = self.run(index, 1, right),
                Placement::Mid | Placement::Side => {
                    let mid = (left + right) * 0.5;
                    let side = (left - right) * 0.5;
                    let (mid, side) = if self.bands[index].placement == Placement::Mid {
                        (self.run(index, 0, mid), side)
                    } else {
                        (mid, self.run(index, 0, side))
                    };
                    left = mid + side;
                    right = mid - side;
                }
            }
        }
        [left * self.makeup, right * self.makeup]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// A band of `shape` at `freq`, everything else at rest.
    fn band(shape: PostShape, freq: f64, gain_db: f64, slope: usize) -> PostBand {
        PostBand {
            shape,
            freq_hz: freq,
            gain_db,
            q: core::f64::consts::FRAC_1_SQRT_2,
            slope,
            placement: Placement::Stereo,
        }
    }

    /// The measured gain at `hz`, in dB, of `eq` on both channels.
    fn measured_db(eq: &mut PostEq, hz: f64) -> f64 {
        eq.reset();
        let frames = 48_000;
        let mut peak = 0.0_f64;
        for n in 0..frames {
            #[allow(clippy::cast_precision_loss)]
            let x = (core::f64::consts::TAU * hz * n as f64 / RATE).sin();
            let out = eq.process([x, x]);
            if n > frames / 2 {
                peak = peak.max(out[0].abs());
            }
        }
        20.0 * peak.max(1e-12).log10()
    }

    #[test]
    fn a_cut_falls_at_its_slope() {
        // ⛔ Each slope, one and two octaves into the stop band: the drop
        // between them is the slope, within a decibel and a half and 5 %.
        for (slope, per_octave) in [(1, 12.0), (2, 24.0), (4, 48.0), (6, 96.0)] {
            let mut bands = [PostBand::default(); POST_BANDS];
            bands[0] = band(PostShape::HighCut, 1_000.0, 0.0, slope);
            let mut eq = PostEq::new();
            eq.set(&bands, false, RATE);
            let one = measured_db(&mut eq, 2_000.0);
            let two = measured_db(&mut eq, 4_000.0);
            let fell = one - two;
            assert!(
                (fell - per_octave).abs() < 1.5 + per_octave * 0.05,
                "{per_octave} dB/oct fell {fell:.2} dB an octave on"
            );
        }
    }

    #[test]
    fn a_bell_lifts_by_its_gain_and_auto_gain_gives_it_back() {
        let mut bands = [PostBand::default(); POST_BANDS];
        bands[0] = band(PostShape::Bell, 1_000.0, 6.0, 0);
        let mut eq = PostEq::new();
        eq.set(&bands, false, RATE);
        let lifted = measured_db(&mut eq, 1_000.0);
        assert!((lifted - 6.0).abs() < 0.1, "{lifted}");
        assert!((eq.response_db(1_000.0) - 6.0).abs() < 0.05);
        eq.set(&bands, true, RATE);
        let mean = eq.mean_db();
        assert!(mean > 0.5, "a +6 dB bell's mean lift is {mean}");
        assert!((eq.makeup - crate::level::from_db(-mean)).abs() < 1e-12);
    }

    #[test]
    fn a_side_band_leaves_a_mono_signal_alone() {
        // ⛔ Placed on the side, a cut cannot touch what is the same in both.
        let mut bands = [PostBand::default(); POST_BANDS];
        bands[0] = PostBand {
            placement: Placement::Side,
            ..band(PostShape::HighCut, 200.0, 0.0, 3)
        };
        let mut eq = PostEq::new();
        eq.set(&bands, false, RATE);
        let mono = measured_db(&mut eq, 5_000.0);
        assert!(mono.abs() < 1e-6, "a mono 5 kHz through a side cut: {mono}");
    }
}
