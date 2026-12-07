//! The parametric EQ (owner instructions 153, 157 (5); roadmap TASK-397, PRD FR-172): eight bands
//! of cookbook biquads, the insert a strip's rack offers to shape a sound. Its card draws the curve
//! ([`response_db`]) over the live spectrum, with a handle per band.
//!
//! **The bands.** Eight, run in series, band 1 first, each off or one of [`EqKind`]:
//!
//! - a high-pass or low-pass at **12 dB/oct**: one cookbook section, its `q` the resonance at the
//!   corner (0.707 is flat, −3 dB there);
//! - a high-pass or low-pass at **24 dB/oct**: a fourth-order Butterworth, two sections at Q 0.5412
//!   and 1.3066 (`1 / (2 cos(π/8))` and `1 / (2 cos(3π/8))`), −3 dB at the corner. ⚠ The band's `q`
//!   scales neither: the slope stays maximally flat whatever the knob reads;
//! - a low or high shelf (`gain_db` reached far past the corner, half of it at the corner, `q` its
//!   slope), a bell (`gain_db` at `hz`, `q` its width) or a notch (`q` its width).
//!
//! Ranges: 16 Hz–20 kHz (held below Nyquist), ±24 dB, Q 0.1–18; the output ±24 dB. ⚠ From 16 Hz
//! since Wavelyne's TASK-411, when this became the core of `Wavelyne Channel Strip`, whose high-pass
//! reaches down there (Handscore's card stopped at 20).
//!
//! **Turned.** A band's frequency and Q glide in octaves and its gain in decibels, over the
//! mixer's 30 ms ([`Glide`]); while any of them moves, the band's coefficients are recomputed every
//! [`SEGMENT`] samples, counted across blocks (so any block lengths give the same bits). The output
//! glides sample by sample. A band switched on or off, or to another kind, changes at once, at the
//! block's edge, its filters starting from silence.
//!
//! **Bypass is exact.** A band off, or a bell or shelf at exactly 0 dB, is skipped (a gain glides
//! to exactly its target, so a band turned back to 0 dB lands there). With every band skipped and
//! the output at 0 dB, the output is the input bit for bit.
//!
//! **Latency:** none.

use crate::biquad::{Design, Shape, Stereo};
use crate::util::{db_to_gain, held, Glide};
use crate::Processor;

/// The bands on one EQ.
pub const BANDS: usize = 8;

/// While a band glides, its coefficients are recomputed every this many samples: the 30 ms glide
/// moves a gain by at most 3.6 % of its jump in that time at 44.1 kHz (0.43 dB of a 12 dB turn).
pub const SEGMENT: usize = 16;

/// The 24 dB/oct filters' two sections: a fourth-order Butterworth's pole pairs,
/// `1 / (2 cos(π/8))` and `1 / (2 cos(3π/8))`. Their product is `1/√2`: −3 dB at the corner.
const BUTTERWORTH_Q: [f32; 2] = [0.541_196_1, 1.306_563];

/// The layout's Q for its pass filters and shelves: flat, without overshoot.
const FLAT_Q: f32 = 0.707;

/// ⛔ **How far the output's trim reaches either side of 0 dB** — what [`EqSettings::clamped`]
/// holds it to. ⚠ Public so a host that asks for more (Wavelyne's `Wavelyne EQ`, whose Output
/// Trim and auto-gain together can pass it) applies the rest itself, outside, rather than having
/// it held here in silence (425.2).
pub const OUTPUT_RANGE_DB: f32 = 24.0;

/// What a band is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum EqKind {
    /// Cuts below `hz` at 12 dB/oct, `q` its resonance.
    HighPass12,
    /// Cuts below `hz` at 24 dB/oct (Butterworth; `q` unused).
    HighPass24,
    /// Lifts or cuts below `hz` by `gain_db`, `q` its slope.
    LowShelf,
    /// Lifts or cuts around `hz` by `gain_db`, `q` its width.
    #[default]
    Bell,
    /// Takes `hz` out, `q` its width.
    Notch,
    /// Lifts or cuts above `hz` by `gain_db`, `q` its slope.
    HighShelf,
    /// Cuts above `hz` at 12 dB/oct, `q` its resonance.
    LowPass12,
    /// Cuts above `hz` at 24 dB/oct (Butterworth; `q` unused).
    LowPass24,
}

impl EqKind {
    /// Whether `gain_db` is its own: a bell's or a shelf's.
    const fn has_gain(self) -> bool {
        matches!(self, Self::LowShelf | Self::Bell | Self::HighShelf)
    }
}

/// One band.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct EqBand {
    /// Whether it sounds.
    pub on: bool,
    /// What it is.
    pub kind: EqKind,
    /// The corner (pass filters, shelves) or the centre (bell, notch), 16 Hz–20 kHz.
    pub hz: f32,
    /// A bell's or a shelf's lift (or cut), ±24 dB; the other kinds ignore it.
    pub gain_db: f32,
    /// The width (bell, notch), the resonance at the corner (12 dB/oct pass filters) or the slope
    /// (shelves), 0.1–18; the 24 dB/oct pass filters ignore it.
    pub q: f32,
}

/// The card's starting layout, every band off: a high-pass at 80 Hz, a low shelf at 120 Hz, bells
/// at 300 Hz, 1 kHz, 3 kHz and 6 kHz, a high shelf at 10 kHz and a low-pass at 18 kHz.
const LAYOUT: [EqBand; BANDS] = [
    EqBand::off(EqKind::HighPass12, 80.0, FLAT_Q),
    EqBand::off(EqKind::LowShelf, 120.0, FLAT_Q),
    EqBand::off(EqKind::Bell, 300.0, 1.0),
    EqBand::off(EqKind::Bell, 1_000.0, 1.0),
    EqBand::off(EqKind::Bell, 3_000.0, 1.0),
    EqBand::off(EqKind::Bell, 6_000.0, 1.0),
    EqBand::off(EqKind::HighShelf, 10_000.0, FLAT_Q),
    EqBand::off(EqKind::LowPass12, 18_000.0, FLAT_Q),
];

impl Default for EqBand {
    /// A flat bell at 1 kHz, off (the layout's fourth band).
    fn default() -> Self {
        LAYOUT[3]
    }
}

impl EqBand {
    const fn off(kind: EqKind, hz: f32, q: f32) -> Self {
        Self {
            on: false,
            kind,
            hz,
            gain_db: 0.0,
            q,
        }
    }

    /// Every field held to its range; one not a finite number takes `fallback`'s.
    fn held_to(self, fallback: &Self) -> Self {
        Self {
            hz: held(self.hz, 16.0, 20_000.0, fallback.hz),
            gain_db: held(self.gain_db, -24.0, 24.0, fallback.gain_db),
            q: held(self.q, 0.1, 18.0, fallback.q),
            ..self
        }
    }

    /// Whether it changes the sound as set.
    fn sounds(&self) -> bool {
        sounds(self.on, self.kind, self.gain_db)
    }
}

/// Whether a band changes the sound: on, and not a bell or shelf at exactly 0 dB.
fn sounds(on: bool, kind: EqKind, gain_db: f32) -> bool {
    on && !(kind.has_gain() && gain_db == 0.0)
}

/// The EQ's eight bands and its output.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct EqSettings {
    /// Run in this order (low to high as laid out, though each may sit anywhere).
    pub bands: [EqBand; BANDS],
    /// The output's trim, ±24 dB.
    pub output_db: f32,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            bands: LAYOUT,
            output_db: 0.0,
        }
    }
}

impl EqSettings {
    /// Every field held to its range; one not a finite number takes its default (a band's, its
    /// place in the layout's).
    pub fn clamped(self) -> Self {
        let mut bands = self.bands;
        for (band, fallback) in bands.iter_mut().zip(&LAYOUT) {
            *band = band.held_to(fallback);
        }
        Self {
            bands,
            output_db: held(self.output_db, -OUTPUT_RANGE_DB, OUTPUT_RANGE_DB, 0.0),
        }
    }
}

/// The EQ's response at `hz`, in dB at `sample_rate`: the curve its card draws, summed from the
/// very sections the processor runs (every band that sounds) and the output. One reading of a
/// [`Response`].
pub fn response_db(settings: &EqSettings, hz: f32, sample_rate: f32) -> f32 {
    Response::new(settings, sample_rate).db_at(hz)
}

/// ⛔ **The EQ's curve, its sections designed once** — Wavelyne's addition (its 425.1), for a
/// reader that asks it at many frequencies: `Wavelyne EQ`'s auto-gain reads 31 a block on the
/// audio thread, and a [`response_db`] each designed every band again. ⚠ Read at one frequency it
/// is [`response_db`] to the bit: the same sections, summed in the same order from the output's
/// trim. Nothing allocated.
#[derive(Clone, Copy, Debug)]
pub struct Response {
    /// The output's trim, dB, held to its range.
    output_db: f32,
    /// Each band's sections; none for a band that does not sound.
    bands: [Sections; BANDS],
    /// The rate they were designed at.
    sample_rate: f32,
}

impl Response {
    /// The curve of `settings` (held to their ranges, as the processor holds them) at
    /// `sample_rate`.
    pub fn new(settings: &EqSettings, sample_rate: f32) -> Self {
        let settings = settings.clamped();
        Self {
            output_db: settings.output_db,
            bands: settings.bands.map(|band| {
                if band.sounds() {
                    Sections::new(band.kind, band.hz, band.gain_db, band.q, sample_rate)
                } else {
                    Sections::NONE
                }
            }),
            sample_rate,
        }
    }

    /// The curve at `hz`, in dB.
    pub fn db_at(&self, hz: f32) -> f32 {
        let mut db = self.output_db;
        for design in self.bands.iter().flat_map(Sections::as_slice) {
            db += design.magnitude_db(hz, self.sample_rate);
        }
        db
    }
}

/// A band's one or two cookbook sections.
#[derive(Clone, Copy, Debug)]
struct Sections {
    designs: [Design; 2],
    count: usize,
}

impl Sections {
    /// None: a band that does not sound.
    const NONE: Self = Self {
        designs: [Design::IDENTITY; 2],
        count: 0,
    };

    fn new(kind: EqKind, hz: f32, gain_db: f32, q: f32, rate: f32) -> Self {
        let one = |shape: Shape, q: f32, gain_db: f32| Design::new(shape, hz, q, gain_db, rate);
        let butterworth = |shape: Shape| {
            [
                one(shape, BUTTERWORTH_Q[0], 0.0),
                one(shape, BUTTERWORTH_Q[1], 0.0),
            ]
        };
        let single = |design: Design| Self {
            designs: [design, Design::IDENTITY],
            count: 1,
        };
        match kind {
            EqKind::HighPass12 => single(one(Shape::HighPass, q, 0.0)),
            EqKind::LowPass12 => single(one(Shape::LowPass, q, 0.0)),
            EqKind::LowShelf => single(one(Shape::LowShelf, q, gain_db)),
            EqKind::Bell => single(one(Shape::Peak, q, gain_db)),
            EqKind::Notch => single(one(Shape::Notch, q, 0.0)),
            EqKind::HighShelf => single(one(Shape::HighShelf, q, gain_db)),
            EqKind::HighPass24 => Self {
                designs: butterworth(Shape::HighPass),
                count: 2,
            },
            EqKind::LowPass24 => Self {
                designs: butterworth(Shape::LowPass),
                count: 2,
            },
        }
    }

    fn as_slice(&self) -> &[Design] {
        &self.designs[..self.count]
    }
}

/// One band as it runs.
#[derive(Clone, Copy, Debug)]
struct Band {
    /// As last set: its exact values once the glides land.
    set: EqBand,
    /// `log2` of the frequency and of the Q (they glide in octaves), and the gain in dB.
    octave: Glide,
    log_q: Glide,
    gain_db: Glide,
    sections: [Stereo; 2],
    count: usize,
    /// Whether it runs in the current segment; a band starting again starts from silence.
    running: bool,
}

impl Band {
    fn new(set: EqBand, rate: f32) -> Self {
        let mut band = Self {
            set,
            octave: Glide::new(set.hz.log2(), rate),
            log_q: Glide::new(set.q.log2(), rate),
            gain_db: Glide::new(set.gain_db, rate),
            sections: [Stereo::default(); 2],
            count: 1,
            running: false,
        };
        band.jump(rate);
        band
    }

    /// The frequency, gain and Q it runs at now: the glides' while they move, exactly the set
    /// values once they land.
    fn now(&self) -> (f32, f32, f32) {
        let hz = if self.octave.moving() {
            self.octave.value().exp2()
        } else {
            self.set.hz
        };
        let q = if self.log_q.moving() {
            self.log_q.value().exp2()
        } else {
            self.set.q
        };
        (hz, self.gain_db.value(), q)
    }

    fn redesign(&mut self, rate: f32) {
        let (hz, gain_db, q) = self.now();
        let sections = Sections::new(self.set.kind, hz, gain_db, q, rate);
        self.count = sections.count;
        for (stereo, design) in self.sections.iter_mut().zip(sections.designs) {
            stereo.design = design;
        }
    }

    /// Set to `new`: a band that stays on and of its kind glides there; any other change is taken
    /// at once.
    fn set(&mut self, new: EqBand, rate: f32) {
        let old = std::mem::replace(&mut self.set, new);
        if new.on && old.on && new.kind == old.kind {
            self.octave.set(new.hz.log2());
            self.log_q.set(new.q.log2());
            self.gain_db.set(new.gain_db);
        } else if new != old {
            self.jump(rate);
        }
    }

    /// Straight to the set values, the filters cleared.
    fn jump(&mut self, rate: f32) {
        self.octave.jump(self.set.hz.log2());
        self.log_q.jump(self.set.q.log2());
        self.gain_db.jump(self.set.gain_db);
        for stereo in &mut self.sections {
            stereo.reset();
        }
        self.redesign(rate);
        self.running = self.set.sounds();
    }

    fn set_sample_rate(&mut self, rate: f32) {
        self.octave.set_sample_rate(rate);
        self.log_q.set_sample_rate(rate);
        self.gain_db.set_sample_rate(rate);
        self.jump(rate);
    }

    /// A segment begins: the glides moved on by [`SEGMENT`] samples, the coefficients recomputed
    /// if they moved, and whether it runs decided.
    fn update(&mut self, rate: f32) {
        let moved = self.octave.advance(SEGMENT)
            | self.log_q.advance(SEGMENT)
            | self.gain_db.advance(SEGMENT);
        if moved {
            self.redesign(rate);
        }
        let running = sounds(self.set.on, self.set.kind, self.gain_db.value());
        if running && !self.running {
            for stereo in &mut self.sections {
                stereo.reset();
            }
        }
        self.running = running;
    }

    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.running {
            return;
        }
        for section in &mut self.sections[..self.count] {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                (*l, *r) = section.run(*l, *r);
            }
        }
    }
}

/// The parametric EQ on a strip's rack.
#[derive(Clone, Debug)]
pub struct Equalizer {
    rate: f32,
    bands: [Band; BANDS],
    /// The output's trim, as a multiplier.
    output: Glide,
    /// Samples left before the next segment begins (0: the next sample begins one).
    until_segment: usize,
}

impl Equalizer {
    /// At `sample_rate`, every band off. Nothing is buffered, so `max_block` is unused.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        Self {
            rate: sample_rate,
            bands: LAYOUT.map(|band| Band::new(band, sample_rate)),
            output: Glide::new(1.0, sample_rate),
            until_segment: 0,
        }
    }

    /// The card's settings, clamped: values glide, a band switched or changed in kind at once.
    pub fn set(&mut self, settings: &EqSettings) {
        let settings = settings.clamped();
        for (band, &new) in self.bands.iter_mut().zip(&settings.bands) {
            band.set(new, self.rate);
        }
        self.output.set(db_to_gain(settings.output_db));
    }

    fn trim(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.output.moving() && self.output.value() == 1.0 {
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let gain = self.output.next();
            *l *= gain;
            *r *= gain;
        }
    }
}

impl Processor for Equalizer {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.rate = sample_rate;
        for band in &mut self.bands {
            band.set_sample_rate(sample_rate);
        }
        self.output.set_sample_rate(sample_rate);
        self.until_segment = 0;
    }

    fn reset(&mut self) {
        for band in &mut self.bands {
            band.jump(self.rate);
        }
        self.output.jump(self.output.target());
        self.until_segment = 0;
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let mut at = 0;
        while at < len {
            if self.until_segment == 0 {
                for band in &mut self.bands {
                    band.update(self.rate);
                }
                self.until_segment = SEGMENT;
            }
            let end = at + self.until_segment.min(len - at);
            let (l, r) = (&mut left[at..end], &mut right[at..end]);
            for band in &mut self.bands {
                band.run(l, r);
            }
            self.trim(l, r);
            self.until_segment -= end - at;
            at = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::PI;

    const RATE: f32 = 48_000.0;

    fn band(kind: EqKind, hz: f32, gain_db: f32, q: f32) -> EqBand {
        EqBand {
            on: true,
            kind,
            hz,
            gain_db,
            q,
        }
    }

    fn only(band: EqBand) -> EqSettings {
        let mut settings = EqSettings::default();
        settings.bands[0] = band;
        settings
    }

    /// `|a s² + b s + c|²` at `s = jw`.
    fn quad(a: f64, b: f64, c: f64, w: f64) -> f64 {
        (c - a * w * w).powi(2) + (b * w).powi(2)
    }

    /// The cookbook's analog prototype of a band at `f0`, in dB at `hz`, through the bilinear
    /// transform's warp (`w = tan(π hz / rate) / tan(π f0 / rate)`): exactly what the digital
    /// band reads. The 24 dB/oct bands are the fourth-order Butterworth's `1 / (1 + w⁸)`.
    fn cookbook_db(kind: EqKind, hz: f32, f0: f32, gain_db: f32, q: f32) -> f64 {
        let rate = f64::from(RATE);
        let w = (PI * f64::from(hz) / rate).tan() / (PI * f64::from(f0) / rate).tan();
        let q = f64::from(q);
        let a = 10f64.powf(f64::from(gain_db) / 40.0);
        let slope = a.sqrt() / q;
        let (num, den) = match kind {
            EqKind::HighPass12 => (quad(1.0, 0.0, 0.0, w), quad(1.0, 1.0 / q, 1.0, w)),
            EqKind::LowPass12 => (1.0, quad(1.0, 1.0 / q, 1.0, w)),
            EqKind::Notch => (quad(1.0, 0.0, 1.0, w), quad(1.0, 1.0 / q, 1.0, w)),
            EqKind::Bell => (quad(1.0, a / q, 1.0, w), quad(1.0, 1.0 / (a * q), 1.0, w)),
            EqKind::LowShelf => (a * a * quad(1.0, slope, a, w), quad(a, slope, 1.0, w)),
            EqKind::HighShelf => (a * a * quad(a, slope, 1.0, w), quad(1.0, slope, a, w)),
            EqKind::HighPass24 => (w.powi(8), 1.0 + w.powi(8)),
            EqKind::LowPass24 => (1.0, 1.0 + w.powi(8)),
        };
        10.0 * (num / den).log10()
    }

    fn response(band: EqBand, hz: f32) -> f32 {
        response_db(&only(band), hz, RATE)
    }

    #[test]
    fn every_kind_reads_the_cookbook_at_its_corner_and_around_it() {
        let bands = [
            band(EqKind::HighPass12, 1_000.0, 0.0, 0.707),
            band(EqKind::HighPass24, 1_000.0, 0.0, 0.707),
            band(EqKind::LowShelf, 1_000.0, 9.0, 0.707),
            band(EqKind::Bell, 1_000.0, 6.0, 2.0),
            band(EqKind::Notch, 1_000.0, 0.0, 2.0),
            band(EqKind::HighShelf, 1_000.0, -9.0, 0.707),
            band(EqKind::LowPass12, 1_000.0, 0.0, 0.707),
            band(EqKind::LowPass24, 1_000.0, 0.0, 0.707),
        ];
        for b in bands {
            for hz in [250.0, 500.0, 707.0, 1_000.0, 1_414.0, 2_000.0, 4_000.0] {
                if b.kind == EqKind::Notch && hz == 1_000.0 {
                    continue; // −∞ in theory: checked below
                }
                let expected = cookbook_db(b.kind, hz, b.hz, b.gain_db, b.q);
                let drawn = f64::from(response(b, hz));
                assert!(
                    (drawn - expected).abs() < 0.05,
                    "{:?} at {hz} Hz: {drawn} dB, the cookbook {expected} dB",
                    b.kind
                );
            }
        }
    }

    #[test]
    fn the_corners_and_centres_read_their_textbook_values() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.05;
        // −3.0103 dB: a fourth-order Butterworth at its corner.
        let root_half_db = 20.0 * std::f32::consts::FRAC_1_SQRT_2.log10();
        // 12 dB/oct: |H| = Q at the corner (−3.0116 dB at 0.707, +12.04 dB at 4).
        let q_db = 20.0 * 0.707f32.log10();
        assert!(near(
            response(band(EqKind::HighPass12, 1_000.0, 0.0, 0.707), 1_000.0),
            q_db
        ));
        assert!(near(
            response(band(EqKind::LowPass12, 1_000.0, 0.0, 0.707), 1_000.0),
            q_db
        ));
        let resonant = 20.0 * 4.0f32.log10();
        assert!(near(
            response(band(EqKind::LowPass12, 1_000.0, 0.0, 4.0), 1_000.0),
            resonant
        ));
        // 24 dB/oct: the two sections' Qs multiply to 1/√2 — −3.01 dB at the corner, and the
        // Butterworth's 1 / (1 + w⁸) an octave out: −24.1 dB below (w 0.4995 after the warp),
        // −24.2 dB above (w 2.009).
        let hp24 = band(EqKind::HighPass24, 1_000.0, 0.0, 0.707);
        let lp24 = band(EqKind::LowPass24, 1_000.0, 0.0, 0.707);
        assert!(near(response(hp24, 1_000.0), root_half_db));
        assert!(near(response(lp24, 1_000.0), root_half_db));
        assert!((-24.5..-23.7).contains(&response(hp24, 500.0)));
        assert!((-24.6..-23.8).contains(&response(lp24, 2_000.0)));
        // …and the band's Q shapes neither section.
        for hz in [300.0, 1_000.0, 3_000.0] {
            let wide = band(EqKind::HighPass24, 1_000.0, 0.0, 9.0);
            assert_eq!(response(hp24, hz), response(wide, hz));
        }
        // A bell reads its gain at its centre; a shelf half its gain at its corner.
        assert!(near(
            response(band(EqKind::Bell, 1_000.0, 6.0, 1.0), 1_000.0),
            6.0
        ));
        assert!(near(
            response(band(EqKind::Bell, 2_500.0, -18.0, 8.0), 2_500.0),
            -18.0
        ));
        assert!(near(
            response(band(EqKind::LowShelf, 200.0, 9.0, 0.707), 200.0),
            4.5
        ));
        assert!(near(
            response(band(EqKind::HighShelf, 4_000.0, -12.0, 0.707), 4_000.0),
            -6.0
        ));
        // A notch takes its centre out.
        assert!(response(band(EqKind::Notch, 1_000.0, 0.0, 2.0), 1_000.0) < -80.0);
        // The output adds its trim; a band off adds nothing.
        let mut settings = only(band(EqKind::Bell, 1_000.0, 6.0, 1.0));
        settings.output_db = -4.0;
        assert!(near(response_db(&settings, 1_000.0, RATE), 2.0));
        settings.bands[0].on = false;
        assert_eq!(response_db(&settings, 1_000.0, RATE), -4.0);
    }

    fn noise(len: usize, seed: u64) -> Vec<f32> {
        let mut rng = Rng::new(seed);
        (0..len).map(|_| 0.5 * rng.next_bipolar()).collect()
    }

    /// `input` through `eq` in blocks of 512; the two channels out.
    fn run(eq: &mut Equalizer, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        for (cl, cr) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
            eq.process(cl, cr);
        }
        (l, r)
    }

    fn bits(x: &[f32]) -> Vec<u32> {
        x.iter().map(|x| x.to_bits()).collect()
    }

    fn assert_bit_exact(eq: &mut Equalizer, seed: u64) {
        let (left, right) = (noise(9_600, seed), noise(9_600, seed + 1));
        let (l, r) = run(eq, &left, &right);
        assert_eq!(bits(&l), bits(&left));
        assert_eq!(bits(&r), bits(&right));
    }

    #[test]
    fn bands_off_or_flat_pass_the_input_bit_for_bit() {
        // Every band off.
        let mut eq = Equalizer::new(RATE, 512);
        assert_bit_exact(&mut eq, 1);
        // Bells and shelves on at exactly 0 dB.
        let mut settings = EqSettings::default();
        for band in &mut settings.bands[1..7] {
            band.on = true;
        }
        eq.set(&settings);
        assert_bit_exact(&mut eq, 3);
        // A bell and the output turned away and back: each lands exactly on 0 dB.
        settings.bands[3].gain_db = 6.0;
        settings.output_db = -6.0;
        eq.set(&settings);
        run(&mut eq, &noise(24_000, 5), &noise(24_000, 6));
        settings.bands[3].gain_db = 0.0;
        settings.output_db = 0.0;
        eq.set(&settings);
        run(&mut eq, &noise(48_000, 7), &noise(48_000, 8));
        assert_bit_exact(&mut eq, 9);
    }

    /// A sine's steady amplitude through `eq`, over the last 100 of its cycles in 1.5 s.
    fn amplitude_through(eq: &mut Equalizer, hz: f64, rate: f32) -> f64 {
        let rate64 = f64::from(rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (len, window) = (
            (rate64 * 1.5) as usize,
            (rate64 / hz * 100.0).round() as usize,
        );
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let input: Vec<f32> = (0..len)
            .map(|i| (0.5 * (2.0 * PI * hz * i as f64 / rate64).sin()) as f32)
            .collect();
        let (l, _) = run(eq, &input, &input);
        assert!(l.iter().all(|x| x.is_finite() && x.abs() < 4.0));
        let tail = &l[len - window..];
        #[allow(clippy::cast_precision_loss)]
        let mean_square =
            tail.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / tail.len() as f64;
        (2.0 * mean_square).sqrt() / 0.5
    }

    #[test]
    fn a_20_hz_steep_high_pass_stays_stable_at_high_and_low_rates() {
        for rate in [44_100.0, 192_000.0] {
            let mut eq = Equalizer::new(rate, 512);
            eq.set(&only(band(EqKind::HighPass24, 20.0, 0.0, 0.707)));
            let db = 20.0 * amplitude_through(&mut eq, 1_000.0, rate).log10();
            assert!(db.abs() < 0.01, "{rate} Hz: 1 kHz at {db} dB");
        }
    }

    #[test]
    fn the_curve_drawn_is_the_eq_heard() {
        let mut settings = EqSettings::default();
        settings.bands[0] = band(EqKind::HighPass24, 100.0, 0.0, 0.707);
        settings.bands[3] = band(EqKind::Bell, 1_000.0, 6.0, 1.4);
        settings.bands[6] = band(EqKind::HighShelf, 8_000.0, -4.0, 0.707);
        settings.output_db = -3.0;
        for hz in [300.0f32, 1_000.0, 12_000.0] {
            let mut eq = Equalizer::new(RATE, 512);
            eq.set(&settings);
            let heard = 20.0 * amplitude_through(&mut eq, f64::from(hz), RATE).log10();
            let drawn = f64::from(response_db(&settings, hz, RATE));
            assert!(
                (heard - drawn).abs() < 0.05,
                "{hz} Hz: heard {heard}, drawn {drawn}"
            );
        }
    }

    #[test]
    fn a_gain_swept_to_12_db_steps_under_half_a_db_per_segment() {
        let mut eq = Equalizer::new(RATE, 512);
        let mut settings = only(band(EqKind::Bell, 1_000.0, 0.0, 1.0));
        eq.set(&settings);
        settings.bands[0].gain_db = 12.0;
        eq.set(&settings);
        let (mut l, mut r) = ([0.0f32; SEGMENT], [0.0f32; SEGMENT]);
        let centre = |eq: &Equalizer| eq.bands[0].sections[0].design.magnitude_db(1_000.0, RATE);
        eq.process(&mut l, &mut r);
        let mut last = centre(&eq);
        assert!(last > 0.1 && last < 0.5, "it moved at once, by {last} dB");
        for _ in 1..(24_000 / SEGMENT) {
            eq.process(&mut l, &mut r);
            let now = centre(&eq);
            assert!((now - last).abs() < 0.5, "{last} dB to {now} dB");
            last = now;
        }
        assert!(!eq.bands[0].gain_db.moving(), "it landed");
        assert_eq!(
            eq.bands[0].sections[0].design,
            Design::new(Shape::Peak, 1_000.0, 1.0, 12.0, RATE)
        );
    }

    #[test]
    fn any_block_lengths_give_the_same_bits_while_bands_move() {
        let mut settings = EqSettings::default();
        settings.bands[0] = band(EqKind::HighPass12, 60.0, 0.0, 0.707);
        settings.bands[3] = band(EqKind::Bell, 900.0, 4.0, 2.0);
        let (left, right) = (noise(6_000, 11), noise(6_000, 12));
        let moved = |sizes: &[usize]| {
            let mut eq = Equalizer::new(RATE, 512);
            eq.set(&settings);
            let mut turned = settings;
            turned.bands[0].hz = 240.0;
            turned.bands[3].gain_db = -9.0;
            turned.bands[3].q = 0.5;
            turned.output_db = 3.0;
            eq.set(&turned);
            let (mut l, mut r) = (left.clone(), right.clone());
            let (mut at, mut i) = (0, 0);
            while at < l.len() {
                let end = (at + sizes[i % sizes.len()]).min(l.len());
                eq.process(&mut l[at..end], &mut r[at..end]);
                at = end;
                i += 1;
            }
            (l, r)
        };
        let whole = moved(&[6_000]);
        assert_eq!(whole, moved(&[1, 7, 0, 100, 333]));
        assert_eq!(whole, moved(&[SEGMENT, 3 * SEGMENT + 1]));
        // Mismatched lengths take the shorter, and nothing at all is fine.
        let mut eq = Equalizer::new(RATE, 512);
        eq.process(&mut [], &mut []);
        eq.process(&mut [0.5; 3], &mut [0.5; 2]);
    }

    #[test]
    fn clamped_holds_every_field_to_its_range() {
        let mut settings = EqSettings::default();
        settings.bands[0] = EqBand {
            on: true,
            kind: EqKind::Notch,
            hz: f32::NAN,
            gain_db: 100.0,
            q: 0.0,
        };
        settings.bands[5].hz = 5.0;
        settings.bands[6].hz = 1e6;
        settings.bands[6].q = f32::INFINITY;
        settings.bands[7].gain_db = f32::NEG_INFINITY;
        settings.bands[7].q = 50.0;
        settings.output_db = f32::NAN;
        let held = settings.clamped();
        assert_eq!(held.bands[0].hz, 80.0); // the layout's first band
        assert_eq!(held.bands[0].gain_db, 24.0);
        assert_eq!(held.bands[0].q, 0.1);
        assert_eq!(held.bands[0].kind, EqKind::Notch);
        assert!(held.bands[0].on);
        // ⚠ 16 Hz since TASK-411: `Wavelyne Channel Strip`'s high-pass reaches it.
        assert_eq!(held.bands[5].hz, 16.0);
        assert_eq!(held.bands[6].hz, 20_000.0);
        assert_eq!(held.bands[6].q, 0.707);
        assert_eq!(held.bands[7].gain_db, 0.0);
        assert_eq!(held.bands[7].q, 18.0);
        assert_eq!(held.output_db, 0.0);
        let quiet = EqSettings {
            output_db: -40.0,
            ..EqSettings::default()
        };
        assert_eq!(quiet.clamped().output_db, -24.0);
        assert_eq!(EqSettings::default().clamped(), EqSettings::default());
    }
}
