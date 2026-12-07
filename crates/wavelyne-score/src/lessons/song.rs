//! An exercise as the stage plays it and the learner practises it (FR-098): cut to the bars
//! asked (the A/B loop) and to the hands asked (hands separate: the stage plays the other), at
//! the tempo asked — a slow demonstration, a rung of the ladder. As a song, the right hand's
//! notes are the Melody and the left's the Chords, each keeping the hand and the finger it was
//! written for, which the hands' plan follows (`hands::plan_given`).

use std::collections::BTreeMap;

use super::day::Hands;
use super::notes::Written;
use super::realize::{Drummer, Score};
use crate::model::{
    bar_ticks, beat_ticks, Arrangement, Drums, Hand, HandPlan, Origin, Part, PartKind, PlayedNote,
    Scale, Voicing, PPQ,
};
use crate::padmap::Layout;

/// A note's velocity as written; an accented one is played out.
const PLAIN: u8 = 80;
const ACCENT: u8 = 104;
/// A drum hit's (FR-143): plain, accented, and a ghost note.
const HIT: u8 = 96;
const HIT_ACCENT: u8 = 124;
const GHOST: u8 = 44;

/// Where bar `bar` of `score` starts (the upbeat is bar 0), in ticks.
pub fn bar_start(score: &Score, bar: u16) -> u32 {
    match (score.pickup > 0, bar) {
        (true, 0) => 0,
        (true, b) => score.pickup + u32::from(b - 1) * bar_ticks(score.meter),
        (false, b) => u32::from(b.max(1) - 1) * bar_ticks(score.meter),
    }
}

/// The last bar `score` reaches.
pub fn last_bar(score: &Score) -> u16 {
    score
        .right
        .iter()
        .chain(&score.left)
        .map(|n| n.bar)
        .max()
        .unwrap_or(1)
}

/// `score` with only `hands`, cut to bars `from..=to` (all of them when `None`): its notes moved
/// to start at 0, each keeping its own bar number (feedback names the bar the learner reads).
pub fn cut(score: &Score, hands: Hands, bars: Option<(u16, u16)>) -> Score {
    let last = last_bar(score);
    let first = if score.pickup > 0 { 0 } else { 1 };
    let (from, to) = bars.map_or((first, last), |(a, b)| {
        let a = a.clamp(first, last);
        (a, b.clamp(a, last))
    });
    let begin = bar_start(score, from);
    let beat = beat_ticks(score.meter);
    // To the last bar: the exercise's own end, on a beat (an upbeat's last bar is short).
    let end = if to >= last {
        score.length.div_ceil(beat) * beat
    } else {
        bar_start(score, to + 1)
    }
    .max(begin + 1);
    let keep = |line: &[Written]| -> Vec<Written> {
        line.iter()
            .filter(|n| n.start >= begin && n.start < end)
            .map(|n| Written {
                start: n.start - begin,
                len: n.len.min(end - n.start),
                ..n.clone()
            })
            .collect()
    };
    // A guitar's places and legato beside the right line's notes, cut the same way.
    let tab = score.tab.as_ref().map(|t| super::tab::TabScore {
        notes: if hands == Hands::Left {
            Vec::new()
        } else {
            score
                .right
                .iter()
                .zip(&t.notes)
                .filter(|(n, _)| n.start >= begin && n.start < end)
                .map(|(_, t)| t.clone())
                .collect()
        },
        ..t.clone()
    });
    Score {
        right: if hands == Hands::Left {
            Vec::new()
        } else {
            keep(&score.right)
        },
        left: if hands == Hands::Right {
            Vec::new()
        } else {
            keep(&score.left)
        },
        pickup: if from == 0 { score.pickup } else { 0 },
        length: end - begin,
        symbols: score
            .symbols
            .iter()
            .filter(|s| s.0 >= begin && s.0 < end)
            .map(|(t, s)| (t - begin, s.clone()))
            .collect(),
        tab,
        ..score.clone()
    }
}

/// The song, and each note's hand and written finger by its id — and, for a drum pattern
/// (FR-143, FR-155), who plays it: the pads with the Day's fingers, or the kit.
#[derive(Clone, Debug)]
pub struct LessonSong {
    pub arrangement: Arrangement,
    pub given: BTreeMap<u32, (Hand, Option<u8>)>,
    pub drummer: Option<Drummer>,
    /// A learner's take of a drum pattern (FR-143): the pattern stays on stage for the pads'
    /// guide (FR-137), and the stage does not play it — the learner does.
    pub unplayed: bool,
    /// A guitar's exercise (TASK-265): the part it is, and its notes' places, fingers and
    /// legato as the Day writes them, by note id.
    pub fretted: Option<(PartKind, crate::frets::Written)>,
}

impl LessonSong {
    /// The hands' plan for the exercise as written: on the keys from its written fingers, or —
    /// a drum pattern — on the pads in `layout` with the Day's fingers and sticking, or on the
    /// kit, whether or not the stage sounds it (a take's silent pattern still guides the pads,
    /// FR-137).
    pub fn plan(&self, instrument: crate::model::InstrumentId, layout: Layout) -> HandPlan {
        // On a guitar: the fretting and picking hands, at the places the Day writes.
        if instrument.is_fretted() && self.drummer.is_none() {
            let (kind, written) = self.fretted.clone().unwrap_or_else(|| {
                let kind = self
                    .arrangement
                    .parts
                    .first()
                    .map_or(PartKind::Melody, |p| p.kind);
                (kind, crate::frets::Written::default())
            });
            let assignment = crate::model::PartAssignment {
                plays: vec![kind],
                ..crate::model::PartAssignment::default_for(instrument)
            };
            let costs = crate::frets::costs_for(instrument);
            return crate::frets::plan_written(
                &self.arrangement,
                &assignment,
                crate::arrange::guitar::GuitarStyle::Open,
                costs,
                &written,
            );
        }
        match (self.drummer, &self.arrangement.drums) {
            (Some(Drummer::Kit(options)), Some(drums)) => {
                self.plan_kit(instrument, &options, &drums.notes)
            }
            (Some(Drummer::Pads(fingers)), Some(drums)) => crate::hands::plan_hits(
                &self.arrangement,
                &drums.notes,
                instrument,
                layout,
                fingers,
                &self.given,
            ),
            _ => crate::hands::plan_given(&self.arrangement, instrument, &self.given),
        }
    }

    /// A kit pattern's plan (FR-149, FR-155): the Drums part on the kit's hands and feet with
    /// `options` (the Day's implement and hands), its sticking given — `R`/`L` a hand on a
    /// hand's note, a foot on a kick (the left on the double pedal).
    fn plan_kit(
        &self,
        instrument: crate::model::InstrumentId,
        options: &crate::sticking::kit::KitOptions,
        notes: &[PlayedNote],
    ) -> HandPlan {
        use crate::sticking::kit::{is_foot_note, Limb};
        let given: BTreeMap<u32, Limb> = notes
            .iter()
            .filter_map(|n| {
                let (hand, _) = self.given.get(&n.id)?;
                let foot = is_foot_note(n.pitch);
                Some((
                    n.id,
                    match (hand, foot) {
                        (Hand::Right, false) => Limb::RightHand,
                        (Hand::Left, false) => Limb::LeftHand,
                        (Hand::Right, true) => Limb::RightFoot,
                        (Hand::Left, true) => Limb::LeftFoot,
                    },
                ))
            })
            .collect();
        let bpm = self.arrangement.bpm;
        HandPlan {
            kit: Some(crate::sticking::kit::plan_given(
                notes, bpm, options, &given,
            )),
            ..HandPlan::new(self.arrangement.id, instrument)
        }
    }
}

/// `score` (cut already, `cut`) as the song of exercise `id`, at `bpm`.
pub fn song(score: &Score, id: &str, bpm: f32) -> LessonSong {
    let mut next_id = 0;
    let mut given = BTreeMap::new();
    let mut part = |kind: PartKind, hand: Hand, line: &[Written]| -> Part {
        let mut notes = Vec::new();
        let mut tied = false;
        for (i, n) in line.iter().enumerate() {
            // The second note of a tie is held, not struck again.
            if tied {
                tied = n.tied;
                continue;
            }
            tied = n.tied;
            let len = if n.tied {
                n.len + line.get(i + 1).map_or(0, |m| m.len)
            } else {
                n.len
            };
            for (k, &pitch) in n.pitches.iter().enumerate() {
                let note_id = next_id;
                next_id += 1;
                let vel = if n.accent { ACCENT } else { PLAIN };
                notes.push(PlayedNote::new(note_id, n.start, len, pitch, vel));
                given.insert(
                    note_id,
                    (hand, n.fingers.as_ref().and_then(|f| f.get(k).copied())),
                );
            }
        }
        Part::new(kind, notes)
    };
    let mut parts = Vec::new();
    let mut drums = None;
    let mut fretted = None;
    if score.drummer.is_some() {
        // A drum pattern (FR-143): the Drums part, on the pads; never thinned (it is played).
        let mut notes = Vec::new();
        for n in &score.right {
            for &pitch in &n.pitches {
                let vel = if n.accent {
                    HIT_ACCENT
                } else if n.ghost {
                    GHOST
                } else {
                    HIT
                };
                notes.push(PlayedNote::new(next_id, n.start, n.len, pitch, vel));
                if let Some(hand) = n.hand {
                    let finger = n.fingers.as_ref().and_then(|f| f.first().copied());
                    given.insert(next_id, (hand, finger));
                }
                next_id += 1;
            }
        }
        drums = Some(Drums {
            notes,
            machine: freally_library::drumkit::Machine::Tr707,
            played: true,
            ..Drums::default()
        });
    } else if let Some(tab) = &score.tab {
        // A guitar's exercise: one part — the Chords for chords, else the Melody (a bass line
        // the Bass) — each note at the place written for it.
        let kind = tab.part;
        let guitar = part(kind, Hand::Left, &score.right);
        let mut written = crate::frets::Written {
            picking: tab.picking,
            ..crate::frets::Written::default()
        };
        // The part's notes in the order they were written (by time, a chord low to high).
        let mut ids = guitar.notes.iter().map(|n| n.id);
        let mut tied = false;
        for (n, t) in score.right.iter().zip(&tab.notes) {
            // The second note of a tie is the first, held.
            if tied {
                tied = n.tied;
                continue;
            }
            tied = n.tied;
            for (k, &at) in t.places.iter().enumerate() {
                let Some(id) = ids.next() else { break };
                written.places.insert(id, at);
                if let Some(&f) = t
                    .fingers
                    .as_ref()
                    .and_then(|f| f.get(k))
                    .filter(|&&f| f > 0)
                {
                    written.fingers.insert(id, f);
                }
                if let Some(&by) = t.plucks.as_ref().and_then(|by| by.get(k)) {
                    written.plucks.by.insert(id, by);
                }
                if let Some(stroke) = t.stroke {
                    written.plucks.stroke.insert(id, stroke);
                }
                if let Some(legato) = t.legato {
                    written.legato.insert(id, legato);
                }
                if t.ghost {
                    written.ghosts.insert(id);
                }
            }
        }
        parts.push(guitar);
        fretted = Some((kind, written));
    } else {
        if !score.right.is_empty() {
            parts.push(part(PartKind::Melody, Hand::Right, &score.right));
        }
        if !score.left.is_empty() {
            parts.push(part(PartKind::Chords, Hand::Left, &score.left));
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let arrangement = Arrangement {
        id: 0,
        // Play-only, as a passage is: nothing of it leaves, and the project never keeps it.
        origin: Origin::Classic {
            id: format!("lesson-{id}"),
        },
        bpm,
        time_sig: score.meter,
        // The sheet's key signature: the exercise's own key.
        key_root: score.key.0,
        scale: if score.key.1 {
            Scale::NaturalMinor
        } else {
            Scale::Major
        },
        bars: score.length.div_ceil(bar_ticks(score.meter)).max(1) as u16,
        ppq: PPQ,
        voicing: Voicing::Playable,
        parts,
        loop_ticks: score.length.max(1),
        lyrics: Vec::new(),
        drums,
    };
    LessonSong {
        arrangement,
        given,
        drummer: score.drummer,
        unplayed: false,
        fretted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lessons::day::Exercise;
    use crate::lessons::realize::realize;

    fn score(toml: &str) -> Score {
        let e: Exercise = toml::from_str(toml).expect("an exercise reads");
        realize(&e, 1).expect("it realizes")
    }

    #[test]
    fn an_exercise_plays_as_two_parts_with_its_fingers_and_its_bars() {
        let s = score(
            r#"id = "a"
tempo = 60
right = "C4 q 1, D4 q 2, E4 q 3, F4 q 4 | G4 w 5"
left = "C3 w 5 | G2 w 1""#,
        );
        let all = song(&cut(&s, Hands::Both, None), "day-001/a", 60.0);
        assert_eq!(all.arrangement.parts.len(), 2);
        assert_eq!(all.arrangement.loop_ticks, 2 * 4 * PPQ);
        let fingers: Vec<Option<u8>> = all.given.values().map(|g| g.1).collect();
        assert_eq!(fingers, [1, 2, 3, 4, 5, 5, 1].map(Some));
        // Bar 2 alone, the right hand only: the G, from tick 0, still in bar 2.
        let two = cut(&s, Hands::Right, Some((2, 2)));
        assert_eq!(two.right.len(), 1);
        assert_eq!((two.right[0].start, two.right[0].bar), (0, 2));
        assert!(two.left.is_empty());
        let played = song(&two, "day-001/a", 40.0);
        assert_eq!(played.arrangement.loop_ticks, 4 * PPQ);
        assert_eq!(played.arrangement.bpm, 40.0);
    }

    #[test]
    fn a_tie_is_struck_once_and_held_through() {
        let s = score(
            r#"id = "t"
tempo = 60
right = "C4 h 1 ~, C4 h 1 | E4 w 3""#,
        );
        let notes = &song(&cut(&s, Hands::Right, None), "t", 60.0)
            .arrangement
            .parts[0]
            .notes;
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].len_ticks, 4 * PPQ);
    }

    #[test]
    fn an_upbeat_stays_an_upbeat_and_a_cut_after_it_starts_on_a_bar_line() {
        let s = score(
            r#"id = "u"
tempo = 60
meter = [3, 4]
pickup = 1
right = "G4 q 5 | C5 h. 1 | C5 h 1""#,
        );
        assert_eq!(cut(&s, Hands::Both, None).pickup, PPQ);
        let later = cut(&s, Hands::Both, Some((1, 2)));
        assert_eq!(later.pickup, 0);
        assert_eq!(later.right[0].start, 0);
    }
}
