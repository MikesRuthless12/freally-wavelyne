//! ⛔⛔ **A SCENE'S FOLLOW ACTION IS SAVED WITH IT, AND A SCENE FROM BEFORE
//! FOLLOWS NOTHING** — TASK-437S's second round (the clip launcher's follow
//! actions, `wavelyne_app::launch`): what a scene does after its bars is
//! project state, written through `ProjectField::Scenes` (one undo step an
//! edit), held to 1–64 bars, and an older file opens with every scene playing
//! on.

use wavelyne_project::id::AuthorId;
use wavelyne_project::op::{Edit, OpKind, ProjectField, Target, Value};
use wavelyne_project::project::{FollowAction, Scene, MAX_FOLLOW_BARS, MIN_FOLLOW_BARS};
use wavelyne_project::{file, Project};

// ⚠ Linked, deliberately unnamed here — see `every_mutation_is_an_op.rs`.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// The scenes, written whole as the launcher writes them.
fn scenes_edit(project: &Project, scenes: Vec<Scene>) -> (OpKind, Vec<Edit>) {
    (
        OpKind::EditScenes,
        vec![Edit::new(
            Target::ProjectField {
                field: ProjectField::Scenes,
            },
            Value::Scenes(project.scenes().to_vec()),
            Value::Scenes(scenes),
        )],
    )
}

fn a_scene(follow: FollowAction, bars: u32) -> Scene {
    Scene {
        name: "Drop".to_owned(),
        slots: Vec::new(),
        follow,
        follow_bars: bars,
    }
}

/// The project as JSON, the manifest a save writes.
fn manifest_of(project: &Project) -> serde_json::Value {
    serde_json::to_value(project).unwrap_or_else(|error| panic!("{error}"))
}

/// ⛔⛔ **A SCENE SAVED BEFORE FOLLOW ACTIONS FOLLOWS NOTHING**, after one
/// bar; and a follow saved now opens as it was saved.
#[test]
fn a_scene_from_before_follow_actions_follows_nothing() {
    let mut project = Project::new(AuthorId::nil(), "Set", 0);
    let edit = scenes_edit(&project, vec![a_scene(FollowAction::Next, 4)]);
    assert!(matches!(project.commit(edit, 1), Ok(Some(_))));

    // A manifest exactly as yesterday's build wrote it: no follow at all.
    let mut manifest = manifest_of(&project);
    let Some(serde_json::Value::Object(scene)) = manifest.pointer_mut("/scenes/0") else {
        panic!("no scene in the manifest");
    };
    assert_eq!(scene.remove("follow"), Some(serde_json::json!("next")));
    assert_eq!(scene.remove("followBars"), Some(serde_json::json!(4)));
    let read: Project = serde_json::from_value(manifest).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        read.scenes()[0].follow,
        FollowAction::None,
        "⛔ an old scene follows on"
    );
    assert_eq!(read.scenes()[0].follow_bars, MIN_FOLLOW_BARS);
    assert_eq!(read.validate(), Ok(()));

    // ⚠ Saved and reopened, the follow is where it was.
    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let opened = file::from_bytes(&bytes).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(opened.project.scenes(), project.scenes());
    assert_eq!(opened.project.scenes()[0].follow, FollowAction::Next);
}

/// ⛔ **A follow outside 1–64 bars is refused as an edit, and held inside them
/// in an opened file** — with a line saying so.
#[test]
fn a_follow_outside_its_bars_is_refused_and_an_opened_one_is_held_inside() {
    let mut project = Project::new(AuthorId::nil(), "Set", 0);
    for bars in [0, MAX_FOLLOW_BARS + 1] {
        let edit = scenes_edit(&project, vec![a_scene(FollowAction::Stop, bars)]);
        assert!(
            project.commit(edit, 1).is_err(),
            "⛔ a follow after {bars} bars was taken"
        );
    }
    for bars in [MIN_FOLLOW_BARS, MAX_FOLLOW_BARS] {
        let edit = scenes_edit(&project, vec![a_scene(FollowAction::Any, bars)]);
        assert!(
            matches!(project.commit(edit, 2), Ok(Some(_))),
            "{bars} bars refused"
        );
    }

    let mut manifest = manifest_of(&project);
    let Some(bars) = manifest.pointer_mut("/scenes/0/followBars") else {
        panic!("no follow bars in the manifest");
    };
    *bars = serde_json::json!(200);
    let read: Project = serde_json::from_value(manifest).unwrap_or_else(|error| panic!("{error}"));
    assert!(read.validate().is_err(), "⛔ 200 bars passed the check");
    let (held, said) = read.repaired().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(held.scenes()[0].follow_bars, MAX_FOLLOW_BARS);
    assert!(
        said.iter().any(|line| line.contains("follow action")),
        "⛔ the change was not said: {said:?}"
    );
}
