//! ⛔⛔ **`Wavelyne EQ`'s frames** — its linear phase and its spectral dynamics, on the crate's
//! one short-time Fourier transform ([`Stft`]) (TASK-621).
//!
//! ## Linear phase
//!
//! In linear phase every band is a real gain on each bin of a frame: the analog-match mode's
//! magnitude exactly (the same sections' power, read at the bin by Vicanek's form), with no phase
//! of its own — so the two modes are one magnitude, one minimum phase and one linear. The frame is
//! the Resolution's: 2,048 to 32,768 samples at 48 kHz (43 to 683 ms, the latency), longer at a
//! higher rate. The left/right bands are applied, then the mid/side ones on the bins made
//! mid/side — the chain's order. A dynamic band's gain is taken from its ear once a hop (a
//! quarter of the frame): ⚠ in linear phase a dynamic band moves no faster than that, which is why
//! a linear-phase EQ is set to a short Resolution for dynamics.
//!
//! ## ⛔⛔ Spectral dynamics — D3
//!
//! A spectral band moves only the bins over its threshold, by as much as its band's shape allows
//! there (its own curve, normalised, is the weight). Per frame: each bin's level (the signal after
//! the static bands, or the side chain; plus +3 dB/oct about 1 kHz with Detector Tilt, so the top
//! triggers as readily as it sounds), smoothed across neighbouring bins by Spectral Density (wide
//! regions at 0 %, single bins at 100 %), through the one gain computer ([`movement`]) against the
//! band's threshold, then per bin Attack and Release. ⛔ **Applied as real, non-negative gains
//! multiplied onto the complex bins, then the inverse transform and overlap-add** (D3,
//! `private/session-2026-11-12/patents-M12-M14.md`): never a minimum-phase impulse response built
//! from the gains, never a convolution with one, never sub-bands. In the zero-latency and
//! analog-match modes the spectral bands have frames of their own, 2,048 at 48 kHz (43 ms); in
//! linear phase they ride its frames, read on a 2,048-point grid.

use super::eq_bands::{movement, BandSetting, Chain, AUTO_CENTRE_DB, BANDS};
use super::eq_layout::{Globals, Place};
use crate::complex::Complex;
use crate::eqdesign::{self, phi_at, Discretise, Power, MAX_SECTIONS};
use crate::stft::Stft;
use core::f64::consts::TAU;

/// The linear-phase frame at each Resolution, at 48 kHz.
pub(super) const RESOLUTIONS: [usize; 5] = [2_048, 4_096, 8_192, 16_384, 32_768];

/// The longest frame at any rate.
const MOST: usize = 65_536;

/// How long the spectral auto threshold takes to follow a band, seconds.
const AUTO_SECONDS: f64 = 2.0;

/// The linear-phase frame — and latency — at Resolution `resolution` and `rate`.
pub(super) fn linear_frame(resolution: usize, rate: f64) -> usize {
    frame_at(RESOLUTIONS[resolution.min(RESOLUTIONS.len() - 1)], rate)
}

/// The spectral frames' length at `rate` — their latency in the minimum-phase modes.
pub(super) fn grid_frame(rate: f64) -> usize {
    frame_at(RESOLUTIONS[0], rate)
}

/// The frame a 48 kHz length `base` becomes at `rate`.
pub(super) fn frame_at(base: usize, rate: f64) -> usize {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let scaled = (base as f64 * rate / 48_000.0).round().max(256.0) as usize;
    scaled.next_power_of_two().min(MOST)
}

/// The four ways a gain is laid on: the left, the right, the mid, the side.
const LANES: usize = 4;

/// Where a detection level is read: the left, the right, the mid, the side, or the louder side.
const READINGS: usize = 5;

const fn lane_of(place: Place) -> (usize, Option<usize>) {
    match place {
        Place::Stereo => (0, Some(1)),
        Place::Left => (0, None),
        Place::Right => (1, None),
        Place::Mid => (2, None),
        Place::Side => (3, None),
    }
}

const fn reading_of(place: Place) -> usize {
    match place {
        Place::Stereo => 4,
        Place::Left => 0,
        Place::Right => 1,
        Place::Mid => 2,
        Place::Side => 3,
    }
}

/// ⛔ What each frame's work keeps between frames.
struct Work {
    rate: f64,
    /// The spectral grid's frame, and its bins.
    grid: usize,
    /// Every band's static power at each linear bin, per lane, and whether it must be read again.
    still: [Vec<f64>; LANES],
    still_lanes: [bool; LANES],
    stale: bool,
    /// Each spectral band's weight at each grid bin, and the shape it was read from.
    weights: Vec<f64>,
    weighed: [Option<[u64; 6]>; BANDS],
    /// Each spectral band's movement at each grid bin, dB.
    offsets: Vec<f64>,
    /// The levels heard this frame and the side chain's, per reading, dB.
    levels: [Vec<f64>; READINGS],
    key_levels: [Vec<f64>; READINGS],
    /// A band's levels smoothed.
    smoothed: Vec<f64>,
    /// The spectral gains per lane, dB then linear.
    gains: [Vec<f64>; LANES],
    lanes_moved: [bool; LANES],
    /// Each spectral band's level over two seconds — its auto threshold.
    longterm: [f64; BANDS],
    /// Each spectral band's deepest movement in the last frame, dB.
    deepest: [f64; BANDS],
    /// This frame's dynamic bands: their power sections and lanes.
    moving: [([Power; MAX_SECTIONS], usize, Place); BANDS],
    /// ⛔ The same bands standing still (no movement) — part of what Delta subtracts, so Delta
    /// is the movement alone and not the band's own gain as well.
    moving_still: [([Power; MAX_SECTIONS], usize); BANDS],
    moving_count: usize,
}

impl Work {
    fn new(rate: f64, linear_bins: usize, grid: usize) -> Self {
        let grid_bins = grid / 2 + 1;
        let lane = || vec![1.0; linear_bins];
        let reading = || vec![-300.0; grid_bins];
        Self {
            rate,
            grid,
            still: [lane(), lane(), lane(), lane()],
            still_lanes: [false; LANES],
            stale: true,
            weights: vec![0.0; BANDS * grid_bins],
            weighed: [None; BANDS],
            offsets: vec![0.0; BANDS * grid_bins],
            levels: [reading(), reading(), reading(), reading(), reading()],
            key_levels: [reading(), reading(), reading(), reading(), reading()],
            smoothed: vec![0.0; grid_bins],
            gains: [
                vec![0.0; grid_bins],
                vec![0.0; grid_bins],
                vec![0.0; grid_bins],
                vec![0.0; grid_bins],
            ],
            lanes_moved: [false; LANES],
            longterm: [AUTO_CENTRE_DB; BANDS],
            deepest: [0.0; BANDS],
            moving: [([Power::default(); MAX_SECTIONS], 0, Place::Stereo); BANDS],
            moving_still: [([Power::default(); MAX_SECTIONS], 0); BANDS],
            moving_count: 0,
        }
    }

    fn grid_bins(&self) -> usize {
        self.grid / 2 + 1
    }

    /// Every spectral movement at rest.
    fn rest(&mut self) {
        self.offsets.fill(0.0);
        self.deepest = [0.0; BANDS];
        for reading in &mut self.key_levels {
            reading.fill(-300.0);
        }
    }

    /// ⛔ The static bands' power at every bin of a frame of `frame`, per lane.
    fn read_still(&mut self, chain: &Chain, frame: usize) {
        let bins = frame / 2 + 1;
        self.still_lanes = [false; LANES];
        for lane in &mut self.still {
            lane[..bins].fill(1.0);
        }
        for band in 0..BANDS {
            let Some(set) = chain.setting(band) else {
                continue;
            };
            if !chain.sounds(band) || set.is_dynamic() {
                continue;
            }
            let Some(shape) = chain.shape_now(band, false) else {
                continue;
            };
            let sections = eqdesign::design(&shape, Discretise::Matched, self.rate);
            let mut terms = [Power::default(); MAX_SECTIONS];
            for (slot, section) in terms.iter_mut().zip(sections.as_slice()) {
                *slot = section.power_terms();
            }
            let count = sections.count;
            let (first, second) = lane_of(set.place);
            for lane in [Some(first), second].into_iter().flatten() {
                self.still_lanes[lane] = true;
                for (k, power) in self.still[lane][..bins].iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let phi = phi_at(TAU * k as f64 / frame as f64);
                    for term in &terms[..count] {
                        *power *= term.at(phi);
                    }
                }
            }
        }
        self.stale = false;
    }

    /// ⛔ This hop's dynamic bands, designed where their ears have moved them — and, with
    /// `still` (Delta), as they would stand with no movement.
    fn read_moving(&mut self, chain: &Chain, still: bool) {
        self.moving_count = 0;
        for band in 0..BANDS {
            let Some(set) = chain.setting(band) else {
                continue;
            };
            if !set.is_dynamic() || !chain.sounds(band) {
                continue;
            }
            let (Some(shape), Some(standing)) =
                (chain.shape_now(band, true), chain.shape_now(band, false))
            else {
                continue;
            };
            let sections = eqdesign::design(&shape, Discretise::Matched, self.rate);
            let slot = &mut self.moving[self.moving_count];
            for (term, section) in slot.0.iter_mut().zip(sections.as_slice()) {
                *term = section.power_terms();
            }
            slot.1 = sections.count;
            slot.2 = set.place;
            if still {
                let sections = eqdesign::design(&standing, Discretise::Matched, self.rate);
                let slot = &mut self.moving_still[self.moving_count];
                for (term, section) in slot.0.iter_mut().zip(sections.as_slice()) {
                    *term = section.power_terms();
                }
                slot.1 = sections.count;
            }
            self.moving_count += 1;
        }
    }

    /// ⛔ The side chain's levels from one of its frames.
    fn hear_key(&mut self, left: &[Complex], right: &[Complex]) {
        let frame = left.len();
        read_levels(left, right, frame, self.grid, &mut self.key_levels, None);
    }

    /// ⛔⛔ **Each spectral band moves the bins over its threshold** — D3's per-bin gain, into
    /// `gains` (linear, per lane, on the grid). Answers whether any lane moved.
    fn move_spectral(&mut self, chain: &Chain, globals: &Globals, hop_seconds: f64) -> bool {
        let bins = self.grid_bins();
        for lane in &mut self.gains {
            lane[..bins].fill(0.0);
        }
        self.lanes_moved = [false; LANES];
        #[allow(clippy::cast_precision_loss)]
        let bin_hz = self.rate / self.grid as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let width = ((1.0 - globals.density.clamp(0.0, 1.0)) * 8.0).round() as usize;
        let follow = 1.0 - (-hop_seconds / AUTO_SECONDS).exp();
        for band in 0..BANDS {
            let Some(set) = chain.setting(band).copied() else {
                continue;
            };
            if !set.is_spectral() {
                self.deepest[band] = 0.0;
                continue;
            }
            self.weigh(chain, band, &set);
            let source = if set.external {
                &self.key_levels[reading_of(set.place)]
            } else {
                &self.levels[reading_of(set.hears())]
            };
            smooth(&source[..bins], width, &mut self.smoothed[..bins]);
            let threshold = if set.auto_threshold {
                self.longterm[band] + (set.threshold_db - AUTO_CENTRE_DB)
            } else {
                set.threshold_db
            };
            let attack = (-hop_seconds / (set.attack_ms.max(0.01) / 1_000.0)).exp();
            let release = (-hop_seconds / (set.release_ms.max(0.01) / 1_000.0)).exp();
            let (first, second) = lane_of(set.place);
            let weights = &self.weights[band * bins..(band + 1) * bins];
            let offsets = &mut self.offsets[band * bins..(band + 1) * bins];
            let (mut heard, mut weight_sum, mut deepest) = (0.0, 0.0, 0.0_f64);
            for c in 0..bins {
                let weight = weights[c];
                let mut level = self.smoothed[c];
                if globals.detector_tilt {
                    #[allow(clippy::cast_precision_loss)]
                    let hz = (c as f64 * bin_hz).max(10.0);
                    level += 3.0 * (hz / 1_000.0).log2();
                }
                let target = if weight < 1e-3 {
                    0.0
                } else {
                    movement(level, threshold, set.ratio, set.range_db, set.below) * weight
                };
                let now = offsets[c];
                let deeper = target.abs() > now.abs() || target.signum() != now.signum();
                let coefficient = if deeper { attack } else { release };
                let next = coefficient.mul_add(now - target, target);
                let next = if next.abs() < 1e-9 { 0.0 } else { next };
                offsets[c] = next;
                if next != 0.0 {
                    self.gains[first][c] += next;
                    if let Some(lane) = second {
                        self.gains[lane][c] += next;
                    }
                    if next.abs() > deepest.abs() {
                        deepest = next;
                    }
                }
                if weight >= 1e-3 && level > -90.0 {
                    heard += weight * level;
                    weight_sum += weight;
                }
            }
            if weight_sum > 0.0 {
                let mean = heard / weight_sum;
                self.longterm[band] += (mean - self.longterm[band]) * follow;
            }
            self.deepest[band] = deepest;
        }
        let mut any = false;
        for (lane, gains) in self.gains.iter_mut().enumerate() {
            let moved = gains[..bins].iter().any(|db| *db != 0.0);
            self.lanes_moved[lane] = moved;
            any |= moved;
            if moved {
                for db in &mut gains[..bins] {
                    *db = 10f64.powf(*db / 20.0);
                }
            }
        }
        any
    }

    /// A spectral band's weights: its own curve's size at each grid bin over its largest —
    /// read again only when its shape changes.
    fn weigh(&mut self, chain: &Chain, band: usize, set: &BandSetting) {
        let Some(shape) = chain.shape_now(band, false) else {
            return;
        };
        let print = [
            set.shape as u64,
            shape.freq_hz.to_bits(),
            shape.q.to_bits(),
            shape.slope.to_bits(),
            u64::from(shape.brickwall),
            set.place as u64,
        ];
        if self.weighed[band] == Some(print) {
            return;
        }
        self.weighed[band] = Some(print);
        let bins = self.grid_bins();
        let probe = eqdesign::BandShape {
            gain_db: 12.0,
            ..shape
        };
        let sections = eqdesign::design(&probe, Discretise::Classic, self.rate);
        let weights = &mut self.weights[band * bins..(band + 1) * bins];
        let mut largest = 0.0_f64;
        for (c, weight) in weights.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phi = phi_at(TAU * c as f64 / self.grid as f64);
            *weight = eqdesign::power_db(sections.power(phi)).abs();
            largest = largest.max(*weight);
        }
        // ⚠ A tilt's curve is largest at its two ends, so it weighs them, not its middle.
        for weight in weights.iter_mut() {
            *weight = if largest > 0.0 {
                *weight / largest
            } else {
                0.0
            };
        }
    }

    /// ⛔⛔ **One frame of both channels**: the static bands (`eq`), this hop's dynamic ones and
    /// the spectral gains laid on each bin; with `delta`, only what the movement changed.
    #[allow(clippy::too_many_lines)]
    fn shape_frame(
        &mut self,
        left: &mut [Complex],
        right: &mut [Complex],
        chain: &Chain,
        globals: &Globals,
        eq: bool,
        hop_seconds: f64,
    ) {
        let frame = left.len().min(right.len());
        let bins = frame / 2 + 1;
        if eq && (self.stale || chain.gliding()) {
            self.read_still(chain, frame);
        }
        if eq {
            self.read_moving(chain, globals.delta);
        } else {
            self.moving_count = 0;
        }
        let spectral =
            (0..BANDS).any(|band| chain.setting(band).is_some_and(BandSetting::is_spectral));
        if spectral {
            // The level each band hears: after the static bands, before any movement.
            let still = if eq { Some(&self.still) } else { None };
            read_levels(
                left,
                right,
                frame,
                self.grid,
                &mut self.levels,
                still.map(|s| (s, self.still_lanes)),
            );
        }
        let moved = spectral && self.move_spectral(chain, globals, hop_seconds);
        let mid_side_still = eq && (self.still_lanes[2] || self.still_lanes[3]);
        let mid_side_moving = self.moving[..self.moving_count]
            .iter()
            .any(|(_, _, place)| place.is_mid_side());
        let mid_side = mid_side_still
            || mid_side_moving
            || (moved && (self.lanes_moved[2] || self.lanes_moved[3]));
        let ratio = (frame / self.grid).max(1);
        for k in 0..bins {
            #[allow(clippy::cast_precision_loss)]
            let phi = phi_at(TAU * k as f64 / frame as f64);
            let mut power = [1.0; LANES];
            if eq {
                for (lane, slot) in power.iter_mut().enumerate() {
                    if self.still_lanes[lane] {
                        *slot = self.still[lane][k];
                    }
                }
            }
            let mut still = power;
            for (index, (terms, count, place)) in
                self.moving[..self.moving_count].iter().enumerate()
            {
                let through = |terms: &[Power]| terms.iter().fold(1.0, |p, term| p * term.at(phi));
                let p = through(&terms[..*count]);
                // ⚠ Delta's reference holds the band where it stands with no movement.
                let standing = if globals.delta {
                    let (terms, count) = &self.moving_still[index];
                    through(&terms[..*count])
                } else {
                    1.0
                };
                let (first, second) = lane_of(*place);
                for lane in [Some(first), second].into_iter().flatten() {
                    power[lane] *= p;
                    still[lane] *= standing;
                }
            }
            let mut gain = power.map(f64::sqrt);
            if moved {
                for (lane, slot) in gain.iter_mut().enumerate() {
                    if self.lanes_moved[lane] {
                        *slot *= grid_gain(&self.gains[lane], k, ratio);
                    }
                }
            }
            let (x_left, x_right) = (left[k], right[k]);
            let lay = |gain: [f64; LANES]| {
                let (l, r) = (x_left * gain[0], x_right * gain[1]);
                if mid_side {
                    let mid = (l + r) * (0.5 * gain[2]);
                    let side = (l - r) * (0.5 * gain[3]);
                    (mid + side, mid - side)
                } else {
                    (l, r)
                }
            };
            let (mut out_left, mut out_right) = lay(gain);
            if globals.delta {
                let (still_left, still_right) = lay(still.map(f64::sqrt));
                out_left = out_left - still_left;
                out_right = out_right - still_right;
            }
            left[k] = out_left;
            right[k] = out_right;
        }
        Stft::mirror(left);
        Stft::mirror(right);
    }
}

/// A spectral gain from the grid at linear bin `k`, `ratio` bins a grid bin, between neighbours.
fn grid_gain(gains: &[f64], k: usize, ratio: usize) -> f64 {
    if ratio == 1 {
        return gains.get(k).copied().unwrap_or(1.0);
    }
    let below = k / ratio;
    #[allow(clippy::cast_precision_loss)]
    let share = (k % ratio) as f64 / ratio as f64;
    let low = gains.get(below).copied().unwrap_or(1.0);
    let high = gains.get(below + 1).copied().unwrap_or(low);
    (high - low).mul_add(share, low)
}

/// Each grid bin's level, dB, as a sine's peak — the left, right, mid, side and the louder side —
/// the loudest of the frame's bins it covers. With `still`, after the static bands.
fn read_levels(
    left: &[Complex],
    right: &[Complex],
    frame: usize,
    grid: usize,
    out: &mut [Vec<f64>; READINGS],
    still: Option<(&[Vec<f64>; LANES], [bool; LANES])>,
) {
    let grid_bins = grid / 2 + 1;
    let bins = frame / 2 + 1;
    let ratio = (frame / grid).max(1);
    #[allow(clippy::cast_precision_loss)]
    let scale = 4.0 / frame as f64;
    for reading in out.iter_mut() {
        reading[..grid_bins].fill(0.0);
    }
    for k in 0..bins {
        let (mut l, mut r) = (left[k], right[k]);
        let (mut mid, mut side) = ((l + r) * 0.5, (l - r) * 0.5);
        if let Some((still, lanes)) = still {
            let gain = |lane: usize| {
                if lanes[lane] {
                    still[lane][k].sqrt()
                } else {
                    1.0
                }
            };
            l = l * gain(0);
            r = r * gain(1);
            mid = (l + r) * (0.5 * gain(2));
            side = (l - r) * (0.5 * gain(3));
            if lanes[2] || lanes[3] {
                l = mid + side;
                r = mid - side;
            }
        }
        let c = ((k + ratio / 2) / ratio).min(grid_bins - 1);
        let values = [
            l.abs(),
            r.abs(),
            mid.abs(),
            side.abs(),
            l.abs().max(r.abs()),
        ];
        for (reading, value) in out.iter_mut().zip(values) {
            let value = value * scale;
            if value > reading[c] {
                reading[c] = value;
            }
        }
    }
    for reading in out.iter_mut() {
        for value in &mut reading[..grid_bins] {
            *value = 20.0 * value.max(1e-15).log10();
        }
    }
}

/// `levels` averaged over `width` bins either side, into `out`.
fn smooth(levels: &[f64], width: usize, out: &mut [f64]) {
    if width == 0 {
        out.copy_from_slice(levels);
        return;
    }
    let n = levels.len();
    let mut sum = 0.0;
    let mut low = 0;
    let mut high = 0;
    for (c, slot) in out.iter_mut().enumerate().take(n) {
        let want_low = c.saturating_sub(width);
        let want_high = (c + width + 1).min(n);
        while high < want_high {
            sum += levels[high];
            high += 1;
        }
        while low < want_low {
            sum -= levels[low];
            low += 1;
        }
        #[allow(clippy::cast_precision_loss)]
        let count = (high - low) as f64;
        *slot = sum / count;
    }
}

/// ⛔⛔ **The frames, for both channels and the side chain.**
pub(super) struct Frames {
    linear: [Stft; 2],
    spectral: [Stft; 2],
    key: [Stft; 2],
    work: Work,
    /// The linear frame now, and whether the linear stage ran last block.
    linear_frame: usize,
    linear_on: bool,
    spectral_on: bool,
    key_on: bool,
}

impl Frames {
    /// ⛔ Everything a frame could need at `rate`, allocated here: the linear frames at the
    /// longest Resolution, the spectral ones and the side chain's at the grid.
    pub(super) fn new(rate: f64) -> Self {
        let most = frame_at(RESOLUTIONS[4], rate);
        let grid = frame_at(RESOLUTIONS[0], rate);
        let linear = || Stft::with_frame(most);
        let small = || Stft::with_frame(grid);
        Self {
            linear: [linear(), linear()],
            spectral: [small(), small()],
            key: [small(), small()],
            work: Work::new(rate, most / 2 + 1, grid),
            linear_frame: most,
            linear_on: false,
            spectral_on: false,
            key_on: false,
        }
    }

    /// The linear frame at Resolution `resolution`.
    fn linear_frame_for(&self, resolution: usize) -> usize {
        linear_frame(resolution, self.work.rate)
    }

    /// Every buffer emptied, every movement at rest.
    pub(super) fn reset(&mut self) {
        for stft in self
            .linear
            .iter_mut()
            .chain(&mut self.spectral)
            .chain(&mut self.key)
        {
            stft.reset();
        }
        self.work.rest();
        self.work.stale = true;
    }

    /// ⛔ The static bands changed: read again at the next frame.
    pub(super) fn touch(&mut self) {
        self.work.stale = true;
    }

    /// Each spectral band's deepest movement in its last frame, dB.
    pub(super) fn deepest(&self) -> &[f64; BANDS] {
        &self.work.deepest
    }

    /// ⛔ Ready the linear stage at `resolution` — its frames set (and emptied) when it starts or
    /// the Resolution moves.
    fn ready_linear(&mut self, resolution: usize) {
        let frame = self.linear_frame_for(resolution);
        if !self.linear_on || frame != self.linear_frame {
            for stft in &mut self.linear {
                stft.set_frame(frame);
            }
            self.linear_frame = frame;
            self.work.stale = true;
            self.work.rest();
        }
        self.linear_on = true;
        self.spectral_on = false;
    }

    /// ⛔ Ready the side chain's frames, when a spectral band listens to it.
    fn ready_key(&mut self, wanted: bool) {
        if wanted && !self.key_on {
            for stft in &mut self.key {
                stft.reset();
            }
            for reading in &mut self.work.key_levels {
                reading.fill(-300.0);
            }
        }
        self.key_on = wanted;
    }

    /// The side chain through its frames for one sample, its levels read when one is due.
    fn hear_key(&mut self, key: Option<[&[f64]; 2]>, at: usize) {
        let (kl, kr) = key.map_or((0.0, 0.0), |[l, r]| {
            (
                l.get(at).copied().unwrap_or(0.0),
                r.get(at).copied().unwrap_or(0.0),
            )
        });
        let [a, b] = &mut self.key;
        let (_, due) = a.exchange(kl);
        let _ = b.exchange(kr);
        if due {
            let left = a.analyse();
            let right = b.analyse();
            self.work.hear_key(left, right);
        }
    }

    /// ⛔⛔ **One block through the linear-phase frames**, in place. The audio thread.
    pub(super) fn linear(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        key: Option<[&[f64]; 2]>,
        chain: &Chain,
        globals: &Globals,
        keyed: bool,
    ) {
        self.ready_linear(globals.resolution);
        self.ready_key(keyed);
        #[allow(clippy::cast_precision_loss)]
        let hop_seconds = self.linear[0].hop() as f64 / self.work.rate;
        let frames = left.len().min(right.len());
        for at in 0..frames {
            if self.key_on {
                self.hear_key(key, at);
            }
            let [a, b] = &mut self.linear;
            let (out_left, due) = a.exchange(left[at]);
            let (out_right, _) = b.exchange(right[at]);
            left[at] = out_left;
            right[at] = out_right;
            if due {
                let (x_left, x_right) = (a.analyse(), b.analyse());
                self.work
                    .shape_frame(x_left, x_right, chain, globals, true, hop_seconds);
                a.resynthesise();
                b.resynthesise();
            }
        }
    }

    /// ⛔⛔ **One block through the spectral frames** (the minimum-phase modes), in place, after
    /// the chain. The audio thread.
    pub(super) fn spectral(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        key: Option<[&[f64]; 2]>,
        chain: &Chain,
        globals: &Globals,
        keyed: bool,
    ) {
        if !self.spectral_on {
            for stft in &mut self.spectral {
                stft.reset();
            }
            self.work.rest();
            self.key_on = false;
        }
        self.spectral_on = true;
        self.linear_on = false;
        self.ready_key(keyed);
        #[allow(clippy::cast_precision_loss)]
        let hop_seconds = self.spectral[0].hop() as f64 / self.work.rate;
        let frames = left.len().min(right.len());
        for at in 0..frames {
            if self.key_on {
                self.hear_key(key, at);
            }
            let [a, b] = &mut self.spectral;
            let (out_left, due) = a.exchange(left[at]);
            let (out_right, _) = b.exchange(right[at]);
            left[at] = out_left;
            right[at] = out_right;
            if due {
                let (x_left, x_right) = (a.analyse(), b.analyse());
                self.work
                    .shape_frame(x_left, x_right, chain, globals, false, hop_seconds);
                a.resynthesise();
                b.resynthesise();
            }
        }
    }

    /// Neither stage ran this block: the next one starts fresh.
    pub(super) fn idle(&mut self) {
        self.linear_on = false;
        self.spectral_on = false;
        self.key_on = false;
    }
}
