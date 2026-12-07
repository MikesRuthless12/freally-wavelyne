//! The pianist's arranger (roadmap TASK-047; PRD FR-022): over every classic,
//! Playable voicing leaves no moment two hands cannot play, its chords never
//! gain a pitch class, and the melody, counter-melody and bassline lose no
//! note.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** Handscore swept 73 genres × 10 seeds
//! of generated loops, at 4 bars and at 8. No generator came into Wavelyne,
//! so the sweep is over the classics — every one, four real parts each, voiced
//! from their own chords as the song's stage voices a song
//! (`song::chords_of`). The rules held are the same, word for word; the 8-bar
//! sweep left with the generator's bar choice (a classic is its own length).

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeSet;

use wavelyne_score::arrange::{first_unplayable_tick, pianist};
use wavelyne_score::classics;
use wavelyne_score::hands;
use wavelyne_score::model::{
    Arrangement, InstrumentId, Part, PartKind, PianoModel, Voicing, PIANO_HIGH, PIANO_LOW,
};
use wavelyne_score::song::chords_of;

/// Every classic: its id, its parts as written, and the pianist's Playable voicing of them.
fn classics() -> Vec<(String, Arrangement, Arrangement)> {
    classics::all()
        .iter()
        .map(|c| {
            let raw = c.arrangement();
            let chords =
                part(&raw, PartKind::Chords).map_or_else(Vec::new, |p| chords_of(&p.notes));
            let mut a = raw.clone();
            a.parts = pianist(&a.parts, &chords, Voicing::Playable);
            wavelyne_score::parts::number(&mut a);
            (c.id.clone(), raw, a)
        })
        .collect()
}

fn part(a: &Arrangement, kind: PartKind) -> Option<&Part> {
    a.parts.iter().find(|p| p.kind == kind)
}

/// ⛔ PRD FR-022: zero unplayable slices, as the arranger walks them (every key
/// held to its end) and as the hand planner plays them (a finger on every note).
#[test]
fn every_moment_of_a_playable_voicing_is_playable() {
    let mut failures = Vec::new();
    for (id, _, a) in classics() {
        if let Some(tick) = first_unplayable_tick(&a.parts) {
            failures.push(format!("{id}: unplayable at tick {tick}"));
            continue;
        }
        let plan = hands::plan(&a, InstrumentId::Piano(PianoModel::Grand));
        if !plan.unreachable.is_empty() {
            failures.push(format!("{id}: no finger for {:?}", plan.unreachable));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// ⛔ PRD FR-022: the melody, counter-melody and bass are never dropped — every
/// note keeps its onset and pitch class, only its octave moves — and a chord's
/// tones are a subset of what its source chord sounded.
#[test]
fn lines_keep_every_note_and_chords_gain_no_pitch_class() {
    for (id, raw_a, a) in classics() {
        for kind in [PartKind::Melody, PartKind::Counter, PartKind::Bass] {
            let (Some(raw), Some(out)) = (part(&raw_a, kind), part(&a, kind)) else {
                continue;
            };
            assert_eq!(raw.notes.len(), out.notes.len(), "{id} {kind:?}");
            let shape = |p: &Part| {
                let mut v: Vec<(u32, u8)> = p
                    .notes
                    .iter()
                    .map(|n| (n.start_tick, n.pitch % 12))
                    .collect();
                v.sort_unstable();
                v
            };
            assert_eq!(shape(raw), shape(out), "{id} {kind:?}");
            for n in &out.notes {
                assert!((PIANO_LOW..=PIANO_HIGH).contains(&n.pitch));
            }
        }
        let (Some(raw), Some(out)) = (part(&raw_a, PartKind::Chords), part(&a, PartKind::Chords))
        else {
            continue;
        };
        for n in &out.notes {
            let source: BTreeSet<u8> = raw
                .notes
                .iter()
                .filter(|r| r.start_tick.abs_diff(n.start_tick) <= hands::TOGETHER_TICKS)
                .map(|r| r.pitch % 12)
                .collect();
            assert!(
                source.contains(&(n.pitch % 12)),
                "{id}: {n:?} not in {source:?}"
            );
        }
    }
}

/// The melody is on top: no other part sounds above it where it sounds.
#[test]
fn the_melody_is_the_highest_note_where_it_plays() {
    let mut over = Vec::new();
    let mut total = 0usize;
    for (id, _, a) in classics() {
        let Some(melody) = part(&a, PartKind::Melody) else {
            continue;
        };
        for m in &melody.notes {
            total += 1;
            let above = a
                .parts
                .iter()
                .filter(|p| p.kind != PartKind::Melody)
                .any(|p| {
                    p.notes
                        .iter()
                        .any(|n| n.start_tick == m.start_tick && n.pitch > m.pitch)
                });
            if above {
                over.push(format!("{id} @{}", m.start_tick));
            }
        }
    }
    // A melody note struck with a higher note is a voicing fault.
    assert!(
        over.is_empty(),
        "{} of {total} melody notes struck under another part: {over:?}",
        over.len()
    );
}
