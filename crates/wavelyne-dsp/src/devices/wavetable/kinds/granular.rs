//! ⛔⛔ **Granular mode** (TASK-665): a cloud of up to [`MAX_GRAINS`] grains a voice, read from
//! the oscillator's sample — its size, density (or the song's grid), position and scan, spray
//! of position, timing, pitch, pan, level and length, nine windows with their amount and skew
//! (each sprayed too), grains forwards and backwards, freeze, a chord across octaves, alignment
//! to the note's period, a warm start, and the unison's copies and the amplitude and filter
//! warps — every draw from the voice's own seed.
//!
//! ## ⛔ Seeded, and the same at every block size (TASK-665's Verify)
//!
//! Each voice's cloud draws from a stream seeded by its note's seed (the engine's, from the
//! project's): every grain takes **the same ten draws in the same order** whatever the sprays
//! are set to, so a seed re-renders identically, and moving one spray never reshuffles the
//! others. A grain is born on the voice's own sample count and every value is read at
//! `ramp.at(offset + i)`, so the host's block size moves nothing.
//!
//! ## What a grain reads
//!
//! **The crate's grain reader, not a second one**: Wavelyne Grain Layers' mip levels and
//! four-point Hermite (`grain_layers::grain::LayerData`, the Normal tier) — each grain on the level at or above its
//! own speed, so a grain read fast does not fold its top back down. Five of the nine windows are
//! Grain Layers' too ([`Windows`]); the other four (sine, triangle, Blackman, and the swell that
//! is its decay played backwards) are tabulated here the same way.
//!
//! ## Pitch and time apart
//!
//! A grain sounds at the note (the oscillator's pitch over the sample's root, every unison
//! copy's ratio, the chord's step, its pitch spray); the read position moves at *Scan* (100 %:
//! the sample's own pace; 0: still; negative: backwards) or not at all when frozen, and the
//! oscillator's *Position* (an X/Y point, a modulation source) moves it on top. Neither moves
//! the other.

use std::sync::{Arc, OnceLock};

use wavelyne_wavetable::noise::Random;
use wavelyne_wavetable::osc::{OscFrame, OscKind, Start};
use wavelyne_wavetable::params::granular as g;
use wavelyne_wavetable::params::kinds::GRANULAR_AT;
use wavelyne_wavetable::params::modulation::LFO_SYNC_BEATS;
use wavelyne_wavetable::params::sample as s;
use wavelyne_wavetable::unison::pan_gains;
use wavelyne_wavetable::warp::{self, Stage};
use wavelyne_wavetable::MAX_UNISON;

use super::source::Source;
use crate::devices::grain_layers::grain::{Sinc, Tier, Windows as LayerWindows};

/// ⛔ **The most grains a voice sounds at once** — the reference's 256.
pub const MAX_GRAINS: usize = 256;

/// How many window shapes.
pub const SHAPES: usize = 9;

/// Points a window is tabulated at, over its life (one more is the end).
const POINTS: usize = 1_024;

/// The shortest grain, in samples.
const SHORTEST: f64 = 16.0;

/// The most grains born in one sample (a dense cloud of tiny grains).
const BIRTHS_A_SAMPLE: usize = 4;

/// ⛔ **The nine windows**, each tabulated over its life, and each one's mean.
pub struct Windows {
    /// Each shape's points, `POINTS + 1` of them.
    rows: [&'static [f32]; SHAPES],
    /// Each shape's mean over its life.
    means: [f64; SHAPES],
}

/// One of the four windows Grain Layers does not have, at `t` in `0 ..= 1`.
fn own_window(shape: usize, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let tau = core::f64::consts::TAU;
    match shape {
        // A sine's half.
        0 => (core::f64::consts::PI * t).sin(),
        // A triangle.
        1 => 1.0 - (2.0 * t - 1.0).abs(),
        // Blackman.
        _ => (0.42 - 0.5 * (tau * t).cos() + 0.08 * (2.0 * tau * t).cos()).max(0.0),
    }
}

impl Windows {
    /// ⛔ **The process's one table** — built the first time a granular kind is prepared, off the
    /// audio thread.
    pub fn get() -> &'static Self {
        static TABLE: OnceLock<Windows> = OnceLock::new();
        static OWN: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
        TABLE.get_or_init(|| {
            let layers = LayerWindows::get();
            let own = OWN.get_or_init(|| {
                let mut rows: Vec<Vec<f32>> = (0..3)
                    .map(|shape| {
                        (0..=POINTS)
                            .map(|point| {
                                #[allow(
                                    clippy::cast_precision_loss,
                                    clippy::cast_possible_truncation
                                )]
                                let value = own_window(shape, point as f64 / POINTS as f64) as f32;
                                value
                            })
                            .collect()
                    })
                    .collect();
                // ⚠ The swell: Grain Layers' decay, played backwards.
                let mut swell = layers.row(4).to_vec();
                swell.reverse();
                rows.push(swell);
                rows
            });
            // ⚠ In `params::granular::WINDOWS`' order.
            let rows: [&'static [f32]; SHAPES] = [
                layers.row(0),
                &own[0],
                &own[1],
                layers.row(1),
                layers.row(2),
                layers.row(3),
                &own[2],
                layers.row(4),
                &own[3],
            ];
            let means = rows.map(|row| {
                let points = row.len().saturating_sub(1).max(1);
                #[allow(clippy::cast_precision_loss)]
                let mean = row[..points].iter().map(|v| f64::from(*v)).sum::<f64>() / points as f64;
                mean
            });
            Self { rows, means }
        })
    }

    /// ⛔ **Window `shape` at `t`** (0–1 of its life), read linearly; past its end, nothing.
    #[inline]
    #[must_use]
    pub fn at(&self, shape: usize, t: f64) -> f64 {
        let row = self.rows[shape.min(SHAPES - 1)];
        if !(0.0..1.0).contains(&t) {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let x = t * (row.len() - 1) as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = x as usize;
        #[allow(clippy::cast_precision_loss)]
        let f = x - i as f64;
        let (a, b) = (
            f64::from(row[i]),
            f64::from(row[(i + 1).min(row.len() - 1)]),
        );
        (b - a) * f + a
    }

    /// A window's mean over its life.
    #[must_use]
    pub fn mean(&self, shape: usize) -> f64 {
        self.means[shape.min(SHAPES - 1)]
    }
}

/// ⛔ **A grain's window**: `shape` at `t`, its peak leaned to `peak` (0–1 of its life), worn
/// `amount` (0: a plain gate, 1: the whole window).
#[cfg(test)]
fn windowed(windows: &Windows, shape: usize, t: f64, peak: f64, amount: f64) -> f64 {
    let leaned = if t < peak {
        0.5 * t / peak
    } else {
        0.5 * (t - peak) / (1.0 - peak) + 0.5
    };
    1.0 - amount * (1.0 - windows.at(shape, leaned))
}

impl Grain {
    /// ⛔ Its window now — the window leaned and worn as it was born with, the divisions solved
    /// at its birth (the audio thread's per-grain cost).
    #[inline]
    fn window(&self, windows: &Windows) -> f64 {
        let t = f64::from(self.age) * self.per_sample;
        let leaned = if t < self.peak {
            t * self.rise
        } else {
            (t - self.peak) * self.fall + 0.5
        };
        1.0 - self.amount * (1.0 - windows.at(self.shape, leaned))
    }
}

/// One grain.
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    /// Where it reads, in the sample's own frames.
    position: f64,
    /// Frames a sample, signed.
    step: f64,
    /// The mip level it reads.
    level: usize,
    /// `2^−level`.
    scale: f64,
    /// Samples it has sounded.
    age: u32,
    /// How long it sounds.
    length: u32,
    /// Its window.
    shape: usize,
    /// Where its window peaks, 0–1 of its life.
    peak: f64,
    /// `1 / length`.
    per_sample: f64,
    /// `0.5 / peak`: the leaned window's rise a share of life.
    rise: f64,
    /// `0.5 / (1 − peak)`: its fall.
    fall: f64,
    /// How much of the window it wears.
    amount: f64,
    /// Its left gain.
    gain_left: f64,
    /// Its right gain.
    gain_right: f64,
}

/// One voice's cloud.
#[derive(Clone, Copy, Debug)]
struct Cloud {
    /// ⛔ Started and not yet heard (its first render seeds it).
    pending: bool,
    /// How many grains sound: `grains[0 .. live]`.
    live: usize,
    /// How far *Scan* has moved the read position since the note began, in frames.
    scan: f64,
    /// Samples until the next grain.
    until: f64,
    /// Samples since the note began.
    age: u64,
    /// Its stream.
    random: Random,
    /// Its note.
    note: u8,
    /// Where the chord's pattern has got to.
    chord: usize,
    /// The next unison copy a grain takes.
    copy: usize,
    /// Each copy's last output (the "Self" warp source).
    last: [f64; MAX_UNISON],
    /// Each copy's warp filters, per slot and lane.
    filters: [[[f64; 2]; 2]; MAX_UNISON],
}

impl Default for Cloud {
    fn default() -> Self {
        Self {
            pending: false,
            live: 0,
            scan: 0.0,
            until: 0.0,
            age: 0,
            random: Random::new(0),
            note: 60,
            chord: 0,
            copy: 0,
            last: [0.0; MAX_UNISON],
            filters: [[[0.0; 2]; 2]; MAX_UNISON],
        }
    }
}

/// ⛔ The Granular kind, for every voice of one oscillator.
pub struct GranularKind {
    /// What it reads, if anything.
    source: Option<Arc<Source>>,
    /// One cloud per voice.
    clouds: Vec<Cloud>,
    /// Every voice's grains, [`MAX_GRAINS`] each.
    grains: Vec<Grain>,
    /// Each grain's unison copy.
    copies: Vec<u8>,
    /// The windows.
    windows: &'static Windows,
    /// The grain reader's sinc (unused at the Normal tier, but its signature's).
    sinc: &'static Sinc,
    /// The sample rate.
    rate: f64,
}

impl Default for GranularKind {
    fn default() -> Self {
        Self {
            source: None,
            clouds: Vec::new(),
            grains: Vec::new(),
            copies: Vec::new(),
            windows: Windows::get(),
            sinc: Sinc::get(),
            rate: 48_000.0,
        }
    }
}

/// A selector's index, from its control.
fn choice(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().max(0.0) as usize;
    index
}

/// What a grain is born with, read once a birth.
struct Birth<'a> {
    /// The frame.
    frame: &'a OscFrame<'a>,
    /// Where the cloud's grains may start: `from .. to`.
    bounds: (f64, f64),
    /// The read point, in frames.
    point: f64,
    /// Frames a sample at the note's pitch.
    base_step: f64,
    /// Frames a sample the read point moves (nought frozen).
    scan_step: f64,
    /// The sample's root period, in frames.
    period: f64,
    /// Samples between grains.
    interval: f64,
    /// The sample offset into the tick.
    at: usize,
    /// Samples since the note began, now.
    time: f64,
}

impl GranularKind {
    /// ⛔ **What it reads from now on.** Off the audio thread: every cloud empties, and the source
    /// it replaces is handed back to be dropped there.
    pub fn set_source(&mut self, source: Option<Arc<Source>>) -> Option<Arc<Source>> {
        self.reset();
        std::mem::replace(&mut self.source, source)
    }

    /// How many grains a voice is sounding now — for the tests.
    #[must_use]
    pub fn live(&self, voice: usize) -> usize {
        self.clouds.get(voice).map_or(0, |cloud| cloud.live)
    }

    /// ⛔ **A grain is born** in `voice`'s cloud, its draws taken in their fixed order.
    #[allow(clippy::too_many_lines)]
    fn spawn(&mut self, voice: usize, birth: &Birth<'_>, age: u32) {
        let frame = birth.frame;
        let at = birth.at;
        let control =
            |field: usize, fallback: f64| frame.control(GRANULAR_AT + field, at, fallback);
        let Some(cloud) = self.clouds.get_mut(voice) else {
            return;
        };
        // ⛔ Ten draws, always, in this order.
        let r = &mut cloud.random;
        let d_position = r.bipolar();
        let d_pitch = r.bipolar();
        let d_pan = r.bipolar();
        let d_level = r.unit();
        let d_size = r.bipolar();
        let d_amount = r.bipolar();
        let d_skew = r.bipolar();
        let d_reverse = r.unit();
        let d_chord = r.unit();
        let _d_spare = r.unit();

        // The chord's next step.
        let chord = g::CHORD_STEPS
            .get(choice(control(g::CHORD, 0.0)))
            .copied()
            .unwrap_or(&[0.0]);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let octaves = control(g::CHORD_RANGE, 1.0).round().clamp(1.0, 4.0) as usize;
        let notes = chord.len() * octaves;
        let pattern = choice(control(g::CHORD_PATTERN, 0.0));
        let step_index = if notes <= 1 {
            0
        } else {
            match pattern {
                1 => notes - 1 - cloud.chord % notes,
                2 => {
                    let period = 2 * notes - 2;
                    let m = cloud.chord % period;
                    if m < notes {
                        m
                    } else {
                        period - m
                    }
                }
                3 => {
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        clippy::cast_precision_loss
                    )]
                    let k = ((d_chord * notes as f64) as usize).min(notes - 1);
                    k
                }
                _ => cloud.chord % notes,
            }
        };
        cloud.chord = cloud.chord.wrapping_add(1);
        #[allow(clippy::cast_precision_loss)]
        let chord_semitones =
            chord[step_index % chord.len()] + 12.0 * (step_index / chord.len()) as f64;

        // Its copy of the unison.
        let layout = frame.unison;
        let copies = layout.copies.clamp(1, MAX_UNISON);
        let copy = cloud.copy % copies;
        cloud.copy = (copy + 1) % copies;

        // Its length.
        let size_ms = control(g::SIZE, 100.0).max(1.0);
        let track = control(g::SIZE_TRACK, 0.0) / 100.0;
        let size_spray = control(g::SIZE_SPRAY, 0.0) / 100.0;
        let note = f64::from(cloud.note);
        let length = size_ms / 1_000.0
            * frame.rate
            * (-track * (note - 60.0) / 12.0).exp2()
            * (0.75 * size_spray * d_size + 1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = length.clamp(SHORTEST, 30.0 * frame.rate) as u32;

        // Its pitch, and which way it reads.
        let pitch_spray = control(g::PITCH_SPRAY, 0.0);
        let reverse = d_reverse < control(g::REVERSE, 0.0) / 100.0;
        let ratio = layout.ratio[copy] * ((chord_semitones + pitch_spray * d_pitch) / 12.0).exp2();
        let mut step = birth.base_step * ratio;
        if reverse {
            step = -step;
        }

        // Where it starts.
        let (from, to) = birth.bounds;
        let span = (to - from).max(1.0);
        let spray = control(g::SPRAY, 0.0) / 100.0;
        let mut position = birth.point + (spray * d_position + layout.position[copy]) * span;
        // ⚠ A grain born in the past (the warm start) began where the read point was then, and
        // has read on since: it is where it would be now.
        let born = birth.time - f64::from(age);
        position += (step - birth.scan_step) * f64::from(age);
        if control(g::ALIGN, 0.0) >= 0.5 && birth.period >= 1.0 {
            // ⛔ In phase with the note: a whole number of periods in, plus where a wave at the
            // grain's own speed would be at its birth — so every grain, frozen or scanning,
            // reads the same phase of the period at the same moment, and none cancel another.
            let period = birth.period;
            let phase = warp::fraction(step * born / period) * period;
            position = warp::floor((position - from) / period) * period + phase + from;
        }
        position = warp::fraction((position - from) / span) * span + from;

        // Its window.
        let shape = choice(control(g::WINDOW, 0.0)).min(SHAPES - 1);
        let window_spray = control(g::WINDOW_SPRAY, 0.0) / 100.0;
        let amount = (control(g::WINDOW_AMOUNT, 100.0) / 100.0 + 0.5 * window_spray * d_amount)
            .clamp(0.0, 1.0);
        let skew = (control(g::WINDOW_SKEW, 0.0) / 100.0 + window_spray * d_skew).clamp(-1.0, 1.0);
        let peak = 0.45 * skew + 0.5;

        // ⛔ Its level: each grain's share of a cloud that holds its level as it thickens. Grains
        // reading the same place at the same time (the read point moving at the grains' own
        // speed, nothing sprayed) add like one sound — divided by their overlap; grains reading
        // different places add like many — divided by its square root. How far apart two
        // neighbours read, against 32 frames, says which, between the two.
        let overlap = f64::from(length) / birth.interval.max(1.0);
        let mean = 1.0 - amount * (1.0 - self.windows.mean(shape));
        let grain = f64::from(length);
        let drift = if control(g::ALIGN, 0.0) >= 0.5 {
            0.0
        } else {
            (birth.scan_step - step).abs() * birth.interval
        };
        let scatter = spray * span
            + (pitch_spray / 12.0 + control(g::REVERSE, 0.0) / 100.0) * grain
            + if notes > 1 || copies > 1 { grain } else { 0.0 };
        let unlike = ((drift + scatter) / 32.0).clamp(0.0, 1.0);
        let level = (1.0 - control(g::LEVEL_SPRAY, 0.0) / 100.0 * d_level)
            / (overlap * mean).max(1.0).powf(1.0 - 0.5 * unlike);
        let (pan_left, pan_right) = pan_gains(control(g::PAN_SPRAY, 0.0) / 100.0 * d_pan);
        let level_index = Tier::Normal.level_for(step.abs());
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let scale = (-(level_index as i32) as f64).exp2();

        if cloud.live >= MAX_GRAINS {
            return;
        }
        let slot = voice * MAX_GRAINS + cloud.live;
        let (Some(grain), Some(owner)) = (self.grains.get_mut(slot), self.copies.get_mut(slot))
        else {
            return;
        };
        *grain = Grain {
            position,
            step,
            level: level_index,
            scale,
            age,
            length,
            shape,
            peak,
            per_sample: 1.0 / f64::from(length.max(1)),
            rise: 0.5 / peak,
            fall: 0.5 / (1.0 - peak),
            amount,
            gain_left: level * pan_left * layout.left[copy],
            gain_right: level * pan_right * layout.right[copy],
        };
        #[allow(clippy::cast_possible_truncation)]
        let owned = copy as u8;
        *owner = owned;
        cloud.live += 1;
    }
}

/// The bounds a cloud's grains start within: the loop when they keep to it, else the region.
fn bounds(frame: &OscFrame<'_>, frames: f64) -> ((f64, f64), bool) {
    let share =
        |field: usize, fallback: f64| (frame.control_now(field, fallback) / 100.0).clamp(0.0, 1.0);
    let (start, end) = (share(s::START, 0.0), share(s::END, 100.0));
    let (lo, hi) = (start.min(end) * frames, start.max(end) * frames);
    let keep = frame.control_now(GRANULAR_AT + g::LOOP, 0.0) >= 0.5
        && choice(frame.control_now(s::LOOP_MODE, 0.0)) != 0;
    if keep {
        let span = hi - lo;
        let ls = share(s::LOOP_START, 0.0) * span + lo;
        let le = if frame.control_now(s::LOOP_LINK, 0.0) >= 0.5 {
            share(s::LOOP_END, 100.0) * span + ls
        } else {
            share(s::LOOP_END, 100.0) * span + lo
        }
        .clamp(lo, hi);
        if le - ls >= 2.0 {
            return ((ls, le), true);
        }
    }
    ((lo, hi.max(lo + 1.0)), false)
}

impl OscKind for GranularKind {
    fn prepare(&mut self, rate: f64, voices: usize) {
        self.rate = rate;
        self.clouds = vec![Cloud::default(); voices];
        self.grains = vec![Grain::default(); voices * MAX_GRAINS];
        self.copies = vec![0; voices * MAX_GRAINS];
        self.windows = Windows::get();
        self.sinc = Sinc::get();
    }

    fn reset(&mut self) {
        for cloud in &mut self.clouds {
            *cloud = Cloud::default();
        }
    }

    fn start(&mut self, voice: usize, start: &Start) {
        let Some(cloud) = self.clouds.get_mut(voice) else {
            return;
        };
        if !start.restart && cloud.live > 0 {
            cloud.note = start.note;
            return;
        }
        *cloud = Cloud {
            pending: true,
            note: start.note,
            random: Random::new(start.seed ^ 0x6A09_E667_F3BC_C908),
            ..Cloud::default()
        };
    }

    #[allow(clippy::too_many_lines)]
    fn render(&mut self, voice: usize, frame: &OscFrame<'_>, left: &mut [f64], right: &mut [f64]) {
        let Some(source) = self.source.clone() else {
            return;
        };
        let frames_out = left.len().min(right.len());
        if frames_out == 0 || voice >= self.clouds.len() {
            return;
        }
        let data = &source.data;
        #[allow(clippy::cast_precision_loss)]
        let frames = data.frames() as f64;
        if frames < 2.0 {
            return;
        }
        let ((from, to), inside) = bounds(frame, frames);
        let span = to - from;
        let source_rate = data.source_rate();
        let root_hz = 440.0 * ((source.root - 69.0) / 12.0).exp2();
        let period = source_rate / root_hz;
        let bpm = if frame.tempo_bpm.is_finite() && frame.tempo_bpm > 0.0 {
            frame.tempo_bpm
        } else {
            120.0
        };
        let sync = choice(frame.control_now(GRANULAR_AT + g::SYNC, 0.0));
        let synced = LFO_SYNC_BEATS
            .get(sync)
            .copied()
            .filter(|beats| sync > 0 && *beats > 0.0);
        let freeze = frame.control_now(GRANULAR_AT + g::FREEZE, 0.0) >= 0.5;
        let offset = frame.offset;
        let [w1, w2] = frame.warps;
        let warps = [w1, w2];
        let layout = frame.unison;

        // ⛔ The note's first sample: the cloud seeded, and — warm — already full.
        if self.clouds[voice].pending {
            self.clouds[voice].pending = false;
            let warm = frame.control_now(GRANULAR_AT + g::WARM_START, 1.0) >= 0.5;
            let size = frame.control_now(GRANULAR_AT + g::SIZE, 100.0) / 1_000.0 * frame.rate;
            let density = frame.control_now(GRANULAR_AT + g::DENSITY, 4.0).max(0.01);
            let interval = synced.map_or(size / density, |beats| beats * 60.0 / bpm * frame.rate);
            if warm && interval > 0.0 {
                let point = warp::fraction(frame.position.at(offset)) * span + from;
                let birth = Birth {
                    frame,
                    bounds: (from, to),
                    point,
                    base_step: frame.increment.at(offset) * source_rate / root_hz,
                    scan_step: if freeze {
                        0.0
                    } else {
                        frame.control_now(GRANULAR_AT + g::SCAN, 100.0) / 100.0 * source_rate
                            / frame.rate
                    },
                    period,
                    interval: interval.max(1.0),
                    at: offset,
                    time: 0.0,
                };
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let count = (size / interval).ceil().clamp(0.0, MAX_GRAINS as f64) as usize;
                for k in (1..count).rev() {
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        clippy::cast_precision_loss
                    )]
                    let age = (k as f64 * interval) as u32;
                    self.spawn(voice, &birth, age);
                }
            }
        }

        let coefficients = |copy: usize| {
            warps.map(|slot| {
                if slot.warp.stage() == Stage::Filter {
                    let amount = (slot.amount.at(offset) + layout.warp[copy]).clamp(0.0, 1.0);
                    warp::filter_coefficient(slot.warp, amount, frame.rate)
                } else {
                    0.0
                }
            })
        };
        let mut filter_coefficients = [[0.0; 2]; MAX_UNISON];
        for (copy, slot) in filter_coefficients
            .iter_mut()
            .enumerate()
            .take(layout.copies)
        {
            *slot = coefficients(copy);
        }
        let any_warp = warps
            .iter()
            .any(|slot| matches!(slot.warp.stage(), Stage::Amplitude | Stage::Filter));

        for i in 0..frames_out {
            let at = offset + i;
            // ── The read point ───────────────────────────────────────────────────────
            let point = warp::fraction(frame.position.at(at) + self.clouds[voice].scan / span)
                * span
                + from;
            let scan_step = if freeze {
                0.0
            } else {
                frame.control(GRANULAR_AT + g::SCAN, at, 100.0) / 100.0 * source_rate / frame.rate
            };
            {
                let cloud = &mut self.clouds[voice];
                cloud.scan = warp::fraction((cloud.scan + scan_step) / span) * span;
            }

            // ── Births ───────────────────────────────────────────────────────────────
            let size = frame.control(GRANULAR_AT + g::SIZE, at, 100.0) / 1_000.0 * frame.rate;
            let density = frame.control(GRANULAR_AT + g::DENSITY, at, 4.0).max(0.01);
            let interval = synced
                .map_or(size / density, |beats| beats * 60.0 / bpm * frame.rate)
                .max(1.0);
            self.clouds[voice].until -= 1.0;
            let mut born = 0;
            while self.clouds[voice].until <= 0.0 && born < BIRTHS_A_SAMPLE {
                let timing = frame.control(GRANULAR_AT + g::TIMING_SPRAY, at, 0.0) / 100.0;
                let jitter = self.clouds[voice].random.bipolar();
                self.clouds[voice].until += interval * (0.9 * timing * jitter + 1.0);
                let birth = Birth {
                    frame,
                    bounds: (from, to),
                    point,
                    base_step: frame.increment.at(at) * source_rate / root_hz,
                    scan_step,
                    period,
                    interval,
                    at,
                    #[allow(clippy::cast_precision_loss)]
                    time: self.clouds[voice].age as f64,
                };
                self.spawn(voice, &birth, 0);
                born += 1;
            }
            if self.clouds[voice].until <= 0.0 {
                self.clouds[voice].until = 1.0;
            }

            // ── The grains ───────────────────────────────────────────────────────────
            let base = voice * MAX_GRAINS;
            let mut sums = [[0.0_f64; 2]; MAX_UNISON];
            let mut index = 0;
            while index < self.clouds[voice].live {
                let slot = base + index;
                let grain = self.grains[slot];
                // ⚠ A grain born under more copies than sound now goes to the last of them.
                let copy =
                    usize::from(self.copies[slot]).min(layout.copies.clamp(1, MAX_UNISON) - 1);
                let w = grain.window(self.windows);
                let (l, r) = source.levels.read(
                    self.sinc,
                    grain.level,
                    grain.position * grain.scale,
                    Tier::Normal,
                );
                sums[copy][0] += f64::from(l) * w * grain.gain_left;
                sums[copy][1] += f64::from(r) * w * grain.gain_right;
                let moved = &mut self.grains[slot];
                moved.position += moved.step;
                if inside && (moved.position >= to || moved.position < from) {
                    moved.position = warp::fraction((moved.position - from) / span) * span + from;
                }
                moved.age += 1;
                if moved.age >= moved.length {
                    // ⚠ Swapped out: the live grains stay packed at the front.
                    let last = base + self.clouds[voice].live - 1;
                    self.grains.swap(slot, last);
                    self.copies.swap(slot, last);
                    self.clouds[voice].live -= 1;
                } else {
                    index += 1;
                }
            }

            // ── The warps, per copy, then out ────────────────────────────────────────
            let cloud = &mut self.clouds[voice];
            cloud.age += 1;
            for (copy, [mut y_left, mut y_right]) in
                sums.into_iter().enumerate().take(layout.copies.max(1))
            {
                if any_warp {
                    let spread = layout.warp[copy];
                    let theta = 0.0;
                    for slot in 0..2 {
                        let kind = warps[slot].warp;
                        let amount = (warps[slot].amount.at(at) + spread).clamp(0.0, 1.0);
                        let source_value = if !kind.takes_source() {
                            0.0
                        } else if frame.sources[slot].is_empty() {
                            cloud.last[copy]
                        } else {
                            frame.sources[slot].get(i).copied().unwrap_or(0.0)
                        };
                        match kind.stage() {
                            Stage::Amplitude => {
                                let curve = frame.curves[slot];
                                y_left = warp::amplitude_drawn(
                                    kind,
                                    y_left,
                                    theta,
                                    amount,
                                    source_value,
                                    curve,
                                );
                                y_right = warp::amplitude_drawn(
                                    kind,
                                    y_right,
                                    theta,
                                    amount,
                                    source_value,
                                    curve,
                                );
                            }
                            Stage::Filter => {
                                let [state_left, state_right] = &mut cloud.filters[copy][slot];
                                let c = filter_coefficients[copy][slot];
                                y_left = warp::filter(kind, y_left, c, state_left);
                                y_right = warp::filter(kind, y_right, c, state_right);
                            }
                            _ => {}
                        }
                    }
                }
                if !y_left.is_finite() {
                    y_left = 0.0;
                }
                if !y_right.is_finite() {
                    y_right = 0.0;
                }
                cloud.last[copy] = 0.5 * (y_left + y_right);
                left[i] += y_left;
                right[i] += y_right;
            }
        }
        drop(source);
    }

    fn is_silent(&self) -> bool {
        self.source.is_none()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_window_starts_and_ends_at_rest_and_peaks_near_one() {
        let windows = Windows::get();
        for shape in 0..SHAPES {
            let peak = (0..1_000)
                .map(|n| windows.at(shape, f64::from(n) / 1_000.0))
                .fold(0.0_f64, f64::max);
            assert!(peak > 0.95, "{shape} peaks at {peak}");
            assert!(windows.at(shape, 1.0) == 0.0);
            let ends = windows.at(shape, 0.0).min(windows.at(shape, 0.999));
            assert!(ends < 0.06, "{shape} ends at {ends}");
            assert!((0.15..0.9).contains(&windows.mean(shape)), "{shape}");
        }
        assert_eq!(g::WINDOWS.len(), SHAPES);
    }

    #[test]
    fn a_window_leans_and_thins_as_it_is_told() {
        let windows = Windows::get();
        // Leaned late, the Hann's peak is late; worn at nothing it is a plain gate.
        let late = (0..100)
            .map(|n| f64::from(n) / 100.0)
            .max_by(|a, b| {
                windowed(windows, 0, *a, 0.9, 1.0).total_cmp(&windowed(windows, 0, *b, 0.9, 1.0))
            })
            .unwrap_or(0.0);
        assert!((late - 0.9).abs() < 0.02, "{late}");
        assert!((windowed(windows, 0, 0.01, 0.5, 0.0) - 1.0).abs() < 1e-12);
    }
}
