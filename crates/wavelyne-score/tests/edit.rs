//! The part editor's edits (roadmap TASK-320; owner instructions 63, 68):
//! each edit, its bounds and its undo.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the edits are made on a song built by hand
//! (`common::song`'s stage) rather than on a generated trap loop, the same rules
//! held. Two tests left with the generator, whose records they followed: the edits
//! kept through another part's re-roll and the voicing
//! (`edits_stay_through_the_voicing_and_another_parts_reroll_and_go_with_their_own`),
//! and through the bar switch and a lock
//! (`edits_follow_the_bar_switch_and_a_locked_part_keeps_them`) — `reroll_part`,
//! `set_bars`, `keep_locked` and `shown` were generation's, and did not come.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::edit::{apply, Edit, Edits, NewNote, MAX_NOTES, MAX_UNDO, MIN_LEN};
use wavelyne_score::model::{Arrangement, Part, PartKind, PlayedNote, PIANO_HIGH, PIANO_LOW};

/// A song on stage, as the part editor edits it: the song built by hand, with an empty
/// counter-melody row (an edit can land on any row the stage has).
fn song() -> Arrangement {
    let mut a = common::song().stage(None).expect("the song has bars");
    a.parts.push(Part::new(PartKind::Counter, Vec::new()));
    a
}

fn notes(a: &Arrangement, kind: PartKind) -> &[PlayedNote] {
    &a.parts.iter().find(|p| p.kind == kind).unwrap().notes
}

fn ids(a: &Arrangement, kind: PartKind) -> Vec<u32> {
    notes(a, kind).iter().map(|n| n.id).collect()
}

fn note(start_tick: u32, len_ticks: u32, pitch: u8) -> NewNote {
    NewNote {
        start_tick,
        len_ticks,
        pitch,
        vel: 100,
    }
}

#[test]
fn added_notes_take_the_next_ids_in_order_and_end_with_the_song() {
    let mut a = song();
    // Every note has an id, the drums' hits after the parts' (a loop has drums since Phase 4E).
    let last = a
        .parts
        .iter()
        .flat_map(|p| &p.notes)
        .chain(a.drums.iter().flat_map(|d| &d.notes))
        .map(|n| n.id)
        .max()
        .unwrap();
    let end = a.loop_ticks;
    let added = apply(
        &mut a,
        PartKind::Melody,
        &Edit::Add {
            notes: vec![note(end - 100, 960, 72), note(0, 240, 60)],
        },
    )
    .unwrap();
    assert_eq!(added, [last + 1, last + 2]);
    let melody = notes(&a, PartKind::Melody);
    let late = melody.iter().find(|n| n.id == last + 1).unwrap();
    assert_eq!(
        (late.start_tick, late.len_ticks),
        (end - 100, 100),
        "cut at the song's end"
    );
    assert!(
        melody
            .windows(2)
            .all(|w| (w[0].start_tick, w[0].pitch) <= (w[1].start_tick, w[1].pitch)),
        "kept in order"
    );
}

#[test]
fn an_added_note_outside_the_song_or_the_keyboard_is_refused() {
    let mut a = song();
    let before = a.clone();
    let end = a.loop_ticks;
    for bad in [
        note(end, 240, 60),
        note(0, 0, 60),
        note(0, 240, PIANO_LOW - 1),
        note(0, 240, PIANO_HIGH + 1),
        NewNote {
            vel: 0,
            ..note(0, 240, 60)
        },
    ] {
        assert!(
            apply(&mut a, PartKind::Melody, &Edit::Add { notes: vec![bad] }).is_err(),
            "{bad:?}"
        );
    }
    assert!(apply(&mut a, PartKind::Melody, &Edit::Add { notes: vec![] }).is_err());
    let flood = vec![note(0, 240, 60); MAX_NOTES];
    assert!(apply(&mut a, PartKind::Melody, &Edit::Add { notes: flood }).is_err());
    assert_eq!(a, before, "a refused edit changes nothing");
}

#[test]
fn removed_notes_go_and_a_note_of_another_part_is_refused() {
    let mut a = song();
    let melody = ids(&a, PartKind::Melody);
    let bass = ids(&a, PartKind::Bass);
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Remove {
            ids: melody[..2].to_vec(),
        },
    )
    .unwrap();
    assert_eq!(ids(&a, PartKind::Melody), melody[2..]);
    assert!(apply(
        &mut a,
        PartKind::Melody,
        &Edit::Remove { ids: vec![bass[0]] }
    )
    .is_err());
    assert!(apply(&mut a, PartKind::Melody, &Edit::Remove { ids: vec![] }).is_err());
}

#[test]
fn moved_notes_go_together_and_stop_at_the_songs_and_keyboards_edges() {
    let mut a = song();
    let melody = notes(&a, PartKind::Melody).to_vec();
    let picked: Vec<u32> = melody[..3].iter().map(|n| n.id).collect();
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Move {
            ids: picked.clone(),
            ticks: 240,
            keys: 2,
        },
    )
    .unwrap();
    for was in &melody[..3] {
        let now = notes(&a, PartKind::Melody)
            .iter()
            .find(|n| n.id == was.id)
            .unwrap();
        assert_eq!(now.start_tick, was.start_tick + 240);
        assert_eq!(now.pitch, was.pitch + 2);
        assert_eq!(now.len_ticks, was.len_ticks);
    }
    // Far past every edge: the group stops whole, its shape kept.
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Move {
            ids: picked.clone(),
            ticks: -1_000_000_i32,
            keys: 500,
        },
    )
    .unwrap();
    let moved: Vec<&PlayedNote> = notes(&a, PartKind::Melody)
        .iter()
        .filter(|n| picked.contains(&n.id))
        .collect();
    assert_eq!(moved.iter().map(|n| n.start_tick).min(), Some(0));
    assert_eq!(moved.iter().map(|n| n.pitch).max(), Some(PIANO_HIGH));
    let spread = |ns: &[&PlayedNote]| {
        ns.iter().map(|n| n.pitch).max().unwrap() - ns.iter().map(|n| n.pitch).min().unwrap()
    };
    let was: Vec<&PlayedNote> = melody[..3].iter().collect();
    assert_eq!(spread(&moved), spread(&was), "the chord's shape is kept");
    let end = a.loop_ticks;
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Move {
            ids: picked.clone(),
            ticks: 1_000_000,
            keys: -500,
        },
    )
    .unwrap();
    let moved = notes(&a, PartKind::Melody)
        .iter()
        .filter(|n| picked.contains(&n.id));
    assert_eq!(
        moved.clone().map(|n| n.start_tick + n.len_ticks).max(),
        Some(end)
    );
    assert_eq!(moved.map(|n| n.pitch).min(), Some(PIANO_LOW));
}

#[test]
fn a_resized_note_stays_inside_the_song_and_above_a_sixty_fourth() {
    let mut a = song();
    let end = a.loop_ticks;
    let added = apply(
        &mut a,
        PartKind::Melody,
        &Edit::Add {
            notes: vec![note(0, 480, 60), note(end - 960, 480, 62)],
        },
    )
    .unwrap();
    let find = |a: &Arrangement, id| {
        notes(a, PartKind::Melody)
            .iter()
            .find(|n| n.id == id)
            .unwrap()
            .len_ticks
    };
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Resize {
            ids: added.clone(),
            ticks: 240,
        },
    )
    .unwrap();
    assert_eq!(find(&a, added[0]), 720);
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Resize {
            ids: added.clone(),
            ticks: 1_000_000,
        },
    )
    .unwrap();
    assert_eq!(find(&a, added[1]), 960, "to the song's end and no further");
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Resize {
            ids: added.clone(),
            ticks: -1_000_000_i32,
        },
    )
    .unwrap();
    assert_eq!(find(&a, added[0]), MIN_LEN);
    let short = apply(
        &mut a,
        PartKind::Melody,
        &Edit::Add {
            notes: vec![note(960, 30, 64)],
        },
    )
    .unwrap();
    apply(
        &mut a,
        PartKind::Melody,
        &Edit::Resize {
            ids: short.clone(),
            ticks: -20,
        },
    )
    .unwrap();
    assert_eq!(find(&a, short[0]), 30, "a shorter note is not made shorter");
}

#[test]
fn every_edit_is_taken_back_and_done_again_exactly() {
    let mut a = song();
    let original = a.clone();
    let mut edits = Edits::default();
    let melody = ids(&a, PartKind::Melody);
    let chords = ids(&a, PartKind::Chords);
    let steps = [
        (
            PartKind::Melody,
            Edit::Add {
                notes: vec![note(480, 240, 70)],
            },
        ),
        (
            PartKind::Melody,
            Edit::Remove {
                ids: vec![melody[0]],
            },
        ),
        (
            PartKind::Chords,
            Edit::Move {
                ids: chords[..3].to_vec(),
                ticks: 120,
                keys: -1,
            },
        ),
        (
            PartKind::Melody,
            Edit::Resize {
                ids: vec![melody[1]],
                ticks: 240,
            },
        ),
    ];
    let mut states = vec![a.clone()];
    for (part, edit) in &steps {
        edits.apply(&mut a, *part, edit).unwrap();
        states.push(a.clone());
    }
    assert_eq!(edits.can(), (true, false));
    for (i, (part, _)) in steps.iter().enumerate().rev() {
        assert_eq!(edits.undo(&mut a), Some(*part));
        assert_eq!(a, states[i], "undo to step {i}");
    }
    assert_eq!(a, original);
    assert_eq!(edits.undo(&mut a), None, "nothing before the first");
    for (i, (part, _)) in steps.iter().enumerate() {
        assert_eq!(edits.redo(&mut a), Some(*part));
        assert_eq!(a, states[i + 1], "redo to step {}", i + 1);
    }
    assert_eq!(edits.redo(&mut a), None);
}

#[test]
fn a_step_that_changes_nothing_is_not_kept_and_a_new_one_forgets_the_undone() {
    let mut a = song();
    let mut edits = Edits::default();
    let first = ids(&a, PartKind::Melody)[0];
    let at_start = notes(&a, PartKind::Melody)
        .iter()
        .filter(|n| n.start_tick == 0)
        .count();
    if at_start > 0 {
        let zero = notes(&a, PartKind::Melody)[0].id;
        edits
            .apply(
                &mut a,
                PartKind::Melody,
                &Edit::Move {
                    ids: vec![zero],
                    ticks: -240,
                    keys: 0,
                },
            )
            .unwrap();
        assert_eq!(
            edits.can(),
            (false, false),
            "a move against the start moves nothing"
        );
    }
    edits
        .apply(&mut a, PartKind::Melody, &Edit::Remove { ids: vec![first] })
        .unwrap();
    edits.undo(&mut a);
    assert_eq!(edits.can(), (false, true));
    edits
        .apply(
            &mut a,
            PartKind::Melody,
            &Edit::Add {
                notes: vec![note(0, 240, 60)],
            },
        )
        .unwrap();
    assert_eq!(
        edits.can(),
        (true, false),
        "a new step forgets what was undone"
    );
}

#[test]
fn the_undo_steps_are_bounded_and_a_gone_part_forgets_them() {
    let mut a = song();
    let mut edits = Edits::default();
    for i in 0..MAX_UNDO + 20 {
        let at = u32::try_from(i % 16).unwrap() * 240;
        edits
            .apply(
                &mut a,
                PartKind::Melody,
                &Edit::Add {
                    notes: vec![note(at, 120, 60)],
                },
            )
            .unwrap();
    }
    let mut undone = 0;
    while edits.undo(&mut a).is_some() {
        undone += 1;
    }
    assert_eq!(undone, MAX_UNDO);
    edits
        .apply(
            &mut a,
            PartKind::Counter,
            &Edit::Add {
                notes: vec![note(0, 120, 60)],
            },
        )
        .unwrap();
    a.parts.retain(|p| p.kind != PartKind::Counter);
    assert_eq!(edits.undo(&mut a), None);
    assert_eq!(edits.can(), (false, false));
}

/// The code review of 2026-10-15: a note that rings past the song's end (one
/// a project could hold) is resized and moved within the song, never a panic.
#[test]
fn a_note_past_the_songs_end_is_edited_without_a_panic() {
    let mut a = song();
    let end = a.loop_ticks;
    let part = a
        .parts
        .iter_mut()
        .find(|p| p.kind == PartKind::Melody)
        .unwrap();
    part.notes[0].start_tick = end - 30;
    part.notes[0].len_ticks = 500;
    let id = part.notes[0].id;
    for edit in [
        Edit::Resize {
            ids: vec![id],
            ticks: -10,
        },
        Edit::Resize {
            ids: vec![id],
            ticks: 10,
        },
        Edit::Move {
            ids: vec![id],
            ticks: 240,
            keys: 0,
        },
    ] {
        apply(&mut a, PartKind::Melody, &edit).unwrap();
    }
    let n = notes(&a, PartKind::Melody)
        .iter()
        .find(|n| n.id == id)
        .unwrap();
    assert!(n.start_tick < end);
}
