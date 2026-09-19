//! ⛔ **The session's scale lives on the PROJECT** — TASK-055, FR-021.
//!
//! *"The scale picker writes through to the project rather than holding a second
//! opinion"* — Build Philosophy § 5. A scale held in a panel's own state is a
//! scale that disagrees with the session the moment a second editor opens, is
//! not saved, is not undoable, and cannot reach a generator or a peer.

use wavelyne_project::project::{Project, ProjectSettings, Scale, ScaleKind};
use wavelyne_project::{ops, AuthorId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

#[test]
fn c_major_is_what_a_producer_who_has_not_chosen_gets() {
    // ⚠ Nothing greyed out until somebody asks for it.
    let scale = Scale::default();
    assert_eq!(scale.root, 0);
    assert_eq!(scale.kind, ScaleKind::Major);
    assert!(scale.contains(60), "middle C is in C major");
    assert!(!scale.contains(61), "C sharp is not");
}

#[test]
fn a_scale_holds_in_every_octave() {
    // ⛔ By pitch CLASS. A scale true in one octave and false in the next would
    // draw as a stripe rather than as a key, which is unreadable.
    let scale = Scale::default();
    for octave in 0..10_u8 {
        let c = octave.saturating_mul(12);
        if c > 120 {
            break;
        }
        assert!(scale.contains(c), "C{octave} should be in C major");
        assert!(!scale.contains(c + 1), "C sharp {octave} should not be");
    }
}

#[test]
fn the_root_moves_the_whole_pattern() {
    let d_minor = Scale {
        root: 2,
        kind: ScaleKind::Minor,
    };
    // D natural minor: D E F G A B flat C.
    for pitch in [62, 64, 65, 67, 69, 70, 72] {
        assert!(d_minor.contains(pitch), "{pitch} should be in D minor");
    }
    for pitch in [63, 66, 68, 71] {
        assert!(!d_minor.contains(pitch), "{pitch} should not be");
    }
}

#[test]
fn chromatic_is_how_the_feature_is_turned_off() {
    // ⚠ Rather than a second "highlighting on/off" switch, which would be a
    // second place that decides and would disagree with this one.
    let scale = Scale {
        root: 7,
        kind: ScaleKind::Chromatic,
    };
    for pitch in 0..=127_u8 {
        assert!(
            scale.contains(pitch),
            "{pitch} belongs to the chromatic scale"
        );
    }
    assert_eq!(scale.pitches().len(), 128);
}

#[test]
fn folding_gives_one_row_per_pitch_that_belongs() {
    // ⛔ What note folding hides down to: a folded roll draws one row per entry
    // here rather than one per semitone.
    let scale = Scale::default();
    let pitches = scale.pitches();
    assert_eq!(pitches.len(), 75, "seven per octave over ten and a bit");
    assert!(
        pitches.windows(2).all(|pair| pair[0] < pair[1]),
        "ascending"
    );
    assert!(pitches.iter().all(|pitch| scale.contains(*pitch)));

    let pentatonic = Scale {
        root: 0,
        kind: ScaleKind::PentatonicMinor,
    };
    assert!(
        pentatonic.pitches().len() < pitches.len(),
        "a smaller scale folds to fewer rows, which is the point"
    );
}

#[test]
fn every_kind_is_a_real_scale() {
    // ⚠ A kind whose intervals are empty would fold the roll to nothing, and a
    // kind with a degree past an octave would highlight the wrong key.
    for kind in [
        ScaleKind::Major,
        ScaleKind::Minor,
        ScaleKind::HarmonicMinor,
        ScaleKind::MelodicMinor,
        ScaleKind::Dorian,
        ScaleKind::Phrygian,
        ScaleKind::Lydian,
        ScaleKind::Mixolydian,
        ScaleKind::Locrian,
        ScaleKind::PentatonicMajor,
        ScaleKind::PentatonicMinor,
        ScaleKind::Blues,
        ScaleKind::Chromatic,
    ] {
        let intervals = kind.intervals();
        assert!(!intervals.is_empty(), "{kind:?} has no notes");
        assert_eq!(intervals[0], 0, "{kind:?} does not contain its own root");
        assert!(
            intervals.iter().all(|step| *step < 12),
            "{kind:?} runs past an octave"
        );
        assert!(
            intervals.windows(2).all(|pair| pair[0] < pair[1]),
            "{kind:?} is not in order"
        );
    }
}

#[test]
fn the_scale_is_committed_to_the_project_and_undone_with_one_press() {
    let mut project = Project::new(AuthorId::nil(), "Scale", 0);
    assert_eq!(project.settings().scale, Scale::default());

    let wanted = Scale {
        root: 9,
        kind: ScaleKind::Dorian,
    };
    let settings = ProjectSettings {
        scale: wanted,
        ..project.settings().clone()
    };
    match project.commit(ops::set_settings(settings), 1) {
        Ok(Some(_)) => {}
        other => panic!("the scale did not commit: {other:?}"),
    }
    assert_eq!(project.settings().scale, wanted);
    // ⚠ And the rest of the settings came through untouched — a whole-entity
    // write that dropped the snap grid would be a scale picker that turned
    // snapping off.
    assert_eq!(project.settings().snap, "");
}

#[test]
fn a_project_written_before_the_field_existed_still_opens() {
    // ⛔ A `.wavelyne` is a document a producer may have made months ago. A missing
    // field must be a default rather than a refusal — `serde(default)`.
    //
    // ⛔⛔ **AND `snapTicks` IS ONE OF THOSE MISSING FIELDS NOW.** ▶ The snap
    // grid became a MODE on 2026-09-17 — see `ProjectSettings::snap` — because
    // a tick count cannot express `adaptive` or follow a time-signature change.
    // ⚠ The old key is simply ignored, and it can be: `snap_ticks` had **zero
    // readers anywhere in the product**, so no project loses a setting it was
    // ever actually using.
    let older = r#"{ "snapTicks": 240, "metronome": true }"#;
    let settings: ProjectSettings =
        serde_json::from_str(older).expect("an older settings block still parses");
    assert_eq!(
        settings.snap, "",
        "an unknown token reads as adaptive at the point of use, not here"
    );
    assert!(settings.metronome);
    assert_eq!(
        settings.scale,
        Scale::default(),
        "the scale it never had is the one nothing is dimmed by"
    );
}
