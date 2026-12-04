//! ⛔⛔ **HEADPHONE CORRECTION — WHAT IS PLAYED, AND WHETHER IT MAY BE FETCHED** — TASK-868 (the
//! owner, 2026-11-14: *"on master - headphones toggle for picking your headphones that you own
//! and it tuning the master to your headphones type so mixes sound good everywhere"*).
//!
//! ▶ A producer picks the headphones they own, and what they HEAR is corrected toward a neutral
//! target. It is a listening aid: it is on the monitoring path and never in a render, a bounce
//! or an export (`wavelyne_audio::correction` is where that is held).
//!
//! ## ⛔ Nothing measured is bundled
//!
//! His answer of 2026-11-16, *"Opt-in download + files"*: Wavelyne carries the NAMES of the
//! models a curve is published for ([`models`]) and nothing else. A picked model's curve is
//! fetched once, from the open AutoEq project, after the producer has allowed it; a curve file
//! of their own always loads, with no network at all.
//!
//! ## ⛔ The three rules of the fetch, and where each is enforced
//!
//! | Rule | Enforced by |
//! |---|---|
//! | **Off until the producer turns it on** | [`may_fetch`] — it reads the STORED preference, never an argument the page passes, exactly as `crate::update::may_check` does |
//! | **Only a model on the bundled list, only its one file** | [`model_url`] — a name that is not on the list has no URL, so the page cannot ask for an address |
//! | **One host, HTTPS, one pinned commit** | [`model_url`] again, pinned by a test; the door itself (`wavelyne-fetch`) refuses any other host |
//!
//! ⚠ Nothing about this machine goes with the request: it is a GET for a static text file.
//!
//! ## ⚠ Everything here is pure
//!
//! No socket and no file: `src-tauri` holds the commands that carry it out, as it does for the
//! updater. So every rule above is tested without a window or a network.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_dsp::devices::{
    eq_correction_controls, eq_curve, CorrectionBand, CorrectionShape, CORRECTION_BANDS,
};

/// ⛔ **The names of the models a curve is published for** — one a line; `#` lines are the
/// file's own note of where the list came from.
const MODELS: &str = include_str!("../data/headphones-autoeq.txt");

/// ⛔ **The one host a curve is fetched from.**
pub const AUTOEQ_HOST: &str = "raw.githubusercontent.com";

/// ⛔ **Where the curves are**: the AutoEq project's results from oratory1990's over-ear
/// measurements, at ONE commit. ⚠ A commit, not a branch: what is at this address never
/// changes, so a curve fetched next year is the curve the list was made from, and a move of
/// that project's folders cannot break a model that is on the list.
const AUTOEQ_RESULTS: &str = "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/\
     7ae0f56d53074872b028649617a22bbb4232feb7/results/oratory1990/over-ear/";

/// The preferences key that holds the opt-in. ⚠ Top level and a plain boolean, so
/// [`crate::prefs::flag_in`] reads it from the document the front end writes.
pub const DOWNLOADS_KEY: &str = "headphoneDownloads";

/// ⛔ **The most a curve's text may weigh.** A published curve is under a kilobyte; a list of
/// a producer's own is a few thousand short lines.
pub const MAX_CURVE_BYTES: usize = 256 * 1024;

/// The most points a frequency/gain list may hold.
const MAX_POINTS: usize = 20_000;
/// The fewest it may hold and still be a curve.
const MIN_POINTS: usize = 4;

/// A section's shape, as the page and the stored setting spell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HeadphoneShape {
    /// A shelf under its frequency.
    LowShelf,
    /// A bell at its frequency.
    Bell,
    /// A shelf over its frequency.
    HighShelf,
}

/// ⛔ **One section of a correction curve.**
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadphoneBand {
    /// Its shape.
    pub shape: HeadphoneShape,
    /// Its frequency, Hz.
    pub hz: f64,
    /// Its gain, dB.
    pub gain_db: f64,
    /// Its Q.
    pub q: f64,
}

/// ⛔ **A correction curve**: a preamp and its sections.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadphoneCurve {
    /// The gain taken off before the sections, dB, so their boosts have room.
    pub preamp_db: f64,
    /// The sections.
    pub bands: Vec<HeadphoneBand>,
}

/// The ranges a section must be inside: `Wavelyne EQ`'s own.
const HZ: (f64, f64) = (20.0, 20_000.0);
const GAIN_DB: (f64, f64) = (-24.0, 24.0);
const Q: (f64, f64) = (0.1, 18.0);

fn inside(value: f64, (low, high): (f64, f64)) -> bool {
    value.is_finite() && value >= low && value <= high
}

impl HeadphoneBand {
    /// Every number finite and inside the equaliser's range.
    fn is_sound(&self) -> bool {
        inside(self.hz, HZ) && inside(self.gain_db, GAIN_DB) && inside(self.q, Q)
    }

    const fn engine(&self) -> CorrectionBand {
        CorrectionBand {
            shape: match self.shape {
                HeadphoneShape::LowShelf => CorrectionShape::LowShelf,
                HeadphoneShape::Bell => CorrectionShape::Bell,
                HeadphoneShape::HighShelf => CorrectionShape::HighShelf,
            },
            hz: self.hz,
            gain_db: self.gain_db,
            q: self.q,
        }
    }
}

impl HeadphoneCurve {
    /// ⛔ **A curve the equaliser can play as it is written**: no more sections than it has
    /// bands, every number finite and in range. ⚠ Asked of a curve read back from the stored
    /// setting too: that file is on disk, where anything can have happened to it.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        self.bands.len() <= CORRECTION_BANDS
            && inside(self.preamp_db, GAIN_DB)
            && self.bands.iter().all(HeadphoneBand::is_sound)
    }

    /// ⛔ **`Wavelyne EQ`'s controls for this curve** — the one equaliser, set to it
    /// (`wavelyne_dsp`'s `eq_correction_controls`).
    #[must_use]
    pub fn controls(&self, linear_phase: bool) -> Vec<f64> {
        let bands: Vec<CorrectionBand> = self.bands.iter().map(HeadphoneBand::engine).collect();
        eq_correction_controls(&bands, self.preamp_db, linear_phase)
    }

    /// The curve the equaliser draws for it at `freqs`, dB.
    #[must_use]
    pub fn drawn(&self, freqs: &[f64]) -> Vec<f64> {
        eq_curve(&self.controls(false), freqs, FIT_RATE).unwrap_or_else(|| vec![0.0; freqs.len()])
    }
}

/// ⛔ **Why a curve's text was refused** — each a thing the producer can be told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "why")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum CurveRefusal {
    /// Over [`MAX_CURVE_BYTES`].
    TooLarge,
    /// Nothing in it is a curve.
    Empty,
    /// A line that could not be read; `line` counts from one.
    Unreadable {
        /// Which line.
        line: u32,
    },
    /// A filter of a kind a correction does not use (a cut, a notch, an all-pass).
    Unsupported {
        /// Which line.
        line: u32,
    },
    /// A number outside what the equaliser can play, or not a number.
    OutOfRange {
        /// Which line.
        line: u32,
    },
    /// More sections than the equaliser has bands.
    TooManyBands,
    /// Too few points to be a curve.
    TooFewPoints,
}

/// A line's number, counting from one, as the page is told it.
fn line_number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// The number after `key` in a filter's words: `Fc 105 Hz` answers 105.
fn after(words: &[&str], key: &str) -> Option<f64> {
    let at = words
        .iter()
        .position(|word| word.eq_ignore_ascii_case(key))?;
    words.get(at + 1)?.parse::<f64>().ok()
}

/// ⛔⛔ **A PUBLISHED CURVE, READ** — the text the AutoEq project publishes for a model, and the
/// one a parametric equaliser exports:
///
/// ```text
/// Preamp: -6.0 dB
/// Filter 1: ON LSC Fc 105 Hz Gain 7.5 dB Q 0.70
/// Filter 2: ON PK Fc 2800 Hz Gain -2.4 dB Q 5.00
/// Filter 3: ON HSC Fc 10000 Hz Gain 3.5 dB Q 0.70
/// ```
///
/// ⚠ **Strict, because it comes off the network or out of a file somebody was handed.** A line
/// that is not a preamp, a filter, a comment or blank refuses the whole text; so does a number
/// that is not finite or is outside the equaliser's range (never clamped: a curve played
/// differently from how it is written is the wrong curve), a kind of filter a correction does
/// not use, and more filters than there are bands. A filter switched `OFF` is left out.
///
/// # Errors
///
/// A [`CurveRefusal`] that says why and, where there is one, on which line.
pub fn parse_parametric(text: &str) -> Result<HeadphoneCurve, CurveRefusal> {
    if text.len() > MAX_CURVE_BYTES {
        return Err(CurveRefusal::TooLarge);
    }
    let mut curve = HeadphoneCurve::default();
    let mut said_anything = false;
    for (index, raw) in text.lines().enumerate() {
        let line = line_number(index);
        let text = raw.trim().trim_start_matches('\u{feff}');
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let Some((head, rest)) = text.split_once(':') else {
            return Err(CurveRefusal::Unreadable { line });
        };
        let words: Vec<&str> = rest.split_whitespace().collect();
        let head = head.trim();
        if head.eq_ignore_ascii_case("preamp") {
            let Some(db) = words.first().and_then(|word| word.parse::<f64>().ok()) else {
                return Err(CurveRefusal::Unreadable { line });
            };
            if !inside(db, GAIN_DB) {
                return Err(CurveRefusal::OutOfRange { line });
            }
            curve.preamp_db = db;
            said_anything = true;
            continue;
        }
        if !head
            .split_whitespace()
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("filter"))
        {
            return Err(CurveRefusal::Unreadable { line });
        }
        let (Some(state), Some(kind)) = (words.first(), words.get(1)) else {
            return Err(CurveRefusal::Unreadable { line });
        };
        if state.eq_ignore_ascii_case("off") {
            said_anything = true;
            continue;
        }
        if !state.eq_ignore_ascii_case("on") {
            return Err(CurveRefusal::Unreadable { line });
        }
        let shape = match kind.to_ascii_uppercase().as_str() {
            "PK" | "PEQ" | "MODAL" => HeadphoneShape::Bell,
            "LSC" | "LS" => HeadphoneShape::LowShelf,
            "HSC" | "HS" => HeadphoneShape::HighShelf,
            _ => return Err(CurveRefusal::Unsupported { line }),
        };
        let (Some(hz), Some(gain_db)) = (after(&words, "Fc"), after(&words, "Gain")) else {
            return Err(CurveRefusal::Unreadable { line });
        };
        // ⚠ A shelf written without a Q is the plain shelf: the cookbook's 1/√2.
        let q = match (after(&words, "Q"), shape) {
            (Some(q), _) => q,
            (None, HeadphoneShape::LowShelf | HeadphoneShape::HighShelf) => {
                core::f64::consts::FRAC_1_SQRT_2
            }
            (None, HeadphoneShape::Bell) => return Err(CurveRefusal::Unreadable { line }),
        };
        let band = HeadphoneBand {
            shape,
            hz,
            gain_db,
            q,
        };
        if !band.is_sound() {
            return Err(CurveRefusal::OutOfRange { line });
        }
        if curve.bands.len() == CORRECTION_BANDS {
            return Err(CurveRefusal::TooManyBands);
        }
        curve.bands.push(band);
        said_anything = true;
    }
    if said_anything {
        Ok(curve)
    } else {
        Err(CurveRefusal::Empty)
    }
}

/// ⛔ **A frequency/gain list, read**: one point a line, a frequency in Hz then a gain in dB,
/// parted by a comma, a semicolon, a tab or spaces. A first line of column names is allowed;
/// `#` and `*` lines are comments. The points come back in order of frequency.
///
/// # Errors
///
/// A [`CurveRefusal`]: too large, a line that is not two numbers, a frequency or a gain no
/// correction has, or too few points to be a curve.
pub fn parse_points(text: &str) -> Result<Vec<(f64, f64)>, CurveRefusal> {
    if text.len() > MAX_CURVE_BYTES {
        return Err(CurveRefusal::TooLarge);
    }
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut header_allowed = true;
    for (index, raw) in text.lines().enumerate() {
        let line = line_number(index);
        let text = raw.trim().trim_start_matches('\u{feff}');
        if text.is_empty() || text.starts_with('#') || text.starts_with('*') {
            continue;
        }
        let mut numbers = text
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter(|word| !word.is_empty())
            .map(str::parse::<f64>);
        let (Some(Ok(hz)), Some(Ok(db))) = (numbers.next(), numbers.next()) else {
            // ⚠ One line of column names, before any point.
            if header_allowed {
                header_allowed = false;
                continue;
            }
            return Err(CurveRefusal::Unreadable { line });
        };
        header_allowed = false;
        if !(hz.is_finite() && hz > 0.0 && hz <= 96_000.0) || !inside(db, GAIN_DB) {
            return Err(CurveRefusal::OutOfRange { line });
        }
        if points.len() == MAX_POINTS {
            return Err(CurveRefusal::TooLarge);
        }
        points.push((hz, db));
    }
    if points.len() < MIN_POINTS {
        return Err(if points.is_empty() {
            CurveRefusal::Empty
        } else {
            CurveRefusal::TooFewPoints
        });
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points.dedup_by(|later, earlier| later.0.total_cmp(&earlier.0).is_eq());
    if points.len() < MIN_POINTS {
        return Err(CurveRefusal::TooFewPoints);
    }
    Ok(points)
}

/// The rate a curve is fitted and drawn at. ⚠ The sections are designed for the stream's own
/// rate when they play; up to 20 kHz the curve is the same at every rate a stream runs at.
const FIT_RATE: f64 = 48_000.0;
/// How close a fit is left alone, dB.
const FIT_GOOD_DB: f64 = 0.15;

/// A twenty-fourth of an octave apart, 20 Hz to 20 kHz: where a fit is measured.
fn fit_grid() -> Vec<f64> {
    (0..=240)
        .map(|n| 20.0 * 2f64.powf(f64::from(n) / 24.0))
        .filter(|hz| *hz <= 20_000.0)
        .collect()
}

/// The list's gain at `hz`: a straight line between its neighbours on a log-frequency axis, and
/// the end value past either end.
fn list_at(points: &[(f64, f64)], hz: f64) -> f64 {
    let Some(first) = points.first() else {
        return 0.0;
    };
    if hz <= first.0 {
        return first.1;
    }
    for pair in points.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        if hz <= high.0 {
            let span = (high.0 / low.0).ln();
            if span <= 0.0 {
                return high.1;
            }
            let along = (hz / low.0).ln() / span;
            return along.mul_add(high.1 - low.1, low.1);
        }
    }
    points.last().map_or(0.0, |last| last.1)
}

/// ⛔ **A list, fitted**: the curve the equaliser plays for it, and how far the fit is from the
/// list at its worst, dB.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    /// The curve.
    pub curve: HeadphoneCurve,
    /// The worst miss, 20 Hz to 20 kHz, dB.
    pub worst_db: f64,
}

/// One band's own curve on the grid.
fn band_curve(band: &HeadphoneBand, grid: &[f64]) -> Vec<f64> {
    HeadphoneCurve {
        preamp_db: 0.0,
        bands: vec![*band],
    }
    .drawn(grid)
}

/// The sum of the squares of what is left.
fn cost(left: &[f64]) -> f64 {
    left.iter().map(|db| db * db).sum()
}

/// A band held to the equaliser's ranges.
fn held(mut band: HeadphoneBand) -> HeadphoneBand {
    band.hz = band.hz.clamp(HZ.0, HZ.1);
    band.gain_db = band.gain_db.clamp(GAIN_DB.0, GAIN_DB.1);
    band.q = band.q.clamp(0.3, 10.0);
    band
}

/// ⛔ **One band moved to where it fits best**, the others standing still: its gain, its
/// frequency and its Q in turn, in steps that get smaller, each kept only if what is left of
/// the list gets smaller. `without` is the list less every OTHER band.
fn settle(band: &mut HeadphoneBand, without: &[f64], grid: &[f64]) {
    let left_with = |band: &HeadphoneBand| -> f64 {
        let own = band_curve(band, grid);
        without
            .iter()
            .zip(&own)
            .map(|(rest, own)| (rest - own) * (rest - own))
            .sum()
    };
    let mut best = left_with(band);
    for (gain_step, ratio) in [(1.0, 1.15), (0.3, 1.05), (0.1, 1.015)] {
        for _ in 0..3 {
            let before = best;
            let tries = [
                HeadphoneBand {
                    gain_db: band.gain_db + gain_step,
                    ..*band
                },
                HeadphoneBand {
                    gain_db: band.gain_db - gain_step,
                    ..*band
                },
                HeadphoneBand {
                    hz: band.hz * ratio,
                    ..*band
                },
                HeadphoneBand {
                    hz: band.hz / ratio,
                    ..*band
                },
                HeadphoneBand {
                    q: band.q * ratio * ratio,
                    ..*band
                },
                HeadphoneBand {
                    q: band.q / (ratio * ratio),
                    ..*band
                },
            ];
            for candidate in tries {
                let candidate = held(candidate);
                let left = left_with(&candidate);
                if left < best {
                    best = left;
                    *band = candidate;
                }
            }
            if best >= before {
                break;
            }
        }
    }
}

/// ⛔⛔ **A FREQUENCY/GAIN LIST AS THE EQUALISER'S BANDS** — the producer's own curve.
///
/// A list is any shape; the equaliser plays shelves and bells. So the list is fitted: the band
/// that takes the most off what is left is added where the list is furthest from the fit so
/// far, settled, and the next one added, until the fit is within [`FIT_GOOD_DB`] everywhere or
/// the bands are used; then every band is settled again against all the others. The loudest
/// the list asks for is taken off as the preamp, so no boost has to clip. ⚠ What is measured is
/// `Wavelyne EQ`'s own curve (`eq_curve`), never a second formula, so the fit's worst miss is
/// what will be heard.
#[must_use]
pub fn fit(points: &[(f64, f64)]) -> Fitted {
    let grid = fit_grid();
    let target: Vec<f64> = grid.iter().map(|hz| list_at(points, *hz)).collect();
    let mut bands: Vec<HeadphoneBand> = Vec::new();
    let mut curves: Vec<Vec<f64>> = Vec::new();
    let left_of = |curves: &[Vec<f64>], skip: Option<usize>| -> Vec<f64> {
        let mut left = target.clone();
        for (index, curve) in curves.iter().enumerate() {
            if Some(index) == skip {
                continue;
            }
            for (left, own) in left.iter_mut().zip(curve) {
                *left -= own;
            }
        }
        left
    };
    let last = grid.len() - 1;
    let (mut low_shelf, mut high_shelf) = (false, false);
    while bands.len() < CORRECTION_BANDS {
        let left = left_of(&curves, None);
        let (at, off) =
            left.iter()
                .copied()
                .enumerate()
                .fold((0, 0.0_f64), |worst, (index, db)| {
                    if db.abs() > worst.1.abs() {
                        (index, db)
                    } else {
                        worst
                    }
                });
        if off.abs() < FIT_GOOD_DB {
            break;
        }
        // ⚠ A miss that runs to an end of the range at more than half its height is a shelf's;
        // one shelf an end.
        let runs_low = !low_shelf && grid[at] < 250.0 && left[0] * off > 0.5 * off * off;
        let runs_high = !high_shelf && grid[at] > 4_000.0 && left[last] * off > 0.5 * off * off;
        // How wide the miss is at half its height, in octaves.
        let half = 0.5 * off.abs();
        let mut low = at;
        while low > 0 && left[low - 1] * off.signum() > half {
            low -= 1;
        }
        let mut high = at;
        while high < last && left[high + 1] * off.signum() > half {
            high += 1;
        }
        let octaves = ((grid[high] / grid[low]).log2()).max(1.0 / 12.0);
        let mut band = if runs_low {
            low_shelf = true;
            HeadphoneBand {
                shape: HeadphoneShape::LowShelf,
                hz: grid[high].clamp(40.0, 400.0),
                gain_db: left[0],
                q: core::f64::consts::FRAC_1_SQRT_2,
            }
        } else if runs_high {
            high_shelf = true;
            HeadphoneBand {
                shape: HeadphoneShape::HighShelf,
                hz: grid[low].clamp(2_000.0, 12_000.0),
                gain_db: left[last],
                q: core::f64::consts::FRAC_1_SQRT_2,
            }
        } else {
            let width = 2f64.powf(octaves);
            HeadphoneBand {
                shape: HeadphoneShape::Bell,
                hz: grid[at],
                gain_db: off,
                q: width.sqrt() / (width - 1.0),
            }
        };
        band = held(band);
        settle(&mut band, &left, &grid);
        curves.push(band_curve(&band, &grid));
        bands.push(band);
    }
    for _ in 0..2 {
        for index in 0..bands.len() {
            let without = left_of(&curves, Some(index));
            let before = cost(&left_of(&curves, None));
            let mut band = bands[index];
            settle(&mut band, &without, &grid);
            let own = band_curve(&band, &grid);
            let after: f64 = without
                .iter()
                .zip(&own)
                .map(|(rest, own)| (rest - own) * (rest - own))
                .sum();
            if after < before {
                bands[index] = band;
                curves[index] = own;
            }
        }
    }
    let left = left_of(&curves, None);
    let worst_db = left.iter().fold(0.0_f64, |worst, db| worst.max(db.abs()));
    // ⚠ The loudest the fitted curve plays, brought down to nothing: headroom for every boost.
    let loudest = target
        .iter()
        .zip(&left)
        .map(|(target, left)| target - left)
        .fold(0.0_f64, f64::max);
    Fitted {
        curve: HeadphoneCurve {
            preamp_db: (-loudest).clamp(GAIN_DB.0, 0.0),
            bands,
        },
        worst_db,
    }
}

/// ⛔ **What a curve file turned out to be.**
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The curve the equaliser plays.
    pub curve: HeadphoneCurve,
    /// `Some` for a frequency/gain list: the fit's worst miss, dB. `None` for a curve that was
    /// written as sections, which is played exactly as written.
    pub worst_db: Option<f64>,
}

/// ⛔ **A curve file of the producer's own, of either kind**: the published text (a preamp and
/// filters), read as written; or a frequency/gain list, fitted.
///
/// # Errors
///
/// The [`CurveRefusal`] of whichever it was.
pub fn load(text: &str) -> Result<Loaded, CurveRefusal> {
    let written = text.lines().any(|line| {
        let head = line
            .trim()
            .trim_start_matches('\u{feff}')
            .to_ascii_lowercase();
        head.starts_with("filter") || head.starts_with("preamp")
    });
    if written {
        return parse_parametric(text).map(|curve| Loaded {
            curve,
            worst_db: None,
        });
    }
    let fitted = fit(&parse_points(text)?);
    Ok(Loaded {
        curve: fitted.curve,
        worst_db: Some(fitted.worst_db),
    })
}

/// ⛔ **Every model a curve is published for**, in the list's own order (by name).
pub fn models() -> impl Iterator<Item = &'static str> {
    MODELS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Whether `name` is on the list, exactly as it is written there.
#[must_use]
pub fn is_listed(name: &str) -> bool {
    models().any(|model| model == name)
}

/// A path segment with everything but letters, digits and `-._~` percent-encoded.
fn segment(name: &str) -> String {
    use core::fmt::Write as _;
    let mut out = String::with_capacity(name.len() * 3);
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// ⛔⛔ **THE ONE ADDRESS A MODEL'S CURVE IS FETCHED FROM** — `None` for any name that is not on
/// the bundled list.
///
/// ⚠ So the page never names an address: it names a model, and only a listed one has a URL.
/// The address is the pinned commit's folder for that model and its one parametric file, the
/// name percent-encoded as a single path segment (a `/` or a `..` in a name could not survive
/// it, and no listed name has either).
#[must_use]
pub fn model_url(name: &str) -> Option<String> {
    if !is_listed(name) {
        return None;
    }
    let part = segment(name);
    Some(format!("{AUTOEQ_RESULTS}{part}/{part}%20ParametricEQ.txt"))
}

/// ⛔ **May a curve be fetched at all?** — only when the stored preferences say so.
///
/// ⚠ `document` is the raw preferences file, not what the page claims. Off for a missing file,
/// a broken one, a missing key and anything that is not literally `true`: off by default, in
/// the safe direction (`crate::prefs::flag_in`).
#[must_use]
pub fn may_fetch(document: Option<&str>) -> bool {
    document.is_some_and(|text| crate::prefs::flag_in(text, DOWNLOADS_KEY))
}

/// ⛔ **What the machine keeps**: whether the correction is on, its phase, and the curve with
/// where it came from. ⚠ The machine's, never the project's: the headphones are the
/// listener's, and a project opened on another desk must not carry them along.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HeadphoneSetting {
    /// The key: whether what is heard is corrected.
    pub on: bool,
    /// Linear phase, or the sections as they are (zero latency).
    pub linear_phase: bool,
    /// The model's name, or the file's.
    pub name: Option<String>,
    /// The curve came from a file of the producer's own.
    pub from_file: bool,
    /// A fitted list's worst miss, dB.
    pub worst_db: Option<f64>,
    /// The curve, once there is one.
    pub curve: Option<HeadphoneCurve>,
}

impl HeadphoneSetting {
    /// ⛔ **The setting read back from disk.** ⚠ Anything that is not a sound setting is the
    /// default — off, with no curve — rather than a refusal: a broken file must never be the
    /// reason nothing plays, and it must never be played either.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        let Ok(mut setting) = serde_json::from_str::<Self>(text) else {
            return Self::default();
        };
        if setting
            .curve
            .as_ref()
            .is_some_and(|curve| !curve.is_sound())
        {
            return Self::default();
        }
        if setting.worst_db.is_some_and(|db| !db.is_finite()) {
            setting.worst_db = None;
        }
        if let Some(name) = &mut setting.name {
            // ⚠ At a character's edge: a cut inside one is a panic.
            let mut cut = name.len().min(MAX_NAME);
            while !name.is_char_boundary(cut) {
                cut -= 1;
            }
            name.truncate(cut);
        }
        setting
    }

    /// The setting as it is written to disk.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| String::from("{}"))
    }

    /// ⛔ **What the monitoring path plays**: `Wavelyne EQ`'s controls, when the key is on and
    /// there is a curve; `None` otherwise, which is the stage out of the path.
    #[must_use]
    pub fn plays(&self) -> Option<Vec<f64>> {
        let curve = self.curve.as_ref().filter(|_| self.on)?;
        Some(curve.controls(self.linear_phase))
    }

    /// What the page is shown.
    #[must_use]
    pub fn view(&self, downloads: bool) -> HeadphoneView {
        HeadphoneView {
            on: self.on && self.curve.is_some(),
            linear_phase: self.linear_phase,
            name: self.name.clone(),
            from_file: self.from_file,
            worst_db: self.worst_db,
            bands: self.curve.as_ref().map_or(0, |curve| {
                u32::try_from(curve.bands.len()).unwrap_or(u32::MAX)
            }),
            has_curve: self.curve.is_some(),
            downloads,
        }
    }
}

/// The longest a name is kept, in bytes.
const MAX_NAME: usize = 120;

/// ⛔ **The correction, as the page shows it.** ⚠ The curve's numbers stay in the backend: the
/// page needs to say what is on, never to redraw a measurement.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct HeadphoneView {
    /// What is heard is corrected.
    pub on: bool,
    /// Linear phase.
    pub linear_phase: bool,
    /// The model's name, or the file's.
    pub name: Option<String>,
    /// The curve came from a file.
    pub from_file: bool,
    /// A fitted list's worst miss, dB.
    pub worst_db: Option<f64>,
    /// How many sections the curve has.
    pub bands: u32,
    /// There is a curve to play.
    pub has_curve: bool,
    /// The producer has allowed curves to be downloaded.
    pub downloads: bool,
}

/// ⛔ **What came of asking for a curve** — a model picked, or a file chosen. Each is a thing
/// the page can say; none is an error string to be shown raw.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "outcome")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum HeadphoneAnswer {
    /// The curve is in: what the page shows now.
    Set {
        /// The correction, as it stands.
        view: HeadphoneView,
    },
    /// The producer closed the file picker without choosing.
    Cancelled,
    /// ⛔ Curves may not be downloaded: the producer has not allowed it. Nothing was asked of
    /// the network.
    DownloadsOff,
    /// The model is not on the list. Nothing was asked of the network.
    NotListed,
    /// The curve could not be fetched (no connection, or the server did not have it).
    Unreachable,
    /// The file could not be read from disk.
    Unreadable,
    /// The text was not a curve, and why.
    Refused {
        /// Why.
        refusal: CurveRefusal,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠ A made-up curve in the published form. Never a real model's numbers.
    const WRITTEN: &str = "Preamp: -6.5 dB\n\
        Filter 1: ON LSC Fc 110 Hz Gain 7.5 dB Q 0.70\n\
        Filter 2: ON PK Fc 52 Hz Gain -6.0 dB Q 0.60\n\
        Filter 3: OFF PK Fc 400 Hz Gain 9.0 dB Q 1.00\n\
        # a note somebody left\n\
        \n\
        Filter 4: ON PK Fc 2800 Hz Gain -2.4 dB Q 5.00\n\
        Filter 5: ON HSC Fc 10000 Hz Gain 3.5 dB Q 0.70\n";

    #[test]
    fn a_published_curve_is_read_as_it_is_written() {
        let curve = parse_parametric(WRITTEN).expect("read");
        assert!((curve.preamp_db + 6.5).abs() < 1e-12);
        assert_eq!(
            curve.bands,
            vec![
                HeadphoneBand {
                    shape: HeadphoneShape::LowShelf,
                    hz: 110.0,
                    gain_db: 7.5,
                    q: 0.7
                },
                HeadphoneBand {
                    shape: HeadphoneShape::Bell,
                    hz: 52.0,
                    gain_db: -6.0,
                    q: 0.6
                },
                // ⚠ The filter switched OFF is not in it.
                HeadphoneBand {
                    shape: HeadphoneShape::Bell,
                    hz: 2_800.0,
                    gain_db: -2.4,
                    q: 5.0
                },
                HeadphoneBand {
                    shape: HeadphoneShape::HighShelf,
                    hz: 10_000.0,
                    gain_db: 3.5,
                    q: 0.7
                },
            ]
        );
        assert!(curve.is_sound());
        // ⚠ Windows line ends, a byte-order mark and lower case are the same curve.
        let dressed = format!("\u{feff}{}", WRITTEN.replace('\n', "\r\n").to_lowercase());
        assert_eq!(parse_parametric(&dressed).expect("read"), curve);
        // A shelf with no Q is the plain shelf.
        let plain = parse_parametric("Filter 1: ON LS Fc 100 Hz Gain 3 dB").expect("read");
        assert!((plain.bands[0].q - core::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    }

    /// ⛔ **A malformed file is refused**, whole, and says where.
    #[test]
    fn a_malformed_curve_is_refused_and_says_where() {
        let refused = |text: &str| parse_parametric(text).expect_err("it was read");
        assert_eq!(refused(""), CurveRefusal::Empty);
        assert_eq!(refused("# only a note\n\n"), CurveRefusal::Empty);
        assert_eq!(
            refused("Preamp: -3 dB\nhello there\n"),
            CurveRefusal::Unreadable { line: 2 }
        );
        assert_eq!(
            refused("Filter 1: ON PK Fc 1000 Hz Gain 3 dB"),
            CurveRefusal::Unreadable { line: 1 },
            "a bell with no Q"
        );
        assert_eq!(
            refused("Filter 1: MAYBE PK Fc 1000 Hz Gain 3 dB Q 1"),
            CurveRefusal::Unreadable { line: 1 }
        );
        assert_eq!(
            refused("Filter 1: ON PK Fc lots Hz Gain 3 dB Q 1"),
            CurveRefusal::Unreadable { line: 1 }
        );
        // A kind a correction does not use.
        for kind in ["LP", "HP", "NO", "AP", "BP"] {
            assert_eq!(
                refused(&format!(
                    "Preamp: 0 dB\nFilter 1: ON {kind} Fc 1000 Hz Gain 0 dB Q 1"
                )),
                CurveRefusal::Unsupported { line: 2 },
                "{kind}"
            );
        }
        // A number the equaliser cannot play, or that is not one: refused, never clamped.
        for line in [
            "Filter 1: ON PK Fc 5 Hz Gain 3 dB Q 1",
            "Filter 1: ON PK Fc 30000 Hz Gain 3 dB Q 1",
            "Filter 1: ON PK Fc 1000 Hz Gain 40 dB Q 1",
            "Filter 1: ON PK Fc 1000 Hz Gain 3 dB Q 0",
            "Filter 1: ON PK Fc 1000 Hz Gain 3 dB Q 99",
            "Filter 1: ON PK Fc 1000 Hz Gain NaN dB Q 1",
            "Filter 1: ON PK Fc inf Hz Gain 3 dB Q 1",
            "Preamp: -60 dB",
            "Preamp: nan dB",
        ] {
            assert_eq!(
                refused(line),
                CurveRefusal::OutOfRange { line: 1 },
                "{line}"
            );
        }
        // More filters than the equaliser has bands.
        let many: String = (1..=CORRECTION_BANDS + 1)
            .map(|n| format!("Filter {n}: ON PK Fc {} Hz Gain 1 dB Q 1\n", 100 * n))
            .collect();
        assert_eq!(refused(&many), CurveRefusal::TooManyBands);
        // Too large to be a curve.
        let huge = "#".repeat(MAX_CURVE_BYTES + 1);
        assert_eq!(refused(&huge), CurveRefusal::TooLarge);
        assert_eq!(parse_points(&huge), Err(CurveRefusal::TooLarge));
    }

    #[test]
    fn a_frequency_gain_list_is_read_in_every_common_form() {
        let want = vec![(20.0, 3.0), (100.0, 1.5), (1_000.0, 0.0), (10_000.0, -2.0)];
        for text in [
            "20,3\n100,1.5\n1000,0\n10000,-2\n",
            "frequency,gain\r\n20,3\r\n100,1.5\r\n1000,0\r\n10000,-2\r\n",
            "* a measurement\n20\t3\n100\t1.5\n1000\t0\n10000\t-2",
            "# out of order, and a third column\n1000; 0; 9\n20; 3; 9\n10000; -2; 9\n100; 1.5; 9\n",
            "  20   3.0\n 100   1.5\n1000   0.0\n10000 -2.0\n",
        ] {
            assert_eq!(parse_points(text).expect("read"), want, "{text:?}");
        }
        assert_eq!(
            parse_points("20,3\n100,1\n"),
            Err(CurveRefusal::TooFewPoints)
        );
        assert_eq!(parse_points("\n\n"), Err(CurveRefusal::Empty));
        assert_eq!(
            parse_points("f,g\n20,3\noops\n100,1\n1000,0\n5000,1\n"),
            Err(CurveRefusal::Unreadable { line: 3 })
        );
        for text in [
            "20,3\n100,99\n1000,0\n5000,1\n",
            "20,3\n-5,1\n1000,0\n5000,1\n",
            "20,3\n100,nan\n1000,0\n5000,1\n",
        ] {
            assert_eq!(
                parse_points(text),
                Err(CurveRefusal::OutOfRange { line: 2 }),
                "{text:?}"
            );
        }
    }

    /// The worst a curve is from a list, 20 Hz to 20 kHz, by the equaliser's own drawing.
    fn worst(curve: &HeadphoneCurve, points: &[(f64, f64)]) -> f64 {
        let grid = fit_grid();
        curve
            .drawn(&grid)
            .iter()
            .zip(&grid)
            .map(|(db, hz)| (db - curve.preamp_db - list_at(points, *hz)).abs())
            .fold(0.0, f64::max)
    }

    /// ⛔ **A list of the producer's own is played within half a decibel**: a made-up smooth
    /// correction (a lift under 100 Hz, a dip, a narrow notch's worth of cut, a tilt at the
    /// top), a point every sixth of an octave.
    #[test]
    fn a_smooth_list_is_fitted_within_half_a_decibel() {
        let bump = |hz: f64, centre: f64, octaves: f64, db: f64| {
            let away = (hz / centre).log2() / octaves;
            db * (-away * away).exp()
        };
        let points: Vec<(f64, f64)> = (0..=60)
            .map(|n| {
                let hz = 20.0 * 2f64.powf(f64::from(n) / 6.0);
                let db = 5.0 / (1.0 + (hz / 90.0).powi(2))
                    + bump(hz, 300.0, 0.8, -3.0)
                    + bump(hz, 3_200.0, 0.25, -4.0)
                    + bump(hz, 6_000.0, 0.5, 2.5)
                    + 3.0 * (hz / 20_000.0).min(1.0).powi(2);
                (hz, db)
            })
            .collect();
        let fitted = fit(&points);
        assert!(fitted.curve.is_sound());
        assert!(fitted.curve.bands.len() <= CORRECTION_BANDS);
        assert!(
            fitted.worst_db < 0.5,
            "the fit is {:.2} dB off at its worst, with {} bands",
            fitted.worst_db,
            fitted.curve.bands.len()
        );
        // ⚠ What it reports is what the equaliser draws.
        assert!((worst(&fitted.curve, &points) - fitted.worst_db).abs() < 1e-6);
        // ⚠ And the loudest it plays is no louder than it came in: headroom for the boosts.
        let grid = fit_grid();
        let loudest = fitted
            .curve
            .drawn(&grid)
            .iter()
            .copied()
            .fold(f64::MIN, f64::max);
        assert!(
            loudest < 0.01 && loudest > -1.0,
            "the loudest it plays is {loudest:.2} dB"
        );
        println!(
            "fitted with {} bands, {:.3} dB off at its worst",
            fitted.curve.bands.len(),
            fitted.worst_db
        );
    }

    /// ⛔ A list that is flat needs no band, and a file of either kind loads by what it is.
    #[test]
    fn a_file_of_either_kind_loads_by_what_it_is() {
        let flat = fit(&[(20.0, 0.0), (200.0, 0.0), (2_000.0, 0.0), (20_000.0, 0.0)]);
        assert!(flat.curve.bands.is_empty() && flat.worst_db < 1e-9);
        let written = load(WRITTEN).expect("loaded");
        assert_eq!(
            written.worst_db, None,
            "written as sections: played as written"
        );
        assert_eq!(written.curve.bands.len(), 4);
        let list = load("20,4\n60,3\n200,0\n2000,0\n20000,0\n").expect("loaded");
        assert!(
            list.worst_db.is_some_and(|db| db < 0.5),
            "{:?}",
            list.worst_db
        );
        assert!(!list.curve.bands.is_empty());
        assert_eq!(load("nothing here"), Err(CurveRefusal::Empty));
        assert_eq!(
            load("Preamp: 0 dB\nFilter 1: ON NO Fc 50 Hz Gain 0 dB Q 9"),
            Err(CurveRefusal::Unsupported { line: 2 })
        );
    }

    /// ⛔ **The bundled list is names, in order, and nothing else.**
    #[test]
    fn the_list_is_names_and_only_names() {
        let names: Vec<&str> = models().collect();
        assert!(names.len() > 400, "{} models", names.len());
        assert!(names.contains(&"Sony MDR-7506"), "the owner's own pair");
        let mut sorted = names.clone();
        sorted.sort_by_key(|name| name.to_lowercase());
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "a name twice");
        for name in &names {
            assert!(!name.is_empty() && name.len() <= MAX_NAME, "{name:?}");
            assert!(
                !name.contains(['/', '\\', '\n', '\r']) && !name.contains(".."),
                "{name:?} could not be one path segment"
            );
            // ⚠ No line of it is a measurement: a name is never a number.
            assert!(name.parse::<f64>().is_err(), "{name:?}");
        }
        assert!(
            !MODELS.contains("Filter") && !MODELS.contains("Preamp"),
            "a curve is in the list"
        );
    }

    /// ⛔⛔ **ONLY A LISTED MODEL HAS AN ADDRESS, AND IT IS THE ONE HOST AT THE ONE COMMIT.**
    #[test]
    fn only_a_listed_model_has_an_address_and_it_is_pinned() {
        let prefix = format!("https://{AUTOEQ_HOST}/jaakkopasanen/AutoEq/");
        for name in models() {
            let url = model_url(name).expect("a listed model has an address");
            assert!(url.starts_with(&prefix), "{url}");
            let rest = &url[prefix.len()..];
            let (commit, path) = rest.split_once('/').expect("a commit, then a path");
            assert!(
                commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()),
                "{commit} is not a commit: a branch moves"
            );
            assert!(path.starts_with("results/oratory1990/over-ear/"), "{path}");
            assert!(path.ends_with("%20ParametricEQ.txt"), "{path}");
            // ⚠ Two segments after the folder, and nothing in either but what a segment holds.
            let tail = &path["results/oratory1990/over-ear/".len()..];
            assert_eq!(tail.matches('/').count(), 1, "{tail}");
            assert!(
                tail.bytes().all(|b| b.is_ascii_alphanumeric()
                    || matches!(b, b'-' | b'.' | b'_' | b'~' | b'%' | b'/')),
                "{tail}"
            );
            assert!(!tail.contains(".."), "{tail}");
        }
        assert_eq!(
            model_url("Sony MDR-7506").as_deref(),
            Some(
                "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/\
                 7ae0f56d53074872b028649617a22bbb4232feb7/results/oratory1990/over-ear/\
                 Sony%20MDR-7506/Sony%20MDR-7506%20ParametricEQ.txt"
            )
        );
        // ⛔ Nothing that is not on the list, however it is dressed.
        for name in [
            "",
            "sony mdr-7506",
            "Sony MDR-7506 ",
            "../../../etc/passwd",
            "Sony MDR-7506/../../x",
            "https://example.com/x",
            "Sony MDR-7506?x=1",
            "# Headphone models",
        ] {
            assert_eq!(model_url(name), None, "{name:?}");
        }
    }

    /// ⛔ **Off until the stored preferences say otherwise.**
    #[test]
    fn a_curve_may_be_fetched_only_when_the_stored_preference_says_so() {
        assert!(!may_fetch(None));
        for document in [
            "",
            "{}",
            "not json",
            r#"{"headphoneDownloads": false}"#,
            r#"{"headphoneDownloads": "true"}"#,
            r#"{"headphoneDownloads": 1}"#,
            r#"{"other": true}"#,
            r#"{"nested": {"headphoneDownloads": true}}"#,
        ] {
            assert!(!may_fetch(Some(document)), "{document}");
        }
        assert!(may_fetch(Some(
            r#"{"headphoneDownloads": true, "theme": "dark"}"#
        )));
    }

    /// ⛔ **The stored setting**: kept as it was left; a broken or unsound file is off with no
    /// curve; and it plays only when the key is on and there is a curve.
    #[test]
    fn the_stored_setting_is_kept_and_a_broken_one_plays_nothing() {
        let curve = parse_parametric(WRITTEN).expect("read");
        let setting = HeadphoneSetting {
            on: true,
            linear_phase: true,
            name: Some(String::from("A made-up pair")),
            from_file: false,
            worst_db: None,
            curve: Some(curve.clone()),
        };
        assert_eq!(HeadphoneSetting::from_json(&setting.to_json()), setting);
        let controls = setting.plays().expect("on, with a curve");
        assert_eq!(controls, curve.controls(true));
        // Off, or no curve: out of the path.
        assert_eq!(
            HeadphoneSetting {
                on: false,
                ..setting.clone()
            }
            .plays(),
            None
        );
        assert_eq!(
            HeadphoneSetting {
                curve: None,
                ..setting.clone()
            }
            .plays(),
            None
        );
        assert_eq!(HeadphoneSetting::default().plays(), None);
        // A broken file, or one whose curve the equaliser cannot play: the default.
        for text in [
            "",
            "not json",
            "[]",
            r#"{"on": true, "curve": {"preampDb": 0, "bands": [{"shape": "bell", "hz": 1e9, "gainDb": 3, "q": 1}]}}"#,
            r#"{"on": true, "curve": {"preampDb": -90, "bands": []}}"#,
        ] {
            assert_eq!(
                HeadphoneSetting::from_json(text),
                HeadphoneSetting::default(),
                "{text}"
            );
        }
        // A file from a build that knew fewer fields still opens.
        let older = HeadphoneSetting::from_json(r#"{"on": true}"#);
        assert!(older.on && older.curve.is_none() && older.plays().is_none());
        // What the page is shown: on only when it can play.
        let view = older.view(false);
        assert!(!view.on && !view.has_curve && !view.downloads && view.bands == 0);
        let view = setting.view(true);
        assert!(view.on && view.has_curve && view.downloads && view.bands == 4);
    }
}
