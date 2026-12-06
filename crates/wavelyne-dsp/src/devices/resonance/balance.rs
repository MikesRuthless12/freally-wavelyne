//! ⛔⛔ **Balance — a model of hearing that unmasks what is buried and calms what dominates**
//! (TASK-632; `build-prompts-guide.md` § F-42).
//!
//! ## The model (DSP, nothing trained)
//!
//! 1. **Critical bands.** The spectrum is summed into the 31 third-octave bands of
//!    [`crate::analysis`] — the crate's one band table — each placed on the Bark scale
//!    ([`bark`], Zwicker and Terhardt's 1980 formula).
//! 2. **A spreading function.** Each band's energy spreads onto its neighbours by the classic
//!    1979 function ([`spreading_db`]): far more upward than downward, as a loud low sound masks
//!    the treble above it. The masking a band receives is the spread energy of every OTHER band
//!    ([`masking`]).
//! 3. **Specific loudness.** How loud a band is heard grows as its excitation (its own energy
//!    and its neighbours' spread onto it) to the power 0.23 (Zwicker's law,
//!    [`specific_loudness`]); the brightness meter is the centre of the specific loudness on the
//!    Bark scale ([`brightness_bark`]), output against input.
//! 4. **A band is MASKED when the others bury it** — its own energy against the masking it
//!    receives ([`masking_ratio_db`]) lower than a balanced sound's — and **DOMINANT** when it is
//!    higher. ⚠ *A balanced sound* is the masking structure of pink noise read through the same
//!    bands ([`Layout::reference`]), so a sound already in balance is left where it is and no
//!    target curve is forced on anything: the gains come from masking ratios, never from a
//!    spectrum compared with a target.
//! 5. **Unmask** raises the masked bands, **Subdue** lowers the dominant ones; **Lift Share**
//!    moves the line between the two, **Spectral Lean** leans the unmasking toward the lows or the
//!    highs, **Listening Level** imitates hearing the sound louder or quieter (the equal-loudness
//!    contours of ISO 226:2003, [`equal_loudness_spl`]), and **Low/High Frequency** bound where
//!    Unmask and Subdue act (swapped, they exclude the range between them).
//! 6. **Loudness held.** Whatever the bands do, one offset brings the output's K-weighted power
//!    — what BS.1770 measures — back to the input's ([`Balance::frame`]).
//!
//! ## ⛔ Design-around D2 (the patents file: US 11,158,341 B2 / EP 3 704 690 B1)
//!
//! The band gains are applied **in the STFT**: real, non-negative gains per bin, interpolated
//! from the band gains and smoothed across frequency and time, multiplied onto the complex
//! spectrum, then inverse transform and weighted overlap-add; the transform's latency is
//! reported. ⛔ Never a log-domain weighted sum of basis functions fitted to a target, never a
//! minimum-phase response recomputed as the target moves, and **no zero-latency Balance**
//! (`every_quality_declares_the_latency_it_has_and_none_is_zero`). ⛔ Single-input: the model
//! hears ONE signal — the input, or the key in its place — and never computes one track's
//! masking by another (D1's family): keyed, the key's own masking sets the gains and the input
//! only receives them, never compared with the key.

use crate::analysis::{band_of, BANDS, BAND_CENTRES_HZ};

/// ⛔ **The Bark of `hz`** — the 1980 analytic Bark formula (J. Acoust. Soc. Am.).
#[must_use]
pub fn bark(hz: f64) -> f64 {
    13.0 * (0.000_76 * hz).atan() + 3.5 * (hz / 7_500.0).powi(2).atan()
}

/// ⛔ **How much of a masker reaches a band `dz` Bark above it, dB** — the classic spreading
/// function (1979). ⚠ About −10 dB a Bark upward and −25 downward: a loud low sound masks the
/// treble above it far more than a loud high one masks the bass.
#[must_use]
pub fn spreading_db(dz: f64) -> f64 {
    let x = dz + 0.474;
    15.81 + 7.5 * x - 17.5 * x.mul_add(x, 1.0).sqrt()
}

/// ⛔ **Specific loudness of an excitation** (Zwicker's power law, exponent 0.23), in arbitrary
/// units: ten decibels more is 10^0.23 (about 1.7) times as loud. ⚠ Less the loudness of the
/// quietest excitation the model hears (−100 dB of a full-scale sine's bin), so a silent band
/// weighs nothing.
#[must_use]
pub fn specific_loudness(excitation: f64) -> f64 {
    (excitation.max(0.0).powf(0.23) - QUIET.powf(0.23)).max(0.0)
}

/// ⛔⛔ **The perceived brightness of a spectrum, Bark** — the centre of its specific loudness
/// on the Bark scale: each active band's excitation (its neighbours spread onto it) through
/// [`specific_loudness`], the bands' Bark weighted by it. What the face's brightness meter
/// compares, output against input.
#[must_use]
pub fn brightness_bark(energies: &[f64; BANDS], layout: &Layout) -> f64 {
    let (mut weighted, mut total) = (0.0, 0.0);
    for band in 0..BANDS {
        if !layout.active[band] {
            continue;
        }
        let excitation: f64 = (0..BANDS)
            .filter(|&masker| layout.active[masker])
            .map(|masker| energies[masker] * layout.spread[band][masker])
            .sum();
        let loudness = specific_loudness(excitation);
        weighted += loudness * layout.bark[band];
        total += loudness;
    }
    if total > 0.0 {
        weighted / total
    } else {
        0.0
    }
}

/// ⛔ **The spreading between every pair of bands, as power factors**: `[maskee][masker]`.
#[must_use]
pub fn spread_matrix() -> [[f64; BANDS]; BANDS] {
    let mut matrix = [[0.0; BANDS]; BANDS];
    for (maskee, row) in matrix.iter_mut().enumerate() {
        for (masker, cell) in row.iter_mut().enumerate() {
            let dz = bark(BAND_CENTRES_HZ[maskee]) - bark(BAND_CENTRES_HZ[masker]);
            *cell = 10.0_f64.powf(spreading_db(dz) / 10.0);
        }
    }
    matrix
}

/// ⛔⛔ **The masking every OTHER band puts on `band`** — the sum of their energies, each spread
/// by the matrix. ⚠ A band that is not `active` (no bins at this frame size) adds nothing.
#[must_use]
pub fn masking(
    energies: &[f64; BANDS],
    active: &[bool; BANDS],
    spread: &[[f64; BANDS]; BANDS],
    band: usize,
) -> f64 {
    let Some(row) = spread.get(band) else {
        return 0.0;
    };
    (0..BANDS)
        .filter(|&masker| masker != band && active[masker])
        .map(|masker| energies[masker] * row[masker])
        .sum()
}

/// ⛔ **A band's energy against the masking it receives, dB** — how far above (or under) the
/// others it stands.
#[must_use]
pub fn masking_ratio_db(energy: f64, masking: f64) -> f64 {
    crate::level::power_to_db(energy.max(1e-30)) - crate::level::power_to_db(masking.max(1e-30))
}

/// ⛔⛔ **The model's own measure of audibility** — a component of `power` in `band`, against the
/// masking the other bands put on it, dB. ⚠ What `a_masked_tone_gains_audibility…` reads, so the
/// test and the device judge with one model.
#[must_use]
pub fn audibility_db(energies: &[f64; BANDS], band: usize, power: f64) -> f64 {
    let active = [true; BANDS];
    masking_ratio_db(power, masking(energies, &active, &spread_matrix(), band))
}

/// The ISO 226:2003 frequencies, Hz.
const ISO_HZ: [f64; 29] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0,
    6_300.0, 8_000.0, 10_000.0, 12_500.0,
];
/// ISO 226:2003's exponent of loudness perception, per frequency.
const ISO_AF: [f64; 29] = [
    0.532, 0.506, 0.480, 0.455, 0.432, 0.409, 0.387, 0.367, 0.349, 0.330, 0.315, 0.301, 0.288,
    0.276, 0.267, 0.259, 0.253, 0.250, 0.246, 0.244, 0.243, 0.243, 0.243, 0.242, 0.242, 0.245,
    0.254, 0.271, 0.301,
];
/// ISO 226:2003's magnitude of the linear transfer function, dB, per frequency.
const ISO_LU: [f64; 29] = [
    -31.6, -27.2, -23.0, -19.1, -15.9, -13.0, -10.3, -8.1, -6.2, -4.5, -3.1, -2.0, -1.1, -0.4, 0.0,
    0.3, 0.5, 0.0, -2.7, -4.1, -1.0, 1.7, 2.5, 1.2, -2.1, -7.1, -11.2, -10.7, -3.1,
];
/// ISO 226:2003's threshold of hearing, dB, per frequency.
const ISO_TF: [f64; 29] = [
    78.5, 68.7, 59.5, 51.1, 44.0, 37.5, 31.5, 26.5, 22.1, 17.9, 14.4, 11.4, 8.6, 6.2, 4.4, 3.0,
    2.2, 2.4, 3.5, 1.7, -1.3, -4.2, -6.0, -5.4, -1.5, 6.0, 12.6, 13.9, 12.3,
];

/// ⛔ **The sound pressure level a tone at `hz` needs to be heard as loud as `phon`** — ISO
/// 226:2003's equal-loudness formula, its three parameters read between the table's frequencies
/// in log-frequency (and held at the table's ends).
#[must_use]
pub fn equal_loudness_spl(hz: f64, phon: f64) -> f64 {
    let hz = hz.clamp(ISO_HZ[0], ISO_HZ[28]);
    let at = ISO_HZ
        .windows(2)
        .position(|pair| hz <= pair[1])
        .unwrap_or(27);
    let travel = ((hz / ISO_HZ[at]).ln() / (ISO_HZ[at + 1] / ISO_HZ[at]).ln()).clamp(0.0, 1.0);
    let read = |table: &[f64; 29]| (table[at + 1] - table[at]).mul_add(travel, table[at]);
    let (af, lu, tf) = (read(&ISO_AF), read(&ISO_LU), read(&ISO_TF));
    let phon = phon.clamp(0.0, 100.0);
    let a = 4.47e-3 * (10.0_f64.powf(0.025 * phon) - 1.15)
        + (0.4 * 10.0_f64.powf((tf + lu) / 10.0 - 9.0)).powf(af);
    (10.0 / af) * a.max(1e-30).log10() - lu + 94.0
}

/// ⛔ **Listening Level's tilt at `hz`, dB** — what hearing the sound `level_db` louder does to
/// it, at a fixed loudness: the contours flatten as the level rises, so the bass needs less of
/// the rise than the mids to grow as much. ⚠ Zero at 1 kHz by construction, and zero everywhere
/// at a level of zero.
#[must_use]
pub fn listening_tilt_db(hz: f64, level_db: f64) -> f64 {
    if level_db == 0.0 {
        return 0.0;
    }
    let rise =
        equal_loudness_spl(hz, REFERENCE_PHON + level_db) - equal_loudness_spl(hz, REFERENCE_PHON);
    let at_1k = equal_loudness_spl(1_000.0, REFERENCE_PHON + level_db)
        - equal_loudness_spl(1_000.0, REFERENCE_PHON);
    at_1k - rise
}

/// The loudness Listening Level starts from, phon.
const REFERENCE_PHON: f64 = 50.0;

/// ⛔ **How much of the deviation from balance Unmask or Subdue corrects at 100 %** — half, a
/// gentle 2:1 (200 % corrects all of it).
const CORRECTION: f64 = 0.5;

/// ⛔ How far Lift Share moves the line between raising and lowering at ±100 %, dB.
const SHARE_SPAN_DB: f64 = 6.0;

/// `ln(10) / 10`: a power ratio in decibels to its exponent (`exp` where a `powf` a bin would
/// cost twice as much).
const POWER_DB_TO_LN: f64 = core::f64::consts::LN_10 / 10.0;

/// ⛔ **Below this a band is not raised** (−100 dB of a full-scale sine's bin): bringing up a band
/// that holds nothing is raising the noise floor.
const QUIET: f64 = 1e-10;

/// ⛔ **The bands one frame size gives** — computed when the frame changes, never per frame.
#[derive(Clone, Debug)]
pub struct Layout {
    /// Whether each band holds at least one bin at this frame size.
    pub active: [bool; BANDS],
    /// ⛔ A balanced sound's masking ratio per band, dB: pink noise read through these bins.
    pub reference: [f64; BANDS],
    /// Each band's place from the lowest (−1) to the highest (+1), on the Bark scale.
    pub position: [f64; BANDS],
    /// Each band's centre, Bark.
    pub bark: [f64; BANDS],
    /// The spreading, `[maskee][masker]`.
    pub spread: [[f64; BANDS]; BANDS],
    /// ⛔ Each bin's band, or `u8::MAX` for none.
    pub band_of_bin: Vec<u8>,
    /// ⛔ Each bin's two neighbouring active bands and how far between them it lies (log-f).
    pub between: Vec<(u8, u8, f64)>,
}

impl Layout {
    /// A layout able to hold `bins` bins. Off the audio thread.
    #[must_use]
    pub fn with_capacity(bins: usize) -> Self {
        let barks: [f64; BANDS] = core::array::from_fn(|band| bark(BAND_CENTRES_HZ[band]));
        let (low, high) = (barks[0], barks[BANDS - 1]);
        let position = barks.map(|z| 2.0 * (z - low) / (high - low) - 1.0);
        Self {
            active: [false; BANDS],
            reference: [0.0; BANDS],
            position,
            bark: barks,
            spread: spread_matrix(),
            band_of_bin: vec![u8::MAX; bins],
            between: vec![(0, 0, 0.0); bins],
        }
    }

    /// ⛔ **Re-laid for `bins` bins of `bin_hz` each.** ⚠ Allocates nothing: the audio thread
    /// calls it when Quality changes the frame.
    pub fn lay(&mut self, bins: usize, bin_hz: f64) {
        let bins = bins.min(self.band_of_bin.len());
        let mut pink = [0.0; BANDS];
        let mut counts = [0_usize; BANDS];
        for bin in 0..bins {
            #[allow(clippy::cast_precision_loss)]
            let hz = bin as f64 * bin_hz;
            let band = if bin == 0 { None } else { band_of(hz) };
            self.band_of_bin[bin] =
                band.map_or(u8::MAX, |band| u8::try_from(band).unwrap_or(u8::MAX));
            if let Some(band) = band {
                counts[band] += 1;
                pink[band] += 1.0 / hz;
            }
        }
        for band in 0..BANDS {
            self.active[band] = counts[band] > 0;
        }
        for band in 0..BANDS {
            self.reference[band] = if self.active[band] {
                masking_ratio_db(pink[band], masking(&pink, &self.active, &self.spread, band))
            } else {
                0.0
            };
        }
        // ⛔ Each bin between the centres of the active bands either side of it, in log-f, so the
        // band gains become a curve with no step at a band edge.
        let first = (0..BANDS).find(|&band| self.active[band]).unwrap_or(0);
        let last = (0..BANDS)
            .rev()
            .find(|&band| self.active[band])
            .unwrap_or(0);
        for bin in 0..bins {
            #[allow(clippy::cast_precision_loss)]
            let hz = (bin as f64 * bin_hz).max(1.0);
            let narrow = |band: usize| u8::try_from(band).unwrap_or(0);
            self.between[bin] = if hz <= BAND_CENTRES_HZ[first] {
                (narrow(first), narrow(first), 0.0)
            } else if hz >= BAND_CENTRES_HZ[last] {
                (narrow(last), narrow(last), 0.0)
            } else {
                let below = (first..=last)
                    .rev()
                    .find(|&band| self.active[band] && BAND_CENTRES_HZ[band] <= hz)
                    .unwrap_or(first);
                let above = (below + 1..=last)
                    .find(|&band| self.active[band])
                    .unwrap_or(last);
                let travel = if above == below {
                    0.0
                } else {
                    (hz / BAND_CENTRES_HZ[below]).ln()
                        / (BAND_CENTRES_HZ[above] / BAND_CENTRES_HZ[below]).ln()
                };
                (narrow(below), narrow(above), travel.clamp(0.0, 1.0))
            };
        }
    }
}

/// ⛔ **What Balance's controls ask for, worked once a block.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Unmask, 0 … 2.
    pub unmask: f64,
    /// Subdue, 0 … 2.
    pub subdue: f64,
    /// Spectral Lean, −1 (darker) … +1 (brighter).
    pub lean: f64,
    /// Lift Share, −1 (more lowering) … +1 (more raising).
    pub share: f64,
    /// The most any band moves, dB.
    pub range_db: f64,
    /// Each band's weight for Unmask and Subdue, from Low and High Frequency.
    pub reach: [f64; BANDS],
    /// Listening Level's tilt per band, dB.
    pub listening: [f64; BANDS],
}

impl Settings {
    /// ⛔ **The settings for these controls.** ⚠ Off the per-sample path: computes the
    /// equal-loudness tilt (a `powf` a band), once when a control moves.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        unmask: f64,
        subdue: f64,
        lean: f64,
        share: f64,
        range_db: f64,
        low_hz: f64,
        high_hz: f64,
        listening_db: f64,
    ) -> Self {
        let mut reach = [0.0; BANDS];
        let mut listening = [0.0; BANDS];
        for band in 0..BANDS {
            let hz = BAND_CENTRES_HZ[band];
            reach[band] = range_reach(hz, low_hz, high_hz);
            listening[band] = listening_tilt_db(hz, listening_db);
        }
        Self {
            unmask,
            subdue,
            lean: lean.clamp(-1.0, 1.0),
            share: share.clamp(-1.0, 1.0),
            range_db,
            reach,
            listening,
        }
    }
}

/// ⛔ **How much Unmask and Subdue act at `hz`, 0 … 1**, between `low` and `high` — or, swapped,
/// everywhere but between them. ⚠ A third of an octave's fade at each edge, so a limit dragged
/// across a band does not step it.
#[must_use]
pub fn range_reach(hz: f64, low: f64, high: f64) -> f64 {
    const FADE_OCTAVES: f64 = 1.0 / 3.0;
    let ramp = |octaves: f64| (octaves / FADE_OCTAVES + 0.5).clamp(0.0, 1.0);
    let above = |edge: f64| ramp((hz / edge.max(1.0)).log2());
    if low <= high {
        above(low) * (1.0 - above(high))
    } else {
        // ⚠ Swapped: everything but the stretch between High (now the lower) and Low.
        1.0 - above(high) * (1.0 - above(low))
    }
}

/// What one frame of Balance did, for the face.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// The largest raise, dB (0 or more).
    pub raise_db: f64,
    /// The deepest cut, dB (0 or less), and where.
    pub cut_db: f64,
    /// Where the deepest cut sits, Hz.
    pub cut_hz: f64,
    /// −1 … +1: how much more of the spectrum the model raises than lowers (its own split,
    /// before the loudness hold's one offset).
    pub coverage: f64,
}

/// ⛔⛔ **One channel's Balance state** — what persists between frames.
#[derive(Clone, Debug)]
pub struct Balance {
    /// Each band's smoothed gain, dB.
    gains: [f64; BANDS],
}

impl Default for Balance {
    fn default() -> Self {
        Self {
            gains: [0.0; BANDS],
        }
    }
}

impl Balance {
    /// Each band's smoothed gain now, dB (before the loudness hold).
    #[must_use]
    pub const fn band_gains(&self) -> &[f64; BANDS] {
        &self.gains
    }

    /// Back to no gain anywhere.
    pub fn reset(&mut self) {
        self.gains = [0.0; BANDS];
    }

    /// ⛔⛔ **One frame**: `heard` (the time-smoothed power per bin of what the model listens
    /// to — the input, or the key) gives the band gains; `main` (the input's own smoothed
    /// power) holds the loudness; the gain per bin lands in `out`, linear, real and never
    /// negative (D2). `strength` scales Unmask and Subdue for this channel (Stereo Lean);
    /// `step` is how far the band gains move toward their aim this frame (`0 … 1`). The audio
    /// thread: nothing allocated.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        heard: &[f64],
        main: &[f64],
        kweight: &[f64],
        layout: &Layout,
        settings: &Settings,
        strength: f64,
        step: f64,
        bin_hz: f64,
        out: &mut [f64],
    ) -> Stats {
        let bins = heard
            .len()
            .min(main.len())
            .min(out.len())
            .min(kweight.len());
        let bins = bins.min(layout.band_of_bin.len());
        let mut energies = [0.0; BANDS];
        for (bin, power) in heard.iter().enumerate().take(bins) {
            let band = usize::from(layout.band_of_bin[bin]);
            if band < BANDS {
                energies[band] += power;
            }
        }
        let shift = settings.share * SHARE_SPAN_DB;
        let mut aims = [0.0; BANDS];
        for band in 0..BANDS {
            if !layout.active[band] {
                continue;
            }
            let ratio = masking_ratio_db(
                energies[band],
                masking(&energies, &layout.active, &layout.spread, band),
            );
            let deviation = ratio - layout.reference[band] - shift;
            let position = layout.position[band];
            let raise = if energies[band] > QUIET {
                strength
                    * settings.unmask
                    * CORRECTION
                    * (-deviation).max(0.0)
                    * settings.lean.mul_add(position, 1.0).max(0.0)
            } else {
                0.0
            };
            let cut = strength
                * settings.subdue
                * CORRECTION
                * deviation.max(0.0)
                * (-settings.lean).mul_add(position, 1.0).max(0.0);
            let aim = settings.reach[band].mul_add(raise - cut, settings.listening[band]);
            aims[band] = aim.clamp(-settings.range_db, settings.range_db);
        }
        for band in 0..BANDS {
            let gain = &mut self.gains[band];
            *gain = crate::filter::flush_denormal((aims[band] - *gain).mul_add(step, *gain));
        }

        // ⛔ The band gains as a curve over the bins, then the one offset that holds the
        // K-weighted power — what BS.1770 measures — where the input's is.
        let mut before = 0.0;
        let mut after = 0.0;
        let (mut raised, mut lowered, mut counted) = (0_usize, 0_usize, 0_usize);
        for bin in 0..bins {
            let (below, above, travel) = layout.between[bin];
            let low = self.gains[usize::from(below).min(BANDS - 1)];
            let high = self.gains[usize::from(above).min(BANDS - 1)];
            let db = (high - low).mul_add(travel, low);
            out[bin] = db;
            let weighted = main[bin] * kweight[bin];
            before += weighted;
            after += weighted * (db * POWER_DB_TO_LN).exp();
            // ⚠ Which side covers more of the spectrum is the MODEL's split, before the hold's
            // one offset moves every bin alike.
            if layout.band_of_bin[bin] != u8::MAX {
                counted += 1;
                if db > 0.1 {
                    raised += 1;
                } else if db < -0.1 {
                    lowered += 1;
                }
            }
        }
        let hold = if before > 1e-24 && after > 1e-30 {
            crate::level::power_to_db(before) - crate::level::power_to_db(after)
        } else {
            0.0
        }
        .clamp(-24.0, 24.0);

        let mut stats = Stats::default();
        for bin in 0..bins {
            let db = out[bin] + hold;
            out[bin] = (db * 0.5 * POWER_DB_TO_LN).exp();
            if db > stats.raise_db {
                stats.raise_db = db;
            }
            if db < stats.cut_db {
                stats.cut_db = db;
                #[allow(clippy::cast_precision_loss)]
                {
                    stats.cut_hz = bin as f64 * bin_hz;
                }
            }
        }
        #[allow(clippy::cast_precision_loss)]
        if counted > 0 {
            stats.coverage = (raised as f64 - lowered as f64) / counted as f64;
        }
        stats
    }
}
