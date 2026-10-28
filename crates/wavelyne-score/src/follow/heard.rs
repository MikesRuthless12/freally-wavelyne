//! What a lesson heard, read as keys (PRD FR-164; Live Listening decisions 5–9): a listener's
//! detections — a note, a chord's onset chroma, a kit's stroke, an onset — read against the
//! score and turned into the keys the following and the checks already take ([`super::Waiter`],
//! [`super::timed`], [`super::checks`]), so a take heard is judged as a take played on MIDI.
//!
//! - **The score informs the reading** (decisions 6, 7): a clear note is taken as heard, its
//!   octave too; an unclear one by its name, in the octave the score expects; a chord as the
//!   set of its note names (no polyphonic transcription; a note told on its onset is the
//!   chord's); a sung note in any octave.
//! - **The stage's own notes are not the learner's** (decision 9): a detection that matches one
//!   of the notes the stage plays, at its time, is dropped — unless the learner was asked to
//!   play that note then too (a clear one: that note's name — the stage's note and the
//!   learner's an octave apart sound as one, and the listener follows one of them).
//! - **Loudness only relative to the take** (decision 5): a key's velocity is its level against
//!   the take's median, so accents, ghost notes and shapes read; [`by_ear`] clears what a
//!   microphone cannot tell (the touch, the held length, the pedal, absolute soft and loud, the
//!   hands' balance, the top voice, a chord's spread).
//! - **Wait and Ask press keys, never let them go**: a chord's notes heard one at a time (a
//!   voice singing a two-note answer, a strum's late string) still add up to the chord.
//!
//! Pure: no clock, no I/O, ⛔ nothing heard kept — the detections in, the keys out.

use super::timeline::Expected;
use crate::arrange::octave_near;
use crate::drummap::{gm, note_of, KitPiece, Target};
use crate::lessons::day::Check;
use crate::listen::latency::median;
use crate::listen::{Detected, ListenKind};

/// A note's pitch this clear (0 none … 255 a pure tone; YIN's `d′` at most 0.15) is taken as
/// heard, its octave with it; less clear, only its name.
pub const CLEAR: u8 = 217;
/// A note name is in a chord's onset chroma when it reaches this (of 255, the strongest): 30 %.
pub const NAME: u8 = 77;
/// A name the score did not ask for is a wrong note when it reaches this: 60 %.
pub const STRONG: u8 = 153;
/// A key's velocity moves this much for each dB its level is over or under the take's median.
const VELOCITY_PER_DB: f32 = 2.0;

/// One detection on the song's ticks — `None` while the clock stood, counted in, or before
/// the take (the plugin's `DetectedAt`, as the core reads it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detection {
    pub detected: Detected,
    pub tick: Option<u32>,
}

/// A key as heard: what a MIDI key would have been caught as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub tick: Option<u32>,
    pub pitch: u8,
    pub vel: u8,
    pub down: bool,
}

/// What the detections are read against.
#[derive(Clone, Copy, Debug)]
pub enum Expect<'a> {
    /// Wait mode or an ear drill's answer: the keys the waiter still waits for in its group
    /// (a drill's: the one it shows).
    Group(&'a [u8]),
    /// A take in tempo: the learner's notes and the stage's own (ms from the take's first
    /// beat), `ms_per_tick` placing a tick on that clock, `window` ms either side of an onset.
    Take {
        expected: &'a [Expected],
        stage: &'a [Expected],
        ms_per_tick: f64,
        window: f64,
    },
}

/// The checks a take heard is judged by: `check` without what a microphone cannot tell — the
/// touch, the held length, the pedal, absolute soft and loud, the hands' balance, the top voice
/// and a chord's spread (decision 5). The notes, the time, the accents and the shapes stay.
pub fn by_ear(check: &Check) -> Check {
    Check {
        touch: None,
        soft_loud: None,
        balance: None,
        top: None,
        held: None,
        spread: None,
        pedal: None,
        ..*check
    }
}

/// The detections `det` (in order) as the keys `kind` hears in them, read against `expect`,
/// onto `out`. In a group, only presses; in a take, presses and — for a note heard ending —
/// its release, and nothing before the take began (`tick` `None`). In a take a key is pressed
/// once on a tick: two detections read as the same key there are one press.
pub fn keys(det: &[Detection], kind: ListenKind, expect: Expect<'_>, out: &mut Vec<Key>) {
    let median = median_db(det);
    let first = out.len();
    // The key each heard note was read as, so its end lets that key go.
    let mut read_as: [Option<u8>; 128] = [None; 128];
    for d in det {
        let vel = velocity(d.detected, median);
        match expect {
            Expect::Group(group) => {
                if !group.is_empty() {
                    in_group(d.detected, kind, group, vel, out);
                }
            }
            Expect::Take {
                expected,
                stage,
                ms_per_tick,
                window,
            } => {
                let Some(tick) = d.tick else { continue };
                let take = Take {
                    expected,
                    stage,
                    at: f64::from(tick) * ms_per_tick,
                    window,
                };
                // Whether `pitch` was pressed (not already down on this tick).
                let mut press = |pitch: u8| {
                    let again = out[first..]
                        .iter()
                        .any(|k| k.down && k.tick == Some(tick) && k.pitch == pitch);
                    if !again {
                        out.push(Key {
                            tick: Some(tick),
                            pitch,
                            vel,
                            down: true,
                        });
                    }
                    !again
                };
                match (kind, d.detected) {
                    (
                        ListenKind::Notes | ListenKind::Chords | ListenKind::Sung,
                        Detected::NoteOff { midi, .. },
                    ) => {
                        if let Some(pitch) = read_as[usize::from(midi.min(127))].take() {
                            out.push(Key {
                                tick: Some(tick),
                                pitch,
                                vel: 0,
                                down: false,
                            });
                        }
                    }
                    (
                        ListenKind::Notes | ListenKind::Chords | ListenKind::Sung,
                        Detected::Note { midi, clarity, .. },
                    ) => {
                        // A note told on a chord's onset is the chord's: the listener follows
                        // one pitch of several there (a triad's missing fundamental, say), and
                        // the chord's names are read from its chroma.
                        let chord = det.iter().any(|c| {
                            c.tick == d.tick && matches!(c.detected, Detected::Chord { .. })
                        });
                        let sung = kind == ListenKind::Sung;
                        if let Some(pitch) = take.note(midi, clarity, sung).filter(|_| !chord) {
                            if press(pitch) {
                                read_as[usize::from(midi.min(127))] = Some(pitch);
                            }
                        }
                    }
                    (ListenKind::Notes | ListenKind::Chords, Detected::Chord { chroma, .. }) => {
                        for pitch in take.chord(&chroma) {
                            press(pitch);
                        }
                    }
                    (ListenKind::Kit, Detected::Stroke { .. }) => {
                        for piece in Family::ALL {
                            if piece.in_stroke(d.detected) {
                                if let Some(pitch) = take.stroke(piece) {
                                    press(pitch);
                                }
                            }
                        }
                    }
                    (ListenKind::Syllables | ListenKind::Onsets, detected)
                        if is_onset(detected) =>
                    {
                        if let Some(pitch) = take.onset() {
                            press(pitch);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Whether `d` is something beginning (a note, a strum, a stroke, an onset).
pub fn is_onset(d: Detected) -> bool {
    !matches!(d, Detected::NoteOff { .. } | Detected::Click { .. })
}

/// How loud `d` was (dBFS), if it says.
fn level(d: Detected) -> Option<f32> {
    match d {
        Detected::Note { level_db, .. }
        | Detected::Chord { level_db, .. }
        | Detected::Stroke { level_db, .. }
        | Detected::Onset { level_db, .. } => Some(f32::from(level_db)),
        Detected::NoteOff { .. } | Detected::Click { .. } => None,
    }
}

/// The median level of what `det` holds that has one (0 with none).
fn median_db(det: &[Detection]) -> f32 {
    let mut levels: Vec<f32> = det.iter().filter_map(|d| level(d.detected)).collect();
    if levels.is_empty() {
        return 0.0;
    }
    median(&mut levels)
}

/// A key's velocity from its level against the take's median: 64 at the median, 2 a dB.
fn velocity(d: Detected, median: f32) -> u8 {
    let db = level(d).unwrap_or(median);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let vel = (64.0 + VELOCITY_PER_DB * (db - median))
        .round()
        .clamp(1.0, 127.0) as u8;
    vel
}

/// Whether two keys share a name (C, C♯ …).
fn same_name(a: u8, b: u8) -> bool {
    a % 12 == b % 12
}

/// `pitch` moved by octaves to the one nearest `near` (the lower of two as near), kept on the
/// MIDI keys.
fn fold(pitch: u8, near: u8) -> u8 {
    octave_near(pitch, i32::from(near), (0, 127))
}

/// The key of the name `class` nearest `near` among `keys`, if any has that name.
fn named_in(keys: &[u8], class: u8, near: u8) -> Option<u8> {
    keys.iter()
        .copied()
        .filter(|&k| same_name(k, class))
        .min_by_key(|&k| k.abs_diff(near))
}

/// A kit piece's family, as listening tells strokes apart (FR-160).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Kick,
    Snare,
    Hat,
    Other,
}

impl Family {
    const ALL: [Self; 4] = [Self::Kick, Self::Snare, Self::Hat, Self::Other];

    /// The family a drum note's piece belongs to (General MIDI's reading: the courses write
    /// each piece's own note).
    fn of(note: u8) -> Self {
        match gm(note) {
            Target::Piece(KitPiece::Kick) => Self::Kick,
            Target::Piece(KitPiece::Snare | KitPiece::CrossStick | KitPiece::Rimshot) => {
                Self::Snare
            }
            Target::Piece(KitPiece::HatClosed | KitPiece::HatOpen | KitPiece::HatPedal) => {
                Self::Hat
            }
            _ => Self::Other,
        }
    }

    /// What a stroke of the family is read as when nothing of it was expected: the kick, the
    /// snare, the closed hat — and for anything else a tom (an extra).
    fn plain(self) -> u8 {
        note_of(match self {
            Self::Kick => KitPiece::Kick,
            Self::Snare => KitPiece::Snare,
            Self::Hat => KitPiece::HatClosed,
            Self::Other => KitPiece::Tom3,
        })
    }

    fn in_stroke(self, d: Detected) -> bool {
        match d {
            Detected::Stroke {
                kick,
                snare,
                hat,
                other,
                ..
            } => match self {
                Self::Kick => kick,
                Self::Snare => snare,
                Self::Hat => hat,
                Self::Other => other,
            },
            _ => false,
        }
    }
}

/// One detection read against a group waited for: its keys onto `out` (a wrong one first, so
/// it is marked against this group, not the next).
fn in_group(d: Detected, kind: ListenKind, group: &[u8], vel: u8, out: &mut Vec<Key>) {
    let mut press = |pitch: u8| {
        out.push(Key {
            tick: None,
            pitch,
            vel,
            down: true,
        });
    };
    let first = group[0];
    match (kind, d) {
        (ListenKind::Notes | ListenKind::Chords, Detected::Note { midi, clarity, .. }) => {
            // Clear: exactly as heard. Unclear: by its name, in the score's octave.
            let pitch = if clarity >= CLEAR {
                midi
            } else {
                named_in(group, midi, midi).unwrap_or(midi)
            };
            press(pitch);
        }
        (ListenKind::Sung, Detected::Note { midi, .. }) => {
            // Any octave: by its name; a name not asked for, wrong, near what was.
            press(named_in(group, midi, midi).unwrap_or_else(|| fold(midi, first)));
        }
        (ListenKind::Notes | ListenKind::Chords, Detected::Chord { chroma, .. }) => {
            let low = group.iter().copied().min().unwrap_or(first);
            for (class, &strength) in (0u8..).zip(&chroma) {
                if strength >= STRONG && !group.iter().any(|&p| same_name(p, class)) {
                    press(fold(class, low));
                }
            }
            for &p in group {
                if chroma[usize::from(p % 12)] >= NAME {
                    press(p);
                }
            }
        }
        (ListenKind::Kit, Detected::Stroke { .. }) => {
            let read = |family: Family| {
                group
                    .iter()
                    .copied()
                    .find(|&p| Family::of(p) == family)
                    .ok_or_else(|| family.plain())
            };
            let struck: Vec<Result<u8, u8>> = Family::ALL
                .into_iter()
                .filter(|f| f.in_stroke(d))
                .map(read)
                .collect();
            // The pieces not waited for first (marked wrong here), then those that were.
            for pitch in struck.iter().filter_map(|r| r.err()) {
                press(pitch);
            }
            for pitch in struck.iter().filter_map(|r| r.ok()) {
                press(pitch);
            }
        }
        (ListenKind::Syllables | ListenKind::Onsets, d) if is_onset(d) => press(first),
        _ => {}
    }
}

/// A take, at one detection's moment.
struct Take<'a> {
    expected: &'a [Expected],
    stage: &'a [Expected],
    /// The detection's time, ms from the take's first beat.
    at: f64,
    window: f64,
}

impl Take<'_> {
    /// The learner's notes it may be (as far as `follow::timed` reaches: twice the window),
    /// nearest first.
    fn near(&self) -> Vec<&Expected> {
        let mut near: Vec<&Expected> = self
            .expected
            .iter()
            .filter(|e| (e.on - self.at).abs() <= self.window * 2.0)
            .collect();
        near.sort_by(|a, b| (a.on - self.at).abs().total_cmp(&(b.on - self.at).abs()));
        near
    }

    /// Whether the stage plays a note `matches` here and the learner was not asked to: its
    /// bleed (decision 9).
    fn bleed(&self, matches: impl Fn(u8) -> bool) -> bool {
        let here = |e: &&Expected| (e.on - self.at).abs() <= self.window && matches(e.pitch);
        self.stage.iter().any(|e| here(&e)) && !self.expected.iter().any(|e| here(&e))
    }

    /// A note heard: clear, as heard; unclear, by its name in the score's octave; sung, by its
    /// name in any octave (a name not asked for: wrong, in the octave of the note nearest).
    /// `None` for the stage's own — but a clear note the stage plays where the learner was
    /// asked for its name in another octave is the learner's, by its name: the two sound
    /// together and the listener follows one of them.
    fn note(&self, midi: u8, clarity: u8, sung: bool) -> Option<u8> {
        let exact = !sung && clarity >= CLEAR && !self.bleed(|p| p == midi);
        if self.bleed(|p| if exact { p == midi } else { same_name(p, midi) }) {
            return None;
        }
        if exact {
            return Some(midi);
        }
        let near = self.near();
        let named = near
            .iter()
            .find(|e| same_name(e.pitch, midi))
            .map(|e| e.pitch);
        Some(match named {
            Some(pitch) => pitch,
            None if sung => fold(midi, near.first().map_or(midi, |e| e.pitch)),
            None => midi,
        })
    }

    /// A chord's onset chroma: each note of the nearest chord asked for whose name is in it,
    /// and each strong name it holds that the chord does not — wrong, at the nearest octave.
    fn chord(&self, chroma: &[u8; 12]) -> Vec<u8> {
        let near = self.near();
        let chord: Vec<u8> = near
            .first()
            .map(|n| {
                near.iter()
                    .filter(|e| (e.on - n.on).abs() < 1.0)
                    .map(|e| e.pitch)
                    .collect()
            })
            .unwrap_or_default();
        let low = chord.iter().copied().min().unwrap_or(60);
        let mut keys: Vec<u8> = Vec::new();
        for (class, &strength) in (0u8..).zip(chroma) {
            let asked: Vec<u8> = chord
                .iter()
                .copied()
                .filter(|&p| same_name(p, class))
                .collect();
            if !asked.is_empty() && strength >= NAME {
                keys.extend(asked);
            } else if asked.is_empty() && strength >= STRONG && !self.bleed(|p| same_name(p, class))
            {
                keys.push(fold(class, low));
            }
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// One piece of a stroke: the piece of its family asked for nearest in time, else the
    /// family's plain one (an extra). `None` for the stage's own.
    fn stroke(&self, family: Family) -> Option<u8> {
        if self.bleed(|p| Family::of(p) == family) {
            return None;
        }
        Some(
            self.near()
                .iter()
                .find(|e| Family::of(e.pitch) == family)
                .map_or_else(|| family.plain(), |e| e.pitch),
        )
    }

    /// Any onset: the key asked for nearest in time (a one-key rhythm's key), timing only.
    /// `None` for the stage's own.
    fn onset(&self) -> Option<u8> {
        if self.bleed(|_| true) {
            return None;
        }
        let nearest = self
            .expected
            .iter()
            .min_by(|a, b| (a.on - self.at).abs().total_cmp(&(b.on - self.at).abs()));
        Some(nearest.map_or(60, |e| e.pitch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_folds_to_the_octave_nearest() {
        assert_eq!(fold(48, 64), 60);
        assert_eq!(fold(72, 61), 60);
        assert_eq!(
            fold(67, 61),
            55,
            "G a fifth up or a fourth down: down is nearer"
        );
        assert_eq!(fold(0, 127), 120, "kept on the MIDI keys");
        assert_eq!(fold(11, 0), 11);
    }

    #[test]
    fn velocity_follows_the_takes_own_levels() {
        let onset = |level_db| Detection {
            detected: Detected::Onset { at: 0, level_db },
            tick: Some(0),
        };
        let take = [onset(-30), onset(-20), onset(-40)];
        let median = median_db(&take);
        assert!((median + 30.0).abs() < f32::EPSILON);
        assert_eq!(velocity(take[0].detected, median), 64);
        assert_eq!(velocity(take[1].detected, median), 84);
        assert_eq!(velocity(take[2].detected, median), 44);
        assert_eq!(velocity(onset(40).detected, median), 127, "clamped to MIDI");
    }

    fn at(pitch: u8, on: f64) -> Expected {
        Expected {
            pitch,
            on,
            len: 500.0,
            hand: crate::model::Hand::Right,
            bar: 1,
            beat: 1.0,
            accent: false,
            ghost: false,
            written: 0,
        }
    }

    /// `det` read in a take (a tick a millisecond, a 120 ms window): the keys pressed.
    fn pressed(det: &[Detection], expected: &[Expected], stage: &[Expected]) -> Vec<(u32, u8)> {
        let mut out = Vec::new();
        let take = Expect::Take {
            expected,
            stage,
            ms_per_tick: 1.0,
            window: 120.0,
        };
        keys(det, ListenKind::Notes, take, &mut out);
        out.iter()
            .filter(|k| k.down)
            .map(|k| (k.tick.unwrap(), k.pitch))
            .collect()
    }

    fn heard(detected: Detected, tick: u32) -> Detection {
        Detection {
            detected,
            tick: Some(tick),
        }
    }

    fn clear(midi: u8) -> Detected {
        Detected::Note {
            at: 0,
            midi,
            cents: 0,
            level_db: -20,
            clarity: 250,
        }
    }

    #[test]
    fn a_note_told_on_a_chords_onset_is_the_chords() {
        let triad = [at(60, 0.0), at(64, 0.0), at(67, 0.0)];
        let mut chroma = [0u8; 12];
        for n in [0, 4, 7] {
            chroma[n] = 255;
        }
        let chord = Detected::Chord {
            at: 0,
            chroma,
            bass: None,
            level_db: -20,
        };
        // The listener's one pitch at the chord's onset: the triad's missing fundamental, C2.
        let det = [heard(chord, 0), heard(clear(36), 0)];
        assert_eq!(pressed(&det, &triad, &[]), [(0, 60), (0, 64), (0, 67)]);
        // A note on a tick of its own is a note.
        let det = [heard(chord, 0), heard(clear(36), 40)];
        assert_eq!(pressed(&det, &triad, &[]).len(), 4);
    }

    #[test]
    fn the_stages_note_an_octave_from_the_learners_is_heard_as_the_learners() {
        let learner = [at(60, 0.0)];
        let stage = [at(48, 0.0), at(43, 500.0)];
        // The stage's C3 under the learner's C4, heard as one clear C3: the learner's C4.
        assert_eq!(pressed(&[heard(clear(48), 0)], &learner, &stage), [(0, 60)]);
        // Both heard: one key.
        let det = [heard(clear(48), 0), heard(clear(60), 0)];
        assert_eq!(pressed(&det, &learner, &stage), [(0, 60)]);
        // The stage's G2 where the learner plays nothing of its name: dropped.
        assert!(pressed(&[heard(clear(43), 500)], &learner, &stage).is_empty());
    }

    #[test]
    fn listening_leaves_out_what_a_microphone_cannot_tell() {
        use crate::lessons::day::{Accents, Level, PedalRule, Shape, Touch, TouchRule};
        let all = Check {
            notes: Some(0.8),
            window: Some(90),
            touch: Some(TouchRule::Both(Touch::Legato)),
            soft_loud: Some(Level::Soft),
            balance: Some(10),
            top: Some(8),
            held: Some(0.8),
            spread: Some(40),
            pedal: Some(PedalRule::DownUp),
            dynamics: Some(Shape::Crescendo),
            accents: Some(Accents::Written),
            hand: None,
        };
        let heard = by_ear(&all);
        assert_eq!(
            heard,
            Check {
                notes: Some(0.8),
                window: Some(90),
                dynamics: Some(Shape::Crescendo),
                accents: Some(Accents::Written),
                ..Check::default()
            }
        );
    }
}
