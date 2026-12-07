//! The classics (PRD FR-037): every one reads, is public domain by its year,
//! is in `SOURCES.md`, holds sound notes in at most four parts — and the
//! hands play every note of it.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::time::Instant;

use wavelyne_score::classics;
use wavelyne_score::hands::plan::plan;
use wavelyne_score::model::{InstrumentId, PartKind};

const SOURCES: &str = include_str!("../src/classics/SOURCES.md");

#[test]
fn every_classic_reads_and_is_sound() {
    let all = classics::all();
    assert!(all.len() >= 20, "at least twenty classics (PRD FR-037)");
    for classic in all {
        let id = &classic.id;
        assert!(classic.year < 1929, "{id}: first published before 1929");
        assert!(
            !classic.credit.is_empty() && !classic.title.is_empty(),
            "{id}: credited and titled"
        );
        assert!(
            SOURCES.contains(&format!("`{id}`")),
            "{id}: its source is in SOURCES.md"
        );
        assert!((1..=32).contains(&classic.bars), "{id}: 1 to 32 bars");
        assert!(
            (40.0..=240.0).contains(&classic.bpm),
            "{id}: a tempo of 40–240"
        );
        let arrangement = classic.arrangement();
        let kinds = classic.part_kinds();
        assert!((1..=4).contains(&kinds.len()), "{id}: one to four parts");
        assert!(kinds.contains(&PartKind::Melody), "{id}: a melody");
        let mut sorted = kinds.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted, kinds, "{id}: the parts in sheet order, each once");
        for part in &arrangement.parts {
            assert!(!part.notes.is_empty(), "{id}: no empty part");
            for (i, note) in part.notes.iter().enumerate() {
                assert!((21..=108).contains(&note.pitch), "{id}: on the keyboard");
                assert!((1..=127).contains(&note.vel), "{id}: a velocity");
                assert!(note.len_ticks > 0, "{id}: a note has length");
                assert!(
                    note.start_tick + note.len_ticks <= arrangement.loop_ticks,
                    "{id}: every note inside the song"
                );
                if i > 0 {
                    let before = &part.notes[i - 1];
                    assert!(
                        (before.start_tick, before.pitch) <= (note.start_tick, note.pitch),
                        "{id}: notes sorted"
                    );
                }
            }
        }
    }
}

#[test]
fn every_id_is_its_own() {
    let all = classics::all();
    for (i, a) in all.iter().enumerate() {
        assert!(
            all[i + 1..].iter().all(|b| b.id != a.id),
            "{}: one classic per id",
            a.id
        );
        assert!(classics::by_id(&a.id).is_some());
    }
    assert!(classics::by_id("no-such-song").is_none());
}

#[test]
fn the_hands_play_every_note_of_every_classic() {
    for classic in classics::all() {
        let started = Instant::now();
        let p = plan(&classic.arrangement(), InstrumentId::default());
        let took = started.elapsed();
        assert!(
            p.unreachable.is_empty(),
            "{}: {} notes the hands cannot play",
            classic.id,
            p.unreachable.len()
        );
        assert!(
            took.as_secs_f32() < 3.0,
            "{}: planned in {took:?}; a load must not keep the stage waiting",
            classic.id
        );
    }
}
