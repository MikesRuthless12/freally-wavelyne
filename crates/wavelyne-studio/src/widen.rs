//! ⛔⛔ **THE MONO-SAFE WIDENER** — Wavelyne's TASK-608 and TASK-609 (PRD FR-196;
//! `build-prompts-guide.md` § F-41), the core of `Wavelyne Width`, written here so `Wavelyne
//! Utility` can take it too (TASK-600 (c): one width algorithm, the better kept; M12's TASK-633).
//!
//! ## ⛔ Why the mono sum cannot move
//!
//! The mid `m = (l + r) / 2` is split into three bands; each band's mid is **decorrelated** (a
//! delay and two all-passes, [`Decorrelator`]) and that copy `d` is **added to one side and
//! taken from the other**: `l' = l + d`, `r' = r − d`. So `l' + r' = l + r` at every width, every
//! Strength, every crossover — the only error is the last bit of two additions, under −300 dB.
//! What a mono speaker plays is the input's own. This is the oldest structure there is for it
//! (the 1954 and 1958 pseudo-stereo designs); its patents are long expired (TASK-600's
//! check). The original side is never touched: Width adds, it does not scale.
//!
//! ## How wide is wide
//!
//! A band's width `w` (0 … 2, the face's 0–200 %) makes `d = w/2 · D(m_band)`. On a mono source,
//! whose side is nothing, the output's correlation is `(1 − w²/4) / (1 + w²/4)`: **0.6 at 100 %,
//! 0 at 200 %** — the widest is two channels that share nothing, never one upside down
//! (`the_correlation_at_each_width_is_written_down`).
//!
//! ## Strength
//!
//! How far in time the decorrelation reaches: every delay of the decorrelator is Strength times
//! its base, longer in the low band (a bass's period is long) and shorter in the high. ⚠ On a low
//! band a long delay leaves part of the copy correlated with the mid, which leans the image left
//! or right — the reason 3–6 suits most material and under 6 suits a bass.
//!
//! ## The floor — the pair's link (TASK-610)
//!
//! Linked to `Wavelyne Sub`, the low crossover IS the shared crossover and **nothing is widened
//! below it**: the low band's width is held at 0, and the summed copy passes a fourth-order
//! high-pass at the crossover, so what the mid band's own crossover lets through below it is gone
//! too — 48 dB down an octave under, and the sub's band stays mono
//! (`under_the_floor_the_correlation_stays_one`).
//!
//! ## Monitoring, solo, level
//!
//! `Stereo`; `Side`, only what was added (`(d, −d)` — it nulls against out − in); `Mid`, the mono
//! sum on both sides, proof it never moved. A soloed band plays that band alone (mid, side and
//! its added width) — a filter, so the mono rule is the band's, not the input's. *Level match*
//! holds the output's power to the input's over about half a second (⚠ a gain on both sides, so
//! the mono sum is then the input's times that one gain). *Output* is the last gain.
//!
//! ⛔ `new` allocates (the decorrelators' lines); `process` is arithmetic on what `new` made and
//! never allocates, locks or blocks. Deterministic: no clock, no randomness.
//!
//! ## Two flavours of the one copy — `Wavelyne Utility`'s Spread (M12's TASK-633)
//!
//! [`Flavour::Smooth`] is the copy above (a pre-delay and two all-passes) and the only one
//! `Wavelyne Width` uses. [`Flavour::Comb`] is the same copy with the all-passes left out: the
//! mid only delayed, so each channel on its own is a comb (`m ± g·m(t − τ)`) — the phasier,
//! more coloured spread. ⛔ **The structure is the same** (`l + d`, `r − d`), so the mono sum is
//! the input's own in both, and a switch between them crossfades over the widths' glide.

/// ⛔ **Which copy is added and taken away** — see the module note. `Smooth` is the default and
/// what `Wavelyne Width` runs; `Wavelyne Utility`'s Spread picks either.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flavour {
    /// The pre-delay and two all-passes: unity gain at every frequency, the smoothest copy.
    #[default]
    Smooth,
    /// The pre-delay alone: each channel a comb, phasier and more coloured.
    Comb,
}

use crate::lowend::{flush, Svf};
use crate::util::Glide;

/// The three bands.
pub const BANDS: usize = 3;
/// The low crossover's range and default, Hz.
///
/// ⛔⛔ **Never above 150 Hz, and the high one never under 6 kHz** (the owner, 2026-12-05: *"anything
/// to do with something someone patented i do not want in any of my apps"*). A live patent
/// (US 8,391,498 B2) claims widening by decorrelating only above a split between 300 Hz and
/// 3 kHz while the frequencies under it are left alone — which this widener's own default was
/// (nothing widened under 400 Hz). So a band left unwidened under a widened one now ends at
/// most at 150 Hz or at least at 6 kHz, each a full octave clear of that range; the pair's
/// floor (the shared crossover with `Wavelyne Sub`) is held the same. `docs/legal-review.md`,
/// *Patents*.
pub const LOW_CROSS: (f64, f64, f64) = (40.0, 150.0, 120.0);
/// The high crossover's range and default, Hz — see [`LOW_CROSS`].
pub const HIGH_CROSS: (f64, f64, f64) = (6_000.0, 16_000.0, 8_000.0);
/// Strength's range and default.
pub const STRENGTH: (f64, f64, f64) = (1.0, 10.0, 4.0);
/// The high crossover is at least this far over the low one.
const CROSS_GAP: f64 = 1.5;
/// Butterworth's Q, the half of a Linkwitz–Riley crossover.
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
/// Each band's decorrelator delays at Strength 1, in milliseconds: the pre-delay and two
/// all-passes. ⚠ Prime-ish ratios, so no two line up into a comb of their own.
const BASE_MS: [f64; 3] = [0.43, 0.29, 0.17];
/// How much longer (or shorter) each band's delays are than [`BASE_MS`].
const BAND_SCALE: [f64; BANDS] = [2.0, 1.0, 0.6];
/// The all-passes' gain.
const ALLPASS_GAIN: f64 = 0.5;
/// The longest delay any line holds, in milliseconds: the low band's pre-delay at the strongest
/// Strength, and 2 ms to spare.
const LONGEST_MS: f64 = STRENGTH.1 * BAND_SCALE[0] * BASE_MS[0] + 2.0;
/// Level match's averaging time, seconds.
const MATCH_S: f64 = 0.5;
/// Level match never moves the output further than this, dB.
const MATCH_LIMIT_DB: f64 = 12.0;
/// The correlation meter's time, seconds.
const METER_S: f64 = 0.3;
/// Controls are re-read and filters retuned once every this many samples.
const CONTROL_EVERY: usize = 32;

/// What the widener plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Monitor {
    /// The widened stereo.
    #[default]
    Stereo,
    /// Only what was added: `(d, −d)`.
    Side,
    /// The mono sum on both sides.
    Mid,
}

/// ⛔ **The widener's controls.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidenSettings {
    /// Each band's width, 0 … 2 (0–200 %), low to high.
    pub widths: [f64; BANDS],
    /// How far in time the decorrelation reaches, [`STRENGTH`].
    pub strength: f64,
    /// The low crossover, Hz.
    pub low_cross: f64,
    /// The high crossover, Hz.
    pub high_cross: f64,
    /// Which bands are soloed.
    pub solo: [bool; BANDS],
    /// What it plays.
    pub monitor: Monitor,
    /// Whether the output's level is matched to the input's.
    pub level_match: bool,
    /// The last gain, dB.
    pub output_db: f64,
    /// ⛔ The pair's link: when set, the low crossover and the floor nothing is widened under.
    pub floor_hz: Option<f64>,
}

impl Default for WidenSettings {
    fn default() -> Self {
        Self {
            widths: [0.0, 1.0, 1.0],
            strength: STRENGTH.2,
            low_cross: LOW_CROSS.2,
            high_cross: HIGH_CROSS.2,
            solo: [false; BANDS],
            monitor: Monitor::Stereo,
            level_match: false,
            output_db: 0.0,
            floor_hz: None,
        }
    }
}

/// `x` held to `lo … hi`; not a finite number is `fallback`.
fn held(x: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if x.is_finite() {
        x.clamp(lo, hi)
    } else {
        fallback
    }
}

impl WidenSettings {
    /// ⛔ Every field held to its range: the crossovers in order and [`CROSS_GAP`] apart, the
    /// floor as the low crossover with the low band's width at nothing.
    #[must_use]
    pub fn clamped(self) -> Self {
        let d = Self::default();
        let floor = self
            .floor_hz
            .filter(|hz| hz.is_finite())
            .map(|hz| hz.clamp(LOW_CROSS.0, LOW_CROSS.1));
        let low =
            floor.unwrap_or_else(|| held(self.low_cross, LOW_CROSS.0, LOW_CROSS.1, d.low_cross));
        let high =
            held(self.high_cross, HIGH_CROSS.0, HIGH_CROSS.1, d.high_cross).max(low * CROSS_GAP);
        let mut widths = self.widths.map(|w| held(w, 0.0, 2.0, 1.0));
        if floor.is_some() {
            widths[0] = 0.0;
        }
        Self {
            widths,
            strength: held(self.strength, STRENGTH.0, STRENGTH.1, d.strength),
            low_cross: low,
            high_cross: high.min(HIGH_CROSS.1),
            solo: self.solo,
            monitor: self.monitor,
            level_match: self.level_match,
            output_db: held(self.output_db, -24.0, 12.0, 0.0),
            floor_hz: floor,
        }
    }
}

/// A delay line read whole samples back ([`Decorrelator::tune`]'s reason), a power of two long.
#[derive(Clone, Debug)]
struct Line {
    buffer: Vec<f64>,
    write: usize,
}

impl Line {
    fn new(longest: usize) -> Self {
        Self {
            buffer: vec![0.0; longest.next_power_of_two().max(4)],
            write: 0,
        }
    }

    /// What was written `delay` samples ago (held to 1 … the line's length less one).
    #[inline]
    fn tap(&self, delay: usize) -> f64 {
        let mask = self.buffer.len() - 1;
        self.buffer[self.write.wrapping_sub(delay.clamp(1, mask)) & mask]
    }

    /// `x` written, and the line moved on a sample.
    #[inline]
    fn write(&mut self, x: f64) {
        self.buffer[self.write] = x;
        self.write = (self.write + 1) & (self.buffer.len() - 1);
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }
}

/// ⛔ **One band's decorrelator**: a pre-delay, then two diffusion all-passes — `v = x + g·w`
/// into the line, `y = w − g·v` out, `w` the line read `delay` late. Unity gain at every
/// frequency; its copy shares nothing with its input at lag zero. ▶ The first draft put out
/// `w − g·x`, which is not an all-pass: its gain swung from 1.5 to 0.8 across each comb, and a
/// 100 % width read a correlation of 0.73 where 0.6 is the arithmetic
/// (`the_correlation_at_each_width_is_written_down`, red first).
#[derive(Clone, Debug)]
struct Decorrelator {
    pre: Line,
    passes: [Line; 2],
    /// The three delays now, in whole samples.
    delays: [usize; 3],
}

impl Decorrelator {
    fn new(rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = (LONGEST_MS * 0.001 * rate).ceil() as usize + 4;
        Self {
            pre: Line::new(longest),
            passes: [Line::new(longest), Line::new(longest)],
            delays: [1; 3],
        }
    }

    /// ⛔ **Whole samples.** ▶ A fractional delay read by linear interpolation is a low-pass —
    /// half a sample's is −3 dB at a quarter of the rate — and inside an all-pass's loop it took
    /// three quarters of a white noise's copy away (a 100 % width read 0.875 for 0.6). The delays
    /// only move with Strength, so a whole sample costs nothing a listener can hear.
    fn tune(&mut self, band: usize, strength: f64, rate: f64) {
        for (delay, base) in self.delays.iter_mut().zip(BASE_MS) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (base * BAND_SCALE[band] * strength * 0.001 * rate).round() as usize;
            *delay = samples.max(1);
        }
    }

    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        self.run_both(x).0
    }

    /// ⛔ **The smooth copy and the comb copy at once** — the comb is the pre-delay's own tap,
    /// so both cost one pass of the lines ([`Flavour`]).
    #[inline]
    fn run_both(&mut self, x: f64) -> (f64, f64) {
        let mut y = self.pre.tap(self.delays[0]);
        let comb = y;
        self.pre.write(x);
        for (pass, &delay) in self.passes.iter_mut().zip(&self.delays[1..]) {
            // ⚠ The line holds `x + g·w`; reading it back `delay` late is `w`.
            let w = pass.tap(delay);
            let v = flush(ALLPASS_GAIN.mul_add(w, y));
            pass.write(v);
            y = ALLPASS_GAIN.mul_add(-v, w);
        }
        (y, comb)
    }

    fn clear(&mut self) {
        self.pre.clear();
        for pass in &mut self.passes {
            pass.clear();
        }
    }
}

/// ⛔ **A three-way Linkwitz–Riley split of one signal**, the low band all-passed at the high
/// crossover so the three sum to one all-pass (flat), as a three-way must.
#[derive(Clone, Copy, Debug, Default)]
struct Split {
    /// The low crossover's shared first section, then its low and high second sections.
    low_first: Svf,
    low_second: Svf,
    high_of_low: Svf,
    /// The high crossover, run on the low crossover's high side.
    high_first: Svf,
    mid_second: Svf,
    high_second: Svf,
    /// The low band's all-pass at the high crossover.
    compensate: Svf,
}

impl Split {
    fn tune(&mut self, low: f64, high: f64, rate: f64) {
        for (filter, hz) in [
            (&mut self.low_first, low),
            (&mut self.low_second, low),
            (&mut self.high_of_low, low),
            (&mut self.high_first, high),
            (&mut self.mid_second, high),
            (&mut self.high_second, high),
            (&mut self.compensate, high),
        ] {
            filter.tune(hz, BUTTERWORTH_Q, rate);
        }
    }

    /// `x` as its three bands, low to high.
    #[inline]
    fn run(&mut self, x: f64) -> [f64; BANDS] {
        let first = self.low_first.tick(x);
        let low = self.compensate.allpass(self.low_second.tick(first.low).low);
        let above = self.high_of_low.tick(first.high).high;
        let second = self.high_first.tick(above);
        let mid = self.mid_second.tick(second.low).low;
        let high = self.high_second.tick(second.high).high;
        [low, mid, high]
    }

    fn reset(&mut self) {
        for filter in [
            &mut self.low_first,
            &mut self.low_second,
            &mut self.high_of_low,
            &mut self.high_first,
            &mut self.mid_second,
            &mut self.high_second,
            &mut self.compensate,
        ] {
            filter.reset();
        }
    }
}

/// ⛔⛔ **The widener.**
#[derive(Clone, Debug)]
pub struct Widener {
    rate: f64,
    settings: WidenSettings,
    /// The mid's bands, and the side's (only heard while a band is soloed).
    mid_split: Split,
    side_split: Split,
    decorrelators: [Decorrelator; BANDS],
    /// Each band's width, gliding (×0.5 already: the copy's gain).
    gains: [Glide; BANDS],
    /// Each band's solo weight, gliding 0 … 1, and whether any is soloed.
    solo_weights: [Glide; BANDS],
    solo_mix: Glide,
    /// The floor's two sections on the summed copy, and how much of the floor is in.
    floor: [Svf; 2],
    floor_mix: Glide,
    /// The last gain, linear, gliding.
    output: Glide,
    /// ⛔ How much of the comb copy is heard in place of the smooth one, gliding 0 … 1
    /// ([`Flavour`]). At rest on 0 the comb is never mixed, so `Wavelyne Width` runs exactly
    /// the arithmetic it always did.
    comb_mix: Glide,
    /// Level match: the two powers' running means, and the gain now.
    power_in: f64,
    power_out: f64,
    match_gain: f64,
    match_step: f64,
    /// The correlation meter's running means of `l·r`, `l²` and `r²`.
    lr: f64,
    ll: f64,
    rr: f64,
    meter_step: f64,
    /// Samples until the controls are re-read.
    until_control: usize,
    /// Whether the filters need retuning.
    retune: bool,
}

impl Widener {
    /// ⛔ At `rate`, at its defaults. ⚠ Allocates: off the audio thread.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let rate = crate::lowend::held_rate(rate);
        #[allow(clippy::cast_possible_truncation)]
        let rate32 = rate as f32;
        let mut widener = Self {
            rate,
            settings: WidenSettings::default(),
            mid_split: Split::default(),
            side_split: Split::default(),
            decorrelators: [
                Decorrelator::new(rate),
                Decorrelator::new(rate),
                Decorrelator::new(rate),
            ],
            gains: [Glide::new(0.0, rate32); BANDS],
            solo_weights: [Glide::new(0.0, rate32); BANDS],
            solo_mix: Glide::new(0.0, rate32),
            floor: [Svf::default(); 2],
            floor_mix: Glide::new(0.0, rate32),
            output: Glide::new(1.0, rate32),
            comb_mix: Glide::new(0.0, rate32),
            power_in: 0.0,
            power_out: 0.0,
            match_gain: 1.0,
            match_step: 1.0 - (-1.0 / (MATCH_S * rate)).exp(),
            lr: 0.0,
            ll: 0.0,
            rr: 0.0,
            meter_step: 1.0 - (-1.0 / (METER_S * rate)).exp(),
            until_control: 0,
            retune: true,
        };
        widener.set(&WidenSettings::default());
        widener.settle();
        widener
    }

    /// ⛔ The controls (clamped): widths, solos and the output glide; the crossovers and
    /// Strength are taken at the next control step, their filters keeping their state.
    pub fn set(&mut self, settings: &WidenSettings) {
        let s = settings.clamped();
        self.retune |= s.low_cross != self.settings.low_cross
            || s.high_cross != self.settings.high_cross
            || s.strength != self.settings.strength
            || s.floor_hz != self.settings.floor_hz;
        self.settings = s;
        let any_solo = s.solo.iter().any(|on| *on);
        for band in 0..BANDS {
            #[allow(clippy::cast_possible_truncation)]
            self.gains[band].set((0.5 * s.widths[band]) as f32);
            self.solo_weights[band].set(if s.solo[band] { 1.0 } else { 0.0 });
        }
        self.solo_mix.set(if any_solo { 1.0 } else { 0.0 });
        self.floor_mix
            .set(if s.floor_hz.is_some() { 1.0 } else { 0.0 });
        #[allow(clippy::cast_possible_truncation)]
        self.output.set(10f64.powf(s.output_db / 20.0) as f32);
    }

    /// ⛔ Every glide where its control is, now — for a rebuild handed its saved values (the
    /// roster's CRD16 rule), never during play.
    pub fn settle(&mut self) {
        for glide in self
            .gains
            .iter_mut()
            .chain(self.solo_weights.iter_mut())
            .chain([
                &mut self.solo_mix,
                &mut self.floor_mix,
                &mut self.output,
                &mut self.comb_mix,
            ])
        {
            glide.jump(glide.target());
        }
        self.retune = true;
        self.control();
    }

    /// ⛔ **Which copy is added** ([`Flavour`]): a switch crossfades over the widths' glide, so
    /// it never clicks. `Wavelyne Width` never calls this and runs [`Flavour::Smooth`].
    pub fn set_flavour(&mut self, flavour: Flavour) {
        self.comb_mix.set(match flavour {
            Flavour::Smooth => 0.0,
            Flavour::Comb => 1.0,
        });
    }

    /// ⛔ **Adding nothing, and staying so**: every band's width landed on nothing, nothing
    /// soloed, the floor and the output at rest, level match off. A host may then skip the
    /// widener and hand its block back bit for bit (`Wavelyne Utility`'s Spread at 0 %); it
    /// should [`Self::reset`] it before it next runs, so the lines never replay old material.
    #[must_use]
    pub fn at_rest(&self) -> bool {
        let landed = |glide: &Glide, value: f32| !glide.moving() && glide.value() == value;
        self.gains.iter().all(|gain| landed(gain, 0.0))
            && self.solo_weights.iter().all(|weight| landed(weight, 0.0))
            && landed(&self.solo_mix, 0.0)
            && landed(&self.output, 1.0)
            && !self.floor_mix.moving()
            && !self.settings.level_match
            && self.settings.monitor == Monitor::Stereo
    }

    /// Silence, as new.
    pub fn reset(&mut self) {
        self.mid_split.reset();
        self.side_split.reset();
        for decorrelator in &mut self.decorrelators {
            decorrelator.clear();
        }
        for filter in &mut self.floor {
            filter.reset();
        }
        self.power_in = 0.0;
        self.power_out = 0.0;
        self.match_gain = 1.0;
        self.lr = 0.0;
        self.ll = 0.0;
        self.rr = 0.0;
        self.until_control = 0;
    }

    /// The output's correlation over about the last 300 ms, −1 … 1 (1 for silence).
    #[must_use]
    pub fn correlation(&self) -> f64 {
        if self.ll + self.rr < 1e-10 {
            return 1.0;
        }
        (self.lr / (self.ll * self.rr).sqrt().max(f64::MIN_POSITIVE)).clamp(-1.0, 1.0)
    }

    /// Level match's gain now, dB (0 when it is off).
    #[must_use]
    pub fn match_db(&self) -> f64 {
        20.0 * self.match_gain.max(1e-9).log10()
    }

    /// The crossovers and the decorrelators' delays, from the settings.
    fn control(&mut self) {
        if !self.retune {
            return;
        }
        self.retune = false;
        let s = self.settings;
        self.mid_split.tune(s.low_cross, s.high_cross, self.rate);
        self.side_split.tune(s.low_cross, s.high_cross, self.rate);
        for (band, decorrelator) in self.decorrelators.iter_mut().enumerate() {
            decorrelator.tune(band, s.strength, self.rate);
        }
        let floor = s.floor_hz.unwrap_or(s.low_cross);
        for filter in &mut self.floor {
            filter.tune(floor, BUTTERWORTH_Q, self.rate);
        }
    }

    /// ⛔⛔ **One block, in place.** No allocation, no lock.
    pub fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
        let monitor = self.settings.monitor;
        let matching = self.settings.level_match && monitor == Monitor::Stereo;
        let match_limit = 10f64.powf(MATCH_LIMIT_DB / 20.0);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.until_control == 0 {
                self.control();
                self.until_control = CONTROL_EVERY;
            }
            self.until_control -= 1;
            let (x_l, x_r) = (
                if l.is_finite() { *l } else { 0.0 },
                if r.is_finite() { *r } else { 0.0 },
            );
            let mid = 0.5 * (x_l + x_r);
            let side = 0.5 * (x_l - x_r);
            let mid_bands = self.mid_split.run(mid);
            let side_bands = self.side_split.run(side);

            let mut added = 0.0;
            let mut copies = [0.0; BANDS];
            // ⛔ The comb copy only while it is heard ([`Flavour`]): at rest on the smooth one
            // this is the arithmetic `Wavelyne Width` always ran, to the bit.
            let comb = f64::from(self.comb_mix.next());
            for band in 0..BANDS {
                let gain = f64::from(self.gains[band].next());
                let copy = if comb == 0.0 {
                    self.decorrelators[band].run(mid_bands[band])
                } else {
                    let (smooth, combed) = self.decorrelators[band].run_both(mid_bands[band]);
                    comb.mul_add(combed - smooth, smooth)
                };
                copies[band] = gain * copy;
                added += copies[band];
            }
            // ⛔ The floor: under the pair's crossover the copy is taken away again.
            // ⚠ Run linked or not, so linking mid-play starts from a settled filter.
            let floor_mix = f64::from(self.floor_mix.next());
            let [first, second] = &mut self.floor;
            let high = second.tick(first.tick(added).high).high;
            if floor_mix > 0.0 {
                added += floor_mix * (high - added);
            }

            let (mut out_l, mut out_r) = match monitor {
                // ⛔ The one line the mono rule rests on.
                Monitor::Stereo => (x_l + added, x_r - added),
                Monitor::Side => (added, -added),
                Monitor::Mid => (mid, mid),
            };

            // A soloed band alone: its mid, its side and its copy.
            let solo_mix = f64::from(self.solo_mix.next());
            let mut solo_l = 0.0;
            let mut solo_r = 0.0;
            for band in 0..BANDS {
                let weight = f64::from(self.solo_weights[band].next());
                if weight > 0.0 {
                    let (a, b) = match monitor {
                        Monitor::Stereo => (
                            mid_bands[band] + side_bands[band] + copies[band],
                            mid_bands[band] - side_bands[band] - copies[band],
                        ),
                        Monitor::Side => (copies[band], -copies[band]),
                        Monitor::Mid => (mid_bands[band], mid_bands[band]),
                    };
                    solo_l += weight * a;
                    solo_r += weight * b;
                }
            }
            if solo_mix > 0.0 {
                out_l += solo_mix * (solo_l - out_l);
                out_r += solo_mix * (solo_r - out_r);
            }

            if matching {
                self.power_in = flush(
                    self.match_step
                        .mul_add(x_l.mul_add(x_l, x_r * x_r) - self.power_in, self.power_in),
                );
                self.power_out = flush(self.match_step.mul_add(
                    out_l.mul_add(out_l, out_r * out_r) - self.power_out,
                    self.power_out,
                ));
                if self.power_out > 1e-12 && self.power_in > 1e-12 {
                    let target = (self.power_in / self.power_out)
                        .sqrt()
                        .clamp(1.0 / match_limit, match_limit);
                    self.match_gain += self.match_step * (target - self.match_gain);
                }
                out_l *= self.match_gain;
                out_r *= self.match_gain;
            } else {
                self.match_gain = 1.0;
            }

            let output = f64::from(self.output.next());
            if output != 1.0 {
                out_l *= output;
                out_r *= output;
            }
            *l = out_l;
            *r = out_r;

            let k = self.meter_step;
            self.lr = flush(k.mul_add(out_l * out_r - self.lr, self.lr));
            self.ll = flush(k.mul_add(out_l * out_l - self.ll, self.ll));
            self.rr = flush(k.mul_add(out_r * out_r - self.rr, self.rr));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    /// Deterministic noise, −0.5 … 0.5: the studio's xorshift, read to 53 bits.
    fn noise(seed: u64, n: usize) -> Vec<f64> {
        let mut rng = crate::util::Rng::new(seed | 1);
        (0..n)
            .map(|_| {
                #[allow(clippy::cast_precision_loss)]
                let unit = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                unit - 0.5
            })
            .collect()
    }

    #[allow(clippy::cast_precision_loss)]
    fn sine(hz: f64, amplitude: f64, n: usize) -> Vec<f64> {
        (0..n)
            .map(|i| amplitude * (TAU * hz * i as f64 / RATE).sin())
            .collect()
    }

    fn widened(
        settings: WidenSettings,
        left: &[f64],
        right: &[f64],
    ) -> (Vec<f64>, Vec<f64>, Widener) {
        let mut widener = Widener::new(RATE);
        widener.set(&settings);
        widener.settle();
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        for (a, b) in l.chunks_mut(317).zip(r.chunks_mut(317)) {
            widener.process(a, b);
        }
        (l, r, widener)
    }

    fn correlation(l: &[f64], r: &[f64]) -> f64 {
        let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
        for (a, b) in l.iter().zip(r) {
            lr += a * b;
            ll += a * a;
            rr += b * b;
        }
        lr / (ll * rr).sqrt()
    }

    /// ⛔⛔ **No live patent: nothing is held back from widening between 150 Hz and 6 kHz** (the
    /// owner, 2026-12-05). US 8,391,498 B2 claims decorrelating only above a split between
    /// 300 Hz and 3 kHz with the frequencies under it left alone; the widener's own default was
    /// that (nothing widened under 400 Hz). Every crossover and the pair's floor are held an
    /// octave clear, whatever is asked.
    #[test]
    fn no_split_holds_the_lows_back_between_150_hz_and_6_khz() {
        for low in [40.0, 150.0, 151.0, 300.0, 400.0, 1_000.0, 3_000.0, 20_000.0] {
            for high in [40.0, 1_000.0, 3_000.0, 5_999.0, 6_000.0, 16_000.0] {
                let held = WidenSettings {
                    low_cross: low,
                    high_cross: high,
                    floor_hz: None,
                    ..WidenSettings::default()
                }
                .clamped();
                assert!(
                    held.low_cross <= 150.0,
                    "{low} Hz held at {}",
                    held.low_cross
                );
                assert!(
                    held.high_cross >= 6_000.0,
                    "{high} Hz held at {}",
                    held.high_cross
                );
                let floored = WidenSettings {
                    floor_hz: Some(low),
                    ..held
                }
                .clamped();
                assert!(
                    floored.floor_hz.is_some_and(|hz| hz <= 150.0),
                    "{low} Hz floor"
                );
                assert!(floored.low_cross <= 150.0);
            }
        }
    }

    /// ⛔ **And measured**: at its defaults a mono noise comes out widened in the octave around
    /// 250 Hz. (The old default held everything under 400 Hz back: there it read one.) ⚠ Noise,
    /// not a tone: a tone's copy is the same tone moved in phase, which a correlation cannot tell
    /// from a level difference.
    #[test]
    fn the_default_widens_at_250_hz() {
        let n = 96_000;
        let mono = noise(11, n);
        let (l, r, _) = widened(WidenSettings::default(), &mono, &mono);
        // The octave around 250 Hz, both sides through the same pair of filters.
        let band = |x: &[f64]| -> Vec<f64> {
            let mut high = Svf::new(177.0, BUTTERWORTH_Q, RATE);
            let mut low = Svf::new(354.0, BUTTERWORTH_Q, RATE);
            x.iter().map(|v| low.tick(high.tick(*v).high).low).collect()
        };
        let (l, r) = (band(&l), band(&r));
        let c = correlation(&l[24_000..], &r[24_000..]);
        assert!(c < 0.85, "around 250 Hz the defaults read {c:.3}");
    }

    /// ⛔⛔ **TASK-608's Verify: (L+R) out equals (L+R) in within −120 dB at every setting** —
    /// every width of every band, every Strength, the crossovers across their ranges, the floor
    /// on and off, mono and stereo sources.
    #[test]
    fn the_mono_sum_is_the_inputs_own_at_every_setting() {
        let n = 24_000;
        let (stereo_l, stereo_r) = (noise(1, n), noise(2, n));
        let mono = noise(3, n);
        let mut worst = f64::NEG_INFINITY;
        for widths in [
            [0.0, 0.0, 0.0],
            [2.0, 2.0, 2.0],
            [0.3, 1.7, 0.9],
            [2.0, 0.0, 1.0],
        ] {
            for strength in [1.0, 4.0, 6.5, 10.0] {
                for (low, high) in [
                    (40.0, 1_000.0),
                    (400.0, 4_000.0),
                    (1_000.0, 16_000.0),
                    (900.0, 1_000.0),
                ] {
                    for floor in [None, Some(120.0)] {
                        for (l_in, r_in) in [(&stereo_l, &stereo_r), (&mono, &mono)] {
                            let settings = WidenSettings {
                                widths,
                                strength,
                                low_cross: low,
                                high_cross: high,
                                floor_hz: floor,
                                ..WidenSettings::default()
                            };
                            let (l, r, _) = widened(settings, l_in, r_in);
                            let error = l
                                .iter()
                                .zip(&r)
                                .zip(l_in.iter().zip(r_in.iter()))
                                .map(|((a, b), (c, d))| ((a + b) - (c + d)).abs())
                                .fold(0.0f64, f64::max);
                            worst = worst.max(20.0 * error.max(1e-300).log10());
                        }
                    }
                }
            }
        }
        assert!(
            worst < -120.0,
            "the mono sum moved by {worst:.1} dB at worst"
        );
    }

    /// A sine's level at `hz` in `x`, by projection onto it (the phase the filters gave it
    /// does not matter).
    #[allow(clippy::cast_precision_loss)]
    fn level_at(x: &[f64], hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let phase = TAU * hz * i as f64 / RATE;
            re += v * phase.cos();
            im += v * phase.sin();
        }
        2.0 * (re * re + im * im).sqrt() / x.len() as f64
    }

    /// ⛔ **TASK-608's Verify: the crossovers sum flat within ±0.05 dB** — the three bands of a
    /// sine add back to its own level at every frequency, either side of both crossovers. ⚠ By
    /// projection, not by peak: a 4 kHz sine's samples at 48 kHz miss its crest by up to 0.3 dB,
    /// which the first draft of this test reported as the crossover's fault.
    #[test]
    fn the_three_bands_sum_flat() {
        for hz in [
            25.0, 120.0, 390.0, 400.0, 410.0, 1_300.0, 3_900.0, 4_000.0, 4_100.0, 9_000.0, 18_000.0,
        ] {
            let mut split = Split::default();
            split.tune(400.0, 4_000.0, RATE);
            let x = sine(hz, 0.5, 96_000);
            let summed: Vec<f64> = x.iter().map(|v| split.run(*v).iter().sum()).collect();
            let db = 20.0 * (level_at(&summed[48_000..], hz) / 0.5).log10();
            assert!(db.abs() < 0.05, "{hz} Hz sums to {db:.3} dB");
        }
    }

    /// ⛔ **TASK-608's Verify: the correlation at 200 %, measured and written down.** A mono
    /// source (pink-ish noise), every band at the same width: 0 % → 1, 100 % → about 0.6,
    /// 200 % → about 0 — the widest is two channels that share nothing, never one inverted.
    #[test]
    fn the_correlation_at_each_width_is_written_down() {
        let n = 96_000;
        let mono = noise(7, n);
        // ⚠ 200 % reads 0.073 since 2026-12-05 (0.047 before): the low crossover is held under
        // 150 Hz (no live patent), so 120–400 Hz goes through the mid band's shorter copy, which
        // shares a little more with the mid there. Still two channels that share almost nothing,
        // never one inverted; a longer mid copy (×1.5, ×2) measured no better.
        for (width, expected, within) in [(0.0, 1.0, 0.06), (1.0, 0.6, 0.06), (2.0, 0.0, 0.08)] {
            let settings = WidenSettings {
                widths: [width; BANDS],
                ..WidenSettings::default()
            };
            let (l, r, widener) = widened(settings, &mono, &mono);
            let measured = correlation(&l[24_000..], &r[24_000..]);
            println!("width {:>3} %: correlation {measured:.4}", width * 100.0);
            assert!(
                (measured - expected).abs() < within,
                "{}%: correlation {measured:.3}, expected about {expected}",
                width * 100.0
            );
            assert!(
                (widener.correlation() - measured).abs() < 0.1,
                "the meter reads {}",
                widener.correlation()
            );
        }
    }

    /// ⛔ **TASK-609's Verify: the Side monitor nulls against (out − in).**
    #[test]
    fn the_side_monitor_is_exactly_what_was_added() {
        let n = 24_000;
        let (l_in, r_in) = (noise(11, n), noise(12, n));
        let base = WidenSettings {
            widths: [0.7, 1.4, 2.0],
            strength: 5.0,
            ..WidenSettings::default()
        };
        let (l, r, _) = widened(base, &l_in, &r_in);
        let (side_l, side_r, _) = widened(
            WidenSettings {
                monitor: Monitor::Side,
                ..base
            },
            &l_in,
            &r_in,
        );
        for i in 0..n {
            assert!(((l[i] - l_in[i]) - side_l[i]).abs() < 1e-12, "left at {i}");
            assert!(((r[i] - r_in[i]) - side_r[i]).abs() < 1e-12, "right at {i}");
        }
        let (mid_l, mid_r, _) = widened(
            WidenSettings {
                monitor: Monitor::Mid,
                ..base
            },
            &l_in,
            &r_in,
        );
        for i in 0..n {
            let mid = 0.5 * (l_in[i] + r_in[i]);
            assert!(
                (mid_l[i] - mid).abs() < 1e-15 && (mid_r[i] - mid).abs() < 1e-15,
                "the mid moved at {i}"
            );
        }
    }

    /// ⛔ **The floor (TASK-610's Verify, Width's half): under the shared crossover the
    /// correlation stays 1.0 with Width at 200 %** — a mono 50 Hz and a mono 60 Hz under a 120 Hz
    /// link.
    #[test]
    fn under_the_floor_the_correlation_stays_one() {
        for hz in [40.0, 50.0, 60.0] {
            let x = sine(hz, 0.5, 96_000);
            let settings = WidenSettings {
                widths: [2.0; BANDS],
                strength: 10.0,
                floor_hz: Some(120.0),
                ..WidenSettings::default()
            };
            let (l, r, _) = widened(settings, &x, &x);
            let c = correlation(&l[48_000..], &r[48_000..]);
            assert!(
                c > 0.999,
                "{hz} Hz under a 120 Hz floor: correlation {c:.5}"
            );
            // And without the link the same sine widens: the floor is what holds it.
            let (l, r, _) = widened(
                WidenSettings {
                    floor_hz: None,
                    low_cross: 120.0,
                    ..settings
                },
                &x,
                &x,
            );
            assert!(
                correlation(&l[48_000..], &r[48_000..]) < 0.9,
                "{hz} Hz unlinked did not widen"
            );
        }
    }

    #[test]
    fn a_width_of_nothing_passes_the_input_through_to_the_last_bit() {
        let (l_in, r_in) = (noise(21, 9_600), noise(22, 9_600));
        let settings = WidenSettings {
            widths: [0.0; BANDS],
            ..WidenSettings::default()
        };
        let (l, r, _) = widened(settings, &l_in, &r_in);
        assert_eq!(l, l_in);
        assert_eq!(r, r_in);
    }

    #[test]
    fn a_soloed_band_is_a_filter() {
        let n = 96_000;
        let low = sine(100.0, 0.4, n);
        let high = sine(16_000.0, 0.4, n);
        let x: Vec<f64> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
        let settings = WidenSettings {
            widths: [0.0; BANDS],
            solo: [false, false, true],
            ..WidenSettings::default()
        };
        let (l, _, _) = widened(settings, &x, &x);
        let tail = &l[48_000..];
        // ⚠ An octave over the 8 kHz crossover the high band passes 16 kHz less half a decibel
        // (a Linkwitz–Riley high-pass's own), and 100 Hz, over six octaves under, not at all.
        let kept = 20.0 * (level_at(tail, 16_000.0) / 0.4).log10();
        let gone = 20.0 * (level_at(tail, 100.0) / 0.4).log10();
        assert!(kept > -1.0, "the soloed band kept 16 kHz at {kept:.2} dB");
        assert!(
            gone < -90.0,
            "the soloed band let 100 Hz through at {gone:.1} dB"
        );
        let _ = high;
    }

    #[test]
    fn level_match_brings_a_widened_mono_source_back_to_its_power() {
        let n = 192_000;
        let mono = noise(31, n);
        let settings = WidenSettings {
            widths: [2.0; BANDS],
            level_match: true,
            ..WidenSettings::default()
        };
        let (l, r, widener) = widened(settings, &mono, &mono);
        let power = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * x + y * y).sum::<f64>();
        let ratio = power(&l[96_000..], &r[96_000..]) / power(&mono[96_000..], &mono[96_000..]);
        assert!(
            (10.0 * ratio.log10()).abs() < 0.5,
            "matched to {:.2} dB",
            10.0 * ratio.log10()
        );
        assert!(
            widener.match_db() < -0.5,
            "level match did nothing: {}",
            widener.match_db()
        );
    }

    /// `widened`, with the copy's flavour set first.
    fn widened_as(
        flavour: Flavour,
        settings: WidenSettings,
        left: &[f64],
        right: &[f64],
    ) -> (Vec<f64>, Vec<f64>) {
        let mut widener = Widener::new(RATE);
        widener.set(&settings);
        widener.set_flavour(flavour);
        widener.settle();
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        for (a, b) in l.chunks_mut(317).zip(r.chunks_mut(317)) {
            widener.process(a, b);
        }
        (l, r)
    }

    /// ⛔ **The comb flavour keeps the one rule** (M12's TASK-633): the mono sum is the input's
    /// own, and on a mono noise 200 % still shares nothing between the channels.
    #[test]
    fn the_comb_flavour_keeps_the_mono_sum_and_decorrelates_as_far() {
        let n = 96_000;
        let mono = noise(41, n);
        let (stereo_l, stereo_r) = (noise(42, n), noise(43, n));
        let settings = WidenSettings {
            widths: [2.0; BANDS],
            ..WidenSettings::default()
        };
        let (l, r) = widened_as(Flavour::Comb, settings, &stereo_l, &stereo_r);
        let worst = l
            .iter()
            .zip(&r)
            .zip(stereo_l.iter().zip(&stereo_r))
            .map(|((a, b), (c, d))| ((a + b) - (c + d)).abs())
            .fold(0.0f64, f64::max);
        assert!(20.0 * worst.max(1e-300).log10() < -120.0, "moved {worst:e}");
        let (l, r) = widened_as(Flavour::Comb, settings, &mono, &mono);
        let c = correlation(&l[24_000..], &r[24_000..]);
        assert!(c.abs() < 0.08, "the comb at 200 % reads {c:.3}");
    }

    /// ⛔ **The comb is a comb**: at 200 % on a mono source each channel is `m + m(t − τ)` within
    /// the mid band, so it is nulled near the odd multiples of `1/(2τ)` — the band filters'
    /// phase moves each null — and doubled half way between: regular notches, about `1/τ`
    /// apart, which a listener hears as phasey. The mid band's delay at the default Strength is
    /// 83 whole samples (578.3 Hz between nulls for it alone). ▶ Measured, both copies ripple
    /// one channel about as much (8.9 dB over a sweep of tones at 100 %); the comb's notches are
    /// regular and the smooth copy's are not, which is the difference.
    #[test]
    fn the_comb_flavour_notches_each_channel_at_regular_intervals() {
        let n = 24_000;
        let tau = (BASE_MS[0] * BAND_SCALE[1] * STRENGTH.2 * 0.001 * RATE).round();
        let spacing = RATE / tau;
        let settings = WidenSettings {
            widths: [2.0; BANDS],
            ..WidenSettings::default()
        };
        let level = |hz: f64| {
            let x = sine(hz, 0.5, n);
            let (l, _) = widened_as(Flavour::Comb, settings, &x, &x);
            20.0 * (level_at(&l[n / 2..], hz) / 0.5).log10()
        };
        let mut nulls = Vec::new();
        // ⚠ Two nulls well inside the mid band (400 Hz – 4 kHz): toward a crossover the next
        // band's own copy, on its own delay, fills a null in (−3 dB near 2.6 kHz, measured).
        for k in [2.0, 3.0] {
            let predicted = (2.0 * k + 1.0) * spacing / 2.0;
            // The deepest point within 80 Hz of the prediction, in 2 Hz steps.
            let (at, depth) = (-40..=40)
                .map(|step| predicted + 2.0 * f64::from(step))
                .map(|hz| (hz, level(hz)))
                .fold(
                    (0.0, f64::MAX),
                    |best, probe| if probe.1 < best.1 { probe } else { best },
                );
            assert!(
                depth < -20.0,
                "the comb near {predicted:.1} Hz reaches only {depth:.1} dB"
            );
            let peak = level(at + spacing / 2.0);
            assert!(
                (peak - 6.02).abs() < 1.0,
                "half way on, {peak:.2} dB rather than +6"
            );
            nulls.push(at);
        }
        // ⚠ A little closer than `1/τ`: the band filters' own delay adds to the copy's
        // (524 Hz measured against 578 for the 83 samples alone).
        for pair in nulls.windows(2) {
            let apart = pair[1] - pair[0];
            assert!(
                (0.85 * spacing..spacing + 10.0).contains(&apart),
                "nulls {apart:.1} Hz apart, not about {spacing:.1}"
            );
        }
    }

    /// ⛔ At rest only when it adds nothing — the door `Wavelyne Utility` skips it through.
    #[test]
    fn at_rest_means_adding_nothing() {
        let mut widener = Widener::new(RATE);
        widener.set(&WidenSettings {
            widths: [0.0; BANDS],
            ..WidenSettings::default()
        });
        widener.settle();
        assert!(widener.at_rest());
        widener.set(&WidenSettings {
            widths: [0.0, 0.5, 0.0],
            ..WidenSettings::default()
        });
        assert!(!widener.at_rest(), "a width on its way is not at rest");
        widener.settle();
        assert!(!widener.at_rest(), "a width of 50 % is not at rest");
    }

    #[test]
    fn a_broken_sample_poisons_nothing_and_settings_are_held() {
        let mut widener = Widener::new(RATE);
        widener.set(&WidenSettings {
            widths: [2.0; BANDS],
            ..WidenSettings::default()
        });
        let mut l = vec![f64::NAN, f64::INFINITY, 0.3, 0.1];
        let mut r = vec![0.0, f64::NEG_INFINITY, -0.3, 0.2];
        widener.process(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|x| x.is_finite()));
        let held = WidenSettings {
            widths: [f64::NAN, 9.0, -1.0],
            strength: 99.0,
            low_cross: 2_000.0,
            high_cross: 1_100.0,
            ..WidenSettings::default()
        }
        .clamped();
        assert_eq!(held.widths, [1.0, 2.0, 0.0]);
        assert_eq!(held.strength, STRENGTH.1);
        assert!(held.high_cross >= held.low_cross * CROSS_GAP);
    }
}
