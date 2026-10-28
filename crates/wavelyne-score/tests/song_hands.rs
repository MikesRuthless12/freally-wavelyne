//! The hands across the whole song (PRD FR-117; roadmap TASK-285): the hand plan runs once over
//! a song's whole flattened stage, so where each hand sits carries across section boundaries —
//! and over ten songs in Playable voicing no moment is unplayable and every note has a finger.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** Handscore's ten songs were generated from ten genres,
//! and its last section re-rolled. No generator came into Wavelyne, so the ten are built by
//! hand from ten classics (`common::song_of`), and the last section's row is filled by hand
//! with another clip of the song's own (`song::fill::place`) — as a re-roll did, new notes on
//! the rows the section has — so the same promise: the hands before its lead-in bar play as
//! they did.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::arrange::first_unplayable_tick;
use wavelyne_score::hands;
use wavelyne_score::model::{Hand, HandPlan, InstrumentId, PianoModel, Voicing};
use wavelyne_score::song::fill::place;

/// ⛔ PRD FR-117's acceptance: no unplayable slice over ten songs in Playable voicing.
#[test]
fn no_moment_of_ten_songs_is_unplayable() {
    let mut failures = Vec::new();
    let mut changed = Vec::new();
    for id in common::SONG_CLASSICS {
        let doc = common::song_of(id);
        assert_eq!(doc.voicing, Voicing::Playable, "{id}");
        let a = doc.stage(None).unwrap_or_else(|| panic!("{id}: no bars"));
        if let Some(tick) = first_unplayable_tick(&a.parts) {
            failures.push(format!("{id}: unplayable at tick {tick}"));
            continue;
        }
        let plan = hands::plan(&a, InstrumentId::Piano(PianoModel::Grand));
        if !plan.unreachable.is_empty() {
            failures.push(format!("{id}: no finger for {:?}", plan.unreachable));
        }
        // One plan over the whole song: each hand's places run on past the first section's end.
        let first = u32::from(doc.song.sections[0].bars) * doc.song.ticks_per_bar();
        for hand in [Hand::Left, Hand::Right] {
            let later = plan
                .anchors
                .iter()
                .any(|anchor| anchor.hand == hand && anchor.tick >= first);
            assert!(
                later,
                "{id}: the {hand:?} hand never moves past the first section"
            );
        }
        // The last section's row filled again by hand — the outro's chords become the verse's:
        // the hands before it play as they did, but for the bar leading into it, fingered for
        // what now follows (the plan looks ahead, as a pianist does).
        let last = doc.song.sections.len() - 1;
        let verse = doc.song.patterns["verse-chords"].clone();
        let edited = place(&doc, last, vec![(verse.part, verse)], "refill")
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        let again = hands::plan(
            &edited.stage(None).unwrap(),
            InstrumentId::Piano(PianoModel::Grand),
        );
        let bar = doc.song.ticks_per_bar();
        let settled = (doc.song.sections[last].start_bar * bar).saturating_sub(bar);
        let before = |p: &HandPlan| -> Vec<_> {
            p.events
                .iter()
                .filter(|e| e.start_tick + e.len_ticks <= settled)
                .map(|e| (e.start_tick, e.pitch, e.part, e.hand, e.finger))
                .collect()
        };
        if before(&plan) != before(&again) {
            changed.push(id);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        changed.is_empty(),
        "an edit to the last section changed the hands before its lead-in bar: {changed:?}"
    );
}
