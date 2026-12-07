//! ⛔⛔ **A TIME MARKER CARRIES WHAT THE TRANSPORT DOES AT IT** — TASK-437S.
//!
//! ▶ A marker was a label: a tick, a name and a colour. It now also says what
//! the playhead does when it gets there — start the song there, loop back to
//! it, skip on from it, or stop on it. The transport's half is
//! `wavelyne_audio::transport::MarkerMap`; this is the project's: the field is
//! saved, opened, committed and refused like every other.

use wavelyne_project::project::{Marker, MarkerAction, Project};
use wavelyne_project::{ops, AuthorId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn marker(tick: u64, action: MarkerAction) -> Marker {
    Marker {
        tick,
        name: "Drop".to_owned(),
        color: 0,
        action,
    }
}

/// ⛔ **A `.wavelyne` written before actions existed opens, every marker a
/// label.** A missing field must be a default rather than a refusal.
#[test]
fn a_marker_written_before_actions_opens_as_a_label() {
    let older = r#"{ "tick": 3840, "name": "Verse", "color": 16711680 }"#;
    let read: Marker = serde_json::from_str(older).expect("an older marker still parses");
    assert_eq!(read.action, MarkerAction::None);
    assert_eq!(read.tick, 3840);
}

/// ⚠ **A label is written exactly as it always was**, so a project whose
/// markers have no action saves the same bytes; an action is written by its
/// own word.
#[test]
fn a_label_is_written_as_before_and_an_action_by_its_word() {
    let label = serde_json::to_value(marker(960, MarkerAction::None)).expect("writes");
    assert!(
        label.get("action").is_none(),
        "⛔ a label grew a field it never had: {label}"
    );

    for (action, word) in [
        (MarkerAction::Start, "start"),
        (MarkerAction::Loop, "loop"),
        (MarkerAction::Skip, "skip"),
        (MarkerAction::Pause, "pause"),
    ] {
        let written = serde_json::to_value(marker(960, action)).expect("writes");
        assert_eq!(written["action"], word, "{action:?}");
        let back: Marker = serde_json::from_value(written).expect("reads back");
        assert_eq!(back.action, action, "{action:?} did not survive the file");
    }
}

/// ⛔ **An action this build does not know is refused, not guessed** — a
/// `.wavelyne` is untrusted input, and a marker that silently became a label
/// would be a song that stops looping with nothing to say why.
#[test]
fn an_unknown_action_is_refused_rather_than_read_as_a_label() {
    let hostile = r#"{ "tick": 0, "name": "x", "color": 0, "action": "teleport" }"#;
    assert!(serde_json::from_str::<Marker>(hostile).is_err());
}

/// ⛔ **The action travels with the markers' one operation** — set, kept, and
/// handed back by the project like the tick and the name.
#[test]
fn an_action_is_committed_with_the_markers() {
    let mut project = Project::new(AuthorId::nil(), "Markers", 0);
    let markers = vec![
        marker(0, MarkerAction::Start),
        marker(3840, MarkerAction::Loop),
        marker(7680, MarkerAction::Skip),
        marker(11_520, MarkerAction::Pause),
    ];
    match project.commit(ops::set_markers(markers.clone()), 1) {
        Ok(Some(_)) => {}
        other => panic!("the markers did not commit: {other:?}"),
    }
    assert_eq!(project.markers(), markers.as_slice());
}
