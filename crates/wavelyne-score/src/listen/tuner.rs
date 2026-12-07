//! The tuner (FR-163): the pitch heard, steadied — the median of the last five readings, then a
//! smoothing that moves only when the median leaves a half-cent band and snaps to a new note —
//! named against A4 (415 to 466 Hz), and, for a guitar or a bass, the nearest open string. The
//! note's name holds a few cents past the half-way point, so a pitch between two notes doesn't
//! flicker between them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::pitch::{cents, note_of, Pitch};

/// The lowest and the highest A4 (Hz) the tuner takes …
pub const A4_RANGE: (f32, f32) = (415.0, 466.0);
/// … and A4 when none is chosen (or one out of it).
pub const A4: f32 = 440.0;

/// Whose open strings the tuner names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Strings {
    /// E2 A2 D3 G3 B3 E4.
    Guitar,
    /// E1 A1 D2 G2.
    Bass,
}

impl Strings {
    /// The open strings' MIDI notes, lowest first.
    pub fn notes(self) -> &'static [u8] {
        match self {
            Self::Guitar => &[40, 45, 50, 55, 59, 64],
            Self::Bass => &[28, 33, 38, 43],
        }
    }
}

/// The open string nearest a pitch: whose, which (from 0, the lowest), its note, and how far the
/// pitch is from it (cents; positive is sharp).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OpenString {
    pub strings: Strings,
    pub index: u8,
    pub midi: u8,
    pub cents: f32,
}

/// The open string of `strings` nearest `hz`, with A4 at `a4`.
// ⚠ `Strings::notes` is a fixed, non-empty list for every instrument.
#[allow(clippy::expect_used)]
pub fn string_of(hz: f32, a4: f32, strings: Strings) -> OpenString {
    let at = cents(hz, a4);
    let (index, &midi) = strings
        .notes()
        .iter()
        .enumerate()
        .min_by(|a, b| {
            let da = (at - f32::from(*a.1) * 100.0).abs();
            let db = (at - f32::from(*b.1) * 100.0).abs();
            da.total_cmp(&db)
        })
        .expect("every instrument has strings");
    OpenString {
        strings,
        index: index as u8,
        midi,
        cents: at - f32::from(midi) * 100.0,
    }
}

/// What the tuner shows: the pitch, its nearest note and how far from it (cents, positive is
/// sharp), how clear it is (0 … 255), and the nearest open string when one is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub hz: f32,
    pub midi: u8,
    pub cents: f32,
    pub clarity: u8,
    pub string: Option<OpenString>,
}

const READINGS: usize = 5;
/// The smoothing's step toward the median, each hop.
const SMOOTHING: f32 = 0.3;
/// The median may wander this far (cents) before the reading moves …
const STILL_CENTS: f32 = 0.5;
/// … and past this it is a new note, taken at once.
const JUMP_CENTS: f32 = 50.0;
/// The note's name holds this far (cents) past the half-way point.
const NAME_HOLD_CENTS: f32 = 8.0;
/// Without a pitch for this long (s), it shows nothing.
const QUIET_S: f32 = 0.5;

/// The tuner's state, fed one reading a hop.
pub struct Tuner {
    a4: f32,
    strings: Option<Strings>,
    /// The last readings (cents from MIDI 0 with A4 at 440) and their clarity, a ring.
    readings: [f32; READINGS],
    clarity: [u8; READINGS],
    count: usize,
    next: usize,
    /// The reading shown (cents from MIDI 0 with A4 at 440).
    shown: Option<f32>,
    midi: u8,
    quiet: u32,
    quiet_limit: u32,
}

impl Tuner {
    /// A tuner fed every `hop` samples at `rate`.
    pub fn new(rate: f32, hop: usize) -> Self {
        Self {
            a4: A4,
            strings: None,
            readings: [0.0; READINGS],
            clarity: [0; READINGS],
            count: 0,
            next: 0,
            shown: None,
            midi: 0,
            quiet: 0,
            quiet_limit: (QUIET_S * rate / hop as f32).ceil() as u32,
        }
    }

    /// A4's frequency (Hz), held within [`A4_RANGE`].
    pub fn set_a4(&mut self, a4: f32) {
        self.a4 = if a4.is_finite() {
            a4.clamp(A4_RANGE.0, A4_RANGE.1)
        } else {
            A4
        };
        self.name();
    }

    pub fn a4(&self) -> f32 {
        self.a4
    }

    /// Whose open strings to name (`None`: only the note).
    pub fn set_strings(&mut self, strings: Option<Strings>) {
        self.strings = strings;
    }

    /// One hop's reading (`None`: no pitch heard).
    pub fn reading(&mut self, pitch: Option<Pitch>) {
        let Some(p) = pitch else {
            self.quiet += 1;
            if self.quiet >= self.quiet_limit {
                self.count = 0;
                self.shown = None;
            }
            return;
        };
        self.quiet = 0;
        self.readings[self.next] = cents(p.hz, A4);
        self.clarity[self.next] = p.clarity;
        self.next = (self.next + 1) % READINGS;
        self.count = (self.count + 1).min(READINGS);
        if self.count < 3 {
            return;
        }
        let mut sorted = self.readings;
        let sorted = &mut sorted[..self.count];
        sorted.sort_unstable_by(f32::total_cmp);
        let median = sorted[self.count / 2];
        self.shown = Some(match self.shown {
            Some(s) if (median - s).abs() <= STILL_CENTS => s,
            Some(s) if (median - s).abs() < JUMP_CENTS => s + SMOOTHING * (median - s),
            _ => median,
        });
        self.name();
    }

    /// The note's name for the reading shown, held past the half-way point.
    fn name(&mut self) {
        let Some(shown) = self.shown else {
            return;
        };
        let at = shown - 1_200.0 * (self.a4 / 440.0).log2();
        let held = (at - f32::from(self.midi) * 100.0).abs() <= 50.0 + NAME_HOLD_CENTS;
        if !held {
            self.midi = note_of(at).0;
        }
    }

    /// What it shows now, `None` while nothing has a pitch.
    pub fn tuning(&self) -> Option<Tuning> {
        let shown = self.shown?;
        let hz = 440.0 * 2f32.powf((shown - 6_900.0) / 1_200.0);
        let at = shown - 1_200.0 * (self.a4 / 440.0).log2();
        let clarity = self.clarity[..self.count]
            .iter()
            .map(|&c| u32::from(c))
            .sum::<u32>()
            / self.count.max(1) as u32;
        Some(Tuning {
            hz,
            midi: self.midi,
            cents: at - f32::from(self.midi) * 100.0,
            clarity: clarity as u8,
            string: self.strings.map(|s| string_of(hz, self.a4, s)),
        })
    }

    /// Forgets the readings (A4 and the strings stay).
    pub fn reset(&mut self) {
        self.count = 0;
        self.next = 0;
        self.shown = None;
        self.quiet = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady(tuner: &mut Tuner, hz: f32, hops: usize) {
        for _ in 0..hops {
            tuner.reading(Some(Pitch { hz, clarity: 250 }));
        }
    }

    #[test]
    fn it_settles_on_the_note_and_its_cents() {
        let mut t = Tuner::new(48_000.0, 256);
        assert_eq!(t.tuning(), None);
        steady(&mut t, 440.0 * 2f32.powf(13.0 / 1_200.0), 40);
        let r = t.tuning().unwrap();
        assert_eq!(r.midi, 69);
        assert!((r.cents - 13.0).abs() < 0.6, "{}", r.cents);
        // A jump to a new note is taken at once.
        steady(&mut t, 110.0, 3);
        assert_eq!(t.tuning().unwrap().midi, 45);
        // Silence clears it after half a second.
        for _ in 0..100 {
            t.reading(None);
        }
        assert_eq!(t.tuning(), None);
    }

    #[test]
    fn the_name_holds_past_the_half_way_point() {
        let mut t = Tuner::new(48_000.0, 256);
        steady(&mut t, 440.0 * 2f32.powf(45.0 / 1_200.0), 40);
        assert_eq!(t.tuning().unwrap().midi, 69);
        // 54 cents sharp of A: still A (held), 54 cents.
        steady(&mut t, 440.0 * 2f32.powf(54.0 / 1_200.0), 40);
        let r = t.tuning().unwrap();
        assert_eq!(r.midi, 69);
        assert!((r.cents - 54.0).abs() < 0.6);
        // 62 cents: B♭, 38 flat.
        steady(&mut t, 440.0 * 2f32.powf(62.0 / 1_200.0), 40);
        let r = t.tuning().unwrap();
        assert_eq!(r.midi, 70);
        assert!((r.cents + 38.0).abs() < 0.6);
    }

    #[test]
    fn a4_is_held_in_its_range() {
        let mut t = Tuner::new(48_000.0, 256);
        t.set_a4(400.0);
        assert_eq!(t.a4(), 415.0);
        t.set_a4(500.0);
        assert_eq!(t.a4(), 466.0);
        t.set_a4(f32::NAN);
        assert_eq!(t.a4(), 440.0);
    }

    #[test]
    fn the_nearest_open_string() {
        let s = string_of(110.0 * 2f32.powf(-30.0 / 1_200.0), 440.0, Strings::Guitar);
        assert_eq!((s.index, s.midi), (1, 45));
        assert!((s.cents + 30.0).abs() < 0.01);
        let s = string_of(150.0, 440.0, Strings::Guitar);
        assert_eq!((s.index, s.midi), (2, 50));
        let s = string_of(41.2, 440.0, Strings::Bass);
        assert_eq!((s.index, s.midi), (0, 28));
        let s = string_of(98.0, 440.0, Strings::Bass);
        assert_eq!((s.index, s.midi), (3, 43));
        // Far above the guitar's top string: still the top string, very sharp.
        let s = string_of(660.0, 440.0, Strings::Guitar);
        assert_eq!(s.index, 5);
        assert!(s.cents > 1_000.0);
    }
}
