//! ⛔⛔ **THE CLASSICS AND THE PASSAGES** — TASK-408 (Handscore's 62
//! public-domain songs, PRD FR-037 there, and its built-in passages).
//!
//! Opened **as lesson material or as a project** (the roadmap's words):
//!
//! - **while a lesson is open**, into the lesson's scratch project — a track a
//!   part on the stock grand, its tempo and metre — and the stage follows its
//!   melody;
//! - **otherwise, into the producer's own project**, landed after its last bar
//!   through the drop's own door, ⛔ **one undoable `Operation`**: nothing the
//!   producer had is replaced.
//!
//! ⛔ **Only the chords may be dragged out** (`@classics.locked`): every answer
//! carries Handscore's own melody check (`wavelyne_score::matching::check`),
//! whose `locked` names each part that may not leave the app — a classic's
//! melody, counter and bass — so the page offers the drag of the chords alone.
//! ⛔ **Re-Dream is left out** (owner, 2026-11-04): no generator in Wavelyne,
//! no command for it.

use std::sync::OnceLock;

use wavelyne_score::classics;
use wavelyne_score::fixtures;
use wavelyne_score::hands::plan::card_notes;
use wavelyne_score::matching;
use wavelyne_score::model::{Arrangement, PartKind};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{none, parse, scratch, Lesson};
use crate::score::wire::BridgeError;

/// Every classic with its credit and its card's notes — the same for the life
/// of the binary, so made once.
fn list() -> &'static Value {
    static LIST: OnceLock<Value> = OnceLock::new();
    LIST.get_or_init(|| {
        Value::Array(
            classics::all()
                .iter()
                .map(|c| {
                    let arrangement = c.arrangement();
                    json!({
                        "id": c.id,
                        "title": c.title,
                        "credit": c.credit,
                        "year": c.year,
                        "parts": c.part_kinds(),
                        "bars": c.bars,
                        "bpm": c.bpm,
                        "loopTicks": arrangement.loop_ticks,
                        "notes": card_notes(&arrangement),
                        "current": false,
                    })
                })
                .collect(),
        )
    })
}

/// **`classics_list`**: every classic, its card's notes.
pub(in crate::score) fn classics_list(
    _lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("classics_list", args)?;
    Ok(list().clone())
}

/// **`fixtures_list`**: the passages.
pub(in crate::score) fn fixtures_list(
    _lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    none("fixtures_list", args)?;
    Ok(Value::Array(
        fixtures::ALL
            .iter()
            .map(|f| {
                let arrangement = f.arrangement();
                json!({
                    "id": f.id,
                    "name": f.name,
                    "loopTicks": arrangement.loop_ticks,
                    "notes": card_notes(&arrangement),
                    "current": false,
                })
            })
            .collect(),
    ))
}

/// What `classic_load` and `fixture_load` take.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SongId {
    id: String,
}

/// **`classic_load`**: a classic opened as lesson material, or as a project.
pub(in crate::score) fn classic_load(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: SongId = parse("classic_load", args)?;
    let classic = classics::by_id(&asked.id).ok_or_else(|| BridgeError::new(UNKNOWN_CLASSIC))?;
    open_song(
        lesson,
        "classic_load",
        &classic.arrangement(),
        &classic.title,
    )
}

/// **`fixture_load`**: a passage opened as lesson material, or as a project.
pub(in crate::score) fn fixture_load(
    lesson: &mut Lesson<'_>,
    args: Option<&Value>,
) -> Result<Value, BridgeError> {
    let asked: SongId = parse("fixture_load", args)?;
    let fixture = fixtures::by_id(&asked.id).ok_or_else(|| BridgeError::new(UNKNOWN_FIXTURE))?;
    open_song(lesson, "fixture_load", &fixture.arrangement(), fixture.name)
}

/// Handscore's own refusals, which its catalogs say.
const UNKNOWN_CLASSIC: &str = "bridge.unknownClassic";
const UNKNOWN_FIXTURE: &str = "bridge.unknownFixture";

/// ⛔ **A song of parts opened** — see the module note: into the lesson's
/// scratch while one is open, else into the producer's own project after its
/// last bar, as one `Operation`. The answer is the tracks it made, the stage's
/// reading of the melody, and the melody check (`match`: what may leave).
fn open_song(
    lesson: &mut Lesson<'_>,
    command: &str,
    arrangement: &Arrangement,
    title: &str,
) -> Result<Value, BridgeError> {
    let refused = || BridgeError::bad_args(command);
    let bytes = wavelyne_score::smf::song_to_smf(arrangement, title, scratch::part_name);
    let report = matching::check(arrangement);
    let in_lesson = lesson.desk.open.is_some();
    let before: Vec<_> = lesson
        .session
        .project()
        .tracks()
        .into_iter()
        .map(|track| track.id)
        .collect();
    if in_lesson {
        let gesture = scratch::song(lesson.session.project(), &bytes, title).ok_or_else(refused)?;
        let gesture = kept_in(lesson.session.project(), gesture, &report, title);
        lesson.commit(command, gesture)?;
        let open = lesson.open(command)?;
        open.song_on = false;
        open.looped = None;
        open.run = None;
        open.staged = None;
    } else {
        let gesture = as_project(lesson.session.project(), &bytes, title).ok_or_else(refused)?;
        let gesture = kept_in(lesson.session.project(), gesture, &report, title);
        lesson.commit_here(command, gesture)?;
    }
    let made: Vec<_> = lesson
        .session
        .project()
        .tracks()
        .into_iter()
        .filter(|track| !before.contains(&track.id))
        .map(|track| (track.id, track.name.clone()))
        .collect();
    let melody = scratch::part_name(PartKind::Melody);
    let staged = made
        .iter()
        .find(|(_, name)| *name == melody)
        .or_else(|| made.first())
        .map(|&(track, _)| scratch::Staged {
            track,
            start: 0,
            stand: None,
        });
    let mut loaded = staged.map_or(Value::Null, |staged| lesson.told(staged));
    if !loaded.is_null() {
        loaded["match"] = json!(report);
    }
    if in_lesson {
        if let (Some(staged), Ok(open)) = (staged, lesson.open(command)) {
            open.staged = Some(staged);
        }
    }
    Ok(json!({
        "loaded": loaded,
        "match": report,
        "tracks": made.iter().map(|(id, name)| json!({ "id": id.to_string(), "name": name })).collect::<Vec<_>>(),
        "asLesson": in_lesson,
    }))
}

/// ⛔⛔ **THE PARTS THAT MAY NOT LEAVE, MARKED ON THE TRACKS THEY LAND AND ON
/// THEIR NOTES** — FR-118 (`@classics.locked`): each track the gesture adds
/// for a part the melody check locks carries the classic's title
/// (`wavelyne_project::Track::classic`), so every door that drags a track
/// out of Wavelyne (`crate::dragout`) refuses it — the chords, unlocked, go
/// unmarked. ⚠ In the same `Operation`: saved, undone and redone with it.
///
/// ⛔⛔ **And the patterns those tracks play** (`MidiSource::classic`) — the
/// 425.2 review (AR12): the lock follows the material. ▶ With the tracks alone
/// marked, the classic's clip moved to a track of the producer's own carried
/// the melody out through that track. ⚠ Only a pattern this gesture adds:
/// nothing the producer had is marked.
fn kept_in(
    project: &wavelyne_project::Project,
    (kind, mut edits): wavelyne_project::ops::Gesture,
    report: &matching::MatchReport,
    title: &str,
) -> wavelyne_project::ops::Gesture {
    use wavelyne_project::Value;

    let locked: Vec<String> = report
        .locked
        .iter()
        .map(|&part| scratch::part_name(part))
        .collect();
    let mut marked = Vec::new();
    for edit in &mut edits {
        if let Value::Track(track) = &mut edit.after {
            let added = project.track(track.id).is_none();
            if added && locked.contains(&track.name.to_lowercase()) {
                track.classic = Some(title.to_owned());
                marked.push(track.id);
            }
        }
    }
    // The patterns the marked tracks' clips play.
    let material: Vec<_> = edits
        .iter()
        .filter_map(|edit| match &edit.after {
            Value::Clip(clip) if marked.contains(&clip.track_id) => clip.content.midi_source(),
            _ => None,
        })
        .collect();
    for edit in &mut edits {
        if let Value::MidiSource(source) = &mut edit.after {
            let added = project.midi_source(source.id).is_none();
            if added && material.contains(&source.id) {
                source.classic = Some(title.to_owned());
            }
        }
    }
    (kind, edits)
}

/// ⛔ **The song landed in the producer's own project after its last bar** —
/// the drop's own door, one gesture; nothing the project had is replaced.
fn as_project(
    project: &wavelyne_project::Project,
    bytes: &[u8],
    stem: &str,
) -> Option<wavelyne_project::ops::Gesture> {
    let read = wavelyne_explorer::smf::read_song(bytes).ok()?;
    let crate::smf_import::Shape::Song(song) = crate::smf_import::shape(read, stem) else {
        return None;
    };
    let mut grid = crate::smf_import::Grid::of(project);
    let at = crate::smf_import::lands_at(project, &grid, &song, project.content_end_tick());
    let landed = crate::smf_import::land(project, &mut grid, &song, at);
    let (maps, markers) = grid.edits(project);
    let mut edits = maps;
    edits.extend(landed.edits);
    edits.extend(markers);
    Some((wavelyne_project::OpKind::AddTrack, edits))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ TASK-408: every classic loads — as a song of parts the drop reads,
    /// its melody check locking all but its chords.
    #[test]
    fn every_classic_loads_and_only_its_chords_may_leave() {
        assert_eq!(classics::all().len(), 62, "Handscore's 62 classics");
        for classic in classics::all() {
            let arrangement = classic.arrangement();
            let bytes =
                wavelyne_score::smf::song_to_smf(&arrangement, &classic.title, scratch::part_name);
            let read = wavelyne_explorer::smf::read_song(&bytes)
                .unwrap_or_else(|_| panic!("{} reads back", classic.id));
            let shape = crate::smf_import::shape(read, &classic.id);
            let parts = match shape {
                crate::smf_import::Shape::Song(song) => song.parts.len(),
                crate::smf_import::Shape::Clip { .. } => 1,
            };
            assert_eq!(
                parts,
                arrangement.parts.len(),
                "{}: a track a part",
                classic.id
            );
            let report = matching::check(&arrangement);
            assert!(report.classic, "{} is a classic", classic.id);
            assert!(
                !report.locked.contains(&PartKind::Chords),
                "{}: its chords may be dragged",
                classic.id
            );
            for kind in arrangement.parts.iter().map(|p| p.kind) {
                if kind != PartKind::Chords {
                    assert!(
                        report.locked.contains(&kind),
                        "{}: its {kind:?} may not leave",
                        classic.id
                    );
                }
            }
        }
    }
}
