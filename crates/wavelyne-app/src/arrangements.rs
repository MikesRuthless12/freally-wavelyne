//! ⛔⛔ **THE ARRANGEMENT PICKER'S EDITS** — TASK-437S (FL Studio's playlist
//! arrangements, by function): switch, new, copy, rename, delete and merge,
//! each one operation through `wavelyne_project::arrangements`.
//!
//! ⚠ The page names arrangements by id; a project with no list yet has one
//! arrangement and no id for it — the page sends `None`, and names it in the
//! producer's language (`first_name`), because Rust has no locale.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::arrangements;
use wavelyne_project::ops::Gesture;
use wavelyne_project::sync::MAX_EDITS;
use wavelyne_project::{ArrangementId, Project};

/// ⛔ **The catalogue key of a switch or a merge too big for a room** — said
/// in the producer's language (`lib/refusal.ts`), its placeholders `changes`
/// and `limit`.
pub const ROOM_TOO_BIG_KEY: &str = "arrangements.roomTooBig";

/// ⛔⛔ **A SWITCH OR A MERGE TOO BIG FOR THE ROOM, REFUSED BEFORE IT IS
/// TRIED** — TASK-437S's second round.
///
/// A switch is ONE operation that parks every clip on the timeline and brings
/// every clip of the other arrangement out — an edit each — and a merge copies
/// each clip in; past [`MAX_EDITS`] (an arrangement of ~500 clips switched
/// with another) a room cannot carry it, and the session's own refusal says
/// *do it in smaller parts*, which a switch has none of.
///
/// ⛔ **Not batched, on purpose.** The arrangement being parked is ONE value
/// holding every clip it parks, written whole: in parts, each part would send
/// the whole list again and the last would carry all of it — and between the
/// parts every peer would be shown a timeline half switched. So it is refused,
/// with the reason and the way out, before anything is tried. ⚠ In a room
/// only: alone, a step of any size applies.
#[must_use]
pub fn room_refusal(gesture: &Gesture, sharing: bool) -> Option<String> {
    let edits = gesture.1.len();
    (sharing && edits > MAX_EDITS).then(|| {
        crate::refusal::keyed(
            ROOM_TOO_BIG_KEY,
            &[
                ("changes", edits.to_string()),
                ("limit", MAX_EDITS.to_string()),
            ],
        )
    })
}

/// ⛔ **One edit of the arrangements**, as the page sends it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ArrangementsEdit {
    /// A new, empty arrangement, put on the timeline.
    Add {
        /// Its name.
        name: String,
        /// What the arrangement on the timeline is called, if it has no entry
        /// yet.
        first_name: String,
    },
    /// A copy of one, put on the timeline. `id` `None`: the project's one.
    Duplicate {
        /// Which one.
        id: Option<String>,
        /// The copy's name.
        name: String,
        /// What the arrangement on the timeline is called, if it has no entry
        /// yet.
        first_name: String,
    },
    /// Another one on the timeline.
    Switch {
        /// Which one.
        id: String,
    },
    /// A new name. `id` `None`: the project's one, which gets its entry first.
    Rename {
        /// Which one.
        id: Option<String>,
        /// Its new name.
        name: String,
    },
    /// Deleted, with everything in it.
    Remove {
        /// Which one.
        id: String,
    },
    /// Its clips and markers copied into the one on the timeline.
    Merge {
        /// Which one is copied from.
        from: String,
    },
}

/// ⛔ **One arrangement, as the picker draws it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ArrangementEntry {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Whether it is the one on the timeline.
    pub current: bool,
    /// How many clips it holds.
    pub clips: u32,
}

/// ⛔ **Every arrangement, as the picker draws them** — empty for a project
/// that has only ever had one.
#[must_use]
pub fn entries(project: &Project) -> Vec<ArrangementEntry> {
    arrangements::list(project)
        .iter()
        .map(|each| {
            let parked = each.clips.len();
            let clips = if each.current {
                project.clip_count() + parked
            } else {
                parked
            };
            ArrangementEntry {
                id: each.id.to_string(),
                name: each.name.clone(),
                current: each.current,
                clips: u32::try_from(clips).unwrap_or(u32::MAX),
            }
        })
        .collect()
}

fn parse(text: &str) -> Result<ArrangementId, String> {
    ArrangementId::parse(text).ok_or_else(|| "that is not an arrangement id".to_owned())
}

/// ⛔ **The entry a rename of the project's one arrangement needs first** —
/// nobody's undo step (see `arrangements::materialise`). `None` for any other
/// edit, and once the list exists.
#[must_use]
pub fn needs_entry(
    project: &Project,
    edit: &ArrangementsEdit,
    first_name: &str,
) -> Option<Gesture> {
    match edit {
        ArrangementsEdit::Rename { id: None, .. } => arrangements::materialise(project, first_name),
        _ => None,
    }
}

/// ⛔ **The gesture one edit makes.**
///
/// # Errors
/// An id that does not parse, or the model's refusal, as a sentence.
pub fn gesture(project: &Project, edit: &ArrangementsEdit) -> Result<Gesture, String> {
    let made = match edit {
        ArrangementsEdit::Add { name, first_name } => arrangements::add(project, name, first_name),
        ArrangementsEdit::Duplicate {
            id,
            name,
            first_name,
        } => {
            let of = match id {
                Some(text) => parse(text)?,
                None => arrangements::current(project).map_or(ArrangementId::nil(), |each| each.id),
            };
            arrangements::duplicate(project, of, name, first_name)
        }
        ArrangementsEdit::Switch { id } => arrangements::switch_to(project, parse(id)?),
        ArrangementsEdit::Rename { id, name } => {
            let which = match id {
                Some(text) => parse(text)?,
                None => arrangements::current(project)
                    .map(|each| each.id)
                    .ok_or_else(|| "that arrangement is not in this project".to_owned())?,
            };
            arrangements::rename(project, which, name)
        }
        ArrangementsEdit::Remove { id } => arrangements::remove(project, parse(id)?),
        ArrangementsEdit::Merge { from } => arrangements::merge_into_current(project, parse(from)?),
    };
    made.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::{ops, AuthorId};

    fn commit(project: &mut Project, gesture: Gesture) {
        match project.commit(gesture, 1) {
            Ok(Some(_)) => {}
            other => panic!("not committed: {other:?}"),
        }
    }

    /// ⛔ **The picker's list follows every edit** — and a rename of the
    /// project's one arrangement gives it its entry first.
    #[test]
    fn the_picker_lists_what_each_edit_leaves() {
        let mut project = Project::new(AuthorId::nil(), "Song", 0);
        commit(
            &mut project,
            ops::add_new_track(wavelyne_project::TrackKind::Midi, "Keys"),
        );
        assert!(entries(&project).is_empty(), "one arrangement, no list");

        let rename = ArrangementsEdit::Rename {
            id: None,
            name: "Album".to_owned(),
        };
        let first = needs_entry(&project, &rename, "Arrangement 1").expect("an entry first");
        commit(&mut project, first);
        let made = gesture(&project, &rename).expect("a rename");
        commit(&mut project, made);
        assert_eq!(entries(&project)[0].name, "Album");
        assert!(needs_entry(&project, &rename, "x").is_none());

        let made = gesture(
            &project,
            &ArrangementsEdit::Add {
                name: "Live".to_owned(),
                first_name: "unused".to_owned(),
            },
        )
        .expect("a new one");
        commit(&mut project, made);
        let list = entries(&project);
        assert_eq!(
            list.iter()
                .map(|each| (each.name.as_str(), each.current))
                .collect::<Vec<_>>(),
            vec![("Album", false), ("Live", true)]
        );
        let switch = ArrangementsEdit::Switch {
            id: list[0].id.clone(),
        };
        let made = gesture(&project, &switch).expect("a switch");
        commit(&mut project, made);
        assert!(entries(&project)[0].current);
        assert_eq!(
            gesture(
                &project,
                &ArrangementsEdit::Switch {
                    id: "nonsense".to_owned()
                }
            ),
            Err("that is not an arrangement id".to_owned())
        );
    }

    /// ⛔⛔ **RENAMING THE ONLY ARRANGEMENT IS ONE UNDO STEP, AND ITS UNDO WORKS** (488.2, a
    /// lead from slice 9, checked: not a bug). The entry `needs_entry` commits first is a
    /// `SwitchArrangement` — nobody's undo step (`History::observe`) — so Ctrl+Z puts the old
    /// name back at once and there is no second step that changes nothing. ⚠ Folding the entry
    /// into the rename's own operation would make that ONE step's undo remove the arrangement
    /// on the timeline, which the model refuses (`check_arrangement_removal`): the undo would fail.
    #[test]
    fn renaming_the_only_arrangement_is_one_undo_step() {
        use wavelyne_project::history::History;
        let mut project = Project::new(AuthorId::nil(), "Song", 0);
        let author = project.author();
        let mut history = History::new();
        let step = |project: &mut Project, history: &mut History, gesture: Gesture| {
            let done = project
                .commit(gesture, 1)
                .expect("commits")
                .expect("applies");
            history.observe(&done);
        };
        let rename = ArrangementsEdit::Rename {
            id: None,
            name: "Album".to_owned(),
        };
        let first = needs_entry(&project, &rename, "Arrangement 1").expect("an entry first");
        step(&mut project, &mut history, first);
        let made = gesture(&project, &rename).expect("a rename");
        step(&mut project, &mut history, made);
        assert_eq!(entries(&project)[0].name, "Album");
        assert_eq!(
            history.undo_depth(author),
            1,
            "⛔ the entry became an undo step"
        );
        history
            .undo(&mut project, author, 2)
            .expect("the undo applies")
            .expect("there was a step");
        assert_eq!(
            entries(&project)[0].name,
            "Arrangement 1",
            "the old name is back"
        );
        assert!(
            !history.can_undo(author),
            "⛔ a second undo would change nothing"
        );
    }

    /// ⛔⛔ **A SWITCH TOO BIG FOR A ROOM IS REFUSED BEFORE IT IS TRIED, IN
    /// THE PRODUCER'S LANGUAGE** — an arrangement of 1 100 clips put away for a
    /// new one is more edits than a room carries; alone it applies.
    #[test]
    fn a_switch_too_big_for_a_room_is_refused_before_it_is_tried() {
        let mut project = Project::new(AuthorId::nil(), "Song", 0);
        let track = wavelyne_project::Track::new(wavelyne_project::TrackKind::Midi, "Keys");
        let id = track.id;
        commit(&mut project, ops::add_track(track));
        let part = wavelyne_project::MidiSource::empty("Part", 960);
        let source = part.id;
        commit(&mut project, ops::add_midi_source(part));
        let mut edits = Vec::new();
        for at in 0..1_100_u64 {
            edits.extend(ops::place_pattern(id, source, at * 960, 960, "Part").1);
        }
        commit(&mut project, (wavelyne_project::OpKind::AddClip, edits));
        let made = gesture(
            &project,
            &ArrangementsEdit::Add {
                name: "Live".to_owned(),
                first_name: "Album".to_owned(),
            },
        )
        .expect("a new one");
        assert!(
            made.1.len() > MAX_EDITS,
            "the switch is {} edits",
            made.1.len()
        );
        let said = room_refusal(&made, true).expect("⛔ refused only after it was tried");
        let keyed: serde_json::Value = serde_json::from_str(&said).expect("a keyed refusal");
        assert_eq!(keyed["key"], ROOM_TOO_BIG_KEY);
        assert_eq!(keyed["args"]["changes"], made.1.len().to_string());
        assert_eq!(keyed["args"]["limit"], MAX_EDITS.to_string());
        assert!(
            room_refusal(&made, false).is_none(),
            "⛔ alone, a switch of any size applies"
        );
        let small = (
            wavelyne_project::OpKind::SwitchArrangement,
            made.1[..MAX_EDITS].to_vec(),
        );
        assert!(
            room_refusal(&small, true).is_none(),
            "⛔ a step a room carries was refused"
        );
        commit(&mut project, made);
        assert_eq!(project.clip_count(), 0, "alone, the whole switch landed");
    }
}
