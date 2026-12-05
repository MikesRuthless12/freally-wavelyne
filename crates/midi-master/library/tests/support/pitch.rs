//! Which note a rendered note sounds: the written one, or an octave away.
//!
//! Written for the genre defaults' listening sheet (2026-10-28), which found
//! every synth bass sounding an octave under its written note, and moved here
//! so the test that holds them to the written note (`bass_pitch.rs`, TASK-252)
//! and the sheet (`plugin/examples/genre_default_sheet.rs`) read one copy. Each
//! includes this file by path, so not every item is used by both.
#![allow(dead_code)]

/// How far from the played note counts as playing it.
pub const IN_TUNE_CENTS: f32 = 50.0;

/// How far under the note a neighbouring octave must sit to be a layer.
pub const LAYER_DB: f32 = 6.0;

/// Where one note sounded: the period YIN found and, for the octave question,
/// the band an octave below and the band an octave above the played note,
/// each in dB against the note's own band.
#[derive(Copy, Clone)]
pub struct Sounded {
    pub note: u8,
    pub hz: Option<f32>,
    pub below_db: f32,
    pub above_db: f32,
}

/// What a [`Sounded`] says about the note that was played.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Tracking {
    InTune,
    /// The period is an octave down, but that octave is a layer at least
    /// [`LAYER_DB`] under the note itself, so the note is what is heard.
    OverASubLayer,
    /// YIN locked an octave up, but the note's own band is within
    /// [`LAYER_DB`] of the band above it, so the note is there.
    InTuneOnTheSecondHarmonic,
    OctaveDown,
    OctaveUp,
    OffPitch,
    NoPitch,
}

impl Tracking {
    pub fn plays_the_note(self) -> bool {
        matches!(
            self,
            Tracking::InTune | Tracking::OverASubLayer | Tracking::InTuneOnTheSecondHarmonic
        )
    }
}

impl Sounded {
    pub fn cents(&self) -> Option<f32> {
        self.hz.map(|hz| 1200.0 * (hz / midi_hz(self.note)).log2())
    }

    pub fn tracking(&self) -> Tracking {
        let Some(off) = self.cents() else {
            return Tracking::NoPitch;
        };
        if off.abs() <= IN_TUNE_CENTS {
            Tracking::InTune
        } else if (off + 1200.0).abs() <= IN_TUNE_CENTS {
            if self.below_db <= -LAYER_DB {
                Tracking::OverASubLayer
            } else {
                Tracking::OctaveDown
            }
        } else if (off - 1200.0).abs() <= IN_TUNE_CENTS {
            if self.above_db <= LAYER_DB {
                Tracking::InTuneOnTheSecondHarmonic
            } else {
                Tracking::OctaveUp
            }
        } else {
            Tracking::OffPitch
        }
    }

    pub fn words(&self) -> String {
        let name = note_name(self.note);
        let off = self.cents().unwrap_or(0.0);
        match self.tracking() {
            Tracking::InTune => format!("{name} in tune ({off:+.0} c)"),
            Tracking::OverASubLayer => format!(
                "{name} in tune over a sub-octave layer {:.0} dB down",
                -self.below_db
            ),
            Tracking::InTuneOnTheSecondHarmonic => format!("{name} in tune (strong 2nd harmonic)"),
            Tracking::OctaveDown => format!(
                "{name} sounds an octave below ({off:+.0} c; the octave down is {:+.0} dB on the note)",
                self.below_db
            ),
            Tracking::OctaveUp => format!("{name} sounds an octave above ({off:+.0} c)"),
            Tracking::OffPitch => format!("{name} off pitch ({off:+.0} c)"),
            Tracking::NoPitch => format!("{name}: no pitch found"),
        }
    }
}

/// Measure one rendered note: YIN at two points in it (early, for what decays
/// fast, and later, past any pitch drop), keeping the more periodic, and the
/// three octave bands over that same stretch.
pub fn sounded(note: u8, mono: &[f32], sr: f32) -> Sounded {
    let hz = midi_hz(note);
    let mut best: Option<(f32, f64, usize)> = None;
    for start in [0.08f32, 0.25] {
        let from = ((start * sr) as usize).min(mono.len());
        if let Some((found, aperiodicity)) = yin(&mono[from..], sr, hz / 2.5, hz * 2.5) {
            if best.is_none_or(|(_, kept, _)| aperiodicity < kept) {
                best = Some((found, aperiodicity, from));
            }
        }
    }
    let from = best.map_or(0, |(_, _, from)| from);
    let stretch = &mono[from..(from + (0.3 * sr) as usize).min(mono.len())];
    let own = band_power(stretch, sr, hz);
    let db = |power: f64| (10.0 * (power.max(1e-24) / own.max(1e-24)).log10()) as f32;
    Sounded {
        note,
        hz: best.map(|(found, _, _)| found),
        below_db: db(band_power(stretch, sr, hz / 2.0)),
        above_db: db(band_power(stretch, sr, hz * 2.0)),
    }
}

/// The strongest Hann-windowed DFT power within ±40 cents of `hz`.
fn band_power(x: &[f32], sr: f32, hz: f32) -> f64 {
    let n = x.len() as f64;
    let mut strongest = 0.0f64;
    for cents in [-40.0f32, -20.0, 0.0, 20.0, 40.0] {
        let step =
            std::f64::consts::TAU * f64::from(hz * 2f32.powf(cents / 1200.0)) / f64::from(sr);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, sample) in x.iter().enumerate() {
            let t = i as f64;
            let windowed = f64::from(*sample) * (0.5 - 0.5 * (std::f64::consts::TAU * t / n).cos());
            re += windowed * (step * t).cos();
            im -= windowed * (step * t).sin();
        }
        strongest = strongest.max(re * re + im * im);
    }
    strongest
}

/// The fundamental a buffer sounds, by YIN (de Cheveigné and Kawahara, 2002):
/// the first dip of the cumulative-mean-normalised difference under 0.15,
/// searched between `lo_hz` and `hi_hz`, then interpolated. Also answers how
/// aperiodic it was there, so two readings can be compared.
fn yin(x: &[f32], sr: f32, lo_hz: f32, hi_hz: f32) -> Option<(f32, f64)> {
    let max_lag = (sr / lo_hz).ceil() as usize;
    let min_lag = ((sr / hi_hz).floor() as usize).max(2);
    let window = max_lag.max(2048);
    if x.len() < window + max_lag + 2 || min_lag + 2 >= max_lag {
        return None;
    }
    if synth::peak(&x[..window + max_lag]) < 1e-4 {
        return None;
    }
    let head = &x[..window];
    let difference: Vec<f64> = (0..=max_lag + 1)
        .map(|lag| {
            head.iter()
                .zip(&x[lag..lag + window])
                .map(|(a, b)| f64::from(a - b).powi(2))
                .sum()
        })
        .collect();
    let mut normalised = vec![1.0f64; difference.len()];
    let mut running = 0.0f64;
    for (lag, (value, out)) in difference
        .iter()
        .zip(normalised.iter_mut())
        .enumerate()
        .skip(1)
    {
        running += value;
        if running > 0.0 {
            *out = value * lag as f64 / running;
        }
    }
    let first_dip = (min_lag..=max_lag).find(|&lag| normalised[lag] < 0.15);
    let mut lag = first_dip.unwrap_or_else(|| {
        (min_lag..=max_lag)
            .min_by(|a, b| normalised[*a].total_cmp(&normalised[*b]))
            .unwrap_or(min_lag)
    });
    while lag < max_lag && normalised[lag + 1] < normalised[lag] {
        lag += 1;
    }
    let (a, b, c) = (normalised[lag - 1], normalised[lag], normalised[lag + 1]);
    let curve = a - 2.0 * b + c;
    let shift = if curve.abs() > 1e-12 {
        (0.5 * (a - c) / curve).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    Some((sr / (lag as f64 + shift) as f32, b))
}

pub fn midi_hz(note: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0)
}

pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(note % 12)],
        i32::from(note / 12) - 1
    )
}
