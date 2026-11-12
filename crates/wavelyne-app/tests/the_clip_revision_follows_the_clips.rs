//! ⛔⛔ **THE CLIP REVISION MOVES WITH THE CLIPS, AND NEVER WITH A FADER** —
//! TASK-368A, M1's reviews of 2026-10-28.
//!
//! ▶ The arrangement's clips are a separate read from the seam, and the page
//! fetched them again only from doors that remembered to: the audio editor, the
//! piano roll and a take landing did not, so a command that answered within a
//! frame left its clips drawn as they were. `ArrangementView::clip_revision` is
//! what the page compares instead, so it has two halves and both are asserted
//! here, through the session every command goes through:
//!
//! - ⛔ **it moves** for a clip, a merged frame of a clip drag, a note, an undo
//!   or redo that takes one back, a peer's clip from the room, and a project
//!   that replaced the one before;
//! - ⛔ **it stays still** for a fader, a pan, an undo of either and a peer's
//!   fader — because the page fetches the clip window whenever it moves, and a
//!   clip read per fader frame is the cost the window exists to avoid.

use wavelyne_app::arrangement::{self, ArrangementEdit};
use wavelyne_app::session::Session;
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::template::Template;
use wavelyne_project::track::TrackKind;

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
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

const BAR: u64 = 3840;

/// A new session from the factory template — two audio tracks, two MIDI.
fn fresh() -> Session {
    Session::new(AuthorId::new(), &Template::factory(), 0, None)
}

/// What the page would be handed now.
fn revision(session: &Session) -> String {
    arrangement::view(session.project()).clip_revision
}

/// The first track of `kind` the template made.
fn track_of(session: &Session, kind: TrackKind) -> TrackId {
    match session
        .project()
        .tracks()
        .iter()
        .find(|track| track.kind == kind)
    {
        Some(track) => track.id,
        None => panic!("the factory template has no {kind:?} track"),
    }
}

/// Commits one gesture, or says why it did not land.
fn commit(
    session: &mut Session,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match session.commit(gesture, at) {
        Ok(Some(_)) => {}
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

/// Commits one arrangement edit through the door the seam's command uses.
fn arrange(session: &mut Session, edit: &ArrangementEdit, at: i64) {
    match arrangement::gesture(session.project(), edit) {
        Ok(gesture) => commit(session, gesture, at),
        Err(refused) => panic!("the arrangement refused the edit: {refused}"),
    }
}

/// Draws a blank clip on `track`, and answers which clip it is.
fn draw_clip(session: &mut Session, track: TrackId, start: u64, at: i64) -> ClipId {
    arrange(
        session,
        &ArrangementEdit::DrawBlankClip {
            track: track.to_string(),
            start_tick: start,
            length_ticks: BAR,
        },
        at,
    );
    match session
        .project()
        .clips_on(track)
        .iter()
        .find(|clip| clip.start_tick == start)
    {
        Some(clip) => clip.id,
        None => panic!("the blank clip was not drawn"),
    }
}

/// Asserts the revision moved, and answers the one it moved to.
fn moved(before: &str, session: &Session, what: &str) -> String {
    let now = revision(session);
    assert_ne!(
        now, before,
        "⛔ {what} changed the clips and the revision stayed where it was — the \
         page would go on drawing the clips from before it"
    );
    now
}

/// Asserts the revision did not move.
fn still(before: &str, session: &Session, what: &str) {
    assert_eq!(
        revision(session),
        before,
        "⛔ {what} touched no clip and the revision moved — every one of those \
         would be a clip read"
    );
}

#[test]
fn a_fader_never_moves_it_and_a_clip_always_does() {
    let mut session = fresh();
    let vocal = track_of(&session, TrackKind::Audio);
    let keys = track_of(&session, TrackKind::Midi);

    // ⚠ Never empty, even before any clip exists: the page reads an empty one
    // as "no revision at all" and fetches the clips on every door.
    let opened = revision(&session);
    assert!(
        !opened.is_empty(),
        "a project with no clips still has a revision"
    );

    commit(&mut session, ops::set_track_gain(vocal, -3.0), 10);
    still(&opened, &session, "a fader move");
    // ⚠ A later frame of the same drag merges into the operation in place.
    commit(&mut session, ops::set_track_gain(vocal, -6.0), 11);
    still(&opened, &session, "a later frame of the same fader drag");
    commit(&mut session, ops::set_track_pan(vocal, 0.25), 2_000);
    still(&opened, &session, "a pan move");

    let clip = draw_clip(&mut session, vocal, 0, 3_000);
    let drawn = moved(&opened, &session, "a blank clip drawn on a track");

    commit(&mut session, ops::set_track_gain(vocal, -9.0), 4_000);
    still(&drawn, &session, "a fader move after a clip edit");

    // ⛔ **A merged frame of a clip drag moves it too.** ▶ The log keeps one
    // operation for the whole drag and rewrites it in place, so a revision
    // that only counted operations would miss every frame after the first.
    commit(&mut session, ops::set_clip_gain(clip, -1.0), 5_000);
    let first_frame = moved(&drawn, &session, "a clip's gain");
    let length = session.project().log().len();
    commit(&mut session, ops::set_clip_gain(clip, -2.0), 5_010);
    assert_eq!(
        session.project().log().len(),
        length,
        "the fixture's second frame was meant to merge into the first"
    );
    let second_frame = moved(&first_frame, &session, "a later frame of a clip-gain drag");

    // ⛔ **The notes are what a MIDI clip is drawn from.** ▶ A piano-roll edit
    // touches no clip at all, only its pattern — and the arrangement's outline
    // of that pattern is exactly what went stale.
    arrange(
        &mut session,
        &ArrangementEdit::PlacePattern {
            track: keys.to_string(),
            start_tick: 0,
            length_ticks: BAR,
            source: None,
        },
        6_000,
    );
    let placed = moved(&second_frame, &session, "a pattern placed on a MIDI track");
    let source: MidiSourceId = match session.project().midi_sources().next() {
        Some(pattern) => pattern.id,
        None => panic!("placing a pattern made none"),
    };
    let author = session.author();
    commit(
        &mut session,
        ops::add_notes(source, vec![ops::note(author, 0, 240, 60, 100)]),
        7_000,
    );
    moved(&placed, &session, "a note written into a pattern");
}

#[test]
fn an_undo_moves_it_when_it_takes_back_a_clip_and_not_when_it_takes_back_a_fader() {
    let mut session = fresh();
    let vocal = track_of(&session, TrackKind::Audio);

    draw_clip(&mut session, vocal, 0, 10);
    let drawn = revision(&session);
    commit(&mut session, ops::set_track_gain(vocal, -3.0), 2_000);

    // ⚠ An undo is an ordinary operation reversing another — so it moves the
    // revision exactly when the thing it reverses would have.
    match session.undo(3_000) {
        Ok(Some(_)) => {}
        other => panic!("the fader move was not undone: {other:?}"),
    }
    still(&drawn, &session, "an undo of a fader move");

    match session.undo(4_000) {
        Ok(Some(_)) => {}
        other => panic!("the clip was not undone: {other:?}"),
    }
    let undone = moved(&drawn, &session, "an undo of a drawn clip");
    assert!(session.project().clips_on(vocal).is_empty());

    match session.redo(5_000) {
        Ok(Some(_)) => {}
        other => panic!("the clip was not redone: {other:?}"),
    }
    moved(&undone, &session, "a redo of a drawn clip");
}

#[test]
fn a_peers_clip_moves_it_and_a_peers_fader_does_not() {
    // ⛔ A peer's operation reaches this machine through `admit`, never through
    // a door of this page's — which is exactly why a revision the page must be
    // told about cannot be a counter some door remembers to bump.
    let mut host = fresh();
    host.set_sharing(true);
    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    if let Err(error) = guest.adopt_snapshot(&host.snapshot()) {
        panic!("the guest could not join: {error}");
    }
    guest.set_sharing(true);
    let vocal = track_of(&guest, TrackKind::Audio);
    let peer = PeerId::new("00000000000000a1");

    let before = revision(&host);
    commit(&mut guest, ops::set_track_gain(vocal, -4.0), 10);
    for raw in guest.drain_outbox() {
        if let Err(error) = host.admit(&peer, &raw) {
            panic!("the host refused the guest's fader: {error}");
        }
    }
    still(&before, &host, "a peer's fader move");

    draw_clip(&mut guest, vocal, BAR, 2_000);
    for raw in guest.drain_outbox() {
        match host.admit(&peer, &raw) {
            Ok(admission) => assert!(admission.operation.is_some(), "the fixture's clip landed"),
            Err(error) => panic!("the host refused the guest's clip: {error}"),
        }
    }
    moved(&before, &host, "a peer's clip");
    assert_eq!(
        revision(&host),
        revision(&guest),
        "two machines holding the same clips name them the same way"
    );
}

/// ⛔ **One frame at 60 fps** — the budget `two_hundred_tracks` holds the view to.
const FRAME_US: u128 = 16_000;

#[test]
fn twenty_thousand_mixer_gestures_after_the_last_clip_still_answer_inside_a_frame() {
    // ⚠ The revision walks the log back from the newest operation to the
    // newest one that touched a clip, and the view is built for every answer
    // the seam gives — a fader drag's every frame. ⚠ So the walk is measured at
    // the length a long mixdown reaches: twenty thousand distinct gestures, each
    // its own operation (a second apart, so none merges into the one before).
    let author = AuthorId::new();
    let mut project = wavelyne_project::Project::new(author, "Mixdown", 0);
    let track = wavelyne_project::Track::new(TrackKind::Audio, "Vocal");
    let vocal = track.id;
    let added = project.commit(ops::add_track(track), 1);
    assert!(
        matches!(added, Ok(Some(_))),
        "the track was not added: {added:?}"
    );
    let drawn = match arrangement::gesture(
        &project,
        &ArrangementEdit::DrawBlankClip {
            track: vocal.to_string(),
            start_tick: 0,
            length_ticks: BAR,
        },
    ) {
        Ok(gesture) => gesture,
        Err(refused) => panic!("the blank clip was refused: {refused}"),
    };
    let drew = project.commit(drawn, 2);
    assert!(
        matches!(drew, Ok(Some(_))),
        "the clip was not drawn: {drew:?}"
    );
    let after_the_clip = arrangement::clip_revision(&project);

    for gesture in 0..20_000_i64 {
        // ⚠ Never 0 dB twice running, so every one changes something.
        let gain = if gesture % 2 == 0 { -1.0 } else { -2.0 };
        let moved = project.commit(ops::set_track_gain(vocal, gain), 10_000 + gesture * 2_000);
        assert!(
            matches!(moved, Ok(Some(_))),
            "gesture {gesture} did not land: {moved:?}"
        );
    }
    assert!(
        project.log().len() > 20_000,
        "the gestures were meant to be distinct operations"
    );

    let _ = arrangement::view(&project);
    let started = std::time::Instant::now();
    let view = arrangement::view(&project);
    let took = started.elapsed().as_micros();

    assert_eq!(
        view.clip_revision, after_the_clip,
        "a fader moved the clip revision"
    );
    assert!(
        took < FRAME_US,
        "⛔ building the view took {took} µs twenty thousand mixer gestures after the last \
         clip, and one frame is {FRAME_US} µs"
    );
    println!("the view, 20 000 gestures after the last clip: {took} µs (budget {FRAME_US} µs)");
}

/// What the page would be handed for each clip on `track`: its source's token.
fn source_revisions(session: &Session, track: TrackId) -> Vec<(String, String)> {
    arrangement::clips(session.project(), &[track], 0, u64::MAX)
        .into_iter()
        .map(|clip| (clip.source_id, clip.source_revision))
        .collect()
}

/// The token `source` carries now, on whichever clip shows it.
fn source_token(session: &Session, track: TrackId, source: &str) -> String {
    match source_revisions(session, track)
        .into_iter()
        .find(|(id, _)| id == source)
    {
        Some((_, token)) => token,
        None => panic!("no clip on the track shows {source}"),
    }
}

#[test]
fn a_clip_move_keeps_its_sources_token_and_a_note_moves_only_its_own_patterns() {
    // ⛔⛔ **M2's `/simplify`, 2026-10-30.** ▶ The page kept every source's
    // outline and waveform keyed by the ONE clip revision, so a clip nudged or
    // a note written into one pattern asked again for the outline and the
    // waveform of every source in the window. ⚠ Each clip now carries its
    // source's own token: still for a clip's own fields, moved for what its
    // source draws, and only for that source.
    let mut session = fresh();
    let keys = track_of(&session, TrackKind::Midi);
    for (at, start) in [(10, 0), (20, 2 * BAR)] {
        arrange(
            &mut session,
            &ArrangementEdit::PlacePattern {
                track: keys.to_string(),
                start_tick: start,
                length_ticks: BAR,
                source: None,
            },
            at,
        );
    }
    // ⚠ A blank clip is recorded into, so it goes on an audio track.
    let vocal = track_of(&session, TrackKind::Audio);
    let blank = draw_clip(&mut session, vocal, 0, 2_000);
    let patterns: Vec<MidiSourceId> = session.project().midi_sources().map(|p| p.id).collect();
    assert_eq!(patterns.len(), 2, "the fixture places two patterns");
    let (hook, verse) = (patterns[0].to_string(), patterns[1].to_string());

    let tokens = source_revisions(&session, keys);
    assert!(
        tokens.len() == 2 && tokens.iter().all(|(_, token)| !token.is_empty()),
        "every clip with a source carries a token: {tokens:?}"
    );
    assert_eq!(
        source_revisions(&session, vocal),
        vec![(String::new(), String::new())],
        "⚠ a blank clip has no source to ask about, so no token"
    );
    let hook_before = source_token(&session, keys, &hook);
    let verse_before = source_token(&session, keys, &verse);

    // ⛔ A clip's own fields draw nothing its source draws.
    let moving = match session
        .project()
        .clips_on(keys)
        .iter()
        .find(|clip| clip.start_tick == 0)
    {
        Some(clip) => clip.id,
        None => panic!("no clip starts the track"),
    };
    let revision_before = revision(&session);
    arrange(
        &mut session,
        &ArrangementEdit::MoveClips {
            moves: vec![arrangement::ClipLanding {
                clip: moving.to_string(),
                track: keys.to_string(),
                start_tick: BAR,
            }],
        },
        3_000,
    );
    moved(&revision_before, &session, "a clip moved");
    commit(&mut session, ops::set_clip_gain(moving, -3.0), 4_000);
    commit(&mut session, ops::set_clip_gain(blank, -3.0), 5_000);
    assert_eq!(
        source_token(&session, keys, &hook),
        hook_before,
        "⛔ a clip moved and its gain changed, and its pattern's token moved — the page \
         would ask again for an outline that has not changed"
    );
    assert_eq!(source_token(&session, keys, &verse), verse_before);

    // ⛔ A note is what the hook's outline is drawn from — and only the hook's.
    let author = session.author();
    commit(
        &mut session,
        ops::add_notes(patterns[0], vec![ops::note(author, 0, 240, 60, 100)]),
        6_000,
    );
    let hook_after = source_token(&session, keys, &hook);
    assert_ne!(
        hook_after, hook_before,
        "⛔ a note written into the hook left its token where it was — the arrangement \
         would go on drawing the outline from before it"
    );
    assert_eq!(
        source_token(&session, keys, &verse),
        verse_before,
        "⛔ a note in the hook moved the verse's token — one note would re-ask every pattern"
    );

    // ⚠ A velocity is not drawn by the outline, so it re-asks nothing.
    let note = match session
        .project()
        .midi_source(patterns[0])
        .and_then(|pattern| pattern.notes.keys().next().copied())
    {
        Some(note) => note,
        None => panic!("the hook holds no note"),
    };
    commit(
        &mut session,
        ops::set_velocities(patterns[0], &[(note, 40)]),
        7_000,
    );
    assert_eq!(source_token(&session, keys, &hook), hook_after);
}

#[test]
fn the_session_keeps_the_revision_and_reads_only_what_came_since() {
    // ⛔⛔ **M2's `/simplify`, 2026-10-30.** ▶ The seam builds the view for
    // every answer — a fader drag's every frame — and the view walked the log
    // back to the last clip edit each time: twenty thousand operations, after a
    // long mixdown, per frame. ⚠ The session keeps what it last read and walks
    // only the operations since; this holds it to the walk's own answer at
    // every kind of change, and to being cheaper than the walk.
    let mut session = fresh();
    let vocal = track_of(&session, TrackKind::Audio);
    let same = |session: &Session, what: &str| {
        assert_eq!(
            session.clip_revision(),
            arrangement::clip_revision(session.project()),
            "⛔ the session's revision is not the log's after {what}"
        );
        assert_eq!(
            session.arrangement_view().clip_revision,
            session.clip_revision(),
            "the view the seam answers with carries the session's revision"
        );
    };
    same(&session, "a fresh session");

    commit(&mut session, ops::set_track_gain(vocal, -3.0), 10);
    same(&session, "a fader move");
    let clip = draw_clip(&mut session, vocal, 0, 2_000);
    same(&session, "a clip drawn");
    commit(&mut session, ops::set_clip_gain(clip, -1.0), 3_000);
    same(&session, "a clip's gain");
    // ⚠ A later frame merges into the operation in place: the same length,
    // the same id, a newer stamp — the case a length alone would miss.
    commit(&mut session, ops::set_clip_gain(clip, -2.0), 3_010);
    same(&session, "a merged frame of a clip-gain drag");
    commit(&mut session, ops::set_track_gain(vocal, -6.0), 4_000);
    same(&session, "a fader after the clip");
    match session.undo(5_000) {
        Ok(Some(_)) => {}
        other => panic!("the fader was not undone: {other:?}"),
    }
    same(&session, "an undo of a fader");
    match session.undo(6_000) {
        Ok(Some(_)) => {}
        other => panic!("the clip gain was not undone: {other:?}"),
    }
    same(&session, "an undo of a clip's gain");
    match session.redo(7_000) {
        Ok(Some(_)) => {}
        other => panic!("the clip gain was not redone: {other:?}"),
    }
    same(&session, "a redo");
    session.start_over(&Template::factory(), 8_000);
    same(&session, "File ▸ New");

    // ⚠ A peer's operation arrives through `admit`, never through `commit`.
    session.set_sharing(true);
    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    if let Err(error) = guest.adopt_snapshot(&session.snapshot()) {
        panic!("the guest could not join: {error}");
    }
    guest.set_sharing(true);
    same(&guest, "an adopted project");
    let guest_vocal = track_of(&guest, TrackKind::Audio);
    draw_clip(&mut guest, guest_vocal, BAR, 9_000);
    let peer = PeerId::new("00000000000000a2");
    for raw in guest.drain_outbox() {
        if let Err(error) = session.admit(&peer, &raw) {
            panic!("the host refused the guest's clip: {error}");
        }
    }
    same(&session, "a peer's clip");

    // ⛔ **And cheaper than the walk**: twenty thousand distinct mixer
    // gestures after the last clip, each its own operation.
    let mixdown = track_of(&session, TrackKind::Audio);
    for gesture in 0..20_000_i64 {
        let gain = if gesture % 2 == 0 { -1.0 } else { -2.0 };
        commit(
            &mut session,
            ops::set_track_gain(mixdown, gain),
            20_000 + gesture * 2_000,
        );
    }
    same(&session, "twenty thousand fader gestures");
    let fastest = |read: &dyn Fn() -> String| {
        (0..25)
            .map(|_| {
                let started = std::time::Instant::now();
                let _ = std::hint::black_box(read());
                started.elapsed().as_nanos()
            })
            .min()
            .unwrap_or(u128::MAX)
    };
    let walked = fastest(&|| arrangement::clip_revision(session.project()));
    let kept = fastest(&|| session.clip_revision());
    println!("the walk: {walked} ns; the session's: {kept} ns");
    assert!(
        kept.saturating_mul(10) < walked,
        "⛔ the session's revision took {kept} ns and the walk {walked} ns — it is walking the \
         log again on every answer"
    );
}

/// A one-channel float WAV of `samples` at `path`.
fn write_wav(path: &std::path::Path, samples: &[f32]) {
    if let Some(parent) = path.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            panic!("the fixture directory could not be made: {error}");
        }
    }
    let data = u32::try_from(samples.len() * 4).unwrap_or(u32::MAX);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&3_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&44_100_u32.to_le_bytes());
    bytes.extend_from_slice(&(44_100_u32 * 4).to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    if let Err(error) = std::fs::write(path, bytes) {
        panic!("the fixture wav could not be written: {error}");
    }
}

#[test]
fn a_peers_sample_found_on_this_machine_moves_it() {
    // ⛔⛔ **`/code-review`, Phase M2 (A2-5).** ▶ A peer's sample arrives with no
    // path, and `sync_admit` finds this producer's own copy AFTER the admit —
    // off the lock, then written back under a second one by `apply_relink`,
    // which is no operation. The log does not move, so the revision did not:
    // a window that drew the clip between the two locks went on drawing it as
    // missing, its waveform never fetched.
    let library = std::env::temp_dir()
        .join("wavelyne-clip-revision-tests")
        .join("a-peers-sample");
    let _ = std::fs::remove_dir_all(&library);
    let copy = library.join("Vendor/House Pack/Kicks/kick.wav");
    write_wav(&copy, &[0.5, -0.5, 0.25]);
    let Ok(peaks) = wavelyne_explorer::peaks::scan(&copy) else {
        panic!("the fixture is not readable audio: {}", copy.display());
    };
    let mut sha256 = [0_u8; 32];
    sha256.copy_from_slice(&peaks.sha256);

    let mut host = fresh();
    host.set_library(vec![library]);
    host.set_sharing(true);
    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    if let Err(error) = guest.adopt_snapshot(&host.snapshot()) {
        panic!("the guest could not join: {error}");
    }
    guest.set_sharing(true);
    commit(
        &mut guest,
        ops::add_audio_source(wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "kick".to_owned(),
            path: None,
            embedded: false,
            channels: 1,
            sample_rate: 44_100,
            frames: 3,
            peaks_chunk: None,
            sha256,
            need: Some(wavelyne_project::Need {
                pack: Some("House Pack".to_owned()),
                file: "kick.wav".to_owned(),
            }),
            recorded: false,
        }),
        10,
    );
    let peer = PeerId::new("00000000000000a3");
    let mut work = Vec::new();
    for raw in guest.drain_outbox() {
        match host.admit(&peer, &raw) {
            Ok(admission) => work.push(admission.relink),
            Err(error) => panic!("the host refused the guest's sample: {error}"),
        }
    }
    assert_eq!(work.len(), 1, "the fixture sends one operation");
    // ▶ `sync_admit`'s steps: the admit, the search with no lock, the write-back.
    let found = work.remove(0).search();
    let admitted = host.clip_revision();
    host.apply_relink(found);
    assert!(
        host.project().missing_audio().is_empty(),
        "the fixture's sample was meant to be found on the host"
    );
    assert_ne!(
        host.clip_revision(),
        admitted,
        "⛔ a peer's sample was found on this machine and the revision stayed where it was \
         — the page goes on drawing the clip as missing"
    );
    assert_eq!(
        host.arrangement_view().clip_revision,
        host.clip_revision(),
        "the view the seam answers with carries the session's revision"
    );
}

#[test]
fn a_project_that_replaces_another_is_a_revision_of_its_own() {
    // ⛔ New, Open and a room's snapshot replace the project wholesale. ▶ Two
    // template projects hold no clip operation at all, so a revision taken from
    // the log alone would read the same for both and a detached window would
    // keep the first one's clips.
    let mut session = fresh();
    let first = revision(&session);
    session.start_over(&Template::factory(), 10);
    moved(&first, &session, "File ▸ New");
    assert_ne!(revision(&fresh()), revision(&fresh()));
}
