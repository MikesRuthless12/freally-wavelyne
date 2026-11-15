//! ⛔ **Decibels, pan laws and correlation, in one place** — because two
//! conversions that disagree about the same signal are worse than either.
//!
//! ⛔⛔ **LOUDNESS LEFT THIS FILE — TASK-411, *never two of the same*.** It held
//! BS.1770-4 K-weighting and a gated loudness meter (`LoudnessMeter`, beside
//! `analysis::loudness`'s true peak and range), and the merge brought Freally
//! Handscore's studio meter with the same job. M6 measured the two on every
//! synthesisable EBU Tech 3341 and 3342 case at 48 and 44.1 kHz: both within
//! 0.03 LU, the studio's true peak nearer a 16× reference, a seventh of the
//! cost a block and no list that grows with the session. So the one meter is
//! `wavelyne_studio::loudness` — the Mixer's LUFS panel, every master and the
//! Spec Gate — and this crate's copy is gone, its `Biquad` with it.
//!
//! ⚠ **The reference is stated, always.** `0 dBFS` here is a full-scale sine at
//! amplitude 1.0, and `-20 dBFS` is the amplitude `0.1`. An analyser that draws
//! a dB grid without saying what its zero is has drawn a lie with gridlines on
//! it, and § 3.5 of the device standard says so.

/// The floor every decibel conversion in this crate returns instead of `-inf`.
///
/// ⚠ **A number, not an infinity.** A curve renderer handed `-inf` draws
/// nothing from there to the edge of the panel; a meter handed `-inf` fails a
/// contrast check on the text it cannot format. −200 dB is forty decibels below
/// anything a 24-bit converter can represent, so it is silence for every
/// purpose except arithmetic.
pub const SILENCE_DB: f64 = -200.0;

/// Amplitude to decibels.
#[must_use]
pub fn to_db(amplitude: f64) -> f64 {
    let magnitude = amplitude.abs();
    if magnitude <= 1e-10 {
        SILENCE_DB
    } else {
        20.0 * magnitude.log10()
    }
}

/// Decibels to amplitude.
///
/// ⛔ **`eˣ`, not `10^x`** (TASK-655): `powf` is the C runtime's general power, about two and
/// a half times an `exp`, and dynamics devices ask for this every sample. `10^(db/20)` is
/// `e^(db · ln 10 / 20)`: the same number within a few parts in 10¹⁶ across every gain a device
/// sets (`the_exponential_is_the_power_within_rounding`), and 0 dB is exactly one.
#[must_use]
pub fn from_db(db: f64) -> f64 {
    if db <= SILENCE_DB {
        0.0
    } else {
        (db * (core::f64::consts::LN_10 / 20.0)).exp()
    }
}

/// Power to decibels. ⚠ Ten, not twenty — the single most common slip in
/// metering code, and it is a factor-of-two error in every reading.
#[must_use]
pub fn power_to_db(power: f64) -> f64 {
    if power <= 1e-20 {
        SILENCE_DB
    } else {
        10.0 * power.log10()
    }
}

/// ⛔ **The left and right multipliers for a PAN** — constant power.
///
/// `position` runs `-1.0` (hard left) to `1.0` (hard right); `0.0` is centre.
///
/// ▶ **Two laws in this product, and the difference is what the signal already
/// is.** A pan *places* a mono source: the sum of squares is 1 at every
/// position, so a source panned across keeps its loudness, and centre is
/// −3.01 dB on each side. A balance *tilts* something that is already stereo —
/// see [`balance_gains`].
///
/// ⛔ **Applying the placing law at every summing point is how a mix loses 3 dB
/// per bus.** A track's pan placed its signal; the group it feeds and the master
/// above that must not place it again. That is exactly what happened the first
/// time per-channel pan was wired, and two tests caught it.
///
/// ⚠ **It lives here rather than in `wavelyne_audio::mixer` because two crates
/// need it**: the render graph pans strips, and `Wavelyne Utility` balances a signal on
/// the audio path. `mixer` delegates. Two implementations of a pan law is two
/// answers to "what is centre", found by A/B-ing a utility against a fader.
#[must_use]
pub fn pan_gains(position: f64) -> (f64, f64) {
    let position = if position.is_nan() {
        0.0
    } else {
        position.clamp(-1.0, 1.0)
    };
    let angle = (position + 1.0) * core::f64::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// ⛔ **The left and right multipliers for a BALANCE** — unity at centre.
///
/// ⚠ Turns one side down rather than redistributing, so a stereo signal passing
/// through a centred balance is untouched. See [`pan_gains`] for the other law
/// and for why there are two.
#[must_use]
pub fn balance_gains(position: f64) -> (f64, f64) {
    let position = if position.is_nan() {
        0.0
    } else {
        position.clamp(-1.0, 1.0)
    };
    let left = if position <= 0.0 { 1.0 } else { 1.0 - position };
    let right = if position >= 0.0 { 1.0 } else { 1.0 + position };
    (left, right)
}

/// ⛔ **A correlation meter**, from a running normalised cross-product.
///
/// ⚠ **Normalised, and both denominators guarded.** Silence has no correlation;
/// answering `0.0` for it is right and answering `NaN` puts a hole in the panel.
#[derive(Clone, Copy, Debug)]
pub struct Correlation {
    /// The averaging pole.
    pole: f64,
    /// Running mean of `l·r`.
    cross: f64,
    /// Running mean of `l²`.
    left_power: f64,
    /// Running mean of `r²`.
    right_power: f64,
}

impl Correlation {
    /// A meter averaging over `seconds`.
    #[must_use]
    pub fn new(seconds: f64, sample_rate: f64) -> Self {
        Self {
            pole: if seconds <= 0.0 {
                0.0
            } else {
                (-1.0 / (seconds * sample_rate)).exp()
            },
            cross: 0.0,
            left_power: 0.0,
            right_power: 0.0,
        }
    }

    /// One stereo frame.
    pub fn push(&mut self, left: f64, right: f64) {
        let alpha = 1.0 - self.pole;
        self.cross = self.pole.mul_add(self.cross, alpha * left * right);
        self.left_power = self.pole.mul_add(self.left_power, alpha * left * left);
        self.right_power = self.pole.mul_add(self.right_power, alpha * right * right);
    }

    /// The reading, in `-1.0 ..= 1.0`. ⚠ Silence reads zero.
    #[must_use]
    pub fn value(&self) -> f64 {
        let denominator = (self.left_power * self.right_power).sqrt();
        if denominator <= 1e-20 {
            0.0
        } else {
            (self.cross / denominator).clamp(-1.0, 1.0)
        }
    }
}

/// ⛔⛔ **A level match: the wet held at the dry's loudness** — the slow mean square of each
/// (`seconds` its time constant), the gain the root of their ratio within `range` (as gains).
/// ▶ `Wavelyne Saturator`'s Auto Gain and `Wavelyne Drive`'s (TASK-641; the Drive's used to
/// take its drive back off, which is right for a quiet signal and over-corrects one the circuit
/// is squashing — a factory preset needed +3.7 dB to sit at its matched level). One match, not
/// two. ⚠ With nothing coming in it answers unity, and the means it holds start the next note
/// from where the last one left them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LevelMatch {
    /// The means' pole.
    pole: f64,
    /// The dry's mean square.
    dry: f64,
    /// The wet's.
    wet: f64,
    /// The gain's floor and ceiling.
    range: (f64, f64),
}

impl LevelMatch {
    /// A match over `seconds` at `sample_rate`, its gain held within `range_db`.
    #[must_use]
    pub(crate) fn new(seconds: f64, sample_rate: f64, range_db: (f64, f64)) -> Self {
        Self {
            pole: (-1.0 / (seconds * sample_rate)).exp(),
            dry: 0.0,
            wet: 0.0,
            range: (from_db(range_db.0), from_db(range_db.1)),
        }
    }

    /// Forget what it heard.
    pub(crate) fn reset(&mut self) {
        self.dry = 0.0;
        self.wet = 0.0;
    }

    /// ⛔ **One frame's gain**, from the frame's dry and wet powers.
    #[inline]
    pub(crate) fn gain(&mut self, dry: f64, wet: f64) -> f64 {
        // ⛔ Multiplies and adds, never `mul_add` (TASK-655: a C-runtime call on this build,
        // two a sample here) — the same smoothing to rounding.
        self.dry = self.pole * (self.dry - dry) + dry;
        self.wet = self.pole * (self.wet - wet) + wet;
        // ⚠ Silence in: unity, with no square root taken for it.
        if self.dry < 1e-12 {
            return 1.0;
        }
        (self.dry / self.wet.max(1e-12))
            .sqrt()
            .clamp(self.range.0, self.range.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn decibels_round_trip() {
        for db in [-96.0, -20.0, -6.0, 0.0, 6.0] {
            let back = to_db(from_db(db));
            assert!((back - db).abs() < 1e-9, "{db} came back as {back}");
        }
    }

    #[test]
    fn the_exponential_is_the_power_within_rounding() {
        let mut worst = 0.0_f64;
        let mut db = -199.0;
        while db < 60.0 {
            let power = 10.0_f64.powf(db / 20.0);
            worst = worst.max((from_db(db) - power).abs() / power);
            db += 0.013;
        }
        assert!(worst < 1e-14, "it moved by {worst:e} of itself");
        assert_eq!(from_db(0.0).to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn minus_twenty_db_is_a_tenth() {
        assert!((from_db(-20.0) - 0.1).abs() < 1e-12);
        assert!((to_db(0.1) - -20.0).abs() < 1e-9);
    }

    #[test]
    fn silence_is_a_number_rather_than_an_infinity() {
        assert!(to_db(0.0).is_finite());
        assert_eq!(to_db(0.0), SILENCE_DB);
        assert_eq!(from_db(SILENCE_DB), 0.0);
        assert!(power_to_db(0.0).is_finite());
    }

    #[test]
    fn power_uses_ten_and_amplitude_uses_twenty() {
        // ⚠ The slip this guards is a factor of two in every reading.
        assert!((power_to_db(0.01) - -20.0).abs() < 1e-9);
        assert!((to_db(0.01) - -40.0).abs() < 1e-9);
    }

    #[test]
    fn correlation_answers_one_minus_one_and_zero() {
        let mut same = Correlation::new(0.05, RATE);
        let mut opposite = Correlation::new(0.05, RATE);
        let mut silent = Correlation::new(0.05, RATE);
        for n in 0..(RATE as usize / 2) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 500.0 * n as f64 / RATE;
            let sample = phase.sin();
            same.push(sample, sample);
            opposite.push(sample, -sample);
            silent.push(0.0, 0.0);
        }
        assert!((same.value() - 1.0).abs() < 0.01, "{}", same.value());
        assert!(
            (opposite.value() - -1.0).abs() < 0.01,
            "{}",
            opposite.value()
        );
        assert_eq!(silent.value(), 0.0);
    }
}
