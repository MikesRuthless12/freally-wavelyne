//! ⛔⛔ **A SCRIPTED SESSION PRODUCES THE EXPECTED CHAPTER SET** — TASK-120,
//! FR-060, § F-25's `timelapse_chapters.rs`.
//!
//! ⛔ **The chapters are DERIVED, so this drives the model and never the module
//! under test.** Every chapter below is produced by making the edit a producer
//! would make — an audio clip on an audio track, a fader move, a device in a
//! chain — and then asking what the derivation found. A test that constructed
//! `Chapter` values and checked they came back would prove nothing at all.
//!
//! ⚠ **The catalogue half is what stops an eighth cause shipping untranslated.**
//! `ChapterCause::ALL` is walked against all eighteen catalogues, so a new
//! variant fails here until its key exists everywhere — which, together with the
//! exhaustive `match` in `label_key`, is the "compile error waiting in the
//! chapter-cause enum" the roadmap asks for.

use std::collections::BTreeSet;

use wavelyne_app::timelapse::{derive_chapters, ChapterCause};
use wavelyne_project::id::AuthorId;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, Project};

// ⚠ Named rather than the lint weakened.
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_midiex as _;
use png as _;
use serde as _;
use thiserror as _;
use ts_rs as _;

/// Where the catalogs live.
fn catalogs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/i18n/locales")
}

/// Walks `a.b.c` into a catalogue.
fn lookup(value: &serde_json::Value, key: &str) -> Option<String> {
    let mut at = value;
    for step in key.split('.') {
        at = at.get(step)?;
    }
    at.as_str().map(std::borrow::ToOwned::to_owned)
}

/// A session with a clock: every commit is a millisecond later than the last,
/// because the derivation reads `Operation::timestamp` for a chapter's place.
struct Take {
    project: Project,
    author: AuthorId,
    now: i64,
}

impl Take {
    fn new() -> Self {
        let author = AuthorId::new();
        Self {
            project: Project::new(author, "Scripted", 0),
            author,
            now: 0,
        }
    }

    fn commit(&mut self, gesture: ops::Gesture) {
        self.now += 1_000;
        let _ = self.project.commit_as(self.author, gesture, self.now);
    }

    /// ⛔ Somebody else's edit, which is what a room looks like in the log.
    fn commit_as(&mut self, other: AuthorId, gesture: ops::Gesture) {
        self.now += 1_000;
        let _ = self.project.commit_as(other, gesture, self.now);
    }

    fn causes(&self) -> Vec<ChapterCause> {
        derive_chapters(
            self.author,
            self.project.name(),
            self.project.created_at(),
            self.project.log().operations(),
        )
        .into_iter()
        .map(|chapter| chapter.cause)
        .collect()
    }
}

/// A MIDI track, an audio track and a clip on each.
fn scripted() -> Take {
    let mut take = Take::new();

    let midi = Track::new(TrackKind::Midi, "Keys");
    let midi_id = midi.id;
    take.commit(ops::add_track(midi));

    let audio = Track::new(TrackKind::Audio, "Vox");
    let audio_id = audio.id;
    take.commit(ops::add_track(audio));

    take.commit(ops::add_clip(ops::blank_clip(midi_id, 0, 960, "Riff")));
    take.commit(ops::add_clip(ops::blank_clip(audio_id, 960, 960, "Line")));
    take
}

/// A stock device that really exists.
fn stock(type_id: &str) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

#[test]
fn the_session_start_is_the_first_chapter_and_it_is_only_ever_one() {
    let take = scripted();
    let causes = take.causes();
    assert_eq!(
        causes.first(),
        Some(&ChapterCause::SessionStart),
        "the first chapter must be where the session begins"
    );
    assert_eq!(
        causes
            .iter()
            .filter(|cause| **cause == ChapterCause::SessionStart)
            .count(),
        1,
        "every operation offers the session start; only the first may take it"
    );
}

#[test]
fn a_clip_on_each_kind_of_track_gives_one_chapter_each() {
    let causes = scripted().causes();
    assert!(
        causes.contains(&ChapterCause::FirstMidiClip),
        "a clip landed on a MIDI track and no chapter said so: {causes:?}"
    );
    assert!(
        causes.contains(&ChapterCause::FirstAudioClip),
        "a clip landed on an audio track and no chapter said so: {causes:?}"
    );
}

#[test]
fn a_second_clip_of_the_same_kind_does_not_repeat_the_chapter() {
    let mut take = scripted();
    let audio = take
        .project
        .tracks()
        .into_iter()
        .find(|track| track.kind == TrackKind::Audio)
        .map(|track| track.id)
        .expect("the scripted session has an audio track");
    let before = take.causes().len();
    take.commit(ops::add_clip(ops::blank_clip(audio, 1_920, 960, "Second")));
    assert_eq!(
        take.causes().len(),
        before,
        "the FIRST clip of a kind is a chapter; the second is an ordinary edit"
    );
}

#[test]
fn touching_the_mixer_is_a_chapter_and_the_untouched_session_has_none() {
    let mut take = scripted();
    assert!(
        !take.causes().contains(&ChapterCause::FirstMixerTouch),
        "nothing has touched the mixer yet"
    );
    let track = take.project.tracks()[0].id;
    take.commit(ops::set_track_gain(track, -6.0));
    assert!(
        take.causes().contains(&ChapterCause::FirstMixerTouch),
        "a fader moved and no chapter said so"
    );
}

#[test]
fn the_first_device_in_a_chain_is_a_chapter() {
    let mut take = scripted();
    assert!(
        !take.causes().contains(&ChapterCause::FirstDevice),
        "no chain holds a device yet"
    );

    let chain = DeviceChain {
        devices: vec![stock("whetstone")],
    };
    take.commit(ops::set_master_chain(chain));
    assert!(
        take.causes().contains(&ChapterCause::FirstDevice),
        "a device landed in the master chain and no chapter said so"
    );
}

#[test]
fn somebody_elses_edit_opens_the_room_chapter() {
    let mut take = scripted();
    assert!(
        !take.causes().contains(&ChapterCause::RoomOpened),
        "only the local author has edited"
    );
    let track = take.project.tracks()[0].id;
    let guest = AuthorId::new();
    take.commit_as(guest, ops::rename_track(track, "Theirs"));
    assert!(
        take.causes().contains(&ChapterCause::RoomOpened),
        "an edit arrived from another author and no chapter said so"
    );
}

#[test]
fn chapters_come_back_in_time_order_and_inside_the_session() {
    let mut take = scripted();
    let track = take.project.tracks()[0].id;
    take.commit(ops::set_track_gain(track, -3.0));
    let chapters = derive_chapters(
        take.author,
        take.project.name(),
        take.project.created_at(),
        take.project.log().operations(),
    );
    let mut previous = i64::MIN;
    for chapter in &chapters {
        assert!(
            chapter.at_ms >= previous,
            "chapters must be in time order: {chapters:?}"
        );
        previous = chapter.at_ms;
        assert!(
            (0.0..=1.0).contains(&chapter.through),
            "a chapter sits inside the session it came from: {chapter:?}"
        );
    }
}

#[test]
fn an_empty_log_has_no_chapters_rather_than_one_for_a_session_that_never_ran() {
    let author = AuthorId::new();
    let project = Project::new(author, "Empty", 0);
    assert!(
        derive_chapters(author, "Empty", 0, project.log().operations()).is_empty(),
        "a session with no operations has nothing to chapter"
    );
}

#[test]
fn every_chapter_cause_is_named_in_all_eighteen_catalogues() {
    let directory = catalogs();
    let Ok(entries) = std::fs::read_dir(&directory) else {
        panic!("{} could not be read", directory.display())
    };
    let mut seen = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        seen += 1;
        let Ok(text) = std::fs::read_to_string(&path) else {
            panic!("{} could not be read", path.display())
        };
        let catalogue: serde_json::Value = match serde_json::from_str(&text) {
            Ok(parsed) => parsed,
            Err(error) => panic!("{} is not JSON: {error}", path.display()),
        };
        for cause in ChapterCause::ALL {
            let key = cause.label_key();
            let found = lookup(&catalogue, key);
            assert!(
                found.is_some_and(|text| !text.trim().is_empty()),
                "{} has no {key} — a chapter a producer cannot read is a chapter that does not exist",
                path.display()
            );
        }
    }
    assert_eq!(seen, 18, "the product ships eighteen catalogues");
}

#[test]
fn no_two_causes_share_a_label_key() {
    let keys: BTreeSet<&str> = ChapterCause::ALL
        .iter()
        .map(|cause| cause.label_key())
        .collect();
    assert_eq!(
        keys.len(),
        ChapterCause::ALL.len(),
        "two causes sharing a key would draw as one chapter twice"
    );
}
