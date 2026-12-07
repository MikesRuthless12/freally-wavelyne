//! ⛔⛔ **A LIST'S BOUND COUNTS WHAT THIS OPERATION ADDS, AND EVERY LIST HAS
//! ONE** — CRPA21, RC review of 2026-09-24.
//!
//! ▶ `MAX_BRANCHES` and `MAX_LYRIC_TRACKS` were compared against the list's
//! length **before the operation** — so one operation carrying a thousand
//! additions checked each of them against the same starting length and landed
//! all of them. ⚠ `MAX_PATTERNS` was enforced only by the application's own
//! gesture, which a file's log or a peer never passes through; and the Katas had
//! no bound at all.
//!
//! ⛔ All four are now counted against the list as it stands AFTER the earlier
//! edits of the same operation, in `Project::check` — the one place a file, a
//! peer and a gesture all go through.

use wavelyne_project::id::{KataId, LyricTrackId};
use wavelyne_project::kata::{Kata, KataPoint, KataSync};
use wavelyne_project::lyrics::{LyricTrack, MAX_LYRIC_TRACKS};
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::pattern::{Pattern, MAX_PATTERNS};
use wavelyne_project::project::Project;
use wavelyne_project::rewind::MAX_BRANCHES;
use wavelyne_project::track::Track;
use wavelyne_project::{ops, AuthorId, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn a_project() -> Project {
    Project::new(AuthorId::new(), "Bounds", 0)
}

/// ⛔⛔ **ONE OPERATION CARRYING ONE BRANCH TOO MANY IS REFUSED.**
#[test]
fn one_operation_cannot_carry_the_branch_list_past_its_bound() {
    let mut project = a_project();
    let edits: Vec<Edit> = (0..=MAX_BRANCHES)
        .flat_map(|n| ops::branch(format!("Fork {n}"), 0, 0).1 .1)
        .collect();
    let result = project.commit((OpKind::EditProject, edits), 1);
    assert!(
        result.is_err(),
        "⛔⛔ one operation added {} branches — each was checked against the \
         length BEFORE the operation",
        MAX_BRANCHES + 1
    );
    assert!(project.branches().is_empty(), "and nothing was written");
}

/// ⛔⛔ **AND THE SAME FOR THE LYRIC SHEETS.**
#[test]
fn one_operation_cannot_carry_the_lyric_sheets_past_their_bound() {
    let mut project = a_project();
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    let _ = project.commit(ops::add_track(track), 1);
    let edits: Vec<Edit> = (0..=MAX_LYRIC_TRACKS)
        .flat_map(|n| {
            ops::set_lyrics(LyricTrack {
                id: LyricTrackId::new(),
                linked_track_id: track_id,
                name: format!("Verse {n}"),
                lines: Vec::new(),
            })
            .1
        })
        .collect();
    let result = project.commit((OpKind::EditLyrics, edits), 2);
    assert!(
        result.is_err(),
        "⛔⛔ one operation added {} lyric sheets",
        MAX_LYRIC_TRACKS + 1
    );
    assert!(project.lyrics().is_empty(), "and nothing was written");
}

/// ⛔ **THE PATTERN BOUND IS THE MODEL'S, NOT THE GESTURE'S.**
#[test]
fn the_pattern_list_is_bounded_by_the_model_itself() {
    let mut project = a_project();
    for n in 0..MAX_PATTERNS {
        #[allow(clippy::cast_possible_wrap)]
        let at = n as i64;
        if let Err(error) = project.commit(ops::add_pattern(Pattern::new(format!("P{n}"))), at) {
            panic!("pattern {n} of {MAX_PATTERNS} was refused: {error}");
        }
    }
    let result = project.commit(ops::add_pattern(Pattern::new("One too many")), 10_000);
    assert!(
        result.is_err(),
        "⛔ pattern {} was accepted — only the app's own gesture enforced the \
         bound, and a file's log or a peer never passes through it",
        MAX_PATTERNS + 1
    );
    assert_eq!(project.patterns().len(), MAX_PATTERNS);
}

/// ⛔ **THE KATAS HAVE A BOUND AT ALL.** ▶ 1 024, the same as a lane's stamps.
#[test]
fn the_kata_list_is_bounded() {
    let mut project = a_project();
    let shape = |n: usize| Kata {
        id: KataId::new(),
        name: format!("Shape {n}"),
        points: vec![KataPoint {
            t: 0.0,
            v: 0.5,
            curve: 0.0,
        }],
        length_beats: 4.0,
        sync: KataSync::Beats,
    };
    let edits: Vec<Edit> = (0..=1_024)
        .flat_map(|n| ops::set_kata(shape(n)).1)
        .collect();
    assert!(
        project.commit((OpKind::EditTrack, edits), 1).is_err(),
        "⛔⛔ 1 025 Katas were accepted — the list had no bound at all"
    );
    assert!(project.katas().is_empty());
}
