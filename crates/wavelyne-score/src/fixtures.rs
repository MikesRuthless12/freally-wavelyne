//! The built-in passages the hands play before there is generation (roadmap
//! TASK-043): a scale, a ii–V–I, an arpeggio, and a passage where one hand
//! crosses over the other — our own, written for the purpose.
//!
//! Each is an ordinary [`Arrangement`] (origin `Classic`, so nothing of it can
//! ever be dragged out), planned by [`crate::hands::plan()`] like any other.

use crate::model::{Arrangement, Origin, Part, PartKind, PlayedNote, Scale, Voicing, PPQ};

/// One fixture: its id, its name (English; the stage shows it in Phase 3's
/// language catalog), and how to build it.
pub struct Fixture {
    pub id: &'static str,
    pub name: &'static str,
    build: fn() -> Arrangement,
}

impl Fixture {
    pub fn arrangement(&self) -> Arrangement {
        (self.build)()
    }

    /// Where its arrangement comes from: a classic, never draggable as a whole.
    pub fn origin(&self) -> Origin {
        origin(self.id)
    }
}

/// Every fixture, in the order the transport offers them.
pub const ALL: [Fixture; 4] = [
    Fixture {
        id: "scale",
        name: "C major scale, hands together",
        build: scale,
    },
    Fixture {
        id: "two-five-one",
        name: "ii–V–I in C",
        build: two_five_one,
    },
    Fixture {
        id: "arpeggio",
        name: "C major arpeggio",
        build: arpeggio,
    },
    Fixture {
        id: "crossing",
        name: "A hand crossing over",
        build: crossing,
    },
];

/// The fixture with this id.
pub fn by_id(id: &str) -> Option<&'static Fixture> {
    ALL.iter().find(|f| f.id == id)
}

const EIGHTH: u32 = PPQ / 2;
const BAR: u32 = PPQ * 4;

/// A passage's origin, from its id.
fn origin(id: &str) -> Origin {
    Origin::Classic {
        id: format!("fixture-{id}"),
    }
}

/// Notes for one part: `(start, length, pitch)`, numbered from `first_id`.
fn part(kind: PartKind, first_id: u32, notes: &[(u32, u32, u8)]) -> Part {
    let notes = notes.iter().enumerate().map(|(i, &(start, len, pitch))| {
        PlayedNote::new(first_id + i as u32, start, len, pitch, 84)
    });
    Part::new(kind, notes.collect())
}

fn arrangement(id: &str, bpm: f32, bars: u16, parts: Vec<Part>) -> Arrangement {
    Arrangement {
        id: 0,
        origin: origin(id),
        bpm,
        time_sig: (4, 4),
        key_root: 0,
        scale: Scale::Major,
        bars,
        ppq: PPQ,
        voicing: Voicing::Playable,
        parts,
        loop_ticks: u32::from(bars) * BAR,
        lyrics: Vec::new(),
        drums: None,
    }
}

/// `pitches` in eighth notes from `from`.
fn run(from: u32, pitches: &[u8]) -> Vec<(u32, u32, u8)> {
    pitches
        .iter()
        .enumerate()
        .map(|(i, &p)| (from + i as u32 * EIGHTH, EIGHTH, p))
        .collect()
}

/// C major, one octave up and back, the hands an octave apart (the right
/// hand from C4, the left from C3), in eighth notes, ending on a held C.
// ⚠ Each hand's line is built just above, with notes in it.
#[allow(clippy::unwrap_used)]
fn scale() -> Arrangement {
    let up_down = |root: u8| {
        let steps = [0u8, 2, 4, 5, 7, 9, 11, 12, 11, 9, 7, 5, 4, 2, 0];
        steps.iter().map(|s| root + s).collect::<Vec<u8>>()
    };
    let mut right = run(0, &up_down(60));
    let mut left = run(0, &up_down(48));
    // The last C is held to the bar's end.
    right.last_mut().unwrap().1 = BAR * 2 - 14 * EIGHTH;
    left.last_mut().unwrap().1 = BAR * 2 - 14 * EIGHTH;
    arrangement(
        "scale",
        96.0,
        2,
        vec![
            part(PartKind::Melody, 0, &right),
            part(PartKind::Bass, 100, &left),
        ],
    )
}

/// Dm7 – G7 – Cmaj7 in close voicing in the right hand, the roots in the
/// left: a bar each, the last held for two.
fn two_five_one() -> Arrangement {
    let chords = [
        (0, BAR, [62u8, 65, 69, 72]),
        (BAR, BAR, [62, 65, 67, 71]),
        (BAR * 2, BAR * 2, [60, 64, 67, 71]),
    ];
    let mut voiced = Vec::new();
    for (start, len, pitches) in chords {
        for p in pitches {
            voiced.push((start, len, p));
        }
    }
    let roots = [(0, BAR, 50u8), (BAR, BAR, 43), (BAR * 2, BAR * 2, 48)];
    arrangement(
        "two-five-one",
        84.0,
        4,
        vec![
            part(PartKind::Chords, 0, &voiced),
            part(PartKind::Bass, 100, &roots),
        ],
    )
}

/// C major, two octaves up and back in the right hand over C and G in the
/// left.
fn arpeggio() -> Arrangement {
    let right = run(0, &[60, 64, 67, 72, 76, 79, 84, 79, 76, 72, 67, 64, 60]);
    let left = [(0, BAR, 48u8), (BAR, BAR, 43), (BAR * 2, BAR, 48)];
    arrangement(
        "arpeggio",
        92.0,
        3,
        vec![
            part(PartKind::Melody, 0, &right),
            part(PartKind::Bass, 100, &left),
        ],
    )
}

/// The left hand plays a bar of bass and rests; the melody then sinks below
/// where it sits, and the right hand crosses over it to play there (owner
/// instruction 49), then comes back.
fn crossing() -> Arrangement {
    let mut melody = run(0, &[72, 76, 79, 76]);
    melody.extend(
        run(BAR, &[45, 47, 48, 47, 45, 0])
            .into_iter()
            .filter(|n| n.2 > 0),
    );
    melody.extend(run(BAR * 2, &[72, 76, 79, 84]));
    let bass = [(0, BAR, 52u8)];
    arrangement(
        "crossing",
        88.0,
        3,
        vec![
            part(PartKind::Melody, 0, &melody),
            part(PartKind::Bass, 100, &bass),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::plan;
    use crate::model::{Hand, InstrumentId};

    #[test]
    fn every_fixture_is_planned_with_every_note_fingered() {
        for fixture in &ALL {
            let arrangement = fixture.arrangement();
            let plan = plan(&arrangement, InstrumentId::default());
            let notes: usize = arrangement.parts.iter().map(|p| p.notes.len()).sum();
            assert_eq!(plan.events.len(), notes, "{}", fixture.id);
            assert!(plan.unreachable.is_empty(), "{}", fixture.id);
            assert!(
                matches!(arrangement.origin, Origin::Classic { .. }),
                "a fixture can never be dragged"
            );
        }
    }

    /// Instruction 49's passage really crosses: the right hand plays below
    /// where the left hand last sat.
    #[test]
    fn the_crossing_passage_crosses() {
        let plan = plan(
            &by_id("crossing").unwrap().arrangement(),
            InstrumentId::default(),
        );
        let low = plan
            .events
            .iter()
            .find(|e| e.pitch == 45)
            .expect("the melody's A2");
        assert_eq!(low.hand, Hand::Right);
        let left = plan.anchors.iter().rfind(|a| a.hand == Hand::Left).unwrap();
        assert!(left.span_low > 45, "{left:?}");
    }
}
