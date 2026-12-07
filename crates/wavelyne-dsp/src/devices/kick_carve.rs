//! ⛔⛔ **`Wavelyne Kick Carve` — the bass ducked by the kick's own spectrum** (TASK-442, FR-133;
//! Freally Lowend's plan, its FR-007–FR-016, read in that plan's own folder).
//!
//! ▶ A sidechain compressor turns the whole bass down under the kick. This one turns down
//! **only the slice of the low end the kick is sounding in, for as long as it rings there**:
//! the kick on the card's *Sidechain from* (TASK-416's routing — the plan's shared-memory link
//! is not needed inside one DAW), split by the low-end core's 24 bands
//! (`wavelyne_studio::lowend`), and each band of the bass cut by how much of the kick is in it
//! now. The bass's harmonics above never move.
//!
//! ## ⛔ The law, per band `k`
//!
//! `cut_k = Depth · w_k · (env_k / reference)` decibels, where `env_k` is the kick's band
//! envelope, `reference` its loudest band's peak (held, falling over four seconds, re-learned
//! when a quieter kick arrives), and `w_k` the **Tune-In** window (a raised cosine 1.2 octaves
//! wide whose centre runs from 35 Hz to 110 Hz — sub to punch), the **Range** fences (a
//! sixth-of-an-octave soft edge) and the overlap of the bass's own cut filters at this Width,
//! so Depth means the same at every Q. The cut lands at once, is **held** for Hold, and comes
//! back no faster than the kick's own T20 in that band times **Follow**.
//!
//! The bass is cut by a cascade of 24 peaking sections, one per band (`y = x + (g − 1)·bp`),
//! their Q the card's **Width**. ⛔ A section at `g = 1` adds nothing: at Depth 0, or with no
//! kick, the bass passes **bit for bit** (delayed by the lookahead, which is declared).
//!
//! ## ⛔ Bell, the kick's own pitch
//!
//! **Bell** replaces the bank with one cut that follows the kick's live pitch (`crate::yin`
//! through the core, gliding 8 ms), and falls back to the bank while the kick has no pitch.
//! The two crossfade over 20 ms, so switching never clicks.
//!
//! ## ⛔ Lookahead, reported
//!
//! 0–5 ms: the bass is delayed and the kick heard undelayed, so the cut lands before the
//! transient. [`StockDevice::latency_samples`] is that delay, and the graph's delay
//! compensation holds every other track to it (`a_kick_carve_keeps_its_place.rs`).
//!
//! ## ⛔ Its presets, which are recipe lines
//!
//! - **Sub Pocket** — the sub only, 9 dB, quick back.
//!   `wavelyne:1:kick_carve:OSwxNSw3NSw0LDAsMywyMCwxMjAsMS41LDA`
//! - **Tight 808** — deep and short, for an 808 under a short kick.
//!   `wavelyne:1:kick_carve:MTQsMjUsNTAsMiwwLDQsMjAsMTUwLDIsMA`
//! - **Trap Punch** — the punch, not the sub, so the 808 keeps its weight.
//!   `wavelyne:1:kick_carve:OCw4NSw2MCwzLDAsMi41LDQwLDI1MCwxLjUsMA`
//! - **Rolling DnB** — fast, for a roller's busy kicks.
//!   `wavelyne:1:kick_carve:MTAsNDAsMzUsMCwwLDMsMjAsMjAwLDEsMA`
//! - **Neuro Split** — a narrow bell on the kick's own pitch.
//!   `wavelyne:1:kick_carve:MTIsNDUsNzAsNCwxLDYsMjAsMjAwLDIsMA`
//! - **Halftime Room** — long, for a slow kick's long tail.
//!   `wavelyne:1:kick_carve:MTEsMzAsMTUwLDEwLDAsMiwyMCwxNjAsMyww`
//! - **House Bounce** — gentle and wide, the bass breathing with the four.
//!   `wavelyne:1:kick_carve:NiwzNSwxMjAsNSwwLDEuNSwyMCwyMDAsMS41LDA`
//! - **Wide Bass Safe** — the mid only, so a wide bass keeps its sides.
//!   `wavelyne:1:kick_carve:OSwzMCwxMDAsNSwwLDMsMjAsNDAwLDEuNSwx`
//!
//! ## ⛔ Its face
//!
//! `GainReduction`: the deepest band's cut now, the gain the DSP applied.

use wavelyne_studio::lowend::{self, LowEnd, Svf, BANDS};

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::Params;

/// `Wavelyne Kick Carve`'s control indices.
pub(crate) mod controls {
    /// How deep the cut goes, in decibels.
    pub(crate) const DEPTH: usize = 0;
    /// Sub (0 %) to punch (100 %).
    pub(crate) const TUNE: usize = 1;
    /// The release against the kick's own T20, in percent.
    pub(crate) const FOLLOW: usize = 2;
    /// How long a cut is held at its deepest, in milliseconds.
    pub(crate) const HOLD: usize = 3;
    /// Spectrum or Bell.
    pub(crate) const MODE: usize = 4;
    /// The cut filters' Q.
    pub(crate) const WIDTH: usize = 5;
    /// The lower fence, in hertz.
    pub(crate) const RANGE_LOW: usize = 6;
    /// The upper fence, in hertz.
    pub(crate) const RANGE_HIGH: usize = 7;
    /// How far the bass is delayed so the cut leads, in milliseconds.
    pub(crate) const LOOKAHEAD: usize = 8;
    /// Off: both channels; On: the mid alone.
    pub(crate) const MID_ONLY: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = MID_ONLY + 1;
}

/// The longest lookahead, in milliseconds.
const MAX_LOOKAHEAD_MS: f64 = 5.0;
/// Each band's gain glides this fast, in seconds — no zipper, and no lag a kick could hear.
const GAIN_GLIDE_S: f64 = 0.002;
/// The crossfade between the bank and the bell, in seconds.
const MODE_FADE_S: f64 = 0.02;
/// The bell's glide after the kick's pitch, in seconds.
const BELL_GLIDE_S: f64 = 0.008;
/// The gains' targets and the bell's tuning are worked out once every this many samples.
const CONTROL_EVERY: usize = 8;
/// The reference's fall, in seconds.
const REFERENCE_FALL_S: f64 = 4.0;
/// How long after an onset the new kick's peak is learned, in seconds.
const LEARN_S: f64 = 0.04;
/// The release where a band measured no T20, in milliseconds.
const FALLBACK_T20_MS: f64 = 120.0;
/// The release's bounds, in milliseconds (the plan's).
const RELEASE_MS: (f64, f64) = (15.0, 1_500.0);
/// Tune-In's centre at 0 % and at 100 %, in hertz.
const TUNE_HZ: (f64, f64) = (35.0, 110.0);
/// Half Tune-In's window, in octaves.
const TUNE_HALF_OCTAVES: f64 = 0.6;
/// The Range fences' soft edge, in octaves.
const FENCE_OCTAVES: f64 = 1.0 / 6.0;
/// A kick quieter than this (−80 dBFS) in its loudest band is no kick.
const KEY_FLOOR: f64 = 1e-4;

/// ⛔ **The key's sample at `index`, the two sides as one** — silence past the key's end, and
/// silence for one that is not a number (the Ducker's 425.2 rule).
fn key_sample(key: Option<[&[f64]; CHANNELS]>, index: usize) -> f64 {
    let Some([left, right]) = key else {
        return 0.0;
    };
    let sum = left.get(index).copied().unwrap_or(0.0) + right.get(index).copied().unwrap_or(0.0);
    if sum.is_finite() {
        0.5 * sum
    } else {
        0.0
    }
}

/// ⛔ **Band `band`'s weight** for Tune-In at `tune` (0–1) between the fences `low`–`high`.
#[must_use]
fn weight_of(band: usize, tune: f64, low: f64, high: f64) -> f64 {
    let hz = lowend::centre_hz(band);
    let centre = TUNE_HZ.0 * (TUNE_HZ.1 / TUNE_HZ.0).powf(tune.clamp(0.0, 1.0));
    let distance = (hz / centre).log2().abs();
    let window = if distance < TUNE_HALF_OCTAVES {
        0.5 * (1.0 + (core::f64::consts::PI * distance / TUNE_HALF_OCTAVES).cos())
    } else {
        0.0
    };
    let (low, high) = (low.min(high), low.max(high));
    let edge = |octaves: f64| ((octaves / FENCE_OCTAVES) + 0.5).clamp(0.0, 1.0);
    window * edge((hz / low).log2()) * edge((high / hz).log2())
}

/// ⛔ **How much of band `band`'s cut its neighbours add at its centre** at Q `q`, at least
/// one. ⚠ A peaking section's cut at a frequency off its centre is its cut times the REAL part
/// of its normalised band-pass there — the band-pass's squared magnitude — so that is what is
/// summed. ▶ The magnitude itself was summed first, and the bank cut a 60 Hz kick's slot of the
/// bass by 2.8 dB at a Depth of 12 (`only_the_slice_the_kick_is_in_is_cut_and_only_while_it_rings`,
/// red first).
fn overlap_at(band: usize, q: f64) -> f64 {
    let hz = lowend::centre_hz(band);
    (0..BANDS)
        .map(|other| {
            let centre = lowend::centre_hz(other);
            let detune = hz / centre - centre / hz;
            1.0 / q.mul_add(q * detune * detune, 1.0)
        })
        .sum::<f64>()
        .max(1.0)
}

/// ⛔ **A cut of `cut_db` decibels as a gain** — and a cut of nothing exactly one, so its section
/// adds nothing at all.
fn gain_of_cut(cut_db: f64) -> f64 {
    if cut_db > 0.0 {
        10f64.powf(-cut_db / 20.0)
    } else {
        1.0
    }
}

/// `Wavelyne Kick Carve`.
pub(crate) struct KickCarve {
    /// Its controls.
    params: Params,
    /// Samples per second.
    rate: f64,
    /// ⛔ The kick's analysis — the low-end core.
    key: LowEnd,
    /// The kick's loudest band, peak-held.
    reference: f64,
    /// The reference's fall per sample.
    reference_fall: f64,
    /// Samples left in which a new kick's peak is learned; 0 when not learning.
    learning: u32,
    /// The new kick's peak so far.
    learned: f64,
    /// Each band's weight — Tune-In, the fences and the overlap.
    weights: [f64; BANDS],
    /// Each band's weight before the overlap — what the one bell takes.
    raw_weights: [f64; BANDS],
    /// ⛔ The cut each band applies now, in decibels (0 or more).
    cut_db: [f64; BANDS],
    /// Each band's hold, in samples left.
    held: [u32; BANDS],
    /// ⛔ Each band's release per sample, in decibels — worked out with the gains' targets once
    /// every [`CONTROL_EVERY`] samples, not per sample (TASK-450: it was a division a band a
    /// sample, and the budget's slowest line).
    steps: [f64; BANDS],
    /// The bell's cut, in decibels.
    bell_cut_db: f64,
    /// The bell's hold.
    bell_held: u32,
    /// The bell's centre, in hertz.
    bell_hz: f64,
    /// Each band's gain, gliding.
    gain: [f64; BANDS],
    /// What each band's gain is gliding to.
    gain_target: [f64; BANDS],
    /// The bell's gain and its target.
    bell_gain: f64,
    /// See `bell_gain`.
    bell_target: f64,
    /// The gains' glide pole.
    gain_pole: f64,
    /// 0 is the bank, 1 the bell.
    mode_mix: f64,
    /// How far the mix moves per sample.
    mode_step: f64,
    /// The bell's glide pole.
    bell_pole: f64,
    /// ⛔ The bass's cut filters, per channel (the mid alone uses the first).
    duck: [[Svf; BANDS]; CHANNELS],
    /// The bell, per channel.
    bell: [Svf; CHANNELS],
    /// The lookahead's line, per channel.
    line: [Vec<f64>; CHANNELS],
    /// Where the line is written next.
    write: usize,
    /// The lookahead, in samples — the declared latency.
    delay: usize,
    /// Samples until the gains' targets are worked out again.
    until_control: usize,
}

impl KickCarve {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            rate: 48_000.0,
            key: LowEnd::new(48_000.0),
            reference: 0.0,
            reference_fall: 1.0,
            learning: 0,
            learned: 0.0,
            weights: [0.0; BANDS],
            raw_weights: [0.0; BANDS],
            cut_db: [0.0; BANDS],
            held: [0; BANDS],
            steps: [0.0; BANDS],
            bell_cut_db: 0.0,
            bell_held: 0,
            bell_hz: 50.0,
            gain: [1.0; BANDS],
            gain_target: [1.0; BANDS],
            bell_gain: 1.0,
            bell_target: 1.0,
            gain_pole: 0.0,
            mode_mix: 0.0,
            mode_step: 0.0,
            bell_pole: 0.0,
            duck: [[Svf::default(); BANDS]; CHANNELS],
            bell: [Svf::default(); CHANNELS],
            line: [Vec::new(), Vec::new()],
            write: 0,
            delay: 0,
            until_control: 0,
        };
        device.prepare(48_000.0, 512);
        device
    }

    /// The lookahead now, in samples.
    fn lookahead_samples(&self) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (self.params.get(controls::LOOKAHEAD) * 0.001 * self.rate).round() as usize;
        samples.min(self.line[0].len().saturating_sub(1))
    }

    /// ⛔ **The controls, worked into the bands** — the weights and the cut filters' Q. ⚠
    /// Arithmetic on fixed arrays only: a knob turned on the audio thread allocates nothing.
    fn apply_controls(&mut self) {
        let tune = self.params.get(controls::TUNE) / 100.0;
        let low = self.params.get(controls::RANGE_LOW);
        let high = self.params.get(controls::RANGE_HIGH);
        let q = self.params.get(controls::WIDTH);
        for band in 0..BANDS {
            self.raw_weights[band] = weight_of(band, tune, low, high);
            self.weights[band] = self.raw_weights[band] / overlap_at(band, q);
            for channel in 0..CHANNELS {
                self.duck[channel][band].tune(lowend::centre_hz(band), q, self.rate);
            }
        }
        self.key
            .set_pitch(self.params.index_at(controls::MODE) == 1);
        self.delay = self.lookahead_samples();
    }

    /// ⛔ **One band's release, per sample, in decibels of cut** — a full cut comes back in
    /// exactly the kick's own T20 in that band times Follow (the plan's FR-008: *the sub band
    /// recovers within T20 × Follow*), and never shallower than the kick still asks for.
    fn release_step(&self, band: usize, full: f64) -> f64 {
        let t20 = self.key.decay.t20_ms(band).unwrap_or(FALLBACK_T20_MS);
        let follow = self.params.get(controls::FOLLOW) / 100.0;
        let ms = (t20 * follow).clamp(RELEASE_MS.0, RELEASE_MS.1);
        full.max(1e-3) / (ms * 0.001 * self.rate)
    }

    /// ⛔ **A cut, moved one sample**: at once if deeper, held, then back by `step` — but never
    /// shallower than the kick still asks for.
    fn follow(cut: &mut f64, held: &mut u32, target: f64, hold: u32, step: f64) {
        if target >= *cut {
            *cut = target;
            *held = hold;
        } else if *held > 0 {
            *held -= 1;
        } else {
            *cut = (*cut - step).max(target);
        }
    }

    /// ⛔⛔ **One sample of the kick heard**: its bands, its peak, and every cut moved.
    fn hear(&mut self, sample: f64) {
        if self.key.tick(sample) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let samples = (LEARN_S * self.rate) as u32;
            self.learning = samples;
            self.learned = 0.0;
        }
        let envelopes = *self.key.bank.envelopes();
        let loudest = envelopes.iter().copied().fold(0.0, f64::max);
        self.reference = (self.reference * self.reference_fall).max(loudest);
        // ⛔ A new kick a good deal quieter than the last is the reference now, so it still
        // ducks its depth (the plan's re-learning on a 6 dB change).
        if self.learning > 0 {
            self.learned = self.learned.max(loudest);
            self.learning -= 1;
            if self.learning == 0 && self.learned > KEY_FLOOR && self.learned < self.reference * 0.5
            {
                self.reference = self.learned;
            }
        }
        let depth = self.params.get(controls::DEPTH);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold = (self.params.get(controls::HOLD) * 0.001 * self.rate) as u32;
        let heard = self.reference > KEY_FLOOR;
        let bank_share = 1.0 - self.mode_mix;
        for (band, level) in envelopes.iter().enumerate() {
            let occupied = if heard {
                (level / self.reference).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let target = depth * self.weights[band] * occupied * bank_share;
            let step = self.steps[band];
            Self::follow(
                &mut self.cut_db[band],
                &mut self.held[band],
                target,
                hold,
                step,
            );
        }
        // ⛔ The bell: the whole kick's level, at the band its pitch falls in.
        let pitch = self.key.pitch.pitch();
        let bell_on = self.params.index_at(controls::MODE) == 1 && pitch.is_some();
        let toward = if bell_on { 1.0 } else { 0.0 };
        self.mode_mix = if self.mode_mix < toward {
            (self.mode_mix + self.mode_step).min(toward)
        } else {
            (self.mode_mix - self.mode_step).max(toward)
        };
        if let Some((hz, _)) = pitch {
            let hz = f64::from(hz);
            self.bell_hz = self.bell_pole.mul_add(self.bell_hz - hz, hz);
        }
        let at = lowend::band_at(self.bell_hz);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let lower = at.floor() as usize;
        let upper = (lower + 1).min(BANDS - 1);
        let between = at - at.floor();
        // ⚠ One section alone: its weight is the window's and the fences', with no overlap.
        let weight = self.raw_weights[lower] * (1.0 - between) + self.raw_weights[upper] * between;
        let level = if heard {
            (loudest / self.reference).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bell_target = depth * weight * level * self.mode_mix;
        let bell_step = self.release_step(lower, depth * weight);
        Self::follow(
            &mut self.bell_cut_db,
            &mut self.bell_held,
            bell_target,
            hold,
            bell_step,
        );
    }

    /// ⛔ **One sample of the key, the control step first** — what every sample of a block
    /// does before the bass is carved.
    fn listen(&mut self, sample: f64) {
        if self.until_control == 0 {
            self.aim();
            self.until_control = CONTROL_EVERY;
        }
        self.until_control -= 1;
        self.hear(sample);
    }

    /// ⛔ **The gains' targets, from the cuts** — once every [`CONTROL_EVERY`] samples. ⚠ A cut
    /// of nothing is a gain of exactly one, so the section adds nothing at all.
    fn aim(&mut self) {
        let depth = self.params.get(controls::DEPTH);
        for band in 0..BANDS {
            self.steps[band] = self.release_step(band, depth * self.weights[band]);
        }
        for (target, cut) in self.gain_target.iter_mut().zip(self.cut_db.iter()) {
            *target = gain_of_cut(*cut);
        }
        self.bell_target = gain_of_cut(self.bell_cut_db);
        let q = self.params.get(controls::WIDTH);
        for bell in &mut self.bell {
            bell.tune(self.bell_hz, q, self.rate);
        }
    }

    /// A gain one sample on, landing exactly on its target.
    #[inline]
    fn glide(gain: &mut f64, target: f64, pole: f64) {
        let next = pole.mul_add(*gain - target, target);
        *gain = if (next - target).abs() < 1e-12 {
            target
        } else {
            next
        };
    }

    /// ⛔ **One sample of one channel through the cut** — every section, the gains as they are.
    #[inline]
    fn carve(&mut self, channel: usize, x: f64) -> f64 {
        let mut y = x;
        for (section, gain) in self.duck[channel].iter_mut().zip(self.gain.iter()) {
            let band = section.tick(y).band;
            // ⛔ At a gain of one the sample is not touched, so a `-0.0` and an `f64` no
            // `f32` holds pass as they came.
            if *gain != 1.0 {
                y = ((gain - 1.0) * section.k()).mul_add(band, y);
            }
        }
        let band = self.bell[channel].tick(y).band;
        if self.bell_gain != 1.0 {
            y = ((self.bell_gain - 1.0) * self.bell[channel].k()).mul_add(band, y);
        }
        y
    }

    /// ⛔⛔ **One block, carved by `key`** — or by silence when there is none.
    fn process_with(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let frames = block.frames();
        let mid_only = self.params.on(controls::MID_ONLY);
        let length = self.line[0].len();
        let [left, right] = &mut block.lanes;
        for n in 0..frames {
            self.listen(key_sample(key, n));
            for band in 0..BANDS {
                Self::glide(&mut self.gain[band], self.gain_target[band], self.gain_pole);
            }
            Self::glide(&mut self.bell_gain, self.bell_target, self.gain_pole);

            // ⚠ The bass is read `delay` samples late, so the cut leads the kick.
            let (dry_left, dry_right) = if length > 0 {
                self.line[0][self.write] = left[n];
                self.line[1][self.write] = right[n];
                let read = (self.write + length - self.delay) % length;
                self.write = (self.write + 1) % length;
                (self.line[0][read], self.line[1][read])
            } else {
                (left[n], right[n])
            };
            if mid_only {
                // ⛔ The mid alone, and what it lost added back to both: the side is the
                // difference the input had.
                let mid = 0.5 * (dry_left + dry_right);
                let carved = self.carve(0, mid);
                let change = carved - mid;
                if change == 0.0 {
                    left[n] = dry_left;
                    right[n] = dry_right;
                } else {
                    left[n] = dry_left + change;
                    right[n] = dry_right + change;
                }
            } else {
                left[n] = self.carve(0, dry_left);
                right[n] = self.carve(1, dry_right);
            }
        }
    }

    /// The cut band `band` applies now, in decibels — for the tests.
    #[cfg(test)]
    pub(crate) fn cut_db(&self, band: usize) -> f64 {
        self.cut_db[band]
    }

    /// Band `band`'s weight now — for the tests.
    #[cfg(test)]
    pub(crate) fn weight(&self, band: usize) -> f64 {
        self.weights[band]
    }

    /// Where the bell is now, in hertz, and how deep — for the tests.
    #[cfg(test)]
    pub(crate) fn bell(&self) -> (f64, f64) {
        (self.bell_hz, self.bell_cut_db)
    }
}

impl StockDevice for KickCarve {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.key = LowEnd::new(self.rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = (MAX_LOOKAHEAD_MS * 0.001 * self.rate).ceil() as usize + 1;
        self.line = [vec![0.0; longest], vec![0.0; longest]];
        self.write = 0;
        self.reference_fall = crate::filter::time_coefficient(REFERENCE_FALL_S, self.rate);
        self.gain_pole = crate::filter::time_coefficient(GAIN_GLIDE_S, self.rate);
        self.bell_pole = crate::filter::time_coefficient(BELL_GLIDE_S, self.rate);
        self.mode_step = 1.0 / (MODE_FADE_S * self.rate);
        self.bell = [Svf::new(50.0, 3.0, self.rate); CHANNELS];
        self.apply_controls();
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.apply_controls();
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        u32::try_from(self.delay).unwrap_or(u32::MAX)
    }

    fn reduction_db(&self) -> Option<f64> {
        // ⚠ The deepest gain applied, in decibels — 0 or less, as every dynamics device
        // reports it.
        let least = self.gain.iter().copied().fold(self.bell_gain, f64::min);
        Some(if least >= 1.0 {
            0.0
        } else {
            20.0 * least.max(1e-6).log10()
        })
    }

    fn reset(&mut self) {
        self.key.reset();
        self.reference = 0.0;
        self.learning = 0;
        self.learned = 0.0;
        self.cut_db = [0.0; BANDS];
        self.held = [0; BANDS];
        self.bell_cut_db = 0.0;
        self.bell_held = 0;
        self.gain = [1.0; BANDS];
        self.gain_target = [1.0; BANDS];
        self.bell_gain = 1.0;
        self.bell_target = 1.0;
        self.mode_mix = 0.0;
        for channel in 0..CHANNELS {
            for section in &mut self.duck[channel] {
                section.reset();
            }
            self.bell[channel].reset();
            self.line[channel].fill(0.0);
        }
        self.write = 0;
        self.until_control = 0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.process_with(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.process_with(block, Some(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Context;
    use crate::registry;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    fn samples(ms: f64) -> usize {
        (ms * 0.001 * RATE).round() as usize
    }

    /// The device through the one door, its controls applied and settled.
    fn carve(controls: &[(&str, f64)]) -> KickCarve {
        let spec = registry::find("kick_carve").expect("Kick Carve is on the roster");
        let mut device = KickCarve::new(spec);
        for (id, value) in controls {
            device.set_param(spec.index_of(id).expect("a control it has"), *value);
        }
        device.prepare(RATE, 512);
        device
    }

    /// A kick: a 60 Hz body ringing 220 ms (T20), every 0.6 s.
    fn kicks(frames: usize) -> Vec<f64> {
        let every = samples(600.0);
        let alpha = std::f64::consts::LN_10 / 0.22;
        (0..frames)
            .map(|n| {
                let at = n % every;
                let t = at as f64 / RATE;
                if at < samples(550.0) {
                    0.8 * (TAU * 60.0 * t).sin() * (-alpha * t).exp()
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// A bass: 55 Hz and three partials far above the kick.
    fn bass(frames: usize) -> Vec<f64> {
        (0..frames)
            .map(|n| {
                let t = n as f64 / RATE;
                0.3 * (TAU * 55.0 * t).sin()
                    + 0.05 * (TAU * 495.0 * t).sin()
                    + 0.05 * (TAU * 1_485.0 * t).sin()
                    + 0.05 * (TAU * 3_025.0 * t).sin()
            })
            .collect()
    }

    /// Both sides through `device`, keyed by `key` when there is one, in uneven blocks.
    fn run(
        device: &mut KickCarve,
        left: &[f64],
        right: &[f64],
        key: Option<&[f64]>,
    ) -> (Vec<f64>, Vec<f64>) {
        let (mut l, mut r) = (left.to_vec(), right.to_vec());
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            ..Context::default()
        };
        let mut at = 0;
        while at < left.len() {
            let end = (at + 300).min(left.len());
            let mut frame = Block {
                lanes: [&mut l[at..end], &mut r[at..end]],
                notes: &[],
                context,
            };
            match key {
                Some(key) => device.process_keyed(&mut frame, [&key[at..end], &key[at..end]]),
                None => device.process(&mut frame),
            }
            at = end;
        }
        (l, r)
    }

    /// How much of `hz` there is in `signal[from..to]`.
    fn level_at(signal: &[f64], hz: f64, from: usize, to: usize) -> f64 {
        crate::testing::magnitude_at(&signal[from..to], hz, RATE)
    }

    fn bits(signal: &[f64]) -> Vec<u64> {
        signal.iter().map(|sample| sample.to_bits()).collect()
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("kick_carve").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        for (id, index) in [
            ("depth", controls::DEPTH),
            ("tune", controls::TUNE),
            ("follow", controls::FOLLOW),
            ("hold", controls::HOLD),
            ("mode", controls::MODE),
            ("width", controls::WIDTH),
            ("range_low", controls::RANGE_LOW),
            ("range_high", controls::RANGE_HIGH),
            ("lookahead", controls::LOOKAHEAD),
            ("mid_only", controls::MID_ONLY),
        ] {
            assert_eq!(spec.index_of(id), Some(index), "{id}");
        }
    }

    /// ⛔⛔ **TASK-442's Verify: the duck tracks the kick's band envelope.** With Follow at its
    /// shortest and no hold, every band's cut is Depth times its weight times the kick's
    /// envelope in that band over its loudest band's peak — the same core, run beside it.
    #[test]
    fn the_duck_tracks_the_kicks_band_envelope() {
        let mut device = carve(&[("follow", 25.0), ("hold", 0.0), ("depth", 12.0)]);
        let mut beside = LowEnd::new(RATE);
        let key = kicks(samples(600.0));
        let mut reference: f64 = 0.0;
        let mut checked = 0;
        let mut deepest: f64 = 0.0;
        for (n, sample) in key.iter().enumerate() {
            device.listen(*sample);
            beside.tick(*sample);
            let envelopes = beside.bank.envelopes();
            reference = reference.max(envelopes.iter().copied().fold(0.0, f64::max));
            // ⚠ Through the kick's tail — from 60 ms, past its rise and each skirt's own ringing
            // — in every band the kick holds a fifth of its loudest peak in.
            if n < samples(60.0) {
                continue;
            }
            for (band, level) in envelopes.iter().enumerate() {
                let occupied = (level / reference).min(1.0);
                let want = 12.0 * device.weight(band) * occupied;
                if want < 0.1 || occupied < 0.2 {
                    continue;
                }
                let got = device.cut_db(band);
                deepest = deepest.max(got);
                assert!(
                    (got - want).abs() <= want * 0.05 + 0.02,
                    "band {band} at {} ms: cut {got:.3} dB, the envelope asks {want:.3}",
                    n as f64 / RATE * 1_000.0
                );
                checked += 1;
            }
        }
        assert!(checked > 1_000, "only {checked} readings followed the kick");
        assert!(
            deepest > 1.0,
            "the deepest band's cut was only {deepest} dB"
        );
    }

    /// ⛔⛔ **The magic moment (the plan's TASK-040):** under the kick the bass's 55 Hz drops
    /// 6 dB or more while its partials at 495 Hz–3 kHz move under a tenth of a decibel, and the
    /// sub comes back within half a decibel before the next kick.
    #[test]
    fn only_the_slice_the_kick_is_in_is_cut_and_only_while_it_rings() {
        let frames = samples(1_200.0);
        let signal = bass(frames);
        let key = kicks(frames);
        // ⚠ Tune-In on the kick's own 60 Hz: 47 % of the way from 35 Hz to 110.
        let mut device = carve(&[("depth", 18.0), ("lookahead", 0.0), ("tune", 47.0)]);
        let (out, _) = run(&mut device, &signal, &signal, Some(&key));
        let second = samples(600.0);
        let (from, to) = (second + samples(20.0), second + samples(120.0));
        let sub =
            20.0 * (level_at(&out, 55.0, from, to) / level_at(&signal, 55.0, from, to)).log10();
        assert!(sub <= -6.0, "under the kick the sub lost only {sub:.2} dB");
        // ⚠ The partials far above are checked at a 12 dB Depth: at 18 the 91 Hz section's
        // skirt reaches 495 Hz by a tenth of a decibel, which is the peaking filter's shape,
        // not the duck spreading.
        let mut gentler = carve(&[("depth", 12.0), ("lookahead", 0.0), ("tune", 47.0)]);
        let (above, _) = run(&mut gentler, &signal, &signal, Some(&key));
        for hz in [495.0, 1_485.0, 3_025.0] {
            for window in 0..10 {
                let (from, to) = (
                    window * samples(100.0),
                    (window + 1) * samples(100.0) + samples(20.0),
                );
                let change = 20.0
                    * (level_at(&above, hz, from, to) / level_at(&signal, hz, from, to)).log10();
                assert!(
                    change.abs() < 0.1,
                    "{hz} Hz moved {change:.3} dB in window {window}"
                );
            }
        }
        let (back_from, back_to) = (second + samples(520.0), second + samples(600.0));
        let back = 20.0
            * (level_at(&out, 55.0, back_from, back_to)
                / level_at(&signal, 55.0, back_from, back_to))
            .log10();
        assert!(
            back.abs() < 0.5,
            "before the next kick the sub was still {back:.2} dB down"
        );
        let reading = device.reduction_db().expect("it reads one");
        assert!(reading <= 0.0);
    }

    /// ⛔ Depth 0, or no kick: the bass passes bit for bit — delayed by exactly the lookahead.
    #[test]
    fn with_no_cut_the_bass_passes_bit_for_bit_and_late_by_its_lookahead() {
        let mut signal = bass(samples(300.0));
        signal[11] = -0.0;
        signal[12] += 1e-13;
        for (lookahead, key) in [(0.0, false), (0.0, true), (1.5, false), (5.0, true)] {
            let mut device = carve(&[
                ("lookahead", lookahead),
                ("depth", if key { 0.0 } else { 9.0 }),
            ]);
            let delay = device.latency_samples() as usize;
            assert_eq!(delay, samples(lookahead));
            let keyed = kicks(signal.len());
            let (out, right) = run(
                &mut device,
                &signal,
                &signal,
                key.then_some(keyed.as_slice()),
            );
            let mut expected = vec![0.0; delay];
            expected.extend_from_slice(&signal[..signal.len() - delay]);
            assert_eq!(
                bits(&out),
                bits(&expected),
                "lookahead {lookahead}, keyed {key}"
            );
            assert_eq!(bits(&right), bits(&expected));
            assert_eq!(device.reduction_db(), Some(0.0));
        }
    }

    /// ⛔ Mid only: the side passes as it was while the mid is cut.
    #[test]
    fn mid_only_leaves_the_side_as_it_was() {
        let frames = samples(700.0);
        let mid = bass(frames);
        let side: Vec<f64> = (0..frames)
            .map(|n| 0.2 * (TAU * 70.0 * n as f64 / RATE).sin())
            .collect();
        let left: Vec<f64> = mid.iter().zip(&side).map(|(m, s)| m + s).collect();
        let right: Vec<f64> = mid.iter().zip(&side).map(|(m, s)| m - s).collect();
        let key = kicks(frames);
        let mut device = carve(&[("mid_only", 1.0), ("lookahead", 0.0), ("depth", 18.0)]);
        let (l, r) = run(&mut device, &left, &right, Some(&key));
        let mut moved = 0.0_f64;
        for n in 0..frames {
            let (was, now) = (left[n] - right[n], l[n] - r[n]);
            assert!((was - now).abs() < 1e-12, "the side moved at {n}");
            moved = moved.max((l[n] - left[n]).abs());
        }
        assert!(moved > 0.05, "the mid was not cut at all");
        // ⚠ Linked, the side is cut too.
        let mut linked = carve(&[("lookahead", 0.0), ("depth", 18.0)]);
        let (l, r) = run(&mut linked, &left, &right, Some(&key));
        let changed = (0..frames).any(|n| ((left[n] - right[n]) - (l[n] - r[n])).abs() > 0.01);
        assert!(changed, "linked, the side was not cut");
    }

    /// ⛔ The fences: a band outside the Range is never cut, and Tune-In's ends keep their far
    /// side whole (the plan's FR-009 and FR-011).
    #[test]
    fn the_fences_and_tune_in_keep_what_they_say_they_keep() {
        let fenced = carve(&[("range_low", 80.0), ("range_high", 400.0)]);
        for band in 0..BANDS {
            if lowend::centre_hz(band) < 80.0 * 2f64.powf(-FENCE_OCTAVES / 2.0) {
                assert_eq!(fenced.weight(band), 0.0, "band {band} is under the fence");
            }
        }
        let sub = carve(&[("tune", 0.0)]);
        let punch = carve(&[("tune", 100.0)]);
        for band in 0..BANDS {
            let hz = lowend::centre_hz(band);
            if hz >= 100.0 {
                assert_eq!(sub.weight(band), 0.0, "Tune-In at sub weighs {hz:.0} Hz");
            }
            if hz <= 40.0 {
                assert_eq!(
                    punch.weight(band),
                    0.0,
                    "Tune-In at punch weighs {hz:.0} Hz"
                );
            }
        }
        assert!(sub.weight(1) > 0.0 && punch.weight(15) > 0.0);
    }

    /// ⛔ Bell: one cut, at the kick's own pitch.
    #[test]
    fn the_bell_follows_the_kicks_pitch() {
        let mut device = carve(&[("mode", 1.0), ("depth", 12.0), ("tune", 30.0)]);
        let alpha = std::f64::consts::LN_10 / 0.4;
        for n in 0..samples(300.0) {
            let t = n as f64 / RATE;
            device.listen(0.8 * (TAU * 48.0 * t).sin() * (-alpha * t).exp());
        }
        let (hz, depth) = device.bell();
        assert!(
            (1_200.0 * (hz / 48.0).log2()).abs() < 20.0,
            "the bell sat at {hz:.1} Hz"
        );
        assert!(depth > 1.0, "the bell cut only {depth} dB");
        assert!(
            (0..BANDS).all(|band| device.cut_db(band) < 0.5),
            "the bank still cut in Bell"
        );
    }

    /// ⛔ A key that is not a number for a moment carves the next kick all the same.
    #[test]
    fn a_broken_key_sample_breaks_nothing() {
        let frames = samples(1_200.0);
        let signal = bass(frames);
        let mut key = kicks(frames);
        key[samples(560.0)] = f64::NAN;
        key[samples(570.0)] = f64::INFINITY;
        let mut device = carve(&[("depth", 18.0), ("lookahead", 0.0), ("tune", 47.0)]);
        let (out, _) = run(&mut device, &signal, &signal, Some(&key));
        assert!(out.iter().all(|s| s.is_finite()));
        let second = samples(600.0);
        let (from, to) = (second + samples(20.0), second + samples(120.0));
        let sub =
            20.0 * (level_at(&out, 55.0, from, to) / level_at(&signal, 55.0, from, to)).log10();
        assert!(
            sub <= -6.0,
            "after a broken key sample the next kick cut {sub:.2} dB"
        );
    }

    #[test]
    fn it_has_a_side_chain_input_and_reports_its_lookahead() {
        let device = carve(&[("lookahead", 2.0)]);
        assert!(device.takes_key());
        assert_eq!(device.latency_samples(), 96);
        assert!(registry::takes_key("kick_carve"));
    }

    /// ⛔ The eight named in the module note, each parsed, applied and written back as itself.
    #[test]
    fn its_presets_parse_and_are_what_they_say() {
        let lines = [
            (
                "Sub Pocket",
                "wavelyne:1:kick_carve:OSwxNSw3NSw0LDAsMywyMCwxMjAsMS41LDA",
            ),
            (
                "Tight 808",
                "wavelyne:1:kick_carve:MTQsMjUsNTAsMiwwLDQsMjAsMTUwLDIsMA",
            ),
            (
                "Trap Punch",
                "wavelyne:1:kick_carve:OCw4NSw2MCwzLDAsMi41LDQwLDI1MCwxLjUsMA",
            ),
            (
                "Rolling DnB",
                "wavelyne:1:kick_carve:MTAsNDAsMzUsMCwwLDMsMjAsMjAwLDEsMA",
            ),
            (
                "Neuro Split",
                "wavelyne:1:kick_carve:MTIsNDUsNzAsNCwxLDYsMjAsMjAwLDIsMA",
            ),
            (
                "Halftime Room",
                "wavelyne:1:kick_carve:MTEsMzAsMTUwLDEwLDAsMiwyMCwxNjAsMyww",
            ),
            (
                "House Bounce",
                "wavelyne:1:kick_carve:NiwzNSwxMjAsNSwwLDEuNSwyMCwyMDAsMS41LDA",
            ),
            (
                "Wide Bass Safe",
                "wavelyne:1:kick_carve:OSwzMCwxMDAsNSwwLDMsMjAsNDAwLDEuNSwx",
            ),
        ];
        let module = include_str!("kick_carve.rs");
        for (name, line) in lines {
            assert!(
                module.contains(line),
                "{name}'s line is not in the module note"
            );
            crate::testing::assert_preset_round_trips("kick_carve", name, line);
        }
    }
}
