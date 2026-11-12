//! ⛔⛔ **SPLIT A TAKE AND THE SECOND HALF PLAYS THE SECOND HALF.**
//!
//! ▶ Found by review on 2026-09-17, and it had been wrong since audio clips
//! existed. `ops::tail_of` advances `content_offset_ticks` — its doc comment
//! says so, and says why: *"the material moves with the edge … or the tail
//! replays the clip's opening — the single thing that makes a split a split
//! rather than two truncations."* ⛔ **And the engine never read that field for
//! audio.** `Playback::piece_of` worked out an audio clip's read head from
//! `source_start_frame`, which a split does not touch.
//!
//! So cutting an eight-bar take at bar five gave two clips that both began at
//! frame zero of the file: bars one to four played twice, over themselves, and
//! the take's real ending became unreachable. The same path is `ops::cut`,
//! `clear_span`, recording over a take, and dragging a clip's left edge.
//!
//! # ⚠ WHY NOTHING CAUGHT IT
//!
//! `the_cut_is_one_stroke.rs` asserts the stroke is one operation, the clip
//! count, and the tick boundaries — all of which were right. ⛔ **No test
//! anywhere asked where the tail READS FROM.** The MIDI half was correct
//! throughout, because `plan_notes` does subtract `content_offset_ticks`, so a
//! split felt right in the piano roll and was wrong in the arrangement.
//!
//! # ▶ Watch it go red
//!
//! In `crates/wavelyne-app/src/playback.rs`, put `piece_of`'s `start_at_session`
//! back to the bare `source_start_frame` instead of
//! `clipwindow::source_start_of`. Both halves then report the same window and
//! every case below fails.

use wavelyne_app::clipwindow::{frames_between, source_start_of};
use wavelyne_project::clip::ClipContent;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId, TrackId};

// ⚠ Workspace dependencies this test binary does not use directly.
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
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// Ticks in one bar of 4/4 at this project's PPQ.
const BAR: u64 = 3840;

/// The take's own rate. ⚠ **Not the session's**, deliberately — see
/// [`a_forty_four_one_take_is_measured_in_its_own_frames`].
const TAKE_RATE: u32 = 48_000;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

fn source(rate: u32) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: "take".to_owned(),
        path: Some("/takes/take.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: rate,
        // ⚠ Long enough that the tail's window is inside the file — a shorter
        // source would clamp somewhere else and the assertion would be about
        // the clamp instead of about the split.
        frames: rate as u64 * 60,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

/// A project holding one eight-bar audio take, starting at bar one.
fn session(rate: u32) -> (Project, TrackId, ClipId) {
    let mut project = Project::new(AuthorId::nil(), "Split", 0);
    let track = Track::new(TrackKind::Audio, "Take");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    commit(
        &mut project,
        ops::import_audio(source(rate), track_id, 0, BAR * 8, "Take"),
        2,
    );
    // ⚠ A `match` rather than `.expect`, because this is a HELPER and not a
    // `#[test]` — `allow-expect-in-tests` does not reach it, and clippy runs
    // with `-D warnings`.
    let found = project
        .clips_on(track_id)
        .into_iter()
        .find(|clip| matches!(clip.content, ClipContent::Audio { .. }))
        .map(|clip| clip.id);
    match found {
        Some(clip) => (project, track_id, clip),
        None => panic!("the import named no audio clip"),
    }
}

/// The two clips on the track, ordered along the timeline.
fn halves(project: &Project, track: TrackId) -> Vec<ClipId> {
    let mut found: Vec<_> = project
        .clips_on(track)
        .into_iter()
        .map(|clip| (clip.start_tick, clip.id))
        .collect();
    found.sort_by_key(|(start, _)| *start);
    found.into_iter().map(|(_, id)| id).collect()
}

/// ⛔⛔ **THE WHOLE POINT.** The tail begins four bars into the file.
#[test]
fn the_tail_of_a_split_reads_where_the_head_stopped() {
    let (mut project, track, clip) = session(TAKE_RATE);
    let gesture = ops::split_clip(&project, clip, BAR * 4).expect("a cut inside the take");
    commit(&mut project, gesture, 3);

    let ids = halves(&project, track);
    assert_eq!(ids.len(), 2, "the cut did not produce two clips");

    let head = project.clip(ids[0]).expect("the head survived");
    let tail = project.clip(ids[1]).expect("the tail exists");

    // ⚠ The head is unchanged: a split moves the tail, never the head.
    assert_eq!(
        source_start_of(&project, head, TAKE_RATE),
        0,
        "the head of a split stopped reading from the start of the file"
    );

    let four_bars = frames_between(&project, 0, BAR * 4, TAKE_RATE);
    assert!(four_bars > 0, "four bars measured as no frames at all");
    assert_eq!(
        source_start_of(&project, tail, TAKE_RATE),
        four_bars,
        "THE TAIL REPLAYS THE HEAD. `content_offset_ticks` moved and the read head did not."
    );
}

/// ⛔ **And the two halves do not read the same place**, stated as the thing a
/// producer actually hears. ⚠ The assertion above is exact; this one is the
/// sentence that assertion is protecting, and it fails for any wrong answer
/// rather than only for the zero.
#[test]
fn the_two_halves_do_not_play_the_same_material() {
    let (mut project, track, clip) = session(TAKE_RATE);
    let gesture = ops::split_clip(&project, clip, BAR * 4).expect("a cut inside the take");
    commit(&mut project, gesture, 3);

    let ids = halves(&project, track);
    let head = project.clip(ids[0]).expect("the head survived");
    let tail = project.clip(ids[1]).expect("the tail exists");

    assert_ne!(
        source_start_of(&project, head, TAKE_RATE),
        source_start_of(&project, tail, TAKE_RATE),
        "both halves of the split read from the same frame — the first four bars play twice"
    );
}

/// ⛔ **Two cuts, and the third piece knows about both of them.**
///
/// ⚠ A split of a split is where an offset that was *nearly* right shows up:
/// the second cut's `tail_of` adds to an offset that already existed, so a
/// reader that used the wrong anchor would be right once and wrong twice.
#[test]
fn a_second_cut_adds_to_the_first() {
    let (mut project, track, clip) = session(TAKE_RATE);
    let first = ops::split_clip(&project, clip, BAR * 2).expect("the first cut");
    commit(&mut project, first, 3);
    let middle = halves(&project, track)[1];
    let second = ops::split_clip(&project, middle, BAR * 5).expect("the second cut");
    commit(&mut project, second, 4);

    let ids = halves(&project, track);
    assert_eq!(ids.len(), 3, "two cuts did not produce three clips");

    let windows: Vec<u64> = ids
        .iter()
        .map(|id| source_start_of(&project, project.clip(*id).expect("a piece"), TAKE_RATE))
        .collect();

    assert_eq!(windows[0], 0);
    assert_eq!(windows[1], frames_between(&project, 0, BAR * 2, TAKE_RATE));
    assert_eq!(windows[2], frames_between(&project, 0, BAR * 5, TAKE_RATE));
}

/// ⛔ **Clearing a span moves the survivor's window too** — `record_over` and
/// comping both take this path, and it is `tail_of` under another name.
#[test]
fn recording_over_the_front_of_a_take_moves_what_is_left() {
    let (mut project, track, clip) = session(TAKE_RATE);
    let edits = ops::clear_span(&project, track, 0, BAR * 3);
    assert!(!edits.is_empty(), "clearing a span produced no edits");
    commit(
        &mut project,
        (wavelyne_project::OpKind::TrimClip, edits),
        3,
    );

    let ids = halves(&project, track);
    assert_eq!(
        ids.len(),
        1,
        "the head should be gone and the tail should remain"
    );
    let rest = project.clip(ids[0]).expect("the tail exists");
    assert_eq!(rest.start_tick, BAR * 3);
    assert_eq!(
        source_start_of(&project, rest, TAKE_RATE),
        frames_between(&project, 0, BAR * 3, TAKE_RATE),
        "the surviving tail still reads from the start of the file"
    );

    // ⚠ The original clip id was kept, because the head was thrown away rather
    // than split off. If that ever changes the assertion above is about a
    // different clip and this says so.
    assert_eq!(
        ids[0], clip,
        "clear_span minted a new id for a clip it only trimmed"
    );
}

/// ⛔⛔ **A 44.1 kHz take is measured in ITS frames, not the session's.**
///
/// ⚠ `source_start_frame` is a position in the FILE — the note in `piece_of`
/// records that adding a session frame to a file frame *"made a 44.1 kHz sample
/// play sharp"*. The offset this adds has to be in the same unit or it
/// reintroduces exactly that bug on every split.
#[test]
fn a_forty_four_one_take_is_measured_in_its_own_frames() {
    let (mut project, track, clip) = session(44_100);
    let cut = ops::split_clip(&project, clip, BAR * 4).expect("a cut inside the take");
    commit(&mut project, cut, 3);
    let tail = project
        .clip(halves(&project, track)[1])
        .expect("the tail exists");

    let at_44 = source_start_of(&project, tail, 44_100);
    let at_48 = source_start_of(&project, tail, 48_000);
    assert!(at_44 > 0 && at_48 > 0);
    assert_ne!(
        at_44, at_48,
        "the window came out the same at two sample rates — it is not in file frames"
    );
    // ⚠ The ratio is the rates', within a frame of rounding.
    let expected = at_48 as f64 * 44_100.0 / 48_000.0;
    assert!(
        (at_44 as f64 - expected).abs() <= 1.0,
        "44.1 kHz window {at_44} is not 48 kHz window {at_48} scaled by the rates"
    );
}

/// ⚠ **A clip that was never cut reads from where it always did**, so this
/// change cannot have moved anything that was already right.
#[test]
fn an_untouched_take_still_starts_at_the_beginning() {
    let (project, _, clip) = session(TAKE_RATE);
    let found = project.clip(clip).expect("the take is there");
    assert_eq!(found.content_offset_ticks, 0);
    assert_eq!(source_start_of(&project, found, TAKE_RATE), 0);
}

/// ⚠ **A MIDI clip gets zero**, whatever its offset says. Its window is
/// honoured in ticks by `plan_notes`, and answering in frames here would be a
/// second answer to a question that already has a right one.
#[test]
fn a_midi_clip_has_no_frame_window() {
    let mut project = Project::new(AuthorId::nil(), "Notes", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    commit(
        &mut project,
        ops::add_clip(ops::blank_clip(track_id, BAR * 2, BAR * 2, "Phrase")),
        2,
    );
    let clip = project
        .clips_on(track_id)
        .first()
        .expect("the phrase is in the project")
        .id;

    let found = project.clip(clip).expect("the phrase is there");
    assert_eq!(source_start_of(&project, found, TAKE_RATE), 0);
}
