//! ⛔⛔ **THE LOW-END CORE** — Wavelyne's TASK-441 (FR-132), from Freally Lowend's plan (its
//! FR-001–FR-004, read in that plan's own folder and never written there).
//!
//! What a kick and a bass are measured by, in the two octaves they fight over:
//!
//! - **a 24-band log filterbank, 25–320 Hz** ([`Filterbank`]). Each band is a TPT
//!   state-variable band-pass, and its envelope is `√(band² − low·high)`: for a steady sinusoid
//!   at any frequency `low·high` is `−(ω·low)²` and `ω·low` is the band-pass's own quadrature
//!   partner, so the envelope is the band-pass output's amplitude **with no rectifier ripple**,
//!   and what lies far from the band reads as far down as the band-pass passes it. ⚠ The
//!   band-pass and the low-pass alone looked like a quadrature pair and were one only at the
//!   centre: every band read everything under it at `1/Q`, −12 dB
//!   (`a_band_the_hit_never_reached_has_no_decay`, red first). Then a light smoother an octave
//!   under the centre for what beats between two tones;
//! - **each band's T20** ([`DecayMeter`]): after an onset, the time the band's envelope takes to
//!   fall twenty decibels, measured between its −10 and −30 dB points under the post-onset peak;
//! - **onset** ([`Onset`]): a low-passed peak follower crossing six decibels over a 400 ms
//!   running floor, re-armed after 20 ms;
//! - **pitch** ([`PitchTracker`]): `crate::yin`'s detector — **one YIN, not a second** — over
//!   25–320 Hz on the signal decimated to about 6 kHz.
//!
//! ## ⛔ Why −10 to −30 dB and a Q of 4, when the plan said −5 to −25 and about 6
//!
//! ▶ **A band is a resonator, and a resonator has a decay of its own.** Its envelope lags the
//! input's like a one-pole of rate `π·f₀/Q`, so right after the peak the measured fall is the
//! input's *minus* the band's own rise, and the slope is wrong there. At Q 6 a 54 Hz band's own
//! rate is 28 /s, not far above a kick tail's: measured from −5 dB, a 120 ms T20 came out
//! **138.5 ms** (`a_bands_decay_is_measured_to_the_millisecond`, red first against exactly
//! that). At Q 4 and from −10 dB the band's transient is under a hundredth of the signal by the
//! first crossing, and the reading is within a millisecond. ⚠ The duck's own filters are not
//! these: their Q is the device's *Width* (Wavelyne Kick Carve).
//!
//! ⛔ `new` allocates (the pitch tracker's frame); every `tick` is arithmetic on fixed arrays and
//! never allocates, locks or blocks (`tests/no_alloc.rs`). Deterministic: no clock, no randomness.

use crate::yin::Yin;

/// How many bands the low end is split into.
pub const BANDS: usize = 24;
/// The lowest band's centre, in hertz.
pub const LOWEST_HZ: f64 = 25.0;
/// The highest band's centre, in hertz.
pub const HIGHEST_HZ: f64 = 320.0;
/// ⛔ The analysis bands' Q — see the module note for why 4.
pub const ANALYSIS_Q: f64 = 4.0;
/// The lowest pitch the tracker looks for, in hertz.
pub const PITCH_LOW_HZ: f32 = 25.0;
/// The highest.
pub const PITCH_HIGH_HZ: f32 = 330.0;
/// ⛔ The rate the pitch is read at, near enough: a signal is decimated to within this — the
/// live tracker's and the explorer's offline read alike (`crate::kickbass`).
pub(crate) const DECIMATED_HZ: f64 = 6_000.0;

/// ⛔ **A rate that is not a finite positive number is 48 kHz** — the one rule every part of
/// the core (and `crate::kickbass`) holds its rate to.
pub(crate) fn held_rate(rate: f64) -> f64 {
    if rate.is_finite() && rate > 0.0 {
        rate
    } else {
        48_000.0
    }
}

/// ⛔ **How far `rate` is decimated for the pitch**: the factor, and the rate it comes out at
/// (within [`DECIMATED_HZ`]).
pub(crate) fn decimation(rate: f64) -> (usize, f64) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let factor = ((rate / DECIMATED_HZ).floor() as usize).max(1);
    #[allow(clippy::cast_precision_loss)]
    let decimated = rate / factor as f64;
    (factor, decimated)
}

/// ⛔ **The decimation's low-pass**: two state-variable sections (a fourth-order Butterworth's
/// Qs) at a fifth of the `decimated` rate, run at `rate` — so nothing the tracker looks for is
/// touched and what folds down is 30 dB down or more.
pub(crate) fn decimation_filters(decimated: f64, rate: f64) -> [Svf; 2] {
    [
        Svf::new(decimated * 0.2, 0.541, rate),
        Svf::new(decimated * 0.2, 1.307, rate),
    ]
}

/// ⛔ **The pitch frame at the `decimated` rate**: two of the lowest period looked for, a power
/// of two, at least 64.
pub(crate) fn pitch_window(decimated: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = (decimated / f64::from(PITCH_LOW_HZ) * 2.0).ceil() as usize;
    window.next_power_of_two().max(64)
}

/// ⛔ **The one YIN over the low end's range** ([`PITCH_LOW_HZ`]–[`PITCH_HIGH_HZ`]), at the
/// `decimated` rate, on frames of `window`.
pub(crate) fn low_yin(decimated: f64, window: usize) -> Yin {
    #[allow(clippy::cast_possible_truncation)]
    let rate = decimated as f32;
    Yin::with_range(rate, window, PITCH_LOW_HZ, PITCH_HIGH_HZ)
}

/// ⛔ **Band `band`'s centre**, geometric from [`LOWEST_HZ`] to [`HIGHEST_HZ`]. ⚠ The one table:
/// the duck's filters, the explorer's profile and the face all read it here.
#[must_use]
pub fn centre_hz(band: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let at = band.min(BANDS - 1) as f64 / (BANDS - 1) as f64;
    LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(at)
}

/// ⛔ **Where `hz` falls on the bank**, as a fractional band index `0.0 ..= 23.0`. ⚠ Below the
/// lowest band is band 0 and above the highest is band 23; not a number is band 0.
#[must_use]
pub fn band_at(hz: f64) -> f64 {
    if hz.is_nan() || hz <= 0.0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let last = (BANDS - 1) as f64;
    ((hz / LOWEST_HZ).ln() / (HIGHEST_HZ / LOWEST_HZ).ln() * last).clamp(0.0, last)
}

/// A number too small to matter, made zero, so no state decays into the subnormals. ⚠ Public for
/// the devices built on this core (`Wavelyne Sub`'s Sub 1), so the floor is one number.
#[inline]
#[must_use]
pub fn flush(x: f64) -> f64 {
    if x.abs() < 1e-30 {
        0.0
    } else {
        x
    }
}

/// ⛔ **One TPT state-variable filter** (the published topology-preserving form), `f64`.
///
/// ⚠ Retuning it keeps its state, so a moving centre (the Bell's, a rotating all-pass) does not
/// click. Unconditionally stable at every setting.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    /// `1 / Q`.
    k: f64,
    /// The three solved coefficients.
    a1: f64,
    /// See `a1`.
    a2: f64,
    /// See `a1`.
    a3: f64,
    /// The first integrator.
    s1: f64,
    /// The second.
    s2: f64,
}

/// What one sample through an [`Svf`] gives: the three classic outputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SvfOut {
    /// The low-pass.
    pub low: f64,
    /// The band-pass, **un-normalised**: its gain at the centre is `Q`. Multiply by
    /// [`Svf::k`] for unity.
    pub band: f64,
    /// The high-pass.
    pub high: f64,
}

impl SvfOut {
    /// ⛔⛔ **The band's amplitude now, from one sample** — `k·√(band² − low·high)`, the
    /// identity a band-pass and its two neighbours give for a sine at the centre (1.0 a
    /// full-scale sine), with no window and no ripple. ⚠ `band² − low·high`, never
    /// `band² + low²` — see the module note. `k` is the filter's [`Svf::k`].
    #[inline]
    #[must_use]
    pub fn amplitude(&self, k: f64) -> f64 {
        k * self
            .band
            .mul_add(self.band, -(self.low * self.high))
            .max(0.0)
            .sqrt()
    }
}

impl Svf {
    /// Tuned to `hz` at `q` for `rate`.
    #[must_use]
    pub fn new(hz: f64, q: f64, rate: f64) -> Self {
        let mut filter = Self::default();
        filter.tune(hz, q, rate);
        filter
    }

    /// ⛔ **Retuned, its state kept.** A rate, a frequency or a Q that is not a finite positive
    /// number is held to something that is — a NaN never reaches a coefficient.
    ///
    /// ⛔ R4-2: the top is never under the floor. ▶ A rate a file's header can claim (a WAVE of
    /// 1 or 2 Hz, which the explorer's reader takes) put `rate × 0.49` under 1 Hz, and a clamp
    /// whose bounds cross panics: one hostile sample in a folder crashed Kick and Bass Match.
    pub fn tune(&mut self, hz: f64, q: f64, rate: f64) {
        let rate = held_rate(rate);
        let hz = if hz.is_finite() {
            hz.clamp(1.0, (rate * 0.49).max(1.0))
        } else {
            1_000.0
        };
        let q = if q.is_finite() {
            q.clamp(0.05, 200.0)
        } else {
            0.707
        };
        let g = (core::f64::consts::PI * hz / rate).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / g.mul_add(g + self.k, 1.0);
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// `1 / Q` — what normalises [`SvfOut::band`] to unity at the centre.
    #[must_use]
    pub const fn k(&self) -> f64 {
        self.k
    }

    /// One sample through.
    #[inline]
    pub fn tick(&mut self, x: f64) -> SvfOut {
        let v3 = x - self.s2;
        let v1 = self.a1.mul_add(self.s1, self.a2 * v3);
        let v2 = self.a3.mul_add(v3, self.a2.mul_add(self.s1, self.s2));
        self.s1 = flush(2.0f64.mul_add(v1, -self.s1));
        self.s2 = flush(2.0f64.mul_add(v2, -self.s2));
        SvfOut {
            low: v2,
            band: v1,
            high: self.k.mul_add(-v1, x) - v2,
        }
    }

    /// ⛔ **The second-order all-pass** of the same sample: `x − 2·k·band`, unity magnitude at
    /// every frequency and its phase turning through 360° about the centre.
    #[inline]
    pub fn allpass(&mut self, x: f64) -> f64 {
        let out = self.tick(x);
        (2.0 * self.k).mul_add(-out.band, x)
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

/// ⛔ **The 24-band log filterbank**, one envelope per band, updated every sample.
#[derive(Clone, Debug)]
pub struct Filterbank {
    /// One band-pass per band.
    bands: [Svf; BANDS],
    /// Each band's envelope, after the ripple smoother.
    envelopes: [f64; BANDS],
    /// Each smoother's pole.
    poles: [f64; BANDS],
}

impl Filterbank {
    /// The bank at `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let mut bank = Self {
            bands: [Svf::default(); BANDS],
            envelopes: [0.0; BANDS],
            poles: [0.0; BANDS],
        };
        bank.set_rate(rate);
        bank
    }

    /// Retuned for `rate`, its state forgotten.
    pub fn set_rate(&mut self, rate: f64) {
        let rate = held_rate(rate);
        for (band, filter) in self.bands.iter_mut().enumerate() {
            let hz = centre_hz(band);
            *filter = Svf::new(hz, ANALYSIS_Q, rate);
            // ⚠ The smoother an octave under the centre, for two tones beating in one band.
            // ⚠ A smoother is a constant delay on an exponential tail, so it moves both of a
            // T20's crossings equally and the T20 not at all.
            self.poles[band] = (-core::f64::consts::TAU * hz * 0.5 / rate).exp();
        }
        self.envelopes = [0.0; BANDS];
    }

    /// ⛔ **One sample in.** ⚠ A sample that is not a number is silence: one NaN in a resonator
    /// is a NaN for the rest of the session.
    #[inline]
    pub fn tick(&mut self, x: f64) {
        let x = if x.is_finite() { x } else { 0.0 };
        for ((filter, envelope), pole) in self
            .bands
            .iter_mut()
            .zip(self.envelopes.iter_mut())
            .zip(self.poles.iter())
        {
            let level = filter.tick(x).amplitude(filter.k());
            *envelope = flush(pole.mul_add(*envelope - level, level));
        }
    }

    /// Every band's envelope now, low to high — linear amplitude, 1.0 a full-scale sine.
    #[must_use]
    pub const fn envelopes(&self) -> &[f64; BANDS] {
        &self.envelopes
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        for filter in &mut self.bands {
            filter.reset();
        }
        self.envelopes = [0.0; BANDS];
    }
}

/// How far under its peak a band has fallen when the T20 clock starts: −10 dB.
const FROM_DB: f64 = 10.0;
/// And when it stops: −30 dB, twenty decibels later.
const TO_DB: f64 = 30.0;
/// A band whose post-onset peak is under this (−80 dBFS) has nothing to measure.
const DECAY_FLOOR: f64 = 1e-4;
/// The longest fall waited for, in seconds; a band still ringing past it reports nothing new.
const LONGEST_FALL_S: f64 = 6.0;
/// ⛔ A band whose peak is this far under the hit's loudest band (20 dB) only heard its
/// neighbours' skirts: it has no decay of its own to report. ⚠ A 40 Hz kick reads −23 dB in
/// the 320 Hz band, three octaves up: that is a skirt.
const DECAY_SPAN_DB: f64 = 20.0;

/// Where one band's T20 measurement is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fall {
    /// Waiting for an onset.
    Idle,
    /// Following the envelope up to its peak.
    Rising {
        /// The highest it has been since the onset.
        peak: f64,
    },
    /// Past −10 dB, waiting for −30.
    Falling {
        /// The post-onset peak.
        peak: f64,
        /// When it passed −10 dB, in samples since the onset.
        from: f64,
    },
}

/// ⛔⛔ **EACH BAND'S T20, MEASURED AFTER EVERY ONSET.**
///
/// ⚠ A band that never falls the whole twenty decibels — a held sub — keeps the T20 it last
/// measured; one that never reached [`DECAY_FLOOR`] has none (`None`), and Kick Carve falls back
/// to its global release there, as the plan asks.
#[derive(Clone, Copy, Debug)]
pub struct DecayMeter {
    /// Where each band is.
    state: [Fall; BANDS],
    /// Each band's last finished T20, in milliseconds.
    t20_ms: [Option<f64>; BANDS],
    /// Each band's envelope one sample ago, for the crossing's interpolation.
    previous: [f64; BANDS],
    /// Samples since the onset.
    clock: f64,
    /// The loudest band's peak since the onset.
    loudest: f64,
    /// ⛔ Each band's own envelope rate, `π·f₀/Q` per second — what [`unlag`] takes out.
    own: [f64; BANDS],
    /// ⚠ Gemini's review, O-10: `FROM_DB`, `TO_DB` and `DECAY_SPAN_DB` as ratios, worked out
    /// once here rather than three `powf`s on every sample of every tick.
    ratios: [f64; 3],
    /// Samples per second.
    rate: f64,
}

impl DecayMeter {
    /// Nothing measured yet, at `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        Self {
            state: [Fall::Idle; BANDS],
            t20_ms: [None; BANDS],
            previous: [0.0; BANDS],
            clock: 0.0,
            loudest: 0.0,
            own: core::array::from_fn(|band| core::f64::consts::PI * centre_hz(band) / ANALYSIS_Q),
            ratios: [db_down(FROM_DB), db_down(TO_DB), db_down(DECAY_SPAN_DB)],
            rate: held_rate(rate),
        }
    }

    /// ⛔ **An onset: every band starts again.** ⚠ A band mid-fall is abandoned rather than
    /// finished — the new hit's tail is not the old one's.
    pub fn onset(&mut self) {
        self.clock = 0.0;
        self.loudest = 0.0;
        for state in &mut self.state {
            *state = Fall::Rising { peak: 0.0 };
        }
    }

    /// ⛔ **One sample of the bank's envelopes.**
    pub fn tick(&mut self, envelopes: &[f64; BANDS]) {
        self.clock += 1.0;
        let now = self.clock;
        let [from_ratio, to_ratio, span_ratio] = self.ratios;
        for (state, level) in self.state.iter().zip(envelopes) {
            if matches!(state, Fall::Rising { .. }) {
                self.loudest = self.loudest.max(*level);
            }
        }
        let audible = self.loudest * span_ratio;
        for (band, &level) in envelopes.iter().enumerate() {
            let before = self.previous[band];
            self.state[band] = match self.state[band] {
                Fall::Idle => Fall::Idle,
                Fall::Rising { peak } => {
                    if level > peak {
                        Fall::Rising { peak: level }
                    } else if peak > DECAY_FLOOR && level <= peak * from_ratio {
                        Fall::Falling {
                            peak,
                            from: crossing(before, level, peak * from_ratio, now),
                        }
                    } else {
                        Fall::Rising { peak }
                    }
                }
                Fall::Falling { peak, from } => {
                    if level <= peak * to_ratio {
                        let to = crossing(before, level, peak * to_ratio, now);
                        // ⚠ A skirt is not a decay: nothing is said for it, and the band keeps
                        // what it last measured of its own.
                        if peak >= audible {
                            let (from_s, to_s) = (from / self.rate, to / self.rate);
                            self.t20_ms[band] = Some(unlag(from_s, to_s, self.own[band]) * 1_000.0);
                        }
                        Fall::Idle
                    } else if (now - from) / self.rate > LONGEST_FALL_S {
                        Fall::Idle
                    } else {
                        Fall::Falling { peak, from }
                    }
                }
            };
            self.previous[band] = level;
        }
    }

    /// Band `band`'s last T20, in milliseconds, or `None` if it has none.
    #[must_use]
    pub fn t20_ms(&self, band: usize) -> Option<f64> {
        self.t20_ms.get(band).copied().flatten()
    }

    /// Forget every measurement.
    pub fn reset(&mut self) {
        self.state = [Fall::Idle; BANDS];
        self.t20_ms = [None; BANDS];
        self.previous = [0.0; BANDS];
        self.clock = 0.0;
        self.loudest = 0.0;
    }
}

/// ⛔⛔ **THE T20 WITH THE BAND'S OWN RISE TAKEN OUT** — seconds.
///
/// ▶ A band's envelope follows its input's like a one-pole of rate `own`: an exponential tail
/// `e^(−αt)` struck at the onset reads `e^(−αt)·(1 − e^(−(own−α)t))`, so between the −10 dB
/// crossing at `from` and the −30 dB at `to` (seconds since the onset) the ratio twenty decibels
/// is `e^(−α(to−from))·(1 − e^(−(own−α)·to)) / (1 − e^(−(own−α)·from))`. Solved for `α` by
/// eight fixed-point steps from the uncorrected slope — exact for a struck exponential, and a
/// decay as fast as the band itself (`α` within 1.5× of `own`) is reported uncorrected rather
/// than through a step that would not converge.
fn unlag(from: f64, to: f64, own: f64) -> f64 {
    let span = (to - from).max(f64::MIN_POSITIVE);
    let mut alpha = core::f64::consts::LN_10 / span;
    for _ in 0..8 {
        let gap = own - alpha;
        if gap <= alpha * 0.5 || from <= 0.0 {
            break;
        }
        let ratio = (1.0 - (-gap * to).exp()) / (1.0 - (-gap * from).exp());
        alpha = (core::f64::consts::LN_10 + ratio.ln()) / span;
    }
    core::f64::consts::LN_10 / alpha
}

/// `db` decibels down, as a ratio.
fn db_down(db: f64) -> f64 {
    10f64.powf(-db / 20.0)
}

/// ⛔ **When, between the last sample and this one, the envelope crossed `target`** — in
/// decibels, linearly, which is exact for an exponential: `now − 1 + fraction`.
fn crossing(before: f64, level: f64, target: f64, now: f64) -> f64 {
    if before <= target || before <= 0.0 || level <= 0.0 {
        return now;
    }
    let span = (before / level).ln();
    if span <= 0.0 {
        return now;
    }
    (now - 1.0) + ((before / target).ln() / span).clamp(0.0, 1.0)
}

/// The onset's absolute floor: nothing under −50 dBFS is a kick.
const ONSET_FLOOR: f64 = 0.003_162;
/// How much over the running floor is a hit: 6 dB.
const ONSET_RISE: f64 = 2.0;
/// The running floor's time constant, in seconds.
const ONSET_FLOOR_S: f64 = 0.4;
/// The re-arm hold, in seconds.
const ONSET_HOLD_S: f64 = 0.02;

/// ⛔⛔ **A KICK, HEARD AS IT ARRIVES.**
///
/// ▶ Not from the bank's bands: a 40 Hz band at Q 4 takes 30 ms to rise, and the duck has to
/// move before the kick does. A 200 Hz low-pass, a peak follower with a 0.3 ms attack, and a
/// crossing upward of six decibels over its own 400 ms running floor — after which it is deaf
/// for 20 ms and until the level has fallen back under the line.
#[derive(Clone, Copy, Debug)]
pub struct Onset {
    /// The low-pass.
    filter: Svf,
    /// The follower.
    level: f64,
    /// Its attack pole.
    attack: f64,
    /// Its release pole.
    release: f64,
    /// The running floor.
    floor: f64,
    /// Its pole.
    floor_pole: f64,
    /// Samples since the last onset.
    since: u32,
    /// The re-arm hold, in samples.
    hold: u32,
    /// Whether the level is over the line now.
    over: bool,
}

impl Onset {
    /// Listening, at `rate`.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let rate = held_rate(rate);
        let pole = |seconds: f64| (-1.0 / (seconds * rate)).exp();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold = (ONSET_HOLD_S * rate).round() as u32;
        Self {
            filter: Svf::new(200.0, 0.707, rate),
            level: 0.0,
            attack: pole(0.000_3),
            release: pole(0.05),
            floor: 0.0,
            floor_pole: pole(ONSET_FLOOR_S),
            since: hold,
            hold,
            over: false,
        }
    }

    /// ⛔ **One sample; `true` on the sample a kick arrives.**
    #[inline]
    pub fn tick(&mut self, x: f64) -> bool {
        let x = if x.is_finite() { x } else { 0.0 };
        let rectified = self.filter.tick(x).low.abs();
        let pole = if rectified > self.level {
            self.attack
        } else {
            self.release
        };
        self.level = flush(pole.mul_add(self.level - rectified, rectified));
        let line = (self.floor * ONSET_RISE).max(ONSET_FLOOR);
        // ⚠ A floor, not an average: it falls with the level at once and climbs back over 400 ms,
        // so a kick after a gap is measured against the gap, not against the last kick's tail.
        self.floor = if self.level < self.floor {
            self.level
        } else {
            flush(self.floor_pole.mul_add(self.floor - self.level, self.level))
        };
        self.since = self.since.saturating_add(1);
        let crossed = !self.over && self.level > line && self.since > self.hold;
        if crossed {
            self.since = 0;
        }
        // ⚠ Under the line again — with a little room, so the ripple of a decaying sub at the
        // line does not count as a second kick.
        self.over = if crossed {
            true
        } else {
            self.over && self.level > line * 0.7
        };
        crossed
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        self.filter.reset();
        self.level = 0.0;
        self.floor = 0.0;
        self.since = self.hold;
        self.over = false;
    }
}

/// ⛔⛔ **A KICK'S OR A SUB'S PITCH, LIVE** — `crate::yin` on the signal decimated to ~6 kHz.
///
/// ▶ At 48 kHz a 25 Hz period is 1,920 samples, and YIN's difference function costs the frame
/// times the longest lag; decimated by eight it is 240, for a sixty-fourth of the work. ⚠ The
/// decimation's low-pass is [`decimation_filters`].
#[derive(Clone, Debug)]
pub struct PitchTracker {
    /// How many input samples per decimated one.
    factor: usize,
    /// The decimation's low-pass.
    filters: [Svf; 2],
    /// Input samples since the last decimated one.
    phase: usize,
    /// The decimated signal, a ring.
    ring: Vec<f32>,
    /// The frame handed to YIN, oldest first.
    frame: Vec<f32>,
    /// Where the ring is written next.
    write: usize,
    /// How much of the ring holds signal.
    filled: usize,
    /// Decimated samples between two detections.
    hop: usize,
    /// Decimated samples since the last one.
    since: usize,
    /// The detector.
    yin: Yin,
    /// The last answer: hertz and confidence.
    last: Option<(f32, f32)>,
}

impl PitchTracker {
    /// ⛔ **Built at `rate`** — the one allocation, the frame and its ring.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        let rate = held_rate(rate);
        let (factor, decimated) = decimation(rate);
        let window = pitch_window(decimated);
        Self {
            factor,
            filters: decimation_filters(decimated, rate),
            phase: 0,
            ring: vec![0.0; window],
            frame: vec![0.0; window],
            write: 0,
            filled: 0,
            hop: (window / 8).max(1),
            since: 0,
            yin: low_yin(decimated, window),
            last: None,
        }
    }

    /// ⛔ **One input sample.** A detection runs once a hop — every ~10 ms.
    #[inline]
    pub fn tick(&mut self, x: f64) {
        let x = if x.is_finite() { x } else { 0.0 };
        let first = self.filters[0].tick(x).low;
        let low = self.filters[1].tick(first).low;
        self.phase += 1;
        if self.phase < self.factor {
            return;
        }
        self.phase = 0;
        let length = self.ring.len();
        #[allow(clippy::cast_possible_truncation)]
        let narrowed = low as f32;
        self.ring[self.write] = narrowed;
        self.write = (self.write + 1) % length;
        self.filled = (self.filled + 1).min(length);
        self.since += 1;
        if self.since < self.hop || self.filled < length {
            return;
        }
        self.since = 0;
        // ⚠ Oldest first: the ring from the write head on, then up to it.
        let (newer, older) = self.ring.split_at(self.write);
        self.frame[..older.len()].copy_from_slice(older);
        self.frame[older.len()..].copy_from_slice(newer);
        self.last = self.yin.detect(&self.frame);
    }

    /// ⛔ The last pitch heard — hertz and YIN's confidence — or `None` for no pitch.
    #[must_use]
    pub const fn pitch(&self) -> Option<(f32, f32)> {
        self.last
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.reset();
        }
        self.ring.fill(0.0);
        self.frame.fill(0.0);
        self.phase = 0;
        self.write = 0;
        self.filled = 0;
        self.since = 0;
        self.last = None;
    }
}

/// ⛔⛔ **THE WHOLE CORE ON ONE SIGNAL** — the bank, its decays, the onset and (when asked) the
/// pitch, advanced together a sample at a time. What Wavelyne Kick Carve runs on its key.
#[derive(Clone, Debug)]
pub struct LowEnd {
    /// The bank.
    pub bank: Filterbank,
    /// Its decays.
    pub decay: DecayMeter,
    /// The onset.
    pub onset: Onset,
    /// The pitch — run only while [`Self::set_pitch`] says so.
    pub pitch: PitchTracker,
    /// Whether the pitch is tracked.
    tracking: bool,
}

impl LowEnd {
    /// The core at `rate`. ⚠ Allocates: off the audio thread.
    #[must_use]
    pub fn new(rate: f64) -> Self {
        Self {
            bank: Filterbank::new(rate),
            decay: DecayMeter::new(rate),
            onset: Onset::new(rate),
            pitch: PitchTracker::new(rate),
            tracking: false,
        }
    }

    /// ⛔ Whether the pitch is tracked. ⚠ It is a sixth of the core's cost, and only a
    /// pitch-following duck reads it.
    pub fn set_pitch(&mut self, on: bool) {
        if on && !self.tracking {
            self.pitch.reset();
        }
        self.tracking = on;
    }

    /// ⛔ **One sample. `true` when a kick arrived on it.**
    #[inline]
    pub fn tick(&mut self, x: f64) -> bool {
        self.bank.tick(x);
        let hit = self.onset.tick(x);
        if hit {
            self.decay.onset();
        }
        self.decay.tick(self.bank.envelopes());
        if self.tracking {
            self.pitch.tick(x);
        }
        hit
    }

    /// Forget everything heard.
    pub fn reset(&mut self) {
        self.bank.reset();
        self.decay.reset();
        self.onset.reset();
        self.pitch.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    #[allow(clippy::cast_precision_loss)]
    fn seconds(n: usize, rate: f64) -> f64 {
        n as f64 / rate
    }

    /// A sine at `hz` falling `t20_ms` per twenty decibels, from an amplitude of 0.5.
    fn decaying(hz: f64, t20_ms: f64, frames: usize, rate: f64) -> Vec<f64> {
        let alpha = 20.0 / (t20_ms / 1_000.0) / (20.0 / std::f64::consts::LN_10);
        (0..frames)
            .map(|n| {
                let t = seconds(n, rate);
                0.5 * (TAU * hz * t).sin() * (-alpha * t).exp()
            })
            .collect()
    }

    #[test]
    fn the_bands_run_from_25_to_320_hz_on_one_ratio() {
        let table: [f64; BANDS] = core::array::from_fn(centre_hz);
        assert!((table[0] - 25.0).abs() < 1e-9);
        assert!((table[BANDS - 1] - 320.0).abs() < 1e-9);
        let ratio = table[1] / table[0];
        for pair in table.windows(2) {
            assert!((pair[1] / pair[0] - ratio).abs() < 1e-9);
        }
        for (band, hz) in table.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let back = band as f64;
            assert!(
                (band_at(*hz) - back).abs() < 1e-9,
                "{hz} Hz is band {}",
                band_at(*hz)
            );
        }
        assert_eq!(band_at(f64::NAN), 0.0);
        assert_eq!(band_at(10.0), 0.0);
        assert!((band_at(10_000.0) - 23.0).abs() < 1e-12);
    }

    /// ⛔ A steady sine at a band's centre reads its own amplitude there, and every frequency
    /// from end to end is heard by some band within 3 dB.
    #[test]
    fn every_frequency_in_the_low_end_is_heard_by_a_band() {
        for step in 0..=40 {
            let hz = 25.0 * (12.8f64).powf(f64::from(step) / 40.0);
            let mut bank = Filterbank::new(RATE);
            let frames = (RATE * 0.8) as usize;
            for n in 0..frames {
                bank.tick(0.5 * (TAU * hz * seconds(n, RATE)).sin());
            }
            let loudest = bank.envelopes().iter().copied().fold(0.0, f64::max);
            let db = 20.0 * (loudest / 0.5).log10();
            assert!(
                db > -3.0 && db < 0.2,
                "{hz:.1} Hz read {db:.2} dB at its loudest band"
            );
        }
        let mut bank = Filterbank::new(RATE);
        let hz = centre_hz(9);
        for n in 0..(RATE as usize) {
            bank.tick(0.5 * (TAU * hz * seconds(n, RATE)).sin());
        }
        let db = 20.0 * (bank.envelopes()[9] / 0.5).log10();
        assert!(db.abs() < 0.05, "at its own centre band 9 read {db:.3} dB");
    }

    /// ⛔⛔ **TASK-441's Verify: a band's decay, to the millisecond.** ▶ Red first against the
    /// plan's −5 to −25 dB at Q 6: the band's own rise made a 120 ms tail read 138.5 ms.
    #[test]
    fn a_bands_decay_is_measured_to_the_millisecond() {
        for (band, rate) in [(7, 48_000.0), (12, 48_000.0), (7, 44_100.0), (16, 96_000.0)] {
            let hz = centre_hz(band);
            for t20 in [120.0, 180.0, 300.0, 600.0] {
                let mut core = LowEnd::new(rate);
                let frames = (rate * (t20 / 1_000.0 * 3.0 + 0.2)) as usize;
                let signal = decaying(hz, t20, frames, rate);
                let mut hits = 0;
                for sample in &signal {
                    if core.tick(*sample) {
                        hits += 1;
                    }
                }
                assert_eq!(hits, 1, "band {band}: {hits} onsets for one hit");
                let measured = core
                    .decay
                    .t20_ms(band)
                    .expect("the band fell twenty decibels");
                assert!(
                    (measured - t20).abs() <= 1.0,
                    "band {band} ({hz:.1} Hz) at {rate}: a {t20} ms T20 read {measured:.2} ms"
                );
            }
        }
    }

    /// ⛔ A band the kick never reached has no decay, rather than a made-up one. ⚠ Faded in over
    /// 10 ms: a sine switched on at full level is a click, and a click reaches every band.
    #[test]
    fn a_band_the_hit_never_reached_has_no_decay() {
        let mut core = LowEnd::new(RATE);
        let fade = RATE * 0.01;
        for (n, sample) in decaying(40.0, 150.0, 30_000, RATE).iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let gain = (n as f64 / fade).min(1.0);
            core.tick(sample * gain * gain * (3.0 - 2.0 * gain));
        }
        assert!(
            core.decay.t20_ms(23).is_none(),
            "320 Hz measured a 40 Hz tail: {:?}",
            core.decay.t20_ms(23)
        );
        assert!(core.decay.t20_ms(3).is_some());
    }

    /// ⛔⛔ **TASK-441's Verify: a sub's pitch, to the cent.**
    #[test]
    fn a_subs_pitch_is_read_to_the_cent() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for hz in [30.0, 36.7, 45.0, 55.0, 70.0, 90.0, 160.0] {
                let mut tracker = PitchTracker::new(rate);
                for n in 0..(rate * 0.6) as usize {
                    tracker.tick(0.5 * (TAU * hz * seconds(n, rate)).sin());
                }
                let (heard, confidence) = tracker.pitch().expect("a sine has a pitch");
                let cents = 1_200.0 * (f64::from(heard) / hz).log2();
                assert!(
                    cents.abs() < 1.0,
                    "{hz} Hz at {rate} read {heard} Hz ({cents:.2} ¢)"
                );
                assert!(confidence > 0.9, "{hz} Hz: confidence {confidence}");
            }
        }
    }

    /// ⛔ An 808's pitch falls from 150 Hz to its 50 Hz body; the tracker settles on the body.
    #[test]
    fn an_808s_falling_pitch_settles_on_its_body() {
        let mut tracker = PitchTracker::new(RATE);
        let mut phase = 0.0;
        for n in 0..(RATE * 0.7) as usize {
            let t = seconds(n, RATE);
            let hz = 50.0 + 100.0 * (-t / 0.02).exp();
            phase += hz / RATE;
            tracker.tick(0.6 * (TAU * phase).sin());
        }
        let (heard, _) = tracker.pitch().expect("a body has a pitch");
        let cents = 1_200.0 * (f64::from(heard) / 50.0).log2();
        assert!(cents.abs() < 3.0, "settled at {heard} Hz ({cents:.2} ¢)");
    }

    /// ⛔ A kick is heard within 2 ms of its start, once, and silence is never one.
    #[test]
    fn a_kick_is_heard_within_two_milliseconds_and_once() {
        let mut onset = Onset::new(RATE);
        let mut fired = Vec::new();
        let every = (RATE * 0.5) as usize;
        for n in 0..every * 4 {
            let at = n % every;
            let t = seconds(at, RATE);
            let kick = if at < (RATE * 0.3) as usize {
                0.5 * (TAU * 55.0 * t).sin() * (-t / 0.08).exp()
            } else {
                0.0
            };
            if onset.tick(kick) {
                fired.push(n);
            }
        }
        assert_eq!(fired.len(), 4, "four kicks, onsets at {fired:?}");
        for (kick, n) in fired.iter().enumerate() {
            let late = seconds(n - kick * every, RATE) * 1_000.0;
            assert!(late <= 2.0, "kick {kick} heard {late:.2} ms late");
        }
        let mut quiet = Onset::new(RATE);
        assert!((0..48_000).all(|_| !quiet.tick(0.0)));
        assert!(!quiet.tick(f64::NAN));
    }

    /// ⛔ R4-2: a rate a file's header can claim (a WAVE of 1 or 2 Hz) is a finite positive
    /// number, so `held_rate` keeps it — and the filter's top, `rate × 0.49`, is then under its
    /// floor of 1 Hz. ▶ `clamp(1.0, 0.49)` panicked: a hostile sample in the explorer's folder
    /// crashed Kick and Bass Match's reading of it.
    #[test]
    fn a_rate_too_low_to_hold_a_band_panics_nothing() {
        for rate in [1.0, 2.0, 2.04] {
            let mut filter = Svf::new(100.0, 0.7, rate);
            let out = filter.tick(0.5);
            assert!(
                out.low.is_finite() && out.band.is_finite() && out.high.is_finite(),
                "{rate} Hz: {out:?}"
            );
            let mut core = LowEnd::new(rate);
            core.set_pitch(true);
            for n in 0..64 {
                core.tick(if n % 2 == 0 { 0.5 } else { -0.5 });
            }
            assert!(core.bank.envelopes().iter().all(|e| e.is_finite()));
        }
    }

    /// ⛔ Not a number in, silence through: nothing in the core is poisoned for good.
    #[test]
    fn a_broken_sample_poisons_nothing() {
        let mut core = LowEnd::new(RATE);
        core.set_pitch(true);
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            core.tick(value);
        }
        for n in 0..24_000 {
            core.tick(0.5 * (TAU * 60.0 * seconds(n, RATE)).sin());
        }
        assert!(core.bank.envelopes().iter().all(|e| e.is_finite()));
        assert!(core.pitch.pitch().is_some());
    }
}
