//! ⛔⛔ **THE SESSION CARD'S FACTS** — TASK-121, FR-061, § F-31.
//!
//! ▶ *"It is the thing people post that makes other people ask what they're
//! using."* One key produces a 1200×630 PNG: tempo, key, track count, the shape
//! of the arrangement, the Wavelyne mark — and, only if the producer says so, the
//! room code.
//!
//! # ⛔⛔ THE DEFENCE IS THIS TYPE, NOT A CHECK
//!
//! § F-31: *"Never include a file path, a sample name from disk, or a peer's
//! handle without their being in the room at the time."*
//!
//! ⛔ **[`SessionCardFacts`] HAS NO `String` FIELD.** Not a sanitised one, not a
//! validated one — **none**. A path cannot travel on it because there is nothing
//! for a path to be. A sample name cannot travel on it. A track name cannot. The
//! producer's own folder structure cannot.
//!
//! ⚠ **That is deliberately stronger than a gate**, because a gate tests the
//! cases somebody thought of. This type makes the leak *unrepresentable*: a
//! future field that wanted to carry text would have to be added here, in a file
//! whose header says why not, and the reviewer would see it.
//!
//! ⛔ **The room code is the ONE exception and it does not live here.** It is
//! held by the room, added by the page only when the producer turns the toggle
//! on, and § F-31 requires that toggle to carry the *"treat this like a
//! password"* warning inline. Putting it in these facts would mean the backend
//! handed it over whether or not anybody asked.
//!
//! # ⛔ Why the shape is computed HERE and not on the page
//!
//! `useArrangement.clips` is **windowed to the scroll position** — the front end
//! only ever holds the clips near the viewport. A card built from it would differ
//! between two presses with no edit in between, which is a bug a producer would
//! report as *"the card keeps changing"* and nobody could reproduce.

use wavelyne_project::project::{Project, ScaleKind};

/// ⚠ How many columns the arrangement's shape is reduced to. Wide enough to read
/// as a waveform at 1200 px, narrow enough that the whole card is a few hundred
/// bytes across the seam.
pub const SHAPE_COLUMNS: usize = 96;

/// ⛔ **Everything the card is allowed to know.**
///
/// See the module header: **there is no `String` here, and that is the feature.**
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SessionCardFacts {
    /// The tempo at the start of the song.
    pub bpm: f64,
    /// The tonic, as a pitch class 0–11 where 0 is C.
    pub scale_root: u8,
    /// Which set of intervals. ⚠ A closed enum, so it serialises to one of a
    /// fixed set of tokens and never to free text.
    pub scale_kind: ScaleKind,
    /// How many tracks the session has.
    pub tracks: u32,
    /// How many clips are on them.
    pub clips: u32,
    /// How long the song is, in whole seconds.
    pub seconds: u32,
    /// ⛔ **The arrangement's shape**, one value per column, 0.0 to 1.0 — how
    /// much of that slice of the song has anything on it.
    ///
    /// ⚠ **Density, not amplitude.** § F-31 asks for *"the arrangement's shape as
    /// a small waveform"*, and the honest reading is what the arrangement looks
    /// like rather than what it sounds like: reading real peaks would mean
    /// resolving every `AudioSourceId` to an absolute path and scanning whole
    /// files, which is both slow and exactly the disk-shaped information this
    /// card must not touch.
    pub shape: Vec<f32>,
}

/// ⛔ **Reads the card's facts out of the project.**
///
/// ⚠ Cheap: one pass over the clips, no file reads, no peak scans.
#[must_use]
pub fn facts(project: &Project) -> SessionCardFacts {
    let settings = project.settings();
    let tracks = project.tracks();
    let end = project.content_end_tick().max(1);

    let mut shape = vec![0.0_f32; SHAPE_COLUMNS];
    let mut clips = 0_u32;
    for track in &tracks {
        for clip in project.clips_on(track.id) {
            clips = clips.saturating_add(1);
            let from = column_of(clip.start_tick, end);
            let to = column_of(clip.start_tick.saturating_add(clip.length_ticks), end);
            for column in from..=to.min(SHAPE_COLUMNS - 1) {
                if let Some(slot) = shape.get_mut(column) {
                    *slot += 1.0;
                }
            }
        }
    }
    // ⚠ Normalised against the busiest column rather than the track count, so a
    // sparse session still draws a readable shape instead of a flat line.
    let busiest = shape.iter().copied().fold(0.0_f32, f32::max);
    if busiest > 0.0 {
        for slot in &mut shape {
            *slot /= busiest;
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    SessionCardFacts {
        bpm: project.tempo_map().first().map_or(120.0, |mark| mark.bpm),
        scale_root: settings.scale.root.min(11),
        scale_kind: settings.scale.kind,
        tracks: u32::try_from(tracks.len()).unwrap_or(u32::MAX),
        clips,
        seconds: project.seconds_at(end) as u32,
        shape,
    }
}

/// Which column a tick falls in.
fn column_of(tick: u64, end: u64) -> usize {
    #[allow(clippy::cast_precision_loss)]
    let fraction = tick as f64 / end as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let column = (fraction * SHAPE_COLUMNS as f64) as usize;
    column.min(SHAPE_COLUMNS - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AuthorId};

    fn commit(
        project: &mut Project,
        gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    ) {
        match project.commit(gesture, 1) {
            Ok(_) => {}
            Err(error) => panic!("refused: {error}"),
        }
    }

    #[test]
    fn an_empty_session_has_a_flat_shape_and_no_tracks() {
        let project = Project::new(AuthorId::nil(), "Empty", 0);
        let card = facts(&project);
        assert_eq!(card.tracks, 0);
        assert_eq!(card.clips, 0);
        assert_eq!(card.shape.len(), SHAPE_COLUMNS);
        assert!(card.shape.iter().all(|value| *value == 0.0));
    }

    #[test]
    fn the_shape_is_normalised_and_bounded() {
        // ⛔ A drawn shape outside 0..1 would run off the card. The bound is the
        // drawing contract and it is asserted rather than assumed.
        let mut project = Project::new(AuthorId::nil(), "Shape", 0);
        for index in 0..4 {
            commit(
                &mut project,
                ops::add_track(Track::new(TrackKind::Audio, format!("T{index}"))),
            );
        }
        let card = facts(&project);
        assert_eq!(card.tracks, 4);
        for value in &card.shape {
            assert!(
                (0.0..=1.0).contains(value),
                "a shape column was {value}, outside 0..1"
            );
        }
    }

    #[test]
    fn the_tempo_is_the_projects_own() {
        let project = Project::new(AuthorId::nil(), "Tempo", 0);
        let card = facts(&project);
        let expected = project.tempo_map().first().map_or(120.0, |mark| mark.bpm);
        assert!((card.bpm - expected).abs() < f64::EPSILON);
    }

    #[test]
    fn the_facts_carry_no_text_at_all() {
        // ⛔⛔ THE FEATURE, AS AN EXECUTABLE CLAIM. § F-31 forbids a path, a
        // sample name or a handle reaching the card. The defence is that
        // `SessionCardFacts` has nowhere to put one — and this asserts it over
        // the SERIALISED form, which is what actually crosses to the page.
        //
        // ⚠ A project named after a real folder, to make the point: if the name
        // were carried, it would show up here.
        let project = Project::new(AuthorId::nil(), "C:/Users/mike/Secret/unreleased", 0);
        let card = facts(&project);
        let Ok(json) = serde_json::to_string(&card) else {
            panic!("the facts do not serialise");
        };
        assert!(
            !json.contains("Users"),
            "the project name reached the card: {json}"
        );
        assert!(!json.contains("Secret"), "a path reached the card: {json}");
        assert!(
            !json.contains('/'),
            "a path separator reached the card: {json}"
        );
        assert!(
            !json.contains('\\'),
            "a path separator reached the card: {json}"
        );
    }
}
