//! ⛔⛔ **STEADY — the low end evened** (TASK-607; PRD FR-195; `build-prompts-guide.md` § F-41).
//!
//! A spectral compressor under about 150 Hz: the low end split into four bands (under 40 Hz,
//! 40–63, 63–100 and 100–150, Linkwitz–Riley), each compressed 4 : 1 on its own, so a bass
//! whose notes come out uneven — a loud open string, a weak fret, an 808 whose low notes swell —
//! leaves at one level, and a generated sub stays clear over it. **Amount** is the threshold:
//! turning it up lowers it, from −6 dBFS at the bottom of its travel to −42 at the top.
//! ⛔ **The make-up is automatic**: each band's average reduction over about two seconds is given
//! back, so what moves is the unevenness, not the level (`steady_evens_an_unsteady_bassline`).
//!
//! ⚠ What is above 150 Hz passes the same all-passes the bands do, so the whole sums flat — but
//! turned, so the device crossfades Steady in and out as its Amount leaves and reaches 0 (`Sub`'s
//! `steady_mix`). At an Amount of 0, the fade settled, nothing runs and the signal is untouched.

use wavelyne_studio::lowend::Svf;

use crate::device::CHANNELS;

/// The crossovers, high to low, Hz.
pub(crate) const CROSSOVERS: [f64; 4] = [150.0, 100.0, 63.0, 40.0];
/// The bands under the top crossover.
const BANDS: usize = 4;
/// The ratio.
const RATIO: f64 = 4.0;
/// ⛔ Each band's level is read by a band-pass at its centre with the low-end core's identity
/// `√(band² − low·high)` — the band's amplitude at once and with no ripple, at any frequency.
/// ▶ A 20 ms running mean of power lagged each note change by a tenth of a second and held the
/// variance to 4.5 dB of the 6 asked (`steady_evens_an_unsteady_bassline`, red twice).
const CENTRES: [f64; BANDS] = [122.0, 79.0, 50.0, 30.0];
/// Their Q: each a band of about an octave.
const DETECT_Q: f64 = 1.4;
/// The reduction's attack and release, seconds. ▶ A 150 ms release on the power held a loud
/// note's reduction over the quiet one after it and pushed it further down: the variance fell
/// 2 dB where 6 was asked (`steady_evens_an_unsteady_bassline`, red first). ⚠ With a detector
/// that does not ripple there is no ripple for the release to smooth, so it can follow a note
/// change as fast as this without moving a held note's level at all.
const ATTACK_S: f64 = 0.003;
const RELEASE_S: f64 = 0.025;
/// How long the make-up averages over, seconds.
const MAKEUP_S: f64 = 2.0;
/// The threshold at Amount 0 and at Amount 1, dBFS.
const THRESHOLD_DB: (f64, f64) = (-6.0, -42.0);
const Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
/// Decibels to a gain's natural log: `10^(dB/20)` is `e^(dB × this)`.
const DB_TO_LN: f64 = core::f64::consts::LN_10 / 20.0;

/// One Linkwitz–Riley split: a shared first section, a second for each side.
#[derive(Clone, Copy, Debug, Default)]
struct Cross {
    first: Svf,
    low: Svf,
    high: Svf,
}

impl Cross {
    fn tune(&mut self, hz: f64, rate: f64) {
        self.first.tune(hz, Q, rate);
        self.low.tune(hz, Q, rate);
        self.high.tune(hz, Q, rate);
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let first = self.first.tick(x);
        (
            self.low.tick(first.low).low,
            self.high.tick(first.high).high,
        )
    }

    fn reset(&mut self) {
        self.first.reset();
        self.low.reset();
        self.high.reset();
    }
}

/// ⛔ **Steady.**
#[derive(Clone, Debug)]
pub(crate) struct Steady {
    /// Per channel: the four splits, and the all-passes that keep the top in step.
    splits: [[Cross; 4]; CHANNELS],
    above: [[Svf; 3]; CHANNELS],
    /// ⛔ Per channel, the all-passes a band that left the tree early still owes: 100–150 Hz the
    /// 63 and 40 Hz splits, 63–100 Hz the 40 Hz one — or the bands do not sum flat.
    owed: [[Svf; 3]; CHANNELS],
    /// Per channel, each band's level detector.
    detect: [[Svf; BANDS]; CHANNELS],
    /// Each band's reduction now and its long average, dB.
    reduction: [f64; BANDS],
    average: [f64; BANDS],
    /// The threshold, dBFS, and as an amplitude — under which a band wants no cut, read with
    /// no logarithm.
    threshold_db: f64,
    threshold: f64,
    attack_pole: f64,
    release_pole: f64,
    makeup_pole: f64,
    amount: f64,
}

impl Steady {
    pub(crate) fn new(rate: f64) -> Self {
        let mut steady = Self {
            splits: [[Cross::default(); 4]; CHANNELS],
            above: [[Svf::default(); 3]; CHANNELS],
            owed: [[Svf::default(); 3]; CHANNELS],
            detect: [[Svf::default(); BANDS]; CHANNELS],
            reduction: [0.0; BANDS],
            average: [0.0; BANDS],
            threshold_db: 0.0,
            threshold: 0.0,
            attack_pole: crate::filter::time_coefficient(ATTACK_S, rate),
            release_pole: crate::filter::time_coefficient(RELEASE_S, rate),
            makeup_pole: crate::filter::time_coefficient(MAKEUP_S, rate),
            amount: 0.0,
        };
        for channel in 0..CHANNELS {
            for (cross, hz) in steady.splits[channel].iter_mut().zip(CROSSOVERS) {
                cross.tune(hz, rate);
            }
            for (allpass, hz) in steady.above[channel].iter_mut().zip(&CROSSOVERS[1..]) {
                allpass.tune(*hz, Q, rate);
            }
            for (detector, hz) in steady.detect[channel].iter_mut().zip(CENTRES) {
                detector.tune(hz, DETECT_Q, rate);
            }
            for (allpass, hz) in
                steady.owed[channel]
                    .iter_mut()
                    .zip([CROSSOVERS[2], CROSSOVERS[3], CROSSOVERS[3]])
            {
                allpass.tune(hz, Q, rate);
            }
        }
        steady.set(0.0);
        steady
    }

    /// Amount, 0 … 1.
    pub(crate) fn set(&mut self, amount: f64) {
        self.amount = amount.clamp(0.0, 1.0);
        self.threshold_db = THRESHOLD_DB.0 + (THRESHOLD_DB.1 - THRESHOLD_DB.0) * self.amount;
        self.threshold = crate::level::from_db(self.threshold_db);
    }

    /// Whether it does anything.
    pub(crate) fn active(&self) -> bool {
        self.amount > 0.0
    }

    /// The deepest cut it makes now, beyond its make-up, dB (0 or less).
    pub(crate) fn reduction_db(&self) -> f64 {
        self.reduction
            .iter()
            .zip(&self.average)
            .map(|(now, average)| -(now - average).max(0.0))
            .fold(0.0, f64::min)
    }

    pub(crate) fn reset(&mut self) {
        for channel in 0..CHANNELS {
            for cross in &mut self.splits[channel] {
                cross.reset();
            }
            for allpass in self.above[channel]
                .iter_mut()
                .chain(self.owed[channel].iter_mut())
                .chain(self.detect[channel].iter_mut())
            {
                allpass.reset();
            }
        }
        self.reduction = [0.0; BANDS];
        self.average = [0.0; BANDS];
    }

    /// ⛔ **One stereo sample.** The bands' gains are linked across the two sides. ⚠ The
    /// loops walk band × side over four arrays by index, which an iterator would only hide.
    #[inline]
    #[allow(clippy::needless_range_loop)]
    pub(crate) fn tick(&mut self, input: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let mut bands = [[0.0; BANDS]; CHANNELS];
        let mut tops = [0.0; CHANNELS];
        for (channel, x) in input.into_iter().enumerate() {
            let splits = &mut self.splits[channel];
            let (mut low, high) = splits[0].split(x);
            // ⚠ The top through the three all-passes the bands below pass.
            let mut top = high;
            for allpass in &mut self.above[channel] {
                top = allpass.allpass(top);
            }
            tops[channel] = top;
            for band in 0..BANDS - 1 {
                let (under, over) = splits[band + 1].split(low);
                bands[channel][band] = over;
                low = under;
            }
            bands[channel][BANDS - 1] = low;
            let [at_63, at_40, also_40] = &mut self.owed[channel];
            bands[channel][0] = at_40.allpass(at_63.allpass(bands[channel][0]));
            bands[channel][1] = also_40.allpass(bands[channel][1]);
        }
        let mut out = tops;
        for band in 0..BANDS {
            let mut amplitude = 0.0f64;
            for channel in 0..CHANNELS {
                let detector = &mut self.detect[channel][band];
                let k = detector.k();
                amplitude = amplitude.max(detector.tick(bands[channel][band]).amplitude(k));
            }
            // ⚠ Under the threshold it wants no cut, and no logarithm is taken to say so.
            let wanted = if amplitude <= self.threshold {
                0.0
            } else {
                (crate::level::to_db(amplitude) - self.threshold_db).max(0.0) * (1.0 - 1.0 / RATIO)
            };
            let pole = if wanted > self.reduction[band] {
                self.attack_pole
            } else {
                self.release_pole
            };
            self.reduction[band] = pole.mul_add(self.reduction[band] - wanted, wanted);
            self.average[band] = self.makeup_pole.mul_add(
                self.average[band] - self.reduction[band],
                self.reduction[band],
            );
            // ⚠ The make-up meeting the cut exactly is unity, and needs no exponential.
            let made_up = self.average[band] - self.reduction[band];
            let gain = if made_up == 0.0 {
                1.0
            } else {
                (made_up * DB_TO_LN).exp()
            };
            for channel in 0..CHANNELS {
                out[channel] += gain * bands[channel][band];
            }
        }
        out
    }
}
