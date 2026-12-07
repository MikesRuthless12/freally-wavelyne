//! ⛔⛔ **AN OPERATION THIS MACHINE REFUSES DECIDES NOTHING HERE** — S1,
//! review of 2026-09-25 (items 1 and 8).
//!
//! ▶ `Sync::admit` recorded every target of an operation as *written at this
//! stamp* BEFORE the project had been asked whether it could take it. ⚠ So a
//! hostile operation — one good edit, one that cannot apply, and a stamp far
//! ahead — was refused by `Project::apply` and STILL won last-writer-wins on
//! every target it named: every honest edit to that target afterwards, stamped
//! below it, was dropped as *superseded*, on this machine only, for good. It
//! cost the sender no strike. ⚠ And every target it named stayed in the table,
//! so a peer could fill it with a million entries at no cost at all.

use wavelyne_project::id::{AuthorId, ClipId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{ClipField, Edit, OpKind, Operation, Target, TrackField, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::sync::{Permissions, Sync, SyncError, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::Track;
use wavelyne_project::{ops, TrackId, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// ⚠ A peer's bytes through the one door, as `Session::admit` does it.
fn admit(
    project: &mut Project,
    sync: &mut Sync,
    me: AuthorId,
    operation: &Operation,
) -> Result<Option<Operation>, String> {
    let raw = serde_json::to_string(operation).map_err(|error| error.to_string())?;
    let grants = Grants::default();
    let battle = Battle::default();
    let clock = project.log().lamport();
    let verdict = sync
        .admit(
            &raw,
            &PeerId::new(&operation.author.to_string()),
            me,
            clock,
            Permissions {
                grants: &grants,
                tracks: &*project,
                battle: &battle,
                clips: &*project,
            },
        )
        .map_err(|error: SyncError| format!("refused: {error}"))?;
    project.observe(verdict.operation().lamport);
    match verdict {
        Verdict::Apply(operation) => project
            .accept(&operation)
            .map(Some)
            .map_err(|error| format!("would not apply: {error}")),
        Verdict::Superseded(_) => Ok(None),
    }
}

fn a_project() -> (Project, AuthorId, TrackId) {
    let me = AuthorId::new();
    let mut project = Project::new(me, "Room", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the base did not build: {other:?}"),
    }
    (project, me, id)
}

fn renaming(track: TrackId, to: &str) -> Edit {
    Edit::new(
        Target::TrackField {
            id: track,
            field: TrackField::Name,
        },
        Value::Absent,
        Value::Text(to.to_owned()),
    )
}

/// ⛔⛔ **A REFUSED OPERATION DOES NOT WIN LAST-WRITER-WINS.**
#[test]
fn a_refused_operation_does_not_supersede_a_later_honest_edit() {
    let (mut project, me, track) = a_project();
    let mut sync = Sync::new();
    for operation in project.log().operations() {
        sync.wrote(operation);
    }

    let base = project.log().lamport();
    // ⛔ The hostile one: a rename of the track, beside a mute of a clip that
    // does not exist, stamped far ahead.
    let hostile = Operation::new(
        AuthorId::new(),
        base + 100,
        OpKind::EditTrack,
        vec![
            renaming(track, "Owned"),
            Edit::new(
                Target::ClipField {
                    id: ClipId::new(),
                    field: ClipField::Muted,
                },
                Value::Absent,
                Value::Bool(true),
            ),
        ],
        1,
    );
    let said = admit(&mut project, &mut sync, me, &hostile);
    assert!(
        said.is_err(),
        "the fixture's operation must not apply: {said:?}"
    );

    // ⚠ An honest peer's rename, stamped below it — it was built before.
    let honest = Operation::new(
        AuthorId::new(),
        base + 50,
        OpKind::EditTrack,
        vec![renaming(track, "Kai's vocal")],
        2,
    );
    let said = admit(&mut project, &mut sync, me, &honest);
    assert!(
        matches!(said, Ok(Some(_))),
        "⛔⛔ an operation this machine REFUSED still decided the track's name: {said:?}"
    );
    assert_eq!(
        project.track(track).map(|held| held.name.clone()),
        Some("Kai's vocal".to_owned())
    );
}
