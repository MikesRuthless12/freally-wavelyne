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
//! the M12–M14 patents check (its design-arounds in the roadmap's TASK-620; the write-up is in `freally-private-docs`)): never a minimum-phase impulse response built
//! from the gains, never a convolution with one, never sub-bands. In the zero-latency and
//! analog-match modes the spectral bands have frames of their own, 2,048 at 48 kHz (43 ms); in
//! linear phase they ride its frames, read on a 2,048-point grid.

use super::eq_bands::{movement, BandSetting, Chain, AUTO_CENTRE_DB, BANDS};
use super::eq_layout::{Globals, Place};
use crate::complex::Complex;
use crate::eqdesign::{self, phi_at, Discretise, Power, MAX_SECTIONS};
use crate::fft;
use crate::stft::{self, Stft};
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

/// ⛔⛔ **From this frame up, each frame's work is spread over the hop after it** ([`Spread`]) —
/// TASK-636. A hop's work (two transforms of the frame and every bin of 24 dynamic bands) landed
/// in the one block its hop ended in: at 32,768 points that block took 7.7 ms against a 2.7 ms
/// period. Spread, no block carries more than a slice of it; the price is one hop of latency.
/// ⚠ From 8,192 points: at 4,096 (Medium at 48 kHz) the whole hop fits a block with room.
const SPREAD_FROM: usize = 8_192;

/// Whether a linear-phase frame of `frame` points is spread ([`SPREAD_FROM`]).
const fn spreads(frame: usize) -> bool {
    frame >= SPREAD_FROM
}

/// ⛔ **The linear phase's latency** at Resolution `resolution` and `rate`: its frame, and a hop
/// more where the frame is spread ([`SPREAD_FROM`]).
pub(super) fn linear_latency(resolution: usize, rate: f64) -> usize {
    let frame = linear_frame(resolution, rate);
    if spreads(frame) {
        frame + frame / 4
    } else {
        frame
    }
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
    /// ⛔ TASK-636: what this frame's shaping reads from outside its own work, taken when the
    /// frame was due ([`Work::take`]) — so a frame shaped over the hop after it ([`Spread`])
    /// shapes exactly what it would have shaped at once.
    taken: Option<Taken>,
    /// The static bands' designs taken with it, read into `still` ([`Work::still_bins`]) when
    /// `still_due`.
    still_terms: [([Power; MAX_SECTIONS], usize, Place); BANDS],
    still_count: usize,
    still_due: bool,
    /// The side chain's levels as they stood when the frame was taken.
    key_taken: [Vec<f64>; READINGS],
    /// Whether the spectral bands moved this frame, and whether it lays mid and side.
    moved: bool,
    mid_side: bool,
}

/// ⛔ TASK-636: **what one frame's shaping reads from outside its own work** — taken when the frame
/// is due, so the frame can be shaped then or over the hop after it, to the bit the same.
#[derive(Clone, Copy, Debug)]
struct Taken {
    /// The bands are laid on (linear phase), or only the spectral ones move.
    eq: bool,
    globals: Globals,
    hop_seconds: f64,
    /// Whether any band is spectral.
    spectral: bool,
    /// Each band's settings, and its glided shape where it is spectral (its weights' source).
    settings: [Option<BandSetting>; BANDS],
    shapes: [Option<eqdesign::BandShape>; BANDS],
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
            taken: None,
            still_terms: [([Power::default(); MAX_SECTIONS], 0, Place::Stereo); BANDS],
            still_count: 0,
            still_due: false,
            key_taken: [reading(), reading(), reading(), reading(), reading()],
            moved: false,
            mid_side: false,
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

    /// ⛔⛔ **A frame taken** — TASK-636: everything its shaping reads from outside its own work,
    /// as it stands now: the static bands' designs (when they are stale or gliding), this hop's
    /// dynamic bands' designs, the settings and shapes the spectral bands read, the device-wide
    /// controls, and the side chain's levels. Designs only — the per-bin work is the stages'.
    fn take(&mut self, chain: &Chain, globals: &Globals, eq: bool, hop_seconds: f64) {
        self.still_due = false;
        if eq && (self.stale || chain.gliding()) {
            self.still_lanes = [false; LANES];
            self.still_count = 0;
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
                let slot = &mut self.still_terms[self.still_count];
                for (term, section) in slot.0.iter_mut().zip(sections.as_slice()) {
                    *term = section.power_terms();
                }
                slot.1 = sections.count;
                slot.2 = set.place;
                let (first, second) = lane_of(set.place);
                for lane in [Some(first), second].into_iter().flatten() {
                    self.still_lanes[lane] = true;
                }
                self.still_count += 1;
            }
            self.still_due = true;
            self.stale = false;
        }
        if eq {
            self.read_moving(chain, globals.delta);
        } else {
            self.moving_count = 0;
        }
        let mut settings = [None; BANDS];
        let mut shapes = [None; BANDS];
        let mut keyed = false;
        for (band, (setting, shape)) in settings.iter_mut().zip(shapes.iter_mut()).enumerate() {
            *setting = chain.setting(band).copied();
            if let Some(set) = setting.filter(BandSetting::is_spectral) {
                *shape = chain.shape_now(band, false);
                keyed |= set.external;
            }
        }
        let spectral = settings.iter().flatten().any(BandSetting::is_spectral);
        if keyed {
            for (taken, now) in self.key_taken.iter_mut().zip(&self.key_levels) {
                taken.copy_from_slice(now);
            }
        }
        self.taken = Some(Taken {
            eq,
            globals: *globals,
            hop_seconds,
            spectral,
            settings,
            shapes,
        });
    }

    /// ⛔ The static bands taken ([`Self::take`]) read into `still` at bins `from..to` of a
    /// `frame`, when they were stale; `from` a multiple of [`CHUNK`].
    fn still_bins(&mut self, frame: usize, from: usize, to: usize) {
        if !self.still_due {
            return;
        }
        let mut chunk = Chunk::default();
        let mut at = from;
        while at < to {
            let length = CHUNK.min(to - at);
            chunk.read(
                at,
                length,
                frame,
                &self.still_terms[..self.still_count],
                None,
            );
            for (lane, power) in self.still.iter_mut().zip(&chunk.moving) {
                lane[at..at + length].copy_from_slice(&power[..length]);
            }
            at += length;
        }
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
    fn move_spectral(&mut self, taken: &Taken) -> bool {
        let (globals, hop_seconds) = (&taken.globals, taken.hop_seconds);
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
            let Some(set) = taken.settings[band] else {
                continue;
            };
            if !set.is_spectral() {
                self.deepest[band] = 0.0;
                continue;
            }
            self.weigh(band, &set, taken.shapes[band]);
            let source = if set.external {
                &self.key_taken[reading_of(set.place)]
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
    fn weigh(&mut self, band: usize, set: &BandSetting, shape: Option<eqdesign::BandShape>) {
        let Some(shape) = shape else {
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
    /// the spectral gains laid on each bin; with `delta`, only what the movement changed. ▶ Taken
    /// and every stage run at once: [`Spread`] runs the same stages over the hop after it.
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
        self.take(chain, globals, eq, hop_seconds);
        self.still_bins(frame, 0, bins);
        self.spectral_stage(left, right, frame);
        self.shape_bins(left, right, frame, 0, bins);
        Stft::mirror(left);
        Stft::mirror(right);
    }

    /// ⛔ The stage between the static bands and the bins: the levels each spectral band hears
    /// (after the static bands, before any movement) and their movement, and whether the frame
    /// lays mid and side.
    fn spectral_stage(&mut self, left: &[Complex], right: &[Complex], frame: usize) {
        let Some(taken) = self.taken else {
            return;
        };
        let moved = if taken.spectral {
            let still = if taken.eq { Some(&self.still) } else { None };
            read_levels(
                left,
                right,
                frame,
                self.grid,
                &mut self.levels,
                still.map(|s| (s, self.still_lanes)),
            );
            self.move_spectral(&taken)
        } else {
            false
        };
        let mid_side_still = taken.eq && (self.still_lanes[2] || self.still_lanes[3]);
        let mid_side_moving = self.moving[..self.moving_count]
            .iter()
            .any(|(_, _, place)| place.is_mid_side());
        self.moved = moved;
        self.mid_side = mid_side_still
            || mid_side_moving
            || (moved && (self.lanes_moved[2] || self.lanes_moved[3]));
    }

    /// ⛔ **The gains laid on bins `from..to`** of a frame of both channels — the static bands,
    /// this hop's dynamic ones (TASK-636: band by band over a chunk of bins, [`band_power`]) and
    /// the spectral gains; with Delta, only what the movement changed. `from` a multiple of
    /// [`CHUNK`].
    fn shape_bins(
        &mut self,
        left: &mut [Complex],
        right: &mut [Complex],
        frame: usize,
        from: usize,
        to: usize,
    ) {
        let Some(taken) = self.taken else {
            return;
        };
        let (eq, delta, moved, mid_side) =
            (taken.eq, taken.globals.delta, self.moved, self.mid_side);
        let ratio = (frame / self.grid).max(1);
        let mut chunk = Chunk::default();
        for k in from..to {
            let at = (k - from) % CHUNK;
            if at == 0 {
                chunk.read(
                    k,
                    CHUNK.min(to - k),
                    frame,
                    &self.moving[..self.moving_count],
                    delta.then_some(&self.moving_still[..self.moving_count]),
                );
            }
            let mut power = [1.0; LANES];
            if eq {
                for (lane, slot) in power.iter_mut().enumerate() {
                    if self.still_lanes[lane] {
                        *slot = self.still[lane][k];
                    }
                }
            }
            let mut still = power;
            for ((power, still), (moving, standing)) in power
                .iter_mut()
                .zip(still.iter_mut())
                .zip(chunk.moving.iter().zip(&chunk.standing))
            {
                *power *= moving[at];
                *still *= standing[at];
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
            if delta {
                let (still_left, still_right) = lay(still.map(f64::sqrt));
                out_left = out_left - still_left;
                out_right = out_right - still_right;
            }
            left[k] = out_left;
            right[k] = out_right;
        }
    }
}

/// How many bins [`Chunk`] reads at once: small enough for the stack of the audio thread, long
/// enough for the loops to vectorise.
const CHUNK: usize = 64;

/// ⛔ TASK-636: **this hop's dynamic bands at a run of bins** — the product of the moving bands'
/// power on each lane, and Delta's standing reference beside it.
struct Chunk {
    /// `[φ0, φ1, φ2]` at each bin ([`phi_at`]), apart, so the loops over them vectorise.
    phi: [[f64; CHUNK]; 3],
    /// The moving bands' power on each lane.
    moving: [[f64; CHUNK]; LANES],
    /// Delta's reference: the same bands standing still (1 without Delta).
    standing: [[f64; CHUNK]; LANES],
    /// One band's power.
    band: [f64; CHUNK],
}

impl Default for Chunk {
    fn default() -> Self {
        Self {
            phi: [[0.0; CHUNK]; 3],
            moving: [[1.0; CHUNK]; LANES],
            standing: [[1.0; CHUNK]; LANES],
            band: [1.0; CHUNK],
        }
    }
}

impl Chunk {
    /// The `length` bins from `first` of a `frame`: each moving band's power laid on its lanes,
    /// and with `standing` (Delta) each one's standing power too.
    #[allow(clippy::needless_range_loop)]
    fn read(
        &mut self,
        first: usize,
        length: usize,
        frame: usize,
        moving: &[([Power; MAX_SECTIONS], usize, Place)],
        standing: Option<&[([Power; MAX_SECTIONS], usize)]>,
    ) {
        let length = length.min(CHUNK);
        for index in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let phi = phi_at(TAU * (first + index) as f64 / frame as f64);
            for (term, value) in self.phi.iter_mut().zip(phi) {
                term[index] = value;
            }
        }
        for lane in self.moving.iter_mut().chain(&mut self.standing) {
            lane[..length].fill(1.0);
        }
        for (index, (terms, count, place)) in moving.iter().enumerate() {
            let (first_lane, second_lane) = lane_of(*place);
            band_power(&terms[..*count], &self.phi, &mut self.band[..length]);
            for lane in [Some(first_lane), second_lane].into_iter().flatten() {
                for (power, band) in self.moving[lane][..length].iter_mut().zip(&self.band) {
                    *power *= band;
                }
            }
            if let Some((terms, count)) = standing.and_then(|standing| standing.get(index)) {
                band_power(&terms[..*count], &self.phi, &mut self.band[..length]);
                for lane in [Some(first_lane), second_lane].into_iter().flatten() {
                    for (power, band) in self.standing[lane][..length].iter_mut().zip(&self.band) {
                        *power *= band;
                    }
                }
            }
        }
    }
}

/// ⛔ **One band's power `|H|²` at a run of bins** — its sections' [`Power`] terms, each read as
/// [`Power::at`] reads it (Vicanek's form), the numerators and denominators multiplied apart and
/// divided once: what was a division per section is one per band. ⚠ The same zeroes as `at`: a
/// denominator at or under zero, or a numerator under it, makes the band nothing there.
// ⚠ Indexed loops on purpose: several arrays in step, written for the vectoriser.
#[allow(clippy::needless_range_loop)]
fn band_power(terms: &[Power], phi: &[[f64; CHUNK]; 3], out: &mut [f64]) {
    let length = out.len().min(CHUNK);
    let [phi0, phi1, phi2] = phi;
    let mut bottom = [1.0_f64; CHUNK];
    let mut lowest_top = [f64::INFINITY; CHUNK];
    let mut lowest_bottom = [f64::INFINITY; CHUNK];
    out[..length].fill(1.0);
    for term in terms {
        let [t0, t1, t2] = term.top;
        let [b0, b1, b2] = term.bottom;
        for index in 0..length {
            let (x0, x1, x2) = (phi0[index], phi1[index], phi2[index]);
            let top = t0 * x0 + (t1 * x1 + t2 * x2);
            let under = b0 * x0 + (b1 * x1 + b2 * x2);
            out[index] *= top;
            bottom[index] *= under;
            if top < lowest_top[index] {
                lowest_top[index] = top;
            }
            if under < lowest_bottom[index] {
                lowest_bottom[index] = under;
            }
        }
    }
    for index in 0..length {
        let ratio = out[index] / bottom[index];
        out[index] = if lowest_bottom[index] > 0.0 && lowest_top[index] >= 0.0 && ratio >= 0.0 {
            ratio
        } else {
            0.0
        };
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

/// ⛔ **One frame of both channels**: analysed, `change`d, resynthesised — the two sides through
/// ONE transform each way (TASK-636: `Stft::analyse_pair` and `resynthesise_pair`, half the
/// transforms of two, the same to rounding), or each through its own when the two are not in step.
/// ⚠ `change` leaves each spectrum conjugate-symmetric (`Work::shape_frame` mirrors them).
fn frame_pair(a: &mut Stft, b: &mut Stft, change: impl FnOnce(&mut [Complex], &mut [Complex])) {
    let paired = Stft::analyse_pair(a, b);
    if !paired {
        let _ = a.analyse();
        let _ = b.analyse();
    }
    change(a.spectrum_mut(), b.spectrum_mut());
    if !(paired && Stft::resynthesise_pair(a, b)) {
        a.resynthesise();
        b.resynthesise();
    }
}

/// How many bins one of [`Spread`]'s shaping slices covers: a run of [`CHUNK`]s.
const SLICE_BINS: usize = 8 * CHUNK;

/// ⛔⛔ **Linear-phase frames of both channels whose work is spread over the hop after them** —
/// TASK-636, Wavelyne EQ's longest Resolutions ([`SPREAD_FROM`]).
///
/// ▶ The same frames as [`frame_pair`] over two [`Stft`]s — a Hann window in and out at a
/// quarter-frame hop, both channels through one complex transform each way, the same stages of
/// [`Work`] — but a frame due now is only windowed and taken ([`Work::take`]); its transforms
/// (stage by stage, [`fft::Plan::stage`]), its static bands, its spectral movement and its bins
/// (slice by slice) are worked a few at a time over the next hop's samples, and its result is
/// laid into the output when the next frame is due. So each frame is heard one hop later than at
/// once — the latency is a hop longer ([`linear_latency`]) — and is otherwise what it would have
/// been, to the bit (`a_spread_frame_is_the_frame_a_hop_later`). ⚠ The work is scheduled by the
/// samples since the frame was due, never by blocks: a host's block size moves nothing.
struct Spread {
    /// The Hann window.
    window: Vec<f64>,
    /// The planned transform.
    plan: fft::Plan,
    /// Each channel's last frame of input, and what overlap-add has gathered, as rings.
    input: [Vec<f64>; 2],
    output: [Vec<f64>; 2],
    /// The frame in flight: both channels in one transform, then each channel's spectrum.
    packed: Vec<Complex>,
    sides: [Vec<Complex>; 2],
    /// The frame (a power of two), a quarter of it, and the mask of a ring.
    frame: usize,
    hop: usize,
    wrap: usize,
    /// The window square's overlap sum, inverted.
    scale: f64,
    /// The rings' cursor, and the samples since the last frame was due.
    cursor: usize,
    filled: usize,
    /// The frame in flight's work: the steps done and how many there are.
    done: usize,
    steps: usize,
    in_flight: bool,
}

impl Spread {
    /// ⛔ Every buffer at `frame` points. Off the audio thread.
    fn new(frame: usize) -> Self {
        let frame = frame.max(64).next_power_of_two();
        let hop = frame / 4;
        let window: Vec<f64> = (0..frame).map(|index| stft::hann(index, frame)).collect();
        // ⚠ The sum of the window's square across the overlaps, as `Stft::set_overlap` takes it.
        let mut sum = 0.0;
        let mut at = 0;
        while at < frame {
            sum += window[at] * window[at];
            at += hop;
        }
        Self {
            window,
            plan: fft::Plan::new(frame),
            input: [vec![0.0; frame], vec![0.0; frame]],
            output: [vec![0.0; frame], vec![0.0; frame]],
            packed: vec![Complex::ZERO; frame],
            sides: [vec![Complex::ZERO; frame], vec![Complex::ZERO; frame]],
            frame,
            hop,
            wrap: frame - 1,
            scale: 1.0 / sum.max(1e-12),
            cursor: 0,
            filled: 0,
            done: 0,
            steps: 0,
            in_flight: false,
        }
    }

    /// Every ring emptied, nothing in flight.
    fn reset(&mut self) {
        for ring in self.input.iter_mut().chain(&mut self.output) {
            ring.fill(0.0);
        }
        self.cursor = 0;
        self.filled = 0;
        self.done = 0;
        self.steps = 0;
        self.in_flight = false;
    }

    /// One sample of each channel in, each one out — and whether a frame is due ([`Stft::exchange`]'s
    /// order: in, out, advance).
    fn exchange(&mut self, samples: [f64; 2]) -> ([f64; 2], bool) {
        let mut out = [0.0; 2];
        for (lane, sample) in samples.into_iter().enumerate() {
            self.input[lane][self.cursor] = sample;
            out[lane] = self.output[lane][self.cursor] * self.scale;
            self.output[lane][self.cursor] = 0.0;
        }
        self.cursor = (self.cursor + 1) & self.wrap;
        self.filled += 1;
        let due = self.filled >= self.hop;
        if due {
            self.filled = 0;
        }
        (out, due)
    }

    /// The transform's passes each way.
    const fn passes(&self) -> usize {
        self.frame.trailing_zeros() as usize
    }

    /// The shaping slices.
    const fn slices(&self) -> usize {
        (self.frame / 2 + 1).div_ceil(SLICE_BINS)
    }

    /// ⛔ The frame due now, windowed: both channels into one transform (`Stft::analyse_pair`'s
    /// first loop).
    fn pack(&mut self) {
        for (index, slot) in self.packed.iter_mut().enumerate() {
            let from = (self.cursor + index) & self.wrap;
            let w = self.window[index];
            *slot = Complex::new(self.input[0][from] * w, self.input[1][from] * w);
        }
    }

    /// The frame packed and taken: its steps begin.
    fn begin(&mut self) {
        self.done = 0;
        self.steps = 2 * self.passes() + 2 * self.slices() + 4;
        self.in_flight = true;
    }

    /// ⛔ The steps the samples since the frame was due have earned.
    fn advance(&mut self, work: &mut Work) {
        if !self.in_flight {
            return;
        }
        let earned = self.steps * self.filled / self.hop;
        while self.done < earned.min(self.steps) {
            self.step(self.done, work);
            self.done += 1;
        }
    }

    /// ⛔ The frame in flight finished — whatever steps are left — and laid into the output
    /// (`Stft::resynthesise_pair`'s last loop), now that the next one is due.
    fn complete(&mut self, work: &mut Work) {
        if !self.in_flight {
            return;
        }
        while self.done < self.steps {
            self.step(self.done, work);
            self.done += 1;
        }
        for (index, value) in self.packed.iter().enumerate() {
            let into = (self.cursor + index) & self.wrap;
            let w = self.window[index];
            self.output[0][into] += value.re * w;
            self.output[1][into] += value.im * w;
        }
        self.in_flight = false;
    }

    /// ⛔⛔ **Step `step` of the frame in flight**: the forward transform's passes; the two
    /// channels apart; the static bands, slice by slice; the spectral bands' movement; the bins,
    /// slice by slice; the mirrors and the two channels together again; the inverse's passes and
    /// its scale. The same work as [`frame_pair`] with [`Work::shape_frame`], in the same order.
    fn step(&mut self, step: usize, work: &mut Work) {
        let (passes, slices, frame) = (self.passes(), self.slices(), self.frame);
        let bins = frame / 2 + 1;
        let slice = |index: usize| {
            let from = index * SLICE_BINS;
            (from, (from + SLICE_BINS).min(bins))
        };
        let [first, second] = &mut self.sides;
        if step < passes {
            self.plan.stage(&mut self.packed, false, step);
        } else if step == passes {
            // `Stft::analyse_pair`'s second loop: A = (Z + conj M) / 2, B = (Z − conj M) / 2i.
            for k in 0..=frame / 2 {
                let mirror = (frame - k) & self.wrap;
                let (z, m) = (self.packed[k], self.packed[mirror]);
                let left = Complex::new(0.5 * (z.re + m.re), 0.5 * (z.im - m.im));
                let right = Complex::new(0.5 * (z.im + m.im), -0.5 * (z.re - m.re));
                first[k] = left;
                second[k] = right;
                first[mirror] = Complex::new(left.re, -left.im);
                second[mirror] = Complex::new(right.re, -right.im);
            }
        } else if step <= passes + slices {
            let (from, to) = slice(step - passes - 1);
            work.still_bins(frame, from, to);
        } else if step == passes + slices + 1 {
            work.spectral_stage(first, second, frame);
        } else if step <= passes + 2 * slices + 1 {
            let (from, to) = slice(step - passes - slices - 2);
            work.shape_bins(first, second, frame, from, to);
        } else if step == passes + 2 * slices + 2 {
            Stft::mirror(first);
            Stft::mirror(second);
            // `Stft::resynthesise_pair`'s first loop: Z = A + iB.
            for ((z, a), b) in self.packed.iter_mut().zip(first.iter()).zip(second.iter()) {
                *z = Complex::new(a.re - b.im, a.im + b.re);
            }
        } else {
            self.plan
                .stage(&mut self.packed, true, step - passes - 2 * slices - 3);
        }
    }
}

/// ⛔⛔ **The frames, for both channels and the side chain.**
pub(super) struct Frames {
    /// ⛔ TASK-679D: the linear-phase frames, built at the chosen Resolution's frame only while
    /// Linear phase is chosen ([`Self::provision_linear`]); `None` otherwise.
    linear: Option<[Stft; 2]>,
    /// ⛔ TASK-636: or, at [`SPREAD_FROM`] and longer, the spread frames.
    spread: Option<Spread>,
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
    /// ⛔ Everything a frame could need at `rate`, allocated here: the spectral frames and the
    /// side chain's at the grid, and the linear frames at `linear` (the chosen Resolution's frame)
    /// only when Linear phase is chosen — TASK-679D's RAM rule: at the longest Resolution they
    /// were about 4 MB at 48 kHz (both channels' rings, spectra and plans, and every lane's static
    /// curve), held by every Wavelyne EQ in every mode.
    pub(super) fn new(rate: f64, linear: Option<usize>) -> Self {
        let grid = frame_at(RESOLUTIONS[0], rate);
        let small = || Stft::with_frame(grid);
        let mut frames = Self {
            linear: None,
            spread: None,
            spectral: [small(), small()],
            key: [small(), small()],
            work: Work::new(rate, 0, grid),
            linear_frame: 0,
            linear_on: false,
            spectral_on: false,
            key_on: false,
        };
        frames.provision_linear(linear);
        frames
    }

    /// ⛔⛔ **The linear-phase frames built at `frame`, or let go (`None`)** — TASK-679D. ⚠
    /// Allocates and frees: off the audio thread only — `prepare`, and `set_param` for Phase
    /// Mode and Resolution, which `StockDevice::param_is_realtime` keeps off it (the graph builds
    /// the EQ fresh when either moves).
    pub(super) fn provision_linear(&mut self, frame: Option<usize>) {
        let held = self
            .linear
            .as_ref()
            .map(|[stft, _]| stft.frame())
            .or_else(|| self.spread.as_ref().map(|spread| spread.frame));
        let wanted = frame.map(|frame| frame.max(64).next_power_of_two());
        if held == wanted {
            return;
        }
        self.linear = wanted
            .filter(|frame| !spreads(*frame))
            .map(|frame| [Stft::with_frame(frame), Stft::with_frame(frame)]);
        self.spread = wanted.filter(|frame| spreads(*frame)).map(Spread::new);
        let bins = wanted.map_or(0, |frame| frame / 2 + 1);
        self.work.still = core::array::from_fn(|_| vec![1.0; bins]);
        self.linear_frame = wanted.unwrap_or(0);
        self.linear_on = false;
        self.work.stale = true;
    }

    /// The linear frame at Resolution `resolution`.
    fn linear_frame_for(&self, resolution: usize) -> usize {
        linear_frame(resolution, self.work.rate)
    }

    /// Every buffer emptied, every movement at rest.
    pub(super) fn reset(&mut self) {
        if let Some(spread) = self.spread.as_mut() {
            spread.reset();
        }
        for stft in self
            .linear
            .iter_mut()
            .flatten()
            .chain(&mut self.spectral)
            .chain(&mut self.key)
        {
            stft.reset();
        }
        self.work.rest();
        self.work.stale = true;
    }

    /// ⚠ For a test: the spread frames, if there are, run at once instead — the same frames on two
    /// [`Stft`]s, as the shorter Resolutions run.
    #[cfg(test)]
    pub(super) fn unspread(&mut self) {
        if let Some(spread) = self.spread.take() {
            self.linear = Some([
                Stft::with_frame(spread.frame),
                Stft::with_frame(spread.frame),
            ]);
            self.linear_on = false;
        }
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
    /// ⚠ Answers whether they are there at that Resolution's frame: built for it by
    /// [`Self::provision_linear`], never here.
    fn ready_linear(&mut self, resolution: usize) -> bool {
        let frame = self.linear_frame_for(resolution);
        if frame != self.linear_frame || (self.linear.is_none() && self.spread.is_none()) {
            return false;
        }
        if !self.linear_on {
            for stft in self.linear.iter_mut().flatten() {
                stft.reset();
            }
            if let Some(spread) = self.spread.as_mut() {
                spread.reset();
            }
            self.work.stale = true;
            self.work.rest();
        }
        self.linear_on = true;
        self.spectral_on = false;
        true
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
            // ⛔ TASK-636: both sides through one transform (`Stft::analyse_pair`).
            if !Stft::analyse_pair(a, b) {
                let _ = a.analyse();
                let _ = b.analyse();
            }
            self.work.hear_key(a.spectrum(), b.spectrum());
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
        if !self.ready_linear(globals.resolution) {
            // ⚠ Never built for this Resolution (a contract broken: see `provision_linear`):
            // nothing allocated here, the block left as it came.
            return;
        }
        self.ready_key(keyed);
        if self.spread.is_some() {
            self.linear_spread(left, right, key, chain, globals);
            return;
        }
        let hop = self.linear.as_ref().map_or(1, |[stft, _]| stft.hop());
        #[allow(clippy::cast_precision_loss)]
        let hop_seconds = hop as f64 / self.work.rate;
        let frames = left.len().min(right.len());
        for at in 0..frames {
            if self.key_on {
                self.hear_key(key, at);
            }
            let Some([a, b]) = self.linear.as_mut() else {
                return;
            };
            let (out_left, due) = a.exchange(left[at]);
            let (out_right, _) = b.exchange(right[at]);
            left[at] = out_left;
            right[at] = out_right;
            if due {
                frame_pair(a, b, |x_left, x_right| {
                    self.work
                        .shape_frame(x_left, x_right, chain, globals, true, hop_seconds);
                });
            }
        }
    }

    /// ⛔⛔ **One block through the spread frames** ([`Spread`]), in place: each frame taken when
    /// it is due and worked over the hop after it, a slice a sample, its result laid down when the
    /// next one is due. The audio thread: nothing allocated.
    fn linear_spread(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        key: Option<[&[f64]; 2]>,
        chain: &Chain,
        globals: &Globals,
    ) {
        let hop = self.spread.as_ref().map_or(1, |spread| spread.hop);
        #[allow(clippy::cast_precision_loss)]
        let hop_seconds = hop as f64 / self.work.rate;
        let frames = left.len().min(right.len());
        for at in 0..frames {
            if self.key_on {
                self.hear_key(key, at);
            }
            let Some(spread) = self.spread.as_mut() else {
                return;
            };
            let ([out_left, out_right], due) = spread.exchange([left[at], right[at]]);
            left[at] = out_left;
            right[at] = out_right;
            if due {
                spread.complete(&mut self.work);
                spread.pack();
                self.work.take(chain, globals, true, hop_seconds);
                spread.begin();
            }
            spread.advance(&mut self.work);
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
                frame_pair(a, b, |x_left, x_right| {
                    self.work
                        .shape_frame(x_left, x_right, chain, globals, false, hop_seconds);
                });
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
