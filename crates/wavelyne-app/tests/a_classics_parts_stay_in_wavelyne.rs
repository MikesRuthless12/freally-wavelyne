//! ⛔⛔ **A CLASSIC'S PARTS STAY IN WAVELYNE — ONLY ITS CHORDS MAY BE DRAGGED
//! OUT** — FR-118, TASK-408 (`@classics.locked`).
//!
//! Handscore's melody check (`wavelyne_score::matching::check`) names the parts
//! of a public-domain classic that may not leave the app: its melody, counter
//! and bass. The lessons page offers the drag of the chords alone — and here the
//! tracks a classic lands carry that mark themselves, so **every** door
//! Wavelyne drags a track out through (`dragout::midi`, `dragout::audio`,
//! `dragout::tracks_to_start`: the arrangement's handle, a track's, the Sheets
//! tray's grip and *Drag all*) refuses all but the chords, saying why — as a
//! project or in a lesson's scratch, after a save and a reopen, and across undo
//! and redo.

use wavelyne_app::dragout::{self, Subject};
use wavelyne_app::exporting::ExportSettings;
use wavelyne_app::mixer::Projection;
use wavelyne_app::score::lessons::Played;
use wavelyne_app::score::{Bridge, Desk};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_audio::mixer::{Mixer, NoVoices};
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AuthorId, Project, TrackId, TrackKind};
use serde_json::{json, Value};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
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

/// The shipped bridge over a desk in a folder of the test's own.
fn bridge(name: &str) -> (Bridge, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "wavelyne-classic-lock-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("a scratch folder: {error}"));
    let desk = Desk::at(
        Some(dir.join("Freally Wavelyne")),
        None,
        Box::new(Played::default()),
    );
    (Bridge::with_desk(desk), dir)
}

fn ask(bridge: &Bridge, session: &mut Session, command: &str, args: Option<Value>) -> Value {
    let mut body = json!({ "id": 3, "command": command });
    if let Some(args) = args {
        body["args"] = args;
    }
    let answer = bridge.handle(
        body.to_string().as_bytes(),
        session,
        &Observed::default(),
        1_000,
    );
    let reply = serde_json::to_value(&answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    assert!(reply.get("error").is_none(), "{command} refused: {reply}");
    reply["ok"].clone()
}

/// The tracks a classic made, by part name.
fn made(opened: &Value) -> Vec<(TrackId, String)> {
    opened["tracks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let id = t["id"]
                .as_str()
                .and_then(TrackId::parse)
                .unwrap_or_else(|| panic!("a track id: {t}"));
            (id, t["name"].as_str().unwrap_or_default().to_owned())
        })
        .collect()
}

/// ⛔ Whether a MIDI drag of `subject` is refused as a classic's.
fn midi_refused(project: &Project, subject: &Subject) -> bool {
    match dragout::midi(project, subject) {
        Ok(_) => false,
        Err(error) => {
            let said = error.to_string();
            assert!(
                said.contains("only a classic's chords"),
                "refused, but not saying why: {said}"
            );
            true
        }
    }
}

/// Every made track but the chords refused, the chords let go, the whole
/// arrangement refused.
fn only_the_chords_leave(project: &Project, made: &[(TrackId, String)]) {
    assert!(made.len() >= 2, "a classic of parts: {made:?}");
    for (id, name) in made {
        let refused = midi_refused(project, &Subject::Tracks(vec![*id]));
        if name == "chords" {
            assert!(!refused, "⛔ a classic's chords may be dragged out");
        } else {
            assert!(refused, "⛔ the classic's {name} left through a drag");
        }
    }
    assert!(
        midi_refused(project, &Subject::Arrangement),
        "⛔ the whole arrangement carried the classic's melody out"
    );
    let picked: Vec<TrackId> = made.iter().map(|(id, _)| *id).collect();
    assert!(
        midi_refused(project, &Subject::Tracks(picked)),
        "⛔ a selection carried the classic's melody out with its chords"
    );
}

fn melody(made: &[(TrackId, String)]) -> TrackId {
    made.iter()
        .find(|(_, name)| name == "melody")
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("a melody: {made:?}"))
}

/// ⛔ FR-118: opened as a project, every drag-out door refuses all but the
/// classic's chords — MIDI and audio — saying why.
#[test]
fn a_classic_opened_as_a_project_lets_only_its_chords_out() {
    let (bridge, dir) = bridge("project");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let made = made(&opened);
    only_the_chords_leave(session.project(), &made);

    // ⛔ The audio door too, refused before a sample is rendered.
    let project = session.project().clone();
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(&project, &mut mixer);
    let rendering = dragout::Session {
        project: &project,
        mixer: &mixer,
        projection: &projection,
    };
    let melody = melody(&made);
    let started = dragout::tracks_to_start(rendering, &Subject::Tracks(vec![melody]));
    assert!(
        started.is_err(),
        "⛔ an audio drag of the classic's melody would start its plugins"
    );
    let rendered = dragout::audio(
        rendering,
        &Subject::Tracks(vec![melody]),
        &ExportSettings::default(),
        &mut NoVoices,
        &|_, _| true,
    );
    match rendered {
        Ok(_) => panic!("⛔ the classic's melody left as audio"),
        Err(error) => assert!(
            error.to_string().contains("only a classic's chords"),
            "{error}"
        ),
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ The mark is the track's own: it survives a save and a reopen, an undo of
/// a later edit, and an undo and redo of the classic itself.
#[test]
fn the_mark_survives_a_save_an_undo_and_a_redo() {
    let (bridge, dir) = bridge("kept");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let made = made(&opened);
    let melody = melody(&made);

    // A later edit of the track, undone.
    session
        .commit(ops::rename_track(melody, "my tune"), 2)
        .unwrap_or_else(|error| panic!("a rename: {error}"));
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![melody])),
        "⛔ renamed, the classic's melody left"
    );
    session.undo(3).expect("an undo").expect("one step");
    assert!(midi_refused(
        session.project(),
        &Subject::Tracks(vec![melody])
    ));

    // The classic undone and redone.
    session.undo(4).expect("an undo").expect("one step");
    assert!(
        session.project().track(melody).is_none(),
        "the classic undone"
    );
    session.redo(5).expect("a redo").expect("one step");
    only_the_chords_leave(session.project(), &made);

    // Saved and opened again.
    let bytes = wavelyne_project::file::to_bytes(session.project(), &serde_json::Map::new());
    let reopened = wavelyne_project::file::from_bytes(&bytes)
        .unwrap_or_else(|error| panic!("the file reads back: {error}"))
        .project;
    only_the_chords_leave(&reopened, &made);
    let _ = std::fs::remove_dir_all(dir);
}

/// `session` with a new track of `kind` named `name`: its id.
fn new_track(session: &mut Session, kind: TrackKind, name: &str) -> TrackId {
    session
        .commit(ops::add_new_track(kind, name), 2)
        .unwrap_or_else(|error| panic!("a track: {error}"));
    session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.name == name)
        .map(|track| track.id)
        .unwrap_or_else(|| panic!("{name} is in the project"))
}

/// The tracks an audio drag of `subject` would start, or why it is refused.
fn audio_drag(project: &Project, subject: &Subject) -> Result<(), String> {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let rendering = dragout::Session {
        project,
        mixer: &mixer,
        projection: &projection,
    };
    dragout::tracks_to_start(rendering, subject).map_err(|error| error.to_string())?;
    dragout::audio(
        rendering,
        subject,
        &ExportSettings::default(),
        &mut NoVoices,
        &|_, _| true,
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

/// ⛔ 425.2 (A-R): a group's stem is its tracks soloed — so a group holding a
/// classic's melody would carry it out as audio. Refused, saying why; a group
/// holding only the chords still leaves.
#[test]
fn a_group_holding_a_classics_part_does_not_carry_it_out() {
    let (bridge, dir) = bridge("group");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let made = made(&opened);
    let melody = melody(&made);
    let chords = made
        .iter()
        .find(|(_, name)| name == "chords")
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("the chords: {made:?}"));
    let tune_bus = new_track(&mut session, TrackKind::Group, "Tune bus");
    let chord_bus = new_track(&mut session, TrackKind::Group, "Chord bus");
    for (track, bus) in [(melody, tune_bus), (chords, chord_bus)] {
        let gesture = ops::set_track_parent(session.project(), track, Some(bus))
            .unwrap_or_else(|| panic!("into its bus"));
        session
            .commit(gesture, 3)
            .unwrap_or_else(|error| panic!("grouped: {error}"));
    }
    match audio_drag(session.project(), &Subject::Tracks(vec![tune_bus])) {
        Ok(()) => panic!("⛔ the classic's melody left as its group's stem"),
        Err(said) => assert!(said.contains("only a classic's chords"), "{said}"),
    }
    audio_drag(session.project(), &Subject::Tracks(vec![chord_bus]))
        .unwrap_or_else(|said| panic!("⛔ a group of the chords alone may leave: {said}"));
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ 425.2 (A-R): a classic's clip copied onto another track (Ctrl-drag,
/// `ops::duplicate_clips`) plays the classic's own pattern — the track it sits
/// on carries the melody out, and is refused as the classic's own is.
#[test]
fn a_classics_clip_copied_to_another_track_does_not_carry_it_out() {
    let (bridge, dir) = bridge("copied");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let melody = melody(&made(&opened));
    let clip = session
        .project()
        .clips_on(melody)
        .first()
        .map(|clip| clip.id)
        .unwrap_or_else(|| panic!("the melody has a clip"));
    let other = new_track(&mut session, TrackKind::Midi, "My lead");
    let copy = ops::duplicate_clips(session.project(), &[(clip, other, 0)]);
    session
        .commit(copy, 3)
        .unwrap_or_else(|error| panic!("copied: {error}"));
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![other])),
        "⛔ a copy of the classic's melody left through another track"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔⛔ 425.2 follow-up (AR12): **the lock follows the material.** ▶ The mark
/// was on the tracks a classic lands, so the classic's clip MOVED to another
/// track (`ops::move_clips_to`) left with that track — nothing marked the
/// notes. ⛔ The patterns a classic lands carry its title too, so the track
/// playing one is refused wherever it sits: as MIDI and as audio, with the
/// classic's own track gone, after *Make unique*, and after a save and a
/// reopen.
#[test]
fn a_classics_clip_moved_to_another_track_does_not_carry_it_out() {
    let (bridge, dir) = bridge("moved");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let melody = melody(&made(&opened));
    let lead = new_track(&mut session, TrackKind::Midi, "Lead");
    let moves: Vec<_> = session
        .project()
        .clips_on(melody)
        .iter()
        .map(|clip| (clip.id, lead, clip.start_tick))
        .collect();
    assert!(!moves.is_empty(), "the melody has a clip");
    let moved = ops::move_clips_to(session.project(), &moves);
    session
        .commit(moved, 3)
        .unwrap_or_else(|error| panic!("moved: {error}"));
    assert!(
        session.project().clips_on(melody).is_empty(),
        "every clip of the melody moved off its track"
    );
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![lead])),
        "⛔ moved to another track, the classic's melody left with it"
    );
    match audio_drag(session.project(), &Subject::Tracks(vec![lead])) {
        Ok(()) => panic!("⛔ moved to another track, the classic's melody left as audio"),
        Err(said) => assert!(said.contains("only a classic's chords"), "{said}"),
    }

    // ⛔ The classic's own track removed: the notes are still the classic's.
    let removed = ops::remove_track(session.project(), melody);
    session
        .commit(removed, 4)
        .unwrap_or_else(|error| panic!("removed: {error}"));
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![lead])),
        "⛔ with the classic's own track gone, its melody left"
    );

    // ⛔ Made unique: the same notes are the same material.
    let clip = session
        .project()
        .clips_on(lead)
        .first()
        .map(|clip| clip.id)
        .unwrap_or_else(|| panic!("the lead has the clip"));
    let unique = ops::make_clip_unique(session.project(), clip)
        .unwrap_or_else(|| panic!("the clip can be made unique"));
    session
        .commit(unique, 5)
        .unwrap_or_else(|error| panic!("made unique: {error}"));
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![lead])),
        "⛔ made unique, the classic's melody left"
    );

    // ⛔ Saved and opened again.
    let bytes = wavelyne_project::file::to_bytes(session.project(), &serde_json::Map::new());
    let reopened = wavelyne_project::file::from_bytes(&bytes)
        .unwrap_or_else(|error| panic!("the file reads back: {error}"))
        .project;
    assert!(
        midi_refused(&reopened, &Subject::Tracks(vec![lead])),
        "⛔ saved and reopened, the classic's moved melody left"
    );
    assert!(
        midi_refused(&reopened, &Subject::Arrangement),
        "⛔ the whole arrangement carried the moved melody out"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// `track` taking its notes from `from` (`TrackInput::notes_from`), committed.
fn route(session: &mut Session, track: TrackId, from: TrackId) {
    let mut routed = session
        .project()
        .track(track)
        .cloned()
        .unwrap_or_else(|| panic!("the track to route"));
    routed.input.notes_from = Some(from);
    session
        .commit(ops::replace_track(routed), 3)
        .unwrap_or_else(|error| panic!("routed: {error}"));
}

/// ⛔⛔ 425.2's last batch (AR1''): **notes routed through another track still
/// carry the classic's melody.** ▶ A track playing another's notes plays what
/// THAT track is fed as well — the engine merges a routed part into a track's
/// own before its note chain and publishes the chain's output — so X taking its
/// notes from Y, and Y from the classic's melody, plays the melody. The drag
/// followed one hop, and X's stem carried the melody out as audio. ⛔ Followed
/// to the end of the chain — and a circle of routes, which a file can hold,
/// still ends.
#[test]
fn notes_routed_through_another_track_do_not_carry_a_classic_out() {
    let (bridge, dir) = bridge("routed");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let melody = melody(&made(&opened));
    let relay = new_track(&mut session, TrackKind::Midi, "Relay");
    let voice = new_track(&mut session, TrackKind::Midi, "Voice");
    route(&mut session, relay, melody);
    route(&mut session, voice, relay);
    match audio_drag(session.project(), &Subject::Tracks(vec![voice])) {
        Ok(()) => panic!("⛔ the classic's melody left as audio, routed through another track"),
        Err(said) => assert!(said.contains("only a classic's chords"), "{said}"),
    }
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![voice])),
        "⛔ a track two routes from the classic's melody was let out"
    );

    // ⚠ Two tracks routed at each other: the walk ends, and neither is the
    // classic's.
    let ping = new_track(&mut session, TrackKind::Midi, "Ping");
    let pong = new_track(&mut session, TrackKind::Midi, "Pong");
    route(&mut session, ping, pong);
    route(&mut session, pong, ping);
    let project = session.project().clone();
    let (told, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = told.send(dragout::midi(&project, &Subject::Tracks(vec![ping])));
    });
    match answer.recv_timeout(std::time::Duration::from_secs(10)) {
        // ⚠ Not refused as the classic's: refused only for holding no notes.
        Ok(kept) => assert!(
            matches!(kept, Err(dragout::DragError::NoNotes)),
            "two tracks routed at each other carry no classic: {kept:?}"
        ),
        Err(_) => panic!("⛔ a circle of routed notes was walked forever"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A render of a clip, as `clip_to_audio` hands one over.
fn rendered(name: &str) -> wavelyne_project::source::AudioSource {
    wavelyne_project::source::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: name.to_owned(),
        path: None,
        embedded: true,
        channels: 2,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

/// The track of `kind` the last commit of `session` added: one `before` did
/// not hold.
fn added(session: &Session, before: &[TrackId], kind: TrackKind) -> TrackId {
    session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.kind == kind && !before.contains(&track.id))
        .map(|track| track.id)
        .unwrap_or_else(|| panic!("a new {kind:?} track"))
}

/// ⛔⛔ 425.2's last batch (AR12''): **a classic's melody converted is still
/// the classic's.** ▶ *Convert to audio* landed the melody's render on a new
/// track nothing marked — or on one of the producer's own — and the audio left
/// through its handle; *Convert to MIDI* of that audio made a pattern nothing
/// marked. ⛔ The result lands on a track marked with the classic, in the same
/// gesture — beside the notes, and replacing them — and the notes heard back
/// out of its audio are the classic's pattern.
#[test]
fn a_classics_melody_converted_to_audio_and_back_does_not_carry_it_out() {
    use wavelyne_project::convert::{
        audio_to_midi, midi_to_audio, midi_to_audio_replacing, Beside, Heard,
    };
    let (bridge, dir) = bridge("converted");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    let melody = melody(&made(&opened));
    let clip = session
        .project()
        .clips_on(melody)
        .first()
        .map(|clip| clip.id)
        .unwrap_or_else(|| panic!("the melody has a clip"));

    // Beside the notes, on a new track.
    let before: Vec<TrackId> = session.project().tracks().iter().map(|t| t.id).collect();
    let beside = midi_to_audio(
        session.project(),
        clip,
        rendered("Melody"),
        Beside::NewTrack,
    )
    .unwrap_or_else(|refusal| panic!("converts: {refusal:?}"));
    session
        .commit(beside, 3)
        .unwrap_or_else(|error| panic!("converted: {error}"));
    let rendered_on = added(&session, &before, TrackKind::Audio);
    match audio_drag(session.project(), &Subject::Tracks(vec![rendered_on])) {
        Ok(()) => panic!("⛔ the classic's melody, converted to audio, left as audio"),
        Err(said) => assert!(said.contains("only a classic's chords"), "{said}"),
    }

    // ⛔ On a track of the producer's own: that track is the classic's now.
    let mine = new_track(&mut session, TrackKind::Audio, "My audio");
    let onto = midi_to_audio(
        session.project(),
        clip,
        rendered("Melody"),
        Beside::Track(mine),
    )
    .unwrap_or_else(|refusal| panic!("converts: {refusal:?}"));
    session
        .commit(onto, 4)
        .unwrap_or_else(|error| panic!("converted: {error}"));
    match audio_drag(session.project(), &Subject::Tracks(vec![mine])) {
        Ok(()) => panic!("⛔ the classic's melody, converted onto my track, left as audio"),
        Err(said) => assert!(said.contains("only a classic's chords"), "{said}"),
    }

    // ⛔ Back to MIDI: the notes heard in the classic's audio are its pattern.
    let audio_clip = session
        .project()
        .clips_on(rendered_on)
        .first()
        .map(|clip| clip.id)
        .unwrap_or_else(|| panic!("the render landed"));
    let before: Vec<TrackId> = session.project().tracks().iter().map(|t| t.id).collect();
    let heard = [Heard {
        start: 0.0,
        duration: 0.5,
        key: 64,
        velocity: 100,
    }];
    let back = audio_to_midi(session.project(), audio_clip, &heard, Beside::NewTrack)
        .unwrap_or_else(|refusal| panic!("converts back: {refusal:?}"));
    session
        .commit(back, 5)
        .unwrap_or_else(|error| panic!("converted back: {error}"));
    let heard_on = added(&session, &before, TrackKind::Midi);
    assert!(
        midi_refused(session.project(), &Subject::Tracks(vec![heard_on])),
        "⛔ the classic's melody, converted to audio and back, left as MIDI"
    );

    // ⛔ Replacing the notes: the audio is the classic's all the same.
    let before: Vec<TrackId> = session.project().tracks().iter().map(|t| t.id).collect();
    let replaced = midi_to_audio_replacing(
        session.project(),
        clip,
        rendered("Melody"),
        Beside::NewTrack,
    )
    .unwrap_or_else(|refusal| panic!("bounces: {refusal:?}"));
    session
        .commit(replaced, 6)
        .unwrap_or_else(|error| panic!("bounced: {error}"));
    let bounced_on = added(&session, &before, TrackKind::Audio);
    match audio_drag(session.project(), &Subject::Tracks(vec![bounced_on])) {
        Ok(()) => panic!("⛔ the classic's melody, bounced in place of its notes, left as audio"),
        Err(said) => assert!(said.contains("only a classic's chords"), "{said}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// ⛔ Opened as lesson material, the lesson's own project holds the same mark.
#[test]
fn a_classic_in_a_lesson_lets_only_its_chords_out() {
    let (bridge, dir) = bridge("lesson");
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    ask(&bridge, &mut session, "lessons_enter", None);
    let opened = ask(
        &bridge,
        &mut session,
        "classic_load",
        Some(json!({ "id": "ode-to-joy" })),
    );
    assert_eq!(opened["asLesson"], true);
    only_the_chords_leave(session.project(), &made(&opened));
    ask(&bridge, &mut session, "lessons_exit", None);
    let _ = std::fs::remove_dir_all(dir);
}
