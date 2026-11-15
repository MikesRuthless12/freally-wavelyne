//! ⛔⛔ **`Wavelyne Tape Echo`'s rhythm mode** (TASK-642): up to sixteen taps on a pattern of
//! one to eight beats, like a tape with sixteen playback heads.
//!
//! ▶ **The pattern is a loop**: the line recirculates once a pattern length, and each tap reads
//! it at its place — so with feedback the whole pattern repeats. ⛔ **A tap on the downbeat is
//! the dry note itself**: it never reads the line (the dry is already heard), and only sounds
//! when the feedback brings the pattern round again.
//!
//! ▶ The taps a producer draws travel as the device's state ([`Drawn`], through
//! `load_state`); with none drawn, Repeats lays them one a Grid step. Groove, Accent, the five
//! level shapes, the eight pan placements, Feel and the prime spacing are laid over them once a
//! block ([`layout`]).

use serde::Deserialize;

use crate::devices::echo_kit::TAP_PRIMES;
use crate::rng;

/// The most taps a pattern holds.
pub(super) const MAX_TAPS: usize = 16;

/// The longest pattern, in beats.
pub(super) const MAX_BEATS: f64 = 8.0;

/// ⛔ **The Grid choices, in beats.**
pub(super) const GRID_BEATS: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 1.0 / 3.0, 1.0 / 6.0];

/// ⛔ **The taps a producer drew** — positions in beats from the downbeat, levels in decibels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Drawn {
    /// Where each sits, in beats, ascending.
    pub(super) at: [f64; MAX_TAPS],
    /// How loud, in decibels.
    pub(super) db: [f64; MAX_TAPS],
    /// How many.
    pub(super) count: usize,
}

/// One tap as the state carries it.
#[derive(Deserialize)]
struct TapJson {
    /// Beats from the downbeat.
    at: f64,
    /// Decibels.
    #[serde(default)]
    db: f64,
}

/// The state as it travels.
#[derive(Deserialize)]
struct PatternJson {
    /// The format.
    version: u32,
    /// The taps.
    taps: Vec<TapJson>,
}

impl Drawn {
    /// ⛔ **The state read whole, or refused** (untrusted: it arrives from a file or a peer).
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let json: PatternJson = serde_json::from_slice(bytes).ok()?;
        if json.version != 1 || json.taps.len() > MAX_TAPS {
            return None;
        }
        let mut taps: Vec<(f64, f64)> = Vec::with_capacity(json.taps.len());
        for tap in &json.taps {
            if !(tap.at.is_finite() && tap.db.is_finite()) || tap.at < 0.0 || tap.at >= MAX_BEATS {
                return None;
            }
            taps.push((tap.at, tap.db.clamp(-60.0, 12.0)));
        }
        taps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut drawn = Self::default();
        for (slot, (at, db)) in taps.into_iter().enumerate() {
            drawn.at[slot] = at;
            drawn.db[slot] = db;
            drawn.count = slot + 1;
        }
        Some(drawn)
    }
}

/// ⛔ **The level shapes**, in the Tap Shape selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LevelShape {
    /// As drawn.
    Flat,
    /// Each tap quieter than the last.
    Decay,
    /// Each louder.
    Rise,
    /// Quiet at the ends, loud in the middle.
    Swell,
    /// Loud at the ends, quiet in the middle.
    Dip,
    /// A seeded scatter.
    Cluster,
}

impl LevelShape {
    /// A Tap Shape choice.
    pub(super) const fn from_choice(choice: usize) -> Self {
        match choice {
            1 => Self::Decay,
            2 => Self::Rise,
            3 => Self::Swell,
            4 => Self::Dip,
            5 => Self::Cluster,
            _ => Self::Flat,
        }
    }

    /// ⛔ **The decibels this shape takes off tap `index` of `count`** at `amount` (`0 ..= 1`).
    fn db(self, index: usize, count: usize, amount: f64, scatter: &[f64; MAX_TAPS]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let place = if count > 1 {
            index as f64 / (count - 1) as f64
        } else {
            0.0
        };
        let depth = -24.0 * amount;
        match self {
            Self::Flat => 0.0,
            Self::Decay => depth * place,
            Self::Rise => depth * (1.0 - place),
            Self::Swell => depth * (1.0 - (core::f64::consts::PI * place).sin()),
            Self::Dip => depth * (core::f64::consts::PI * place).sin(),
            Self::Cluster => depth * scatter[index.min(MAX_TAPS - 1)],
        }
    }
}

/// ⛔ **The pan placements**, in the Tap Pan selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PanPlace {
    /// Every tap in the centre.
    Centre,
    /// Halved into stereo pairs: each pair one tap a side, each side moving on its own.
    StereoPairs,
    /// Left, right, left …
    LeftRight,
    /// Right, left, right …
    RightLeft,
    /// Alternating, half way out.
    Narrow,
    /// From the right across to the left.
    SweepLeft,
    /// From the left across to the right.
    SweepRight,
    /// Spread over the field in a seeded order.
    Spread,
}

impl PanPlace {
    /// A Tap Pan choice.
    pub(super) const fn from_choice(choice: usize) -> Self {
        match choice {
            1 => Self::StereoPairs,
            2 => Self::LeftRight,
            3 => Self::RightLeft,
            4 => Self::Narrow,
            5 => Self::SweepLeft,
            6 => Self::SweepRight,
            7 => Self::Spread,
            _ => Self::Centre,
        }
    }

    /// ⛔ **Where tap `index` of `count` sits**, `-1 ..= 1`.
    fn pan(self, index: usize, count: usize, order: &[f64; MAX_TAPS]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let place = if count > 1 {
            index as f64 / (count - 1) as f64
        } else {
            0.5
        };
        let alternate = if index.is_multiple_of(2) { -1.0 } else { 1.0 };
        match self {
            Self::Centre => 0.0,
            Self::StereoPairs | Self::LeftRight => alternate,
            Self::RightLeft => -alternate,
            Self::Narrow => 0.5 * alternate,
            Self::SweepLeft => 1.0 - 2.0 * place,
            Self::SweepRight => 2.0f64.mul_add(place, -1.0),
            Self::Spread => order[index.min(MAX_TAPS - 1)],
        }
    }
}

/// ⛔ **What lays the pattern out this block.**
#[derive(Clone, Copy, Debug)]
pub(super) struct RhythmSet {
    /// How many taps.
    pub(super) repeats: usize,
    /// A Grid step, in beats.
    pub(super) grid: f64,
    /// The pattern's length, in beats.
    pub(super) beats: f64,
    /// A beat in samples, when synced; `None` when the times are free.
    pub(super) beat_samples: Option<f64>,
    /// The pattern's length in samples when free (the Time control).
    pub(super) free_samples: f64,
    /// Groove, `-1 ..= 1`.
    pub(super) groove: f64,
    /// Accent, `-1 ..= 1` (a warp when free).
    pub(super) accent: f64,
    /// Feel, in samples.
    pub(super) feel: f64,
    /// The level shape and its amount.
    pub(super) shape: (LevelShape, f64),
    /// The pan placement.
    pub(super) pan: PanPlace,
    /// The prime spacing.
    pub(super) prime: bool,
}

/// ⛔ **The pattern this block**: each tap's place (samples), gain and pan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct RhythmTaps {
    /// Where each tap reads, in samples.
    pub(super) at: [f64; MAX_TAPS],
    /// How loud.
    pub(super) gain: [f64; MAX_TAPS],
    /// Where it sits.
    pub(super) pan: [f64; MAX_TAPS],
    /// How many read the line.
    pub(super) count: usize,
    /// The downbeat tap's gain (zero is none): it sounds the pattern's return.
    pub(super) downbeat: f64,
    /// The pattern's length, in samples.
    pub(super) length: f64,
}

/// ⛔ The seeded scatter the Cluster shape and the Spread placement draw — fixed, so a pattern
/// always lays out the same way.
fn scatter() -> ([f64; MAX_TAPS], [f64; MAX_TAPS]) {
    let mut stream = rng::stream(0x5_0011, "spool/rhythm");
    let levels = core::array::from_fn(|_| stream.unit());
    let places = core::array::from_fn(|_| stream.bipolar());
    (levels, places)
}

/// ⛔⛔ **The pattern laid out** — the taps in beats (drawn, then extended or trimmed to
/// Repeats one Grid step on), then into samples with everything laid over them.
pub(super) fn layout(drawn: &Drawn, set: &RhythmSet) -> RhythmTaps {
    let repeats = set.repeats.clamp(1, MAX_TAPS);
    let grid = set.grid.max(1e-6);
    let mut beats = [0.0_f64; MAX_TAPS];
    let mut levels = [0.0_f64; MAX_TAPS];
    let mut count = drawn.count.min(repeats);
    beats[..count].copy_from_slice(&drawn.at[..count]);
    levels[..count].copy_from_slice(&drawn.db[..count]);
    // ⛔ Repeats past the drawn taps: new ones on the next Grid steps.
    let mut next = if count == 0 {
        1.0
    } else {
        (beats[count - 1] / grid).floor() + 1.0
    };
    while count < repeats {
        beats[count] = next * grid;
        count += 1;
        next += 1.0;
    }
    let length_beats = set.beats.clamp(1.0, MAX_BEATS);
    let (scatter, order) = scatter();
    let mut taps = RhythmTaps::default();
    let length = set
        .beat_samples
        .map_or(set.free_samples, |beat| beat * length_beats);
    taps.length = length;
    let kept: usize = beats[..count]
        .iter()
        .filter(|at| **at < length_beats - 1e-9)
        .count();
    let mut slot = 0;
    for (index, (at, db)) in beats.iter().zip(levels).take(count).enumerate() {
        if *at >= length_beats - 1e-9 {
            continue;
        }
        let shaped = db + set.shape.0.db(index, kept, set.shape.1, &scatter);
        let mut gain = crate::level::from_db(shaped);
        let step = (at / grid).round();
        let on_grid = (at - step * grid).abs() < 1e-9;
        #[allow(clippy::cast_possible_truncation)]
        let odd = on_grid && (step as i64) % 2 == 1;
        let place = match set.beat_samples {
            Some(beat) => {
                // ⛔ Groove: the off-beat grid steps late (swing) or early (shuffle), up to a
                // third of a step. Accent: the odd steps or the others louder.
                let swung = if odd { set.groove * grid / 3.0 } else { 0.0 };
                gain *= accent_gain(set.accent, odd);
                (at + swung) * beat
            }
            None => {
                // ⛔ Free: Accent bunches the taps toward the start or the end.
                let fraction = at / length_beats;
                fraction.powf(2f64.powf(-1.5 * set.accent)) * length
            }
        };
        if *at < 1e-9 {
            // ⛔ The downbeat is the dry note itself.
            taps.downbeat = gain;
            continue;
        }
        let stretch = if set.prime {
            1.0 + TAP_PRIMES[slot] / 2_000.0
        } else {
            1.0
        };
        taps.at[slot] = (place * stretch + set.feel).max(1.0);
        taps.gain[slot] = gain;
        taps.pan[slot] = set.pan.pan(slot, kept, &order);
        slot += 1;
    }
    taps.count = slot;
    if set.pan == PanPlace::StereoPairs {
        // ⛔ Halved: each pair's second tap sits on its first, the other side.
        let mut pair = 1;
        while pair < taps.count {
            taps.at[pair] = taps.at[pair - 1];
            taps.gain[pair] = taps.gain[pair - 1];
            pair += 2;
        }
    }
    taps
}

/// ⛔ **Accent's gain on a repeat**: positive turns the even ones down, negative the odd ones,
/// by up to 12 dB.
pub(super) fn accent_gain(accent: f64, odd: bool) -> f64 {
    let accent = accent.clamp(-1.0, 1.0);
    if odd {
        1.0 - 0.75 * (-accent).max(0.0)
    } else {
        1.0 - 0.75 * accent.max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(beat: f64) -> RhythmSet {
        RhythmSet {
            repeats: 4,
            grid: 0.5,
            beats: 4.0,
            beat_samples: Some(beat),
            free_samples: 0.0,
            groove: 0.0,
            accent: 0.0,
            feel: 0.0,
            shape: (LevelShape::Flat, 0.5),
            pan: PanPlace::Centre,
            prime: false,
        }
    }

    #[test]
    fn repeats_lays_a_tap_a_grid_step_and_a_drawn_pattern_is_extended() {
        let taps = layout(&Drawn::default(), &set(24_000.0));
        assert_eq!(taps.count, 4);
        assert_eq!(&taps.at[..4], &[12_000.0, 24_000.0, 36_000.0, 48_000.0]);
        assert!((taps.length - 96_000.0).abs() < 1e-9);
        let drawn = Drawn::parse(br#"{"version":1,"taps":[{"at":0.75,"db":-6},{"at":0,"db":0}]}"#)
            .expect("a pattern");
        let taps = layout(&drawn, &set(24_000.0));
        // ⚠ The downbeat is not a read; Repeats' other two land on the next grid steps.
        assert!((taps.downbeat - 1.0).abs() < 1e-12);
        assert_eq!(taps.count, 3);
        assert_eq!(&taps.at[..3], &[18_000.0, 24_000.0, 36_000.0]);
        assert!((taps.gain[0] - crate::level::from_db(-6.0)).abs() < 1e-12);
    }

    #[test]
    fn a_refused_pattern_is_refused_whole() {
        assert!(Drawn::parse(b"{").is_none());
        assert!(Drawn::parse(br#"{"version":2,"taps":[]}"#).is_none());
        assert!(Drawn::parse(br#"{"version":1,"taps":[{"at":9.0}]}"#).is_none());
        assert!(Drawn::parse(br#"{"version":1,"taps":[{"at":-1.0}]}"#).is_none());
    }

    #[test]
    fn groove_swings_the_off_steps_and_accent_turns_the_others_down() {
        let mut swung = set(24_000.0);
        swung.groove = 1.0;
        swung.accent = 1.0;
        let taps = layout(&Drawn::default(), &swung);
        // ⚠ Steps 1 and 3 are odd: late by a third of a step (4 000 samples).
        assert_eq!(&taps.at[..4], &[16_000.0, 24_000.0, 40_000.0, 48_000.0]);
        assert!((taps.gain[0] - 1.0).abs() < 1e-12 && (taps.gain[1] - 0.25).abs() < 1e-12);
    }

    #[test]
    fn every_level_shape_and_pan_placement_is_its_own() {
        let mut seen = Vec::new();
        for shape in 0..6 {
            let mut shaped = set(24_000.0);
            shaped.repeats = 7;
            shaped.shape = (LevelShape::from_choice(shape), 1.0);
            seen.push(layout(&Drawn::default(), &shaped).gain);
        }
        for (at, gains) in seen.iter().enumerate() {
            for other in seen.iter().skip(at + 1) {
                assert_ne!(gains, other, "two shapes laid the same levels");
            }
        }
        let mut pans = Vec::new();
        for place in 0..8 {
            let mut panned = set(24_000.0);
            panned.repeats = 7;
            panned.pan = PanPlace::from_choice(place);
            let taps = layout(&Drawn::default(), &panned);
            assert!(taps.pan[..taps.count].iter().all(|p| p.abs() <= 1.0));
            pans.push((taps.pan, taps.at));
        }
        for (at, pan) in pans.iter().enumerate() {
            for other in pans.iter().skip(at + 1) {
                assert_ne!(pan, other, "two placements laid the same pattern");
            }
        }
    }
}
