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

use wavelyne_app::timelapse::{derive_chapters, plan, ChapterCause, TimelapseOptions};
use wavelyne_project::id::AuthorId;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, Project};

// ⚠ Named rather than the lint weakened.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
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
fn mix_it_for_me_touches_the_mixer_too() {
    // ⛔ TASK-420: *Mix it for me* is one operation of its own kind, and it
    // moves every fader — a chapter, as a fader dragged by hand is.
    let mut take = scripted();
    let track = take.project.tracks()[0].id;
    let (_, edits) = ops::set_track_gain(track, -6.0);
    take.commit((wavelyne_project::op::OpKind::MixItForMe, edits));
    assert!(
        take.causes().contains(&ChapterCause::FirstMixerTouch),
        "Mix it for me moved a fader and no chapter said so"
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
        devices: vec![stock("eq")],
    };
    take.commit(ops::set_master_chain(chain));
    assert!(
        take.causes().contains(&ChapterCause::FirstDevice),
        "a device landed in the master chain and no chapter said so"
    );
}

/// ⛔ **CRAPP12 — an UNATTRIBUTED edit is nobody, not a guest.** A template's
/// tracks are committed as `AuthorId::nil()` (`Session::commit_unattributed`)
/// before the producer touches anything, so every session opened from one
/// showed a "Room opened" chapter at 00:00 with nobody else there.
#[test]
fn an_unattributed_edit_does_not_open_a_room() {
    let mut take = Take::new();
    take.commit_as(
        AuthorId::nil(),
        ops::add_track(Track::new(TrackKind::Audio, "From the template")),
    );
    let midi = Track::new(TrackKind::Midi, "Keys");
    take.commit(ops::add_track(midi));
    assert!(
        !take.causes().contains(&ChapterCause::RoomOpened),
        "⛔ a template's unattributed edit was drawn as somebody joining: {:?}",
        take.causes()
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

// ── ⛔ What `/code-review` found, as gates ──────────────────────────────────

#[test]
fn a_clip_gain_drag_is_not_the_start_of_mixing() {
    // ⛔⛔ **`ops::set_clip_gain` stamps `OpKind::Mix` too.** ▶ Found by
    // `/code-review`: the first derivation asked only for the kind, so a
    // producer dragging a CLIP's gain in the arrangement raised
    // *"The mixing starts"* without having touched a mixer control — and
    // `FirstMixerTouch`'s own doc says "a fader, pan, mute, solo, arm or
    // monitor moved".
    let mut take = scripted();
    let clip = take
        .project
        .tracks()
        .into_iter()
        .find_map(|track| take.project.clips_on(track.id).first().map(|clip| clip.id))
        .expect("the scripted session has a clip");

    take.commit(ops::set_clip_gain(clip, -3.0));
    assert!(
        !take.causes().contains(&ChapterCause::FirstMixerTouch),
        "a clip's own gain is not the mixer: {:?}",
        take.causes()
    );

    // ⚠ And the real thing still does raise it, or the narrowing would have
    // turned the chapter off entirely — which no other assertion here would see.
    let track = take.project.tracks()[0].id;
    take.commit(ops::set_track_gain(track, -6.0));
    assert!(
        take.causes().contains(&ChapterCause::FirstMixerTouch),
        "a fader moved and the chapter did not fire"
    );
}

#[test]
fn a_clock_that_goes_backwards_mid_log_does_not_truncate_the_session() {
    // ⛔⛔ **The log is ordered by LAMPORT, not by wall clock**, and in a room the
    // peers' clocks differ — so an operation in the middle can carry a stamp
    // later than the last one's.
    //
    // ▶ Found by `/code-review`. `span_of` took `first` and `last` only, so a
    // late middle stamp put the span's end BEFORE that operation: the frame
    // loop never advanced past it, and it and every operation after it were
    // silently never applied. The export stopped mid-session and the last frame
    // was not the finished project.
    let mut take = Take::new();
    let audio = Track::new(TrackKind::Audio, "Vox");
    let audio_id = audio.id;
    take.commit(ops::add_track(audio));

    // ⚠ A peer whose clock is an hour fast, in the MIDDLE of the log.
    take.now += 3_600_000;
    let guest = AuthorId::new();
    take.commit_as(guest, ops::rename_track(audio_id, "Theirs"));

    // ⚠ …and then the local machine carries on at its own, earlier, time.
    take.now -= 3_600_000;
    take.commit(ops::add_clip(ops::blank_clip(audio_id, 0, 960, "Line")));

    let operations = take.project.log().operations();
    let latest = operations
        .iter()
        .map(|operation| operation.timestamp)
        .max()
        .expect("the log has operations");
    let last = operations.last().expect("the log has operations").timestamp;
    assert!(
        latest > last,
        "the fixture must really have a late stamp in the middle, or this proves nothing"
    );

    let earliest = operations
        .iter()
        .map(|operation| operation.timestamp)
        .min()
        .expect("the log has operations");

    // ⛔⛔ **THE ASSERTION THAT SEPARATES THE TWO IMPLEMENTATIONS.**
    //
    // ⚠ The first version of this test checked that every chapter's `through`
    // was inside 0..=1 — and it **passed against the broken code**, because
    // `through` is `.clamp(0.0, 1.0)`. A clamp absorbs exactly the error the
    // test was written to find. ▶ Trap 17, found by running it against the old
    // implementation.
    //
    // ⛔ The span is what the frame loop walks. With `first`/`last` only it is
    // 2 000 ms here and the fast peer's operation sits an hour past its end — so
    // `while operations[next].timestamp <= at` stalls on it and never applies it
    // OR the clip that follows. With every stamp considered it is the real span.
    let planned = plan(&take.project, TimelapseOptions::default());
    assert_eq!(
        planned.session_ms,
        latest - earliest,
        "the session's span must cover every operation in it, not just the first and the last"
    );
}
