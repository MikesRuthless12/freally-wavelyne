//! ⛔⛔ **The splitters** (TASK-671): low/high, low/mid/high, left/right and mid/side — each band
//! a rack of its own, summed back.
//!
//! ▶ **A splitter with nothing in its bands is a wire.** That is its whole contract
//! (`the_splitters_null_when_summed`): putting one in costs nothing until a band does something.
//! A Linkwitz-Riley crossover cannot keep it (its bands sum to an all-pass, flat in level and
//! turned in phase), so the bands are made **complementary** — every band after the first is
//! what the bands before it left:
//!
//! | crossover | low | mid | high | the sum |
//! |---|---|---|---|---|
//! | **Transparent** (zero latency) | `LP₁(x)` | `LP₂(x) − LP₁(x)` | `x − LP₂(x)` | `x` |
//! | **Linear Phase** (a symmetric FIR, half its length late) | `F₁(x)` | `F₂(x) − F₁(x)` | `x(n−D) − F₂(x)` | `x(n−D)` |
//!
//! Transparent's low-passes are second-order Butterworth sections (`crate::filter::Svf`): the low
//! band falls at 12 dB/oct, and the band above it, being the rest, rises out of it more gently
//! with a lift of under 2 dB at the corner. Linear Phase's are windowed-sinc FIRs played by
//! `crate::convolve` (zero latency of its own): both slopes steep, nothing turned in phase, and
//! the whole splitter half the FIR late — declared.
//!
//! **Left/right** hands band 1 the left side alone (`(l, 0)`) and band 2 the right (`(0, r)`);
//! **mid/side** hands band 1 the mid on both sides (`(m, m)`) and band 2 the side as a stereo
//! signal (`(s, −s)`). Each band's output is summed, so a stereo device in a band keeps its
//! stereo, and with nothing in either the sum is the input.
//!
//! ⚠ **Bands of different latency are lined up** to the slowest, so a look-ahead in the high
//! band does not comb against a dry low band.

use crate::convolve::{Convolver, Impulse};
use crate::device::Context;
use crate::devices::DryPath;
use crate::filter::{Band as Corner, Shape, Svf};

use super::units::{split, SPLIT_PARAMS};
use super::{build_slots, control, latency_of, reset_all, run, Build, Moment, RackUnit, Slot};
use wavelyne_wavetable::state::rack::{Module, MAX_BANDS};

/// Which split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Low and high.
    LowHigh,
    /// Low, mid and high.
    LowMidHigh,
    /// Left and right.
    LeftRight,
    /// Mid and side.
    MidSide,
}

impl Mode {
    /// The mode at a selector's index.
    const fn at(index: usize) -> Self {
        match index {
            1 => Self::LowMidHigh,
            2 => Self::LeftRight,
            3 => Self::MidSide,
            _ => Self::LowHigh,
        }
    }

    /// How many bands.
    const fn bands(self) -> usize {
        match self {
            Self::LowMidHigh => 3,
            _ => 2,
        }
    }

    /// How many crossovers.
    const fn crossovers(self) -> usize {
        match self {
            Self::LowHigh => 1,
            Self::LowMidHigh => 2,
            Self::LeftRight | Self::MidSide => 0,
        }
    }
}

/// ⛔ The half-length of the linear-phase FIR at `rate`: 1,023 taps either side at 48 kHz.
fn fir_half(rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let half = (1_023.0 * rate / 48_000.0).round() as usize;
    half.clamp(255, 4_095)
}

/// ⛔ A linear-phase low-pass at `corner` hertz: a windowed sinc `2·half + 1` taps long, its
/// window a four-term Blackman-Harris, its taps summing to exactly one.
pub(crate) fn linear_phase_low_pass(corner: f64, rate: f64, half: usize) -> Vec<f64> {
    let length = 2 * half + 1;
    let cutoff = (corner / rate).clamp(1e-5, 0.49);
    #[allow(clippy::cast_precision_loss)]
    let mut taps: Vec<f64> = (0..length)
        .map(|n| {
            let x = n as f64 - half as f64;
            let sinc = if n == half {
                2.0 * cutoff
            } else {
                (core::f64::consts::TAU * cutoff * x).sin() / (core::f64::consts::PI * x)
            };
            let phase = core::f64::consts::TAU * n as f64 / (length - 1) as f64;
            let window = 0.358_75 - 0.488_29 * phase.cos() + 0.141_28 * (2.0 * phase).cos()
                - 0.011_68 * (3.0 * phase).cos();
            sinc * window
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    if sum.abs() > 0.0 {
        for tap in &mut taps {
            *tap /= sum;
        }
    }
    taps
}

/// One band: its rack, its buffers, and the line that lines it up.
struct Band {
    /// Its modules, built.
    slots: Vec<Slot>,
    /// Its left lane.
    left: Vec<f64>,
    /// Its right lane.
    right: Vec<f64>,
    /// Each side's alignment.
    align: [DryPath; 2],
    /// How far it is delayed to line up with the slowest band.
    late_by: usize,
    /// Its level now, as a gain.
    gain: f64,
    /// Its level asked for.
    target: f64,
}

/// ⛔⛔ **A splitter.**
pub(crate) struct Splitter {
    /// Which split.
    mode: Mode,
    /// Whether the crossovers are linear phase.
    linear: bool,
    /// The rate.
    rate: f64,
    /// Transparent's low-passes, `[crossover][side]`.
    low_passes: [[Svf; 2]; 2],
    /// Linear phase's FIRs, one per crossover.
    firs: Vec<Convolver>,
    /// Linear phase's dry line, each side, late by the FIRs' half-length.
    dry: [DryPath; 2],
    /// The bands.
    bands: Vec<Band>,
    /// The longest block.
    max_block: usize,
    /// Its whole latency.
    latency: u32,
}

impl Splitter {
    /// ⛔ A splitter built from its module. Off the audio thread.
    pub(crate) fn new(module: &Module, build: &Build<'_>) -> Self {
        let params = SPLIT_PARAMS;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mode = Mode::at(control(module, params, split::MODE) as usize);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let linear = (control(module, params, split::CROSSOVER_MODE) as usize) == 1
            && mode.crossovers() > 0;
        let rate = build.rate;
        let corners = Self::corners(
            control(module, params, split::CROSSOVER_1),
            control(module, params, split::CROSSOVER_2),
            rate,
            mode == Mode::LowMidHigh,
        );
        let mut low_passes = [[Svf::default(); 2]; 2];
        for (side_pair, corner) in low_passes.iter_mut().zip(corners) {
            for filter in side_pair.iter_mut() {
                *filter = Svf::new(Self::corner(corner), rate);
            }
        }
        let half = if linear { fir_half(rate) } else { 0 };
        let firs = if linear {
            corners[..mode.crossovers()]
                .iter()
                .filter_map(|corner| {
                    Impulse::mono(linear_phase_low_pass(*corner, rate, half))
                        .map(|impulse| Convolver::new(&impulse))
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut bands: Vec<Band> = (0..mode.bands())
            .map(|index| {
                let modules = module
                    .bands
                    .get(index)
                    .map_or(&[][..], |chain| &chain.modules[..]);
                let slots = build_slots(modules, build);
                let gain = level(control(module, params, split::BAND_1_LEVEL + index));
                Band {
                    slots,
                    left: vec![0.0; build.max_block],
                    right: vec![0.0; build.max_block],
                    align: [DryPath::default(), DryPath::default()],
                    late_by: 0,
                    gain,
                    target: gain,
                }
            })
            .collect();
        let slowest = bands
            .iter()
            .map(|band| latency_of(&band.slots))
            .max()
            .unwrap_or(0);
        for band in &mut bands {
            let delay = (slowest - latency_of(&band.slots)) as usize;
            band.late_by = delay;
            for line in &mut band.align {
                *line = DryPath::delayed(delay);
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        let latency = slowest.saturating_add(half as u32);
        Self {
            mode,
            linear,
            rate,
            low_passes,
            firs,
            dry: [DryPath::delayed(half), DryPath::delayed(half)],
            bands,
            max_block: build.max_block.max(1),
            latency,
        }
    }

    /// The two corners inside the band — in order when there are three bands, so a second
    /// crossover set under the first never turns the middle band inside out.
    fn corners(first: f64, second: f64, rate: f64, ordered: bool) -> [f64; 2] {
        let top = 0.45 * rate;
        let (a, b) = (first.min(top), second.min(top));
        if a <= b || !ordered {
            [a, b]
        } else {
            [b, a]
        }
    }

    /// A Butterworth low-pass at `hz`.
    fn corner(hz: f64) -> Corner {
        Corner {
            shape: Shape::LowPass,
            freq_hz: hz,
            q: core::f64::consts::FRAC_1_SQRT_2,
            gain_db: 0.0,
        }
    }

    /// One piece of at most `max_block`.
    fn piece(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        moment: &Moment,
        context: &Context<'_>,
    ) {
        let n = left.len().min(right.len());
        self.split_into_bands(left, right, n);
        for band in &mut self.bands {
            run(
                &mut band.slots,
                &mut band.left[..n],
                &mut band.right[..n],
                moment,
                context,
            );
            if band.late_by > 0 {
                for (side, lane) in [&mut band.left, &mut band.right].into_iter().enumerate() {
                    for sample in &mut lane[..n] {
                        *sample = band.align[side].tick(*sample);
                    }
                }
            }
        }
        left[..n].fill(0.0);
        right[..n].fill(0.0);
        #[allow(clippy::cast_precision_loss)]
        let span = n.max(1) as f64;
        for band in &mut self.bands {
            #[allow(clippy::float_cmp)]
            let steady = band.gain == band.target;
            if steady {
                let gain = band.gain;
                // ⚠ At 0 dB the gain is exactly one and the sum is the bands' own.
                for i in 0..n {
                    left[i] += gain * band.left[i];
                    right[i] += gain * band.right[i];
                }
            } else {
                let step = (band.target - band.gain) / span;
                for i in 0..n {
                    #[allow(clippy::cast_precision_loss)]
                    let gain = band.gain + step * (i + 1) as f64;
                    left[i] += gain * band.left[i];
                    right[i] += gain * band.right[i];
                }
                band.gain = band.target;
            }
        }
    }

    /// ⛔ The input split into the bands' lanes.
    fn split_into_bands(&mut self, left: &[f64], right: &[f64], n: usize) {
        match (self.mode, self.linear) {
            (Mode::LeftRight, _) => {
                let (first, second) = self.bands.split_at_mut(1);
                let (a, b) = (&mut first[0], &mut second[0]);
                a.left[..n].copy_from_slice(&left[..n]);
                a.right[..n].fill(0.0);
                b.left[..n].fill(0.0);
                b.right[..n].copy_from_slice(&right[..n]);
            }
            (Mode::MidSide, _) => {
                let (first, second) = self.bands.split_at_mut(1);
                let (a, b) = (&mut first[0], &mut second[0]);
                for i in 0..n {
                    let mid = 0.5 * (left[i] + right[i]);
                    let side = 0.5 * (left[i] - right[i]);
                    a.left[i] = mid;
                    a.right[i] = mid;
                    b.left[i] = side;
                    b.right[i] = -side;
                }
            }
            (mode, false) => {
                let three = mode == Mode::LowMidHigh;
                for i in 0..n {
                    for (side, x) in [left[i], right[i]].into_iter().enumerate() {
                        let low = self.low_passes[0][side].process(x);
                        lane(&mut self.bands[0], side)[i] = low;
                        if three {
                            let low_mid = self.low_passes[1][side].process(x);
                            lane(&mut self.bands[1], side)[i] = low_mid - low;
                            lane(&mut self.bands[2], side)[i] = x - low_mid;
                        } else {
                            lane(&mut self.bands[1], side)[i] = x - low;
                        }
                    }
                }
            }
            (mode, true) => {
                let three = mode == Mode::LowMidHigh;
                // F₁ into band 1's lanes; F₂ into band 2's (three bands), each in place.
                for (index, fir) in self.firs.iter_mut().enumerate() {
                    let band = &mut self.bands[index];
                    band.left[..n].copy_from_slice(&left[..n]);
                    band.right[..n].copy_from_slice(&right[..n]);
                    fir.process(&mut band.left[..n], &mut band.right[..n]);
                }
                let last = self.bands.len() - 1;
                for i in 0..n {
                    let late = (self.dry[0].tick(left[i]), self.dry[1].tick(right[i]));
                    if three {
                        let (low, low_mid) = (
                            (self.bands[0].left[i], self.bands[0].right[i]),
                            (self.bands[1].left[i], self.bands[1].right[i]),
                        );
                        self.bands[1].left[i] = low_mid.0 - low.0;
                        self.bands[1].right[i] = low_mid.1 - low.1;
                        self.bands[last].left[i] = late.0 - low_mid.0;
                        self.bands[last].right[i] = late.1 - low_mid.1;
                    } else {
                        let low = (self.bands[0].left[i], self.bands[0].right[i]);
                        self.bands[last].left[i] = late.0 - low.0;
                        self.bands[last].right[i] = late.1 - low.1;
                    }
                }
            }
        }
    }
}

/// One side's lane of a band.
fn lane(band: &mut Band, side: usize) -> &mut [f64] {
    if side == 0 {
        &mut band.left
    } else {
        &mut band.right
    }
}

/// A level in decibels as a gain; exactly one at 0 dB.
fn level(db: f64) -> f64 {
    if db == 0.0 {
        1.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

impl RackUnit for Splitter {
    fn latency(&self) -> u32 {
        self.latency
    }

    fn reset(&mut self) {
        for pair in &mut self.low_passes {
            for filter in pair {
                filter.reset();
            }
        }
        for fir in &mut self.firs {
            fir.reset();
        }
        for line in &mut self.dry {
            line.reset();
        }
        for band in &mut self.bands {
            reset_all(&mut band.slots);
            for line in &mut band.align {
                line.reset();
            }
            band.gain = band.target;
        }
    }

    fn is_live(&self, index: usize) -> bool {
        match index {
            split::CROSSOVER_1 | split::CROSSOVER_2 => !self.linear,
            _ => index >= split::BAND_1_LEVEL && index < split::BAND_1_LEVEL + MAX_BANDS,
        }
    }

    fn set_control(&mut self, index: usize, value: f64) {
        match index {
            split::CROSSOVER_1 | split::CROSSOVER_2 if !self.linear => {
                let which = usize::from(index == split::CROSSOVER_2);
                let hz = value.clamp(20.0, 0.45 * self.rate);
                for filter in &mut self.low_passes[which] {
                    filter.set(Self::corner(hz), self.rate);
                }
            }
            _ if index >= split::BAND_1_LEVEL => {
                if let Some(band) = self.bands.get_mut(index - split::BAND_1_LEVEL) {
                    band.target = level(value);
                }
            }
            _ => {}
        }
    }

    fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        moment: &Moment,
        context: &Context<'_>,
    ) {
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let take = self.max_block.min(frames - at);
            self.piece(
                &mut left[at..at + take],
                &mut right[at..at + take],
                moment,
                context,
            );
            at += take;
        }
    }
}
