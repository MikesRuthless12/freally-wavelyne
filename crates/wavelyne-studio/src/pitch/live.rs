//! ⛔⛔ **The live path of M6's pitch engine** — Wavelyne's TASK-650, `Wavelyne Voice Changer`:
//! [`super`]'s TD-PSOLA run on the audio thread as the voice arrives, **never a second engine**.
//!
//! The same five steps as a pitch move on a clip ([`super`]), each taken as soon as the voice
//! that answers it has arrived:
//!
//! 1. **The pitch track:** [`Yin::detect`] every [`super::HOP_MS`] over the newest frame of the
//!    voice's mono fold. No dip under YIN's threshold is no pitch: the voice is unvoiced there.
//! 2. **Pitch marks**, one per period, found a fixed distance behind the newest sample (the
//!    *trail*): the first on the waveform's peak within the period before it, each next on the
//!    peak within a sixth of a period of where the last mark and the period put it — the offline
//!    rule ([`super::MARK_REACH`], [`super::peak`]), so the marks follow the waveform.
//! 3. **Grains:** around each mark, two of its periods under a Hann window, cut from every
//!    channel at the same marks (read from the mono fold), so a stereo voice keeps its image.
//! 4. **Synthesis:** marks laid one *sung* period apart, each taking the grain of the analysis
//!    mark nearest it and adding it there, scaled by `√(formant ÷ ratio)` — the offline
//!    `1 / √ratio` when the formants stay (and `1 / √ratio` for formants moved down, whose grains
//!    are laid two periods long). What is sung is asked of a **steer**: handed the pitch heard
//!    (Hz) and where in the voice the mark lies (samples since the last reset, on the count of
//!    the samples handed in), it answers the pitch wanted (Hz) — a ratio of it (a shift), the
//!    nearest note of a scale (a snap), or one note whatever was sung (a monotone). The ratio is
//!    held to two octaves either way ([`MAX_SHIFT_SEMITONES`]). ⛔ At a ratio of exactly 1 each
//!    grain goes back on its own mark, so a voice whose formants alone move never drifts from
//!    its dry.
//! 5. **Unvoiced audio is never touched**: it passes delayed by the latency, sample for sample,
//!    and a voiced run's moved voice fades in and out over [`super::VOICING_FADE_MS`]. ⛔ **Nor
//!    is a voice moved by nothing**: a grain laid at a ratio and a formant of exactly 1 moves
//!    nothing, so where only such grains lie the dry passes, bit for bit — decided grain by
//!    grain in the voice's own time, so a steer that stops moving the voice at a point of it lets
//!    the dry back in at that point, not a latency early.
//!
//! **Formants apart from pitch** (formant shifting by resampling the grains: a 1992 Speech
//! Communication paper on voice transformation). Each grain is laid `formant` times as fast as it was read, so the vocal tract's
//! ringing inside it, and with it every formant, moves by `formant`; the pitch is still the
//! synthesis marks' spacing alone. Moved up, a grain reads the offline grain's two periods and
//! lays them shorter; moved down, it lays two periods and reads fewer — never more than a period
//! either side, which would take in the next pulse and lay it at the wrong pace, an echo. At a
//! formant of exactly 1 the grain is the offline grain, sample for sample. **Link** moves the
//! formants with the pitch as well: a sample sped up or slowed down.
//!
//! **The latency** is fixed per mode and exact: the voice and the unvoiced audio leave together,
//! `trail + longest period + reach` samples late, so a dry path delayed by [`Live::latency`] lines
//! up with both.
//!
//! - [`Latency::Normal`] tracks 60–1000 Hz (YIN's whole range) and finds the marks half a YIN
//!   frame behind the newest sample, so each mark is placed by a frame centred on it and a voice's
//!   first syllable is moved from its first period: about 41 ms at 48 kHz.
//! - [`Latency::Low`] tracks 100–1000 Hz and finds the marks as soon as their reach is in: about
//!   13 ms at 48 kHz. ⚠ What it gives up: a voiced run is recognised once YIN's newest frame holds
//!   enough of it, so the first few milliseconds of each run pass unmoved, and a voice under
//!   100 Hz passes unmoved too.
//!
//! When a grain is due before the mark nearest it has been read (a very low voice in the low
//! latency mode, or formants moved far down, whose grains are long), the nearest mark already
//! read is taken instead — the grain a period early, never a gap.
//!
//! ⛔ **The audio thread.** [`Live::new`] allocates every ring, sized for the slower mode, and
//! nothing after it does: [`Live::process`], [`Live::set`], [`Live::set_latency`] and
//! [`Live::reset`] never allocate, lock or block. A sample that is not a number is taken as
//! silence, so it never reaches a ring. The same input, settings and steer give the same bits,
//! however the blocks are cut.

use std::f32::consts::PI;

use super::{peak, samples_in, HOP_MS, MARK_REACH, VOICING_FADE_MS};
use crate::util::held;
use crate::yin::{self, Yin};

/// The furthest the live path moves a voice, in semitones either way: two octaves.
pub const MAX_SHIFT_SEMITONES: f32 = 24.0;
/// The furthest it moves the formants, in semitones either way (a link's share included).
pub const MAX_FORMANT_SEMITONES: f32 = 24.0;
/// The lowest pitch [`Latency::Low`] tracks, in Hz.
pub const LOW_LATENCY_MIN_HZ: f32 = 100.0;

/// The furthest ratio of [`MAX_SHIFT_SEMITONES`] and [`MAX_FORMANT_SEMITONES`]: two octaves.
const MAX_RATIO: f32 = 4.0;
/// How many pitch marks are kept: far more than lie between the oldest grain still to be laid
/// and the newest mark at the highest pitch tracked.
const MARKS: usize = 512;

/// How far behind the voice the live path runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Latency {
    /// 60–1000 Hz, every syllable moved from its first period: about 41 ms at 48 kHz.
    #[default]
    Normal,
    /// 100–1000 Hz, each voiced run's first few milliseconds unmoved: about 13 ms at 48 kHz.
    Low,
}

/// What the live path does to the formants.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveSettings {
    /// The formants moved by this many semitones (−24…24; not a number: 0).
    pub formant_semitones: f32,
    /// The formants moved with the pitch as well, as a sample sped up or slowed down.
    pub link: bool,
}

impl LiveSettings {
    /// Every field held to its range.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            formant_semitones: held(
                self.formant_semitones,
                -MAX_FORMANT_SEMITONES,
                MAX_FORMANT_SEMITONES,
                0.0,
            ),
            ..self
        }
    }
}

/// What the live path is doing to the voice at the sample it is putting out — a face's readouts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Whether the voice is voiced there.
    pub voiced: bool,
    /// The pitch heard, in Hz (0: none).
    pub heard_hz: f32,
    /// The pitch sung, in Hz (0: none).
    pub sung_hz: f32,
    /// How far the formants are moved, as a ratio (1: not at all).
    pub formant: f32,
}

/// One pitch mark: where, the period there, and which voiced run it belongs to.
#[derive(Clone, Copy, Debug, Default)]
struct Mark {
    at: u64,
    period: f32,
    run: u32,
}

/// One grain's shape: the pitch ratio and the formant ratio it is laid at, its half-width as
/// laid, and its gain.
#[derive(Clone, Copy, Debug)]
struct Shape {
    ratio: f32,
    formant: f32,
    half: usize,
    gain: f32,
}

impl Shape {
    /// Whether a grain of this shape moves the voice at all.
    fn moves(self) -> bool {
        self.ratio != 1.0 || self.formant != 1.0
    }
}

/// One mode's figures at a rate, in samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Figures {
    /// The longest period tracked.
    longest: usize,
    /// How far behind the newest sample the marks are found.
    trail: usize,
    /// How late everything leaves.
    latency: usize,
}

impl Figures {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn of(rate: f32, mode: Latency) -> Self {
        let lowest = match mode {
            Latency::Normal => yin::MIN_HZ,
            Latency::Low => LOW_LATENCY_MIN_HZ,
        };
        let longest = (rate / lowest).ceil() as usize;
        let reach = (longest as f64 * MARK_REACH).ceil() as usize + 1;
        let trail = match mode {
            Latency::Normal => yin::window_for(rate) / 2,
            Latency::Low => reach,
        };
        Self {
            longest,
            trail,
            latency: trail + longest + reach,
        }
    }
}

/// ⛔ **M6's TD-PSOLA, live** — see the module note.
#[derive(Clone, Debug)]
pub struct Live {
    rate: f32,
    mode: Latency,
    settings: LiveSettings,
    /// [`LiveSettings::formant_semitones`] as a ratio.
    formant: f32,
    /// The detector of each mode, both built at [`Live::new`] so a switch allocates nothing.
    normal: Yin,
    low: Yin,
    figures: Figures,
    /// Samples between two pitch readings.
    hop: usize,
    /// How far the voiced amount moves in a sample.
    fade_step: f32,
    /// One less than every ring's length (a power of two).
    mask: usize,
    /// The voice's mono fold, written twice (`i` and `i + len`), so any stretch of it is one slice.
    mono: Vec<f32>,
    /// Each channel, written twice the same way.
    lanes: [Vec<f32>; 2],
    /// Each channel's moved voice, its grains added where they are laid.
    wet: [Vec<f32>; 2],
    /// Whether each sample lies inside a voiced run.
    heard: Vec<bool>,
    /// Whether a grain that moves the voice covers each sample.
    moved: Vec<bool>,
    /// The next sample's position. ⚠ It starts at the rings' length (so nothing ever goes below
    /// 0), and a steer is told positions less that.
    now: u64,
    since_hop: usize,
    /// The period YIN last read, in samples; `None` for unvoiced.
    period: Option<f32>,
    /// Where the next mark is looked for; `None` between voiced runs.
    guess: Option<f64>,
    /// The voiced run being marked (the first is 1).
    run: u32,
    marks: Vec<Mark>,
    /// How many marks have ever been found.
    written: u64,
    /// The next synthesis mark, in samples; `None` when no run is being sung.
    next: Option<f64>,
    /// The run being sung (0: none yet).
    sung_run: u32,
    /// The index of the mark nearest [`Self::next`].
    near: u64,
    /// The pitch the steer asked for the next synthesis mark, and the index of the mark it was
    /// asked for.
    wanted: Option<(u64, f32)>,
    /// How much of the moved voice is heard (0: the dry, 1: the moved voice).
    amount: f32,
    /// The last grain laid, for [`Live::reading`].
    last: Reading,
    reading: Reading,
}

impl Live {
    /// The live path at `sample_rate` (held to 1–768 kHz), in [`Latency::Normal`]. ⚠ Allocates.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub fn new(sample_rate: f32) -> Self {
        let rate = yin::rate(sample_rate);
        let normal = Yin::new(rate, yin::window_for(rate));
        let low_window = (2.5 * Figures::of(rate, Latency::Low).longest as f32).ceil() as usize;
        let low = Yin::with_range(rate, low_window, LOW_LATENCY_MIN_HZ, yin::MAX_HZ);
        let slowest = Figures::of(rate, Latency::Normal);
        let len = (slowest.latency + yin::window_for(rate) + 8 * slowest.longest + 64)
            .next_power_of_two();
        let mut live = Self {
            rate,
            mode: Latency::Normal,
            settings: LiveSettings::default(),
            formant: 1.0,
            normal,
            low,
            figures: slowest,
            hop: samples_in(HOP_MS, rate).max(1),
            fade_step: 1.0 / samples_in(VOICING_FADE_MS, rate).max(1) as f32,
            mask: len - 1,
            mono: vec![0.0; 2 * len],
            lanes: [vec![0.0; 2 * len], vec![0.0; 2 * len]],
            wet: [vec![0.0; len], vec![0.0; len]],
            heard: vec![false; len],
            moved: vec![false; len],
            now: 0,
            since_hop: 0,
            period: None,
            guess: None,
            run: 0,
            marks: vec![Mark::default(); MARKS],
            written: 0,
            next: None,
            sung_run: 0,
            near: 0,
            wanted: None,
            amount: 0.0,
            last: Reading::default(),
            reading: Reading::default(),
        };
        live.reset();
        live
    }

    /// ⛔ **How late everything leaves**, in samples — exact, the voice and the unvoiced audio
    /// alike.
    #[must_use]
    pub fn latency(&self) -> usize {
        self.figures.latency
    }

    /// The latency `mode` has at `sample_rate`, without building one.
    #[must_use]
    pub fn latency_of(sample_rate: f32, mode: Latency) -> usize {
        Figures::of(yin::rate(sample_rate), mode).latency
    }

    /// Which mode it runs in.
    #[must_use]
    pub fn mode(&self) -> Latency {
        self.mode
    }

    /// ⛔ **Switch modes.** The latency changes, so everything held is forgotten (a
    /// [`Live::reset`]); the same mode again changes nothing. Never allocates.
    pub fn set_latency(&mut self, mode: Latency) {
        if mode != self.mode {
            self.mode = mode;
            self.figures = Figures::of(self.rate, mode);
            self.reset();
        }
    }

    /// The formants, taken from the next grain on. Never allocates.
    pub fn set(&mut self, settings: &LiveSettings) {
        self.settings = settings.clamped();
        self.formant = (self.settings.formant_semitones / 12.0).exp2();
    }

    /// What it is doing at the sample it last put out.
    #[must_use]
    pub fn reading(&self) -> Reading {
        self.reading
    }

    /// Forget every sound held. Never allocates.
    pub fn reset(&mut self) {
        self.mono.fill(0.0);
        for lane in self.lanes.iter_mut().chain(self.wet.iter_mut()) {
            lane.fill(0.0);
        }
        self.heard.fill(false);
        self.moved.fill(false);
        self.now = self.origin();
        self.since_hop = 0;
        self.period = None;
        self.guess = None;
        self.run = 0;
        self.written = 0;
        self.next = None;
        self.sung_run = 0;
        self.near = 0;
        self.wanted = None;
        self.amount = 0.0;
        self.last = Reading::default();
        self.reading = Reading::default();
    }

    /// Where position 0 of the voice sits on the rings' count.
    fn origin(&self) -> u64 {
        self.heard.len() as u64
    }

    /// ⛔ **The audio thread.** `left` and `right` (read to the shorter) moved in place, each
    /// sample [`Live::latency`] late; `steer` is asked once per synthesis mark for the pitch to
    /// sing (Hz), handed the pitch heard (Hz) and where the mark lies in the voice (the samples
    /// handed in since the last reset before it). Never allocates, locks or blocks.
    pub fn process(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        steer: &mut dyn FnMut(f32, u64) -> f32,
    ) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let newest = self.now;
            self.now += 1;
            self.write(newest, *l, *r);
            self.since_hop += 1;
            if self.since_hop >= self.hop {
                self.since_hop = 0;
                self.track(newest);
            }
            self.find_marks(newest);
            self.lay_grains(newest, steer);
            [*l, *r] = self.emit(newest);
        }
    }

    /// The sample at `at` into every ring, twice; not a number is silence.
    fn write(&mut self, at: u64, left: f32, right: f32) {
        let finite = |x: f32| if x.is_finite() { x } else { 0.0 };
        let (left, right) = (finite(left), finite(right));
        let len = self.mask + 1;
        #[allow(clippy::cast_possible_truncation)]
        let slot = at as usize & self.mask;
        let [left_lane, right_lane] = &mut self.lanes;
        for (ring, value) in [
            (&mut self.mono, (left + right) * 0.5),
            (left_lane, left),
            (right_lane, right),
        ] {
            ring[slot] = value;
            ring[slot + len] = value;
        }
    }

    /// Step 1: the period of the newest YIN frame ending at `newest`.
    fn track(&mut self, newest: u64) {
        let yin = match self.mode {
            Latency::Normal => &mut self.normal,
            Latency::Low => &mut self.low,
        };
        let window = yin.window();
        #[allow(clippy::cast_possible_truncation)]
        let start = (newest + 1 - window as u64) as usize & self.mask;
        let rate = self.rate;
        self.period = yin
            .detect(&self.mono[start..start + window])
            .map(|(hz, _)| rate / hz);
    }

    /// Step 2: every mark whose reach has arrived at the trail.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn find_marks(&mut self, newest: u64) {
        let cursor = newest - self.figures.trail as u64;
        let Some(period) = self.period else {
            // Unvoiced: the run, if one was being marked, is over.
            self.guess = None;
            return;
        };
        let p = f64::from(period);
        let after_last = self.last_mark().map_or(0, |mark| mark.at + 1);
        let Some(mut guess) = self.guess else {
            // A run begins: its first mark on the peak of the period before the trail.
            let lo = (cursor + 1)
                .saturating_sub(p.round() as u64)
                .max(after_last);
            if lo <= cursor {
                let at = self.peak_between(lo, cursor + 1);
                self.run += 1;
                self.push(newest, at, period);
                self.guess = Some(at as f64 + p);
            }
            return;
        };
        let reach = (p * MARK_REACH).max(1.0);
        while guess + reach <= cursor as f64 {
            let last = self.last_mark().map_or(0, |mark| mark.at);
            let lo = ((guess - reach).round() as u64).max(last + 1);
            let hi = ((guess + reach).round() as u64 + 1).min(cursor + 1);
            if lo >= hi {
                break;
            }
            let at = self.peak_between(lo, hi);
            self.push(newest, at, period);
            guess = at as f64 + p;
        }
        self.guess = Some(guess);
    }

    /// The position of the largest sample of the mono fold in `lo..hi` (the first on a tie).
    fn peak_between(&self, lo: u64, hi: u64) -> u64 {
        #[allow(clippy::cast_possible_truncation)]
        let (start, len) = (lo as usize & self.mask, (hi - lo) as usize);
        lo + peak(&self.mono[start..start + len], 0, len) as u64
    }

    /// The mark with index `index` (of every mark ever found).
    fn mark(&self, index: u64) -> Mark {
        #[allow(clippy::cast_possible_truncation)]
        let slot = (index % MARKS as u64) as usize;
        self.marks[slot]
    }

    /// The newest mark, if any is kept.
    fn last_mark(&self) -> Option<Mark> {
        (self.written > 0).then(|| self.mark(self.written - 1))
    }

    /// A mark found at `at` in the current run: kept, and the voice heard as voiced from the
    /// run's previous mark to it (never before the sample being put out).
    fn push(&mut self, newest: u64, at: u64, period: f32) {
        let emitting = newest - self.figures.latency as u64;
        let from = match self.last_mark() {
            Some(last) if last.run == self.run => last.at,
            _ => at,
        };
        for position in from.max(emitting)..=at {
            #[allow(clippy::cast_possible_truncation)]
            let slot = position as usize & self.mask;
            self.heard[slot] = true;
        }
        #[allow(clippy::cast_possible_truncation)]
        let slot = (self.written % MARKS as u64) as usize;
        self.marks[slot] = Mark {
            at,
            period,
            run: self.run,
        };
        self.written += 1;
    }

    /// A grain's shape for a mark of `period` sung at `wanted` Hz.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn shape(&self, period: f32, wanted: f32) -> Shape {
        let heard = self.rate / period;
        let ratio = if wanted.is_finite() && wanted > 0.0 {
            (wanted / heard).clamp(MAX_RATIO.recip(), MAX_RATIO)
        } else {
            1.0
        };
        let link = if self.settings.link { ratio } else { 1.0 };
        let formant = (self.formant * link).clamp(MAX_RATIO.recip(), MAX_RATIO);
        // ⚠ Never wider than a period either side, read or laid: formants up read the offline
        // grain's two periods and lay them shorter; formants down lay two periods and read
        // fewer — never the next pulse along, which laid at another pace is an echo of it.
        let widest = formant.max(1.0);
        Shape {
            ratio,
            formant,
            half: ((period / widest).round() as usize).max(1),
            gain: (widest / ratio).sqrt(),
        }
    }

    /// Whether every sample a grain of `shape` around `mark` reads has arrived by `newest`.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn read_in(mark: Mark, shape: Shape, newest: u64) -> bool {
        mark.at + (shape.half as f32 * shape.formant).ceil() as u64 + 2 <= newest
    }

    /// Steps 3 and 4: every synthesis mark whose grain can be laid now, laid.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn lay_grains(&mut self, newest: u64, steer: &mut dyn FnMut(f32, u64) -> f32) {
        let emitting = newest - self.figures.latency as u64;
        loop {
            let oldest = self.written.saturating_sub(MARKS as u64);
            self.near = self.near.max(oldest);
            let Some(s) = self.next else {
                // A run not yet sung: start it at its first mark.
                let Some(first) =
                    (self.near..self.written).find(|&i| self.mark(i).run > self.sung_run)
                else {
                    self.near = self.written;
                    return;
                };
                let mark = self.mark(first);
                self.near = first;
                self.sung_run = mark.run;
                self.next = Some(mark.at as f64);
                continue;
            };
            let run = self.sung_run;
            // The mark nearest `s` in its run, of those found.
            while self.near + 1 < self.written {
                let (here, after) = (self.mark(self.near), self.mark(self.near + 1));
                if after.run != run || (after.at as f64 - s).abs() > (s - here.at as f64).abs() {
                    break;
                }
                self.near += 1;
            }
            let mark = self.mark(self.near);
            let later = self.near + 1 < self.written && self.mark(self.near + 1).run == run;
            let open = self.guess.is_some() && self.run == run;
            let period = f64::from(mark.period);
            if !later && !open && s > mark.at as f64 + 0.5 * period {
                // The run has been sung to its end.
                self.next = None;
                self.wanted = None;
                continue;
            }
            // No mark still to come can lie nearer `s` than this one.
            let reach = (period * MARK_REACH).max(1.0);
            let settled = later || !open || s <= mark.at as f64 + 0.5 * (period - reach);
            let to = s.round() as u64;
            let at = to.saturating_sub(self.origin());
            let wanted = self.wanted_for(self.near, at, steer);
            let shape = self.shape(mark.period, wanted);
            let ready = settled && Self::read_in(mark, shape, newest);
            if !ready && to.saturating_sub(shape.half as u64) > emitting + 1 {
                // Neither settled nor due: wait for more of the voice.
                return;
            }
            // The nearest mark whose grain has wholly arrived, from this one back — the steer
            // asked again for a mark other than the one it was asked for, so that a grain is
            // sung at the pitch asked of its own (a shift by nothing moves nothing).
            let mut index = self.near;
            let chosen = loop {
                let candidate = self.mark(index);
                if candidate.run != run {
                    break None;
                }
                if Self::read_in(candidate, self.shape(candidate.period, wanted), newest) {
                    let wanted = self.wanted_for(index, at, steer);
                    let fitted = self.shape(candidate.period, wanted);
                    break Self::read_in(candidate, fitted, newest)
                        .then_some((index, candidate, fitted));
                }
                if index <= oldest {
                    break None;
                }
                index -= 1;
            };
            let (laid, step) = if let Some((index, from, fitted)) = chosen {
                // ⛔ **At a ratio of exactly 1 the grain goes back where it came from**, and the
                // next is looked for a period on: the synthesis marks ride the analysis marks, so
                // a voice whose formants alone move (or nothing at all) never drifts from the dry
                // a Mix blends it with. A ratio off 1 has no such place: its pulses come at their
                // own pace.
                let locked = fitted.ratio == 1.0 && index == self.near;
                let to = if locked { from.at } else { to };
                self.add_grain(from.at, to, fitted, emitting);
                self.last = Reading {
                    voiced: true,
                    heard_hz: self.rate / from.period,
                    sung_hz: self.rate / from.period * fitted.ratio,
                    formant: fitted.formant,
                };
                let laid = if locked { to as f64 } else { s };
                (laid, f64::from(from.period / fitted.ratio))
            } else {
                (s, period / f64::from(shape.ratio))
            };
            // ⚠ Always forward, so no synthesis mark is ever laid twice.
            self.next = Some((laid + step.max(1.0)).max(s + 1.0));
            self.wanted = None;
        }
    }

    /// The pitch the steer wants sung at the voice's sample `at` by the mark with index `index`,
    /// asked once per synthesis mark and mark.
    fn wanted_for(&mut self, index: u64, at: u64, steer: &mut dyn FnMut(f32, u64) -> f32) -> f32 {
        match self.wanted {
            Some((asked, wanted)) if asked == index => wanted,
            _ => {
                let wanted = steer(self.rate / self.mark(index).period, at);
                self.wanted = Some((index, wanted));
                wanted
            }
        }
    }

    /// One grain: every channel around `from` under a Hann window, laid `shape.formant` times as
    /// fast as it is read, scaled by `shape.gain` and added to the moved voice around `to` —
    /// never before `emitting`, which is already out — and what it covers marked moved, if it
    /// moves the voice.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )]
    fn add_grain(&mut self, from: u64, to: u64, shape: Shape, emitting: u64) {
        let half = shape.half as u64;
        let step = PI / shape.half as f32;
        let formant = f64::from(shape.formant);
        let moves = shape.moves();
        for position in to.saturating_sub(half).max(emitting)..=to + half {
            let offset = position as i64 - to as i64;
            let weight = shape.gain * 0.5 * (1.0 + (step * offset as f32).cos());
            let slot = position as usize & self.mask;
            self.moved[slot] |= moves;
            if shape.formant == 1.0 {
                // ⛔ The offline grain, sample for sample.
                let source = (from as i64 + offset) as usize & self.mask;
                for (wet, lane) in self.wet.iter_mut().zip(&self.lanes) {
                    wet[slot] += weight * lane[source];
                }
            } else {
                let at = from as f64 + offset as f64 * formant;
                let base = at.floor();
                let fraction = (at - base) as f32;
                let start = (base as u64 - 1) as usize & self.mask;
                for (wet, lane) in self.wet.iter_mut().zip(&self.lanes) {
                    wet[slot] += weight * hermite(&lane[start..start + 4], fraction);
                }
            }
        }
    }

    /// Step 5: the sample `latency` behind `newest`, the moved voice faded over the dry by
    /// whether it lies in a voiced run; its ring slots emptied for their next turn.
    fn emit(&mut self, newest: u64) -> [f32; 2] {
        let at = newest - self.figures.latency as u64;
        #[allow(clippy::cast_possible_truncation)]
        let slot = at as usize & self.mask;
        let voiced = std::mem::take(&mut self.heard[slot]);
        let moved = std::mem::take(&mut self.moved[slot]);
        let target = if voiced && moved { 1.0 } else { 0.0 };
        if self.amount < target {
            self.amount = (self.amount + self.fade_step).min(target);
        } else if self.amount > target {
            self.amount = (self.amount - self.fade_step).max(target);
        }
        let amount = self.amount;
        let mut out = [0.0; 2];
        for ((sample, wet), lane) in out.iter_mut().zip(&mut self.wet).zip(&self.lanes) {
            let dry = lane[slot];
            let moved = std::mem::take(&mut wet[slot]);
            *sample = if amount <= 0.0 {
                dry
            } else if amount >= 1.0 {
                moved
            } else {
                dry + (moved - dry) * amount
            };
        }
        self.reading = if voiced {
            self.last
        } else {
            Reading::default()
        };
        out
    }
}

/// The four-point, third-order Hermite (Catmull-Rom) read between `taps[1]` and `taps[2]`, `t` of
/// the way (0…1).
fn hermite(taps: &[f32], t: f32) -> f32 {
    let (before, here, after, beyond) = (taps[0], taps[1], taps[2], taps[3]);
    let slope = 0.5 * (after - before);
    let curve = before - 2.5 * here + 2.0 * after - 0.5 * beyond;
    let bend = 0.5 * (beyond - before) + 1.5 * (here - after);
    ((bend * t + curve) * t + slope) * t + here
}

#[cfg(test)]
mod tests;
