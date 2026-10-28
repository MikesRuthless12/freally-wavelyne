//! The hand split's invariants (roadmap TASK-034, PRD FR-015), on fixed
//! passages and on thousands of random playable ones: no hand ever holds more
//! than five keys or spans more than 15 semitones, every note is played by
//! exactly one hand, and the same notes always split the same way.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::hands::fingering::playable;
use wavelyne_score::hands::split::split;
use wavelyne_score::hands::{plan, PlanNote, TOGETHER_TICKS};
use wavelyne_score::model::{
    Arrangement, Hand, InstrumentId, Origin, Part, PartKind, PlayedNote, Scale, Voicing,
};

/// A small, seeded generator, so a failure names its seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A playable passage: each hand keeps to its own window of at most 12
/// semitones for a phrase and never holds more than it can finger; notes may
/// be held across slices within a phrase.
fn passage(seed: u64) -> Vec<PlanNote> {
    let mut rng = Rng(seed | 1);
    let mut notes: Vec<PlanNote> = Vec::new();
    let mut tick = 0;
    for phrase in 0..4u32 {
        let left_base = 33 + rng.below(16) as u8;
        let right_base = left_base + 16 + rng.below(12) as u8;
        let phrase_end = (phrase + 1) * 6 * 480;
        for _slice in 0..6 {
            for (base, part, max) in [
                (left_base, PartKind::Bass, 3),
                (right_base, PartKind::Melody, 4),
            ] {
                let count = rng.below(max + 1);
                let mut used = Vec::new();
                for _ in 0..count {
                    let pitch = base + rng.below(12) as u8;
                    if used.contains(&pitch) {
                        continue;
                    }
                    // Held for up to two slices, so held notes never exceed five a hand.
                    // …and never past its phrase, whose windows are its own.
                    let len = (480 * (1 + rng.below(2) as u32)).min(phrase_end - tick);
                    // Only what one hand can finger, held keys and all — the
                    // test Phase 3's arranger makes (`fingering::playable`).
                    let mut holding: Vec<u8> = notes
                        .iter()
                        .filter(|n| {
                            n.part == part && n.start < tick && n.end() > tick + TOGETHER_TICKS
                        })
                        .map(|n| n.pitch)
                        .chain(used.iter().copied())
                        .collect();
                    holding.push(pitch);
                    let hand = if part == PartKind::Bass {
                        Hand::Left
                    } else {
                        Hand::Right
                    };
                    if holding
                        .iter()
                        .any(|&p| p == pitch && holding.iter().filter(|&&q| q == p).count() > 1)
                        || !playable(&holding, hand)
                    {
                        continue;
                    }
                    used.push(pitch);
                    notes.push(PlanNote {
                        id: notes.len() as u32,
                        part,
                        start: tick,
                        len,
                        pitch,
                        vel: 80,
                    });
                }
            }
            tick += 480;
        }
    }
    notes.sort_by_key(|n| (n.start, n.pitch, n.part, n.id));
    notes
}

/// Every instant a slice starts: what each hand holds then.
fn check(notes: &[PlanNote], hands: &[Hand], seed: u64) {
    let mut starts: Vec<u32> = notes.iter().map(|n| n.start).collect();
    starts.dedup();
    for &at in &starts {
        for hand in [Hand::Left, Hand::Right] {
            let mut held: Vec<u8> = notes
                .iter()
                .zip(hands)
                .filter(|(n, h)| {
                    **h == hand && n.start <= at + TOGETHER_TICKS && n.end() > at + TOGETHER_TICKS
                })
                .map(|(n, _)| n.pitch)
                .collect();
            held.sort_unstable();
            held.dedup();
            assert!(
                held.len() <= 5,
                "seed {seed}: {hand:?} holds {held:?} at {at}"
            );
            if let (Some(lo), Some(hi)) = (held.first(), held.last()) {
                assert!(
                    hi - lo <= 15,
                    "seed {seed}: {hand:?} spans {held:?} at {at}"
                );
            }
        }
    }
}

#[test]
fn random_playable_passages_keep_every_invariant() {
    for seed in 1..=2000u64 {
        let notes = passage(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let split = split(&notes);
        assert_eq!(
            split.hands.len(),
            notes.len(),
            "seed {seed}: one hand a note"
        );
        check(&notes, &split.hands, seed);
        assert_eq!(split, split_again(&notes), "seed {seed}: deterministic");
    }
}

fn split_again(notes: &[PlanNote]) -> wavelyne_score::hands::split::Split {
    split(notes)
}

/// A part's notes: `(start, length, pitch)`.
type Notes = Vec<(u32, u32, u8)>;

fn arrangement(parts: Vec<(PartKind, Notes)>) -> Arrangement {
    let mut id = 0;
    Arrangement {
        id: 7,
        origin: Origin::Classic { id: "test".into() },
        bpm: 100.0,
        time_sig: (4, 4),
        key_root: 0,
        scale: Scale::Major,
        bars: 4,
        ppq: 960,
        voicing: Voicing::Playable,
        parts: parts
            .into_iter()
            .map(|(kind, notes)| {
                let notes = notes.into_iter().map(|(start, len, pitch)| {
                    id += 1;
                    PlayedNote::new(id, start, len, pitch, 90)
                });
                Part::new(kind, notes.collect())
            })
            .collect(),
        loop_ticks: 4 * 3840,
        lyrics: Vec::new(),
        drums: None,
    }
}

/// FR-015's part costs: the bass goes to the left hand and the melody to
/// the right, even when one hand could reach both.
/// A note beyond the keyboard (an imported file can name MIDI 12 or 115) is
/// no key to play: it is left unplayed, and the rest is planned as ever.
#[test]
fn a_note_beyond_the_keyboard_is_left_unplayed() {
    let a = arrangement(vec![
        (PartKind::Melody, vec![(0, 480, 115), (480, 480, 64)]),
        (PartKind::Bass, vec![(0, 960, 12), (960, 960, 45)]),
    ]);
    let p = plan(&a, InstrumentId::default());
    assert_eq!(p.unreachable, vec![1, 3], "the notes at 115 and 12");
    let played: Vec<u8> = p.events.iter().map(|e| e.pitch).collect();
    assert_eq!(played, vec![64, 45]);
}

#[test]
fn the_bass_is_the_left_hands_and_the_melody_the_rights() {
    let a = arrangement(vec![
        (PartKind::Melody, vec![(0, 480, 64), (480, 480, 65)]),
        (PartKind::Bass, vec![(0, 960, 57)]),
    ]);
    let p = plan(&a, InstrumentId::default());
    for e in &p.events {
        let want = if e.part == PartKind::Bass {
            Hand::Left
        } else {
            Hand::Right
        };
        assert_eq!(e.hand, want, "{e:?}");
    }
}

/// Every note is played exactly once — the plan's events and its unreachable
/// notes together cover every id once — in Raw voicing too, where a chord no
/// hand can hold leaves notes unreachable.
#[test]
fn every_note_is_played_once_or_listed_unreachable() {
    let mut a = arrangement(vec![(
        PartKind::Chords,
        // Twelve keys at once: more than two hands hold.
        (0..12).map(|i| (0, 960, 40 + i * 5)).collect(),
    )]);
    a.voicing = Voicing::Raw;
    let p = plan(&a, InstrumentId::default());
    let mut ids: Vec<u32> = p.events.iter().map(|e| e.note_id).collect();
    ids.extend(&p.unreachable);
    ids.sort_unstable();
    assert_eq!(ids, (1..=12).collect::<Vec<u32>>());
    assert!(!p.unreachable.is_empty());
    for hand in [Hand::Left, Hand::Right] {
        assert!(p.events.iter().filter(|e| e.hand == hand).count() <= 5);
    }
}

/// What you hear is what you see: a muted part is not played, and a soloed
/// part is the only one played.
#[test]
fn muted_parts_are_not_played_and_a_solo_plays_alone() {
    let mut a = arrangement(vec![
        (PartKind::Melody, vec![(0, 480, 72)]),
        (PartKind::Bass, vec![(0, 480, 36)]),
    ]);
    a.parts[1].muted = true;
    assert_eq!(plan(&a, InstrumentId::default()).events.len(), 1);
    a.parts[1].muted = false;
    a.parts[1].solo = true;
    let p = plan(&a, InstrumentId::default());
    assert_eq!(p.events.len(), 1);
    assert_eq!(p.events[0].part, PartKind::Bass);
}
