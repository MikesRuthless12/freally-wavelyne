//! ⛔⛔ **THE STAGE FOLLOWS ONE MIDI TRACK: `stage_get`** — Phase M3, TASK-372
//! (PRD FR-092: *"the stage's note at a tick equals the track's"*).
//!
//! The page names a track; the bridge answers that track as the song the stage
//! plays — its notes where its clips play them, the hands' plan for them, and
//! what stands. ▶ Every case below asks through the shipped bridge, the page's
//! own envelope in and its JSON out.
//!
//! ⚠ **The tempo map moves no note.** A note is a tick here and a tick on the
//! transport, so the fixture changes tempo mid-song and the notes are compared
//! tick for tick: the page times them (`src/stage/time.ts`, held by
//! `time.test.ts` through a tempo change and a brace).
//!
//! ⛔ **What stands** (TASK-373 to TASK-375): each of the factory's four
//! pianos, four guitars and three basses as itself, the Electric Guitar
//! through an Wavelyne Guitar Amp as the Overdriven or the Distortion Guitar, the grand
//! for anything else — or the stage header's `instrument`; a guitar's *Plays*
//! (`plays`) and a bass guitar's `strings`, each part of the song's id.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};
use wavelyne_app::clipwindow::placed_notes;
use wavelyne_app::score::{keys, Bridge};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::id::DeviceId;
use wavelyne_project::project::{TempoCurve, TempoMark};
use wavelyne_project::source::MidiSource;
use wavelyne_project::template::Template;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};
use wavelyne_score::edit::MAX_NOTES;
use wavelyne_score::model::MAX_DRUM_HITS;

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_studio as _;

const BAR: u64 = 3840;

fn session() -> Session {
    Session::new(AuthorId::new(), &Template::factory(), 0, None)
}

fn commit(session: &mut Session, gesture: ops::Gesture) {
    if let Err(error) = session.commit(gesture, 1) {
        panic!("the fixture's gesture did not commit: {error}");
    }
}

/// One request through the shipped bridge, the whole response as JSON.
fn ask_with(session: &mut Session, args: Option<Value>) -> Value {
    let body = match args {
        Some(args) => json!({ "id": 7, "command": "stage_get", "args": args }),
        None => json!({ "id": 7, "command": "stage_get" }),
    };
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        session,
        &Observed::default(),
        1,
    );
    assert!(!answer.committed, "stage_get only reads");
    serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"))
}

/// `stage_get` for `track`, answered (`known`: the revision the page holds).
fn follow(session: &mut Session, track: TrackId, known: Option<&str>) -> Value {
    let mut args = json!({ "trackId": track.to_string() });
    if let Some(known) = known {
        args["known"] = json!(known);
    }
    let reply = ask_with(session, Some(args));
    assert!(
        reply.get("error").is_none(),
        "stage_get was refused: {reply}"
    );
    reply["ok"].clone()
}

/// A MIDI track named `name` with one pattern of `notes` (`(tick, pitch)`, a
/// quarter long) placed at `at` for a bar, as a drum kit when `kit`.
fn midi_track(
    session: &mut Session,
    name: &str,
    kit: bool,
    at: u64,
    notes: &[(u64, u8)],
) -> TrackId {
    let mut track = Track::new(TrackKind::Midi, name);
    track.drum_kit = kit;
    let id = track.id;
    commit(session, ops::add_track(track));
    place(session, id, name, at, notes);
    id
}

/// One more pattern of `notes` on `track`, placed at `at` for a bar.
fn place(session: &mut Session, track: TrackId, name: &str, at: u64, notes: &[(u64, u8)]) {
    let mut pattern = MidiSource::empty(name, BAR);
    let source = pattern.id;
    for &(start, pitch) in notes {
        let note = ops::note(AuthorId::nil(), start, 480, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(session, ops::add_midi_source(pattern));
    commit(session, ops::place_pattern(track, source, at, BAR, name));
}

/// A note's `field`, a whole number.
fn whole(note: &Value, field: &str) -> u64 {
    note[field]
        .as_u64()
        .unwrap_or_else(|| panic!("{field} is a whole number: {note}"))
}

/// The pitches sounding at `tick` in the answer's one part.
fn stage_sounds(song: &Value, tick: u64) -> BTreeSet<u64> {
    song["arrangement"]["parts"][0]["notes"]
        .as_array()
        .unwrap_or_else(|| panic!("one part with notes: {song}"))
        .iter()
        .filter(|n| {
            let on = whole(n, "startTick");
            on <= tick && tick < on + whole(n, "lenTicks")
        })
        .map(|n| whole(n, "pitch"))
        .collect()
}

/// ⛔ **The track's own answer**: the pitches its clips play at `tick`, by the
/// rule every reader asks (`clipwindow::placed_notes`).
fn track_sounds(session: &Session, track: TrackId, tick: u64) -> BTreeSet<u64> {
    let project = session.project();
    project
        .clips_on(track)
        .into_iter()
        .flat_map(|clip| placed_notes(project, clip))
        .filter(|placed| placed.on_tick <= tick && tick < placed.off_tick)
        .map(|placed| u64::from(placed.pitch))
        .collect()
}

#[test]
fn the_stages_note_at_a_tick_is_the_tracks_through_a_tempo_change() {
    let mut session = session();
    let mark = |tick: u64, bpm: f64| TempoMark {
        tick,
        bpm,
        curve: TempoCurve::Instant,
    };
    // ⛔ Half the tempo from bar 2: a tick is a tick on both sides of it.
    commit(
        &mut session,
        ops::set_tempo_map(vec![mark(0, 120.0), mark(BAR, 60.0)]),
    );
    // Another track the stage is not following, and before it in the order.
    midi_track(&mut session, "Pad", false, 0, &[(0, 48), (1920, 50)]);
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60), (960, 64)]);
    // Bar 2: the same notes, the placement a fourth up.
    place(
        &mut session,
        keys,
        "Up",
        BAR,
        &[(0, 60), (960, 64), (2880, 67)],
    );
    // Bar 3: a clip muted — it plays nothing.
    place(&mut session, keys, "Muted", 2 * BAR, &[(0, 72)]);
    // Bar 4: trimmed from the left past its first note.
    place(
        &mut session,
        keys,
        "Trimmed",
        3 * BAR,
        &[(0, 55), (1920, 57)],
    );
    let clips: Vec<_> = session
        .project()
        .clips_on(keys)
        .into_iter()
        .map(|clip| (clip.id, clip.start_tick))
        .collect();
    let at = |start: u64| {
        clips
            .iter()
            .find(|(_, tick)| *tick == start)
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("a clip at {start}"))
    };
    commit(&mut session, ops::transpose_clip(at(BAR), 5));
    commit(&mut session, ops::set_clip_muted(at(2 * BAR), true));
    let trim = ops::trim_clip(
        session.project(),
        at(3 * BAR),
        3 * BAR + 960,
        BAR - 960,
        960,
    );
    commit(&mut session, trim);

    let answer = follow(&mut session, keys, None);
    let song = &answer["song"];
    let arrangement = &song["arrangement"];
    // One part, the followed track's, by its own name.
    let parts = arrangement["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1, "one track, one part: {parts:?}");
    assert_eq!(parts[0]["label"], "Keys");
    // ⚠ The opening tempo: the stage times its motions by it, and its notes by
    // their ticks (`src/stage/time.ts`).
    assert_eq!(arrangement["bpm"], 120.0);
    assert_eq!(song["stand"], json!({ "kind": "piano", "piano": "grand" }));

    // ⛔⛔ The Verify: at every tick, a sixteenth apart through the four bars, the
    // stage sounds exactly what the track's clips play.
    for tick in (0..4 * BAR + 240).step_by(240) {
        assert_eq!(
            stage_sounds(song, tick),
            track_sounds(&session, keys, tick),
            "at tick {tick}"
        );
    }
    // And the transposition, the mute and the trim each really were exercised.
    assert_eq!(stage_sounds(song, BAR), BTreeSet::from([65]));
    assert!(stage_sounds(song, 2 * BAR).is_empty(), "the muted clip");
    assert!(stage_sounds(song, 3 * BAR).is_empty(), "trimmed away");
    assert_eq!(stage_sounds(song, 3 * BAR + 1920), BTreeSet::from([57]));

    // ⛔ The hands play every one of those notes: a finger each, none left over.
    let notes: BTreeSet<(u64, u64)> = parts[0]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["startTick"].as_u64().unwrap(),
                n["pitch"].as_u64().unwrap(),
            )
        })
        .collect();
    let fingered: BTreeSet<(u64, u64)> = song["handPlan"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["startTick"].as_u64().unwrap(),
                e["pitch"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(fingered, notes, "every note fingered");
    assert_eq!(song["handPlan"]["unreachable"], json!([]));
    assert_eq!(song["handPlan"]["arrangementId"], arrangement["id"]);
    assert_eq!(answer["revision"], arrangement["id"]);
}

#[test]
fn a_drum_kit_track_stands_the_kit_and_its_drummer_plays_it() {
    let mut session = session();
    let drums = midi_track(
        &mut session,
        "Drums",
        true,
        0,
        &[(0, 36), (960, 38), (1920, 36), (2880, 38)],
    );
    let answer = follow(&mut session, drums, None);
    let song = &answer["song"];
    assert_eq!(song["stand"], json!({ "kind": "kit", "leftHanded": false }));
    // ⚠ A kit's pitches are voices, not notes: its hits are the drums, and no part.
    assert_eq!(song["arrangement"]["parts"], json!([]));
    let hits: Vec<(u64, u64)> = song["arrangement"]["drums"]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["startTick"].as_u64().unwrap(),
                n["pitch"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(hits, vec![(0, 36), (960, 38), (1920, 36), (2880, 38)]);
    // ⛔ The kit's own plan: a limb and a stroke for every hit.
    let strokes = song["handPlan"]["kit"]["events"].as_array().unwrap();
    assert_eq!(strokes.len(), 4, "{strokes:?}");
    assert_eq!(song["handPlan"]["events"], json!([]), "no keyboard plan");
}

#[test]
fn a_track_that_is_not_midi_is_nothing_to_follow() {
    let mut session = session();
    let audio = Track::new(TrackKind::Audio, "Vox");
    let vox = audio.id;
    commit(&mut session, ops::add_track(audio));
    let nothing = json!({ "revision": null, "song": null });
    assert_eq!(follow(&mut session, vox, None), nothing);
    // A track the project does not have (deleted, or another project's).
    assert_eq!(follow(&mut session, TrackId::new(), None), nothing);
    // ⚠ An empty MIDI track IS one to follow: its instrument stands, at rest.
    let empty = midi_track(&mut session, "Empty", false, 0, &[]);
    let answer = follow(&mut session, empty, None);
    assert_eq!(
        answer["song"]["arrangement"]["parts"][0]["notes"],
        json!([])
    );
    assert_eq!(answer["song"]["stand"]["kind"], "piano");
}

#[test]
fn what_is_not_a_track_id_is_refused() {
    let mut session = session();
    for args in [
        None,
        Some(json!({})),
        Some(json!({ "trackId": "not a uuid" })),
        Some(json!({ "trackId": 7 })),
        Some(json!({ "trackId": TrackId::new().to_string(), "known": 3 })),
        Some(json!({ "trackId": TrackId::new().to_string(), "extra": true })),
    ] {
        let reply = ask_with(&mut session, args.clone());
        assert_eq!(
            reply["error"],
            json!({ "key": keys::BAD_ARGS, "args": { "command": "stage_get" } }),
            "{args:?}"
        );
    }
}

#[test]
fn the_same_song_is_not_planned_or_sent_twice() {
    let mut session = session();
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let first = follow(&mut session, keys, None);
    let revision = first["revision"].as_str().unwrap().to_owned();
    // ⛔ The page holds it: answered by name alone.
    let again = follow(&mut session, keys, Some(&revision));
    assert_eq!(again, json!({ "revision": revision, "song": null }));
    // ⚠ A fader moves the session's serial and not the song.
    commit(&mut session, ops::set_track_gain(keys, -6.0));
    let faded = follow(&mut session, keys, Some(&revision));
    assert_eq!(
        faded["revision"],
        revision.as_str(),
        "a fader is not a new song"
    );
    // A note is.
    place(&mut session, keys, "More", BAR, &[(0, 64)]);
    let edited = follow(&mut session, keys, Some(&revision));
    assert_ne!(edited["revision"], revision.as_str());
    assert_eq!(edited["song"]["arrangement"]["id"], edited["revision"]);
    assert_eq!(
        edited["song"]["arrangement"]["parts"][0]["notes"][1]["pitch"],
        64
    );
    // ⚠ And two tracks with the same notes are two songs.
    let twin = midi_track(&mut session, "Twin", false, 0, &[(0, 60)]);
    assert_ne!(
        follow(&mut session, twin, None)["revision"],
        first["revision"]
    );
}

/// `(tick, pitch)` for `count` notes a bar can hold, one a pitch a moment: from
/// tick 0 up a `step`-tick grid, `pitches` keys at each moment.
fn wall(count: usize, step: u64, pitches: std::ops::Range<u8>) -> Vec<(u64, u8)> {
    (0..)
        .flat_map(|at: u64| pitches.clone().map(move |pitch| (at * step, pitch)))
        .take(count)
        .collect()
}

/// ⛔⛔ **R1-5 (the M3 review): THE PLAN RUNS UNDER THE SESSION'S LOCK, SO A
/// TRACK PAST THE STAGE'S BOUND IS REFUSED BEFORE ANYTHING IS PLANNED** —
/// Handscore's own bounds: [`MAX_NOTES`] a part, [`MAX_DRUM_HITS`] a kit. The
/// page is told how many and how many the stage plays (`tooMany`), and says so.
#[test]
fn a_track_past_the_stages_bound_is_refused_before_it_is_planned() {
    let mut session = session();
    // 64 moments a bar on 80 keys: 5,120 notes, a thousand past the bound.
    let keys = midi_track(&mut session, "Wall", false, 0, &wall(5120, 60, 21..101));
    let answer = follow(&mut session, keys, None);
    let revision = answer["revision"]
        .as_str()
        .unwrap_or_else(|| panic!("a refusal names its song: {answer}"))
        .to_owned();
    assert_eq!(
        answer,
        json!({
            "revision": revision,
            "song": null,
            "tooMany": { "notes": 5120, "most": MAX_NOTES },
        })
    );
    // ⚠ Held by name like any song: asked again, the page keeps what it holds.
    assert_eq!(
        follow(&mut session, keys, Some(&revision)),
        json!({ "revision": revision, "song": null })
    );
    // ⛔ A kit's bound is its own: past it, refused the same way.
    let hits = MAX_DRUM_HITS + 1;
    let kit = midi_track(&mut session, "Roll", true, 0, &wall(hits, 2, 0..128));
    let answer = follow(&mut session, kit, None);
    assert_eq!(
        answer["tooMany"],
        json!({ "notes": hits, "most": MAX_DRUM_HITS })
    );
    assert_eq!(answer["song"], Value::Null);
}

// ── The pianos — TASK-373 ────────────────────────────────────────────────────

/// ⛔ Stock device `type_id` put on `track`'s chain at `at`, in `domain`, switched
/// on or off, its controls `params` (none: their defaults) — the way the
/// browser puts one there (`chain::add_device`).
fn add_stock(
    session: &mut Session,
    track: TrackId,
    type_id: &str,
    domain: Domain,
    enabled: bool,
    params: Vec<f64>,
    at: usize,
) {
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain,
        enabled,
        params,
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let Some(on) = session.project().track(track) else {
        panic!("the fixture's track is in the project");
    };
    match wavelyne_project::chain::add_device(on, device, at) {
        Ok(gesture) => commit(session, gesture),
        Err(refusal) => panic!("the chain refused {type_id}: {refusal:?}"),
    }
}

/// ⛔ `type_id` in `track`'s instrument slot, switched on or off.
fn instrument(session: &mut Session, track: TrackId, type_id: &str, enabled: bool) {
    assert!(
        wavelyne_dsp::secretarium::find(type_id).is_some(),
        "{type_id} is one of the factory library's"
    );
    add_stock(
        session,
        track,
        type_id,
        Domain::Instrument,
        enabled,
        Vec::new(),
        0,
    );
}

/// `stage_get` for `track` with the producer's `instrument` (the stage's own id,
/// the instrument's asset: `honkytonk`, `slapBass`), answered.
fn follow_as(session: &mut Session, track: TrackId, instrument: &str) -> Value {
    follow_with(session, track, json!({ "instrument": instrument }))
}

/// `stage_get` for `track` with `more` arguments beside its id, answered.
fn follow_with(session: &mut Session, track: TrackId, more: Value) -> Value {
    let mut args = json!({ "trackId": track.to_string() });
    if let (Some(args), Some(more)) = (args.as_object_mut(), more.as_object()) {
        args.extend(more.clone());
    }
    let reply = ask_with(session, Some(args));
    assert!(
        reply.get("error").is_none(),
        "stage_get was refused: {reply}"
    );
    reply["ok"].clone()
}

/// The refusal `stage_get` answers a question it cannot take.
fn refused() -> Value {
    json!({ "key": keys::BAD_ARGS, "args": { "command": "stage_get" } })
}

#[test]
fn each_piano_stands_for_its_own_instrument() {
    // ⛔ The factory library's four pianos, each by its own model — a variant
    // (`@…`, TASK-361I) is its instrument's. ⚠ The stage's id for the
    // honky-tonk is `honkytonk` (`src/stage/pianos/ids.ts`).
    for (type_id, piano) in [
        ("factory.grandpiano", "grand"),
        ("factory.acousticpiano", "acoustic"),
        ("factory.uprightpiano", "upright"),
        ("factory.honkytonkpiano", "honkytonk"),
        ("factory.uprightpiano@7.2.2.1", "upright"),
    ] {
        let mut session = session();
        let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60), (960, 64)]);
        instrument(&mut session, keys, type_id, true);
        let song = &follow(&mut session, keys, None)["song"];
        assert_eq!(
            song["stand"],
            json!({ "kind": "piano", "piano": piano }),
            "{type_id}"
        );
        // ⚠ The hands are planned for the piano that stands.
        assert_eq!(
            song["handPlan"]["events"].as_array().map(Vec::len),
            Some(2),
            "{type_id}: every note fingered"
        );
    }
}

#[test]
fn any_other_instrument_and_none_stand_the_grand() {
    // ⛔ The grand is the stage's piano for every other melodic track: one
    // with no instrument (it sounds the default grand, `clipconvert::voice_for`),
    // and an upright switched off — which sounds nothing, so it is not the
    // instrument (`clipconvert::instrument_of`). ⚠ A cello and the expansions'
    // Starlight Piano stood the grand until Phase M14.2: since TASK-950 every
    // acoustic instrument stands its own model, and since TASK-951 every synth
    // sound, keys included, the synth keyboard (`a_cello_stands_its_own_model`,
    // `a_synth_keys_sound_stands_the_synth`, below).
    for (type_id, enabled) in [(None, true), (Some("factory.uprightpiano"), false)] {
        let mut session = session();
        let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
        if let Some(type_id) = type_id {
            instrument(&mut session, keys, type_id, enabled);
        }
        assert_eq!(
            follow(&mut session, keys, None)["song"]["stand"],
            json!({ "kind": "piano", "piano": "grand" }),
            "{type_id:?}, on: {enabled}"
        );
    }
}

#[test]
fn a_synth_keys_sound_stands_the_synth() {
    // ⛔ Phase M14.2 (TASK-951): an expansion's keys sound, which no modelled engine
    // plays, stands the synth keyboard, never the grand.
    let mut session = session();
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    instrument(&mut session, keys, "factory.pianostarlight", true);
    assert_eq!(
        follow(&mut session, keys, None)["song"]["stand"],
        json!({ "kind": "piano", "piano": "synth" })
    );
}

#[test]
fn a_cello_stands_its_own_model() {
    // ⛔ Phase M14.2 (TASK-950, TASK-957): every acoustic instrument stands its own
    // model, a bowed string held and played by its family's touch planner.
    let mut session = session();
    let keys = midi_track(&mut session, "Cello", false, 0, &[(0, 48)]);
    instrument(&mut session, keys, "factory.cello", true);
    assert_eq!(
        follow(&mut session, keys, None)["song"]["stand"],
        json!({ "kind": "touch", "model": "cello", "family": "strings" })
    );
}

#[test]
fn the_producers_instrument_stands_over_the_tracks() {
    let mut session = session();
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    instrument(&mut session, keys, "factory.uprightpiano", true);
    let own = follow(&mut session, keys, None);
    // ⛔ The stage header's choice (`stage_get`'s `instrument`) stands instead…
    let chosen = follow_as(&mut session, keys, "honkytonk");
    assert_eq!(
        chosen["song"]["stand"],
        json!({ "kind": "piano", "piano": "honkytonk" })
    );
    // …and it is another song to the page: the stand is part of its id.
    assert_ne!(chosen["revision"], own["revision"]);
    let revision = chosen["revision"].as_str().unwrap().to_owned();
    let again = ask_with(
        &mut session,
        Some(json!({ "trackId": keys.to_string(), "instrument": "honkytonk", "known": revision })),
    );
    assert_eq!(
        again["ok"]["song"],
        Value::Null,
        "the same choice, the same song"
    );
    // ⚠ Nothing chosen is the instrument's own.
    let null = ask_with(
        &mut session,
        Some(json!({ "trackId": keys.to_string(), "instrument": null })),
    );
    assert_eq!(null["ok"]["revision"], own["revision"]);
    // ⛔ TASK-374/375: any of the stage's instruments, across the families — a
    // piano's track stood as a bass guitar, its hands a bassist's.
    let slapped = follow_as(&mut session, keys, "slapBass");
    assert_eq!(slapped["song"]["stand"]["kind"], "guitar");
    assert_eq!(slapped["song"]["stand"]["card"]["asset"], "slapBass");
    assert_eq!(slapped["song"]["arrangement"]["parts"][0]["kind"], "bass");
    assert_eq!(
        slapped["song"]["handPlan"]["frets"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "the bassist frets the note"
    );
    // ⛔ A drum kit stands the kit whatever is chosen: a kit's voices are not notes.
    let drums = midi_track(&mut session, "Drums", true, 0, &[(0, 36)]);
    for chosen in ["upright", "electric"] {
        assert_eq!(
            follow_as(&mut session, drums, chosen)["song"]["stand"],
            json!({ "kind": "kit", "leftHanded": false })
        );
    }
    // ⛔ Phase M14.2's keys family stands on the stage: a harpsichord is chosen,
    // a keyboard on the piano path (TASK-952).
    assert_eq!(
        follow_as(&mut session, keys, "harpsichord")["song"]["stand"],
        json!({ "kind": "piano", "piano": "harpsichord" })
    );
    // ⛔ An instrument the stage has no model for is refused, never guessed —
    // and `rock` is a model, not an instrument (its two are `overdriven` and
    // `distortion`), nor is `piano` (TASK-373's argument, now `instrument`) taken.
    for asked in [
        json!({ "instrument": "theremin" }),
        json!({ "instrument": "Grand" }),
        json!({ "instrument": "honky-tonk" }),
        json!({ "instrument": "rock" }),
        json!({ "instrument": "pluckBass5" }),
        json!({ "instrument": 3 }),
        json!({ "piano": "grand" }),
    ] {
        let mut args = asked.clone();
        args["trackId"] = json!(keys.to_string());
        assert_eq!(
            ask_with(&mut session, Some(args))["error"],
            refused(),
            "{asked}"
        );
    }
}

// ── The guitars and the basses — TASK-374, TASK-375 ─────────────────────────

/// One Wavelyne Guitar Amp after `track`'s instrument, its Model `model` (0 Crunch, 1
/// High Gain; `None` its default), switched on or off.
fn guitar_amp(session: &mut Session, track: TrackId, model: Option<f64>, enabled: bool) {
    let Some(on) = session.project().track(track) else {
        panic!("the fixture's track is in the project");
    };
    let at = on.chain.devices.len();
    let params = model.map(|model| vec![model, 0.0, 0.0]).unwrap_or_default();
    add_stock(
        session,
        track,
        "guitar_amp",
        Domain::Audio,
        enabled,
        params,
        at,
    );
}

/// The answer's one part's kind: what the instrument plays the track as.
fn plays(song: &Value) -> Value {
    song["arrangement"]["parts"][0]["kind"].clone()
}

/// An E minor chord struck on every beat of a bar, as a guitarist holds it:
/// E2 B2 E3 G3 B3 E4.
const STRUMS: [(u64, u8); 24] = [
    (0, 40),
    (0, 47),
    (0, 52),
    (0, 55),
    (0, 59),
    (0, 64),
    (960, 40),
    (960, 47),
    (960, 52),
    (960, 55),
    (960, 59),
    (960, 64),
    (1920, 40),
    (1920, 47),
    (1920, 52),
    (1920, 55),
    (1920, 59),
    (1920, 64),
    (2880, 40),
    (2880, 47),
    (2880, 52),
    (2880, 55),
    (2880, 59),
    (2880, 64),
];

/// A line: A3 B3 C#4 D4, a beat apart.
const LINE: [(u64, u8); 4] = [(0, 57), (960, 59), (1920, 61), (2880, 62)];

#[test]
fn each_guitar_and_bass_stands_for_its_own_instrument() {
    // ⛔ The factory library's seven, each as itself: the muted guitar on the
    // electric's model, the slap bass on the pluck bass's (InstrumentSpec::model).
    // ⚠ A bass plays the Bass, whatever its track looks like.
    for (type_id, asset, model, strings, part) in [
        ("factory.guitar", "guitar", "guitar", 6, "chords"),
        ("factory.nylonguitar", "nylon", "nylon", 6, "chords"),
        (
            "factory.electricguitar",
            "electric",
            "electric",
            6,
            "chords",
        ),
        ("factory.mutedguitar", "muted", "electric", 6, "chords"),
        ("factory.pluckbass", "pluckBass", "pluckBass", 4, "bass"),
        ("factory.slapbass", "slapBass", "pluckBass", 4, "bass"),
        (
            "factory.uprightbass",
            "uprightBass",
            "uprightBass",
            4,
            "bass",
        ),
        // A variant (TASK-361I) is its instrument's.
        ("factory.nylonguitar@3.1.0.0", "nylon", "nylon", 6, "chords"),
    ] {
        let mut session = session();
        let track = midi_track(&mut session, "Strings", false, 0, &STRUMS);
        instrument(&mut session, track, type_id, true);
        let song = &follow(&mut session, track, None)["song"];
        let stand = &song["stand"];
        assert_eq!(stand["kind"], "guitar", "{type_id}: {stand}");
        assert_eq!(stand["card"]["asset"], asset, "{type_id}");
        assert_eq!(stand["card"]["model"], model, "{type_id}");
        assert_eq!(
            stand["card"]["fretted"]["tuning"].as_array().map(Vec::len),
            Some(strings),
            "{type_id}"
        );
        assert_eq!(plays(song), part, "{type_id}");
        assert_eq!(stand["plays"], part, "{type_id}");
        // ⛔ The hands are planned on its neck: a string and a fret for its notes.
        assert!(
            !song["handPlan"]["frets"].as_array().unwrap().is_empty(),
            "{type_id}: fretted"
        );
        assert_eq!(song["handPlan"]["events"], json!([]), "{type_id}: no keys");
    }
}

#[test]
fn the_electric_through_the_guitar_amp_is_the_overdriven_or_the_distortion_guitar() {
    // ⛔ Handscore's two rock guitars were MIDI Master's electric string through
    // Handscore's amp (owner instruction 126); here they are the factory's
    // Electric Guitar through the Wavelyne Guitar Amp (TASK-379): Crunch the overdriven,
    // High Gain the distortion — the rock guitar's model for both.
    for (model, enabled, asset) in [
        (None, true, "overdriven"),
        (Some(0.0), true, "overdriven"),
        (Some(1.0), true, "distortion"),
        // ⚠ Switched off, the string is heard clean: the electric.
        (Some(1.0), false, "electric"),
    ] {
        let mut session = session();
        let track = midi_track(&mut session, "Lead", false, 0, &STRUMS);
        instrument(&mut session, track, "factory.electricguitar", true);
        guitar_amp(&mut session, track, model, enabled);
        let stand = &follow(&mut session, track, None)["song"]["stand"];
        assert_eq!(
            stand["card"]["asset"], asset,
            "{model:?}, on: {enabled}: {stand}"
        );
        let rock = asset != "electric";
        assert_eq!(
            stand["card"]["model"],
            if rock { "rock" } else { "electric" }
        );
    }
    // ⚠ The amp makes only the electric a rock guitar: the muted guitar stays
    // muted, and a piano through it is a piano.
    for (type_id, kind, asset) in [
        ("factory.mutedguitar", "guitar", Some("muted")),
        ("factory.grandpiano", "piano", None),
    ] {
        let mut session = session();
        let track = midi_track(&mut session, "Amped", false, 0, &STRUMS);
        instrument(&mut session, track, type_id, true);
        guitar_amp(&mut session, track, Some(1.0), true);
        let stand = &follow(&mut session, track, None)["song"]["stand"];
        assert_eq!(stand["kind"], kind, "{type_id}");
        if let Some(asset) = asset {
            assert_eq!(stand["card"]["asset"], asset, "{type_id}");
        }
    }
}

#[test]
fn the_browsers_rock_guitar_chains_stand_as_the_rock_guitar() {
    // ⛔ TASK-374A: the browser's two factory chains, loaded as the shelf loads
    // them (`chains::chain`, then `chain::replace_chain`, one gesture) — the
    // factory Electric Guitar's dry tone into the Wavelyne Guitar Amp, and the delay and
    // the room AFTER the amp. ⚠ Two effects after the amp must not hide it:
    // the stage stands the Overdriven Guitar for Crunch and the Distortion for
    // High Gain, on the rock guitar's model.
    for (chain, asset) in [
        ("overdriven-guitar", "overdriven"),
        ("distortion-guitar", "distortion"),
    ] {
        let mut session = session();
        let track = midi_track(&mut session, "Lead", false, 0, &STRUMS);
        let Some(loaded) = wavelyne_app::chains::chain(chain) else {
            panic!("⛔ the browser has no factory chain `{chain}`");
        };
        let Some(on) = session.project().track(track) else {
            panic!("the fixture's track is in the project");
        };
        match wavelyne_project::chain::replace_chain(on, loaded) {
            Ok(gesture) => commit(&mut session, gesture),
            Err(refusal) => panic!("the track refused {chain}: {refusal:?}"),
        }
        let stand = &follow(&mut session, track, None)["song"]["stand"];
        assert_eq!(stand["kind"], "guitar", "{chain}: {stand}");
        assert_eq!(stand["card"]["asset"], asset, "{chain}: {stand}");
        assert_eq!(stand["card"]["model"], "rock", "{chain}");
    }
}

#[test]
fn a_guitar_plays_its_track_as_chords_or_as_a_line() {
    let mut session = session();
    // ⛔ By default a track striking chords is the Chords — strummed, a stroke
    // across the shape's strings — and one striking a note at a time a line,
    // the Melody, picked a string at a time (Handscore's FR-059).
    let chords = midi_track(&mut session, "Rhythm", false, 0, &STRUMS);
    instrument(&mut session, chords, "factory.guitar", true);
    let strummed = &follow(&mut session, chords, None)["song"];
    assert_eq!(plays(strummed), "chords");
    let strokes = strummed["handPlan"]["strokes"].as_array().unwrap();
    assert!(
        strokes
            .iter()
            .any(|s| s["strings"].as_array().map_or(0, Vec::len) >= 4),
        "a strum crosses the strings: {strokes:?}"
    );
    let line = midi_track(&mut session, "Lead", false, 0, &LINE);
    instrument(&mut session, line, "factory.electricguitar", true);
    let picked = &follow(&mut session, line, None)["song"];
    assert_eq!(plays(picked), "melody");
    let strokes = picked["handPlan"]["strokes"].as_array().unwrap();
    assert!(
        !strokes.is_empty()
            && strokes
                .iter()
                .all(|s| s["by"] == "pick" && s["strings"].as_array().map(Vec::len) == Some(1)),
        "a line is picked a string at a time: {strokes:?}"
    );
    // ⛔ *Plays* (Handscore's FR-063): the producer's Chords, Melody or Counter,
    // each another song to the page.
    let own = follow(&mut session, line, None);
    for part in ["chords", "melody", "counter"] {
        let asked = follow_with(&mut session, line, json!({ "plays": part }));
        assert_eq!(plays(&asked["song"]), part);
        assert_eq!(asked["song"]["stand"]["plays"], part);
        assert_eq!(
            asked["revision"] == own["revision"],
            part == "melody",
            "{part}: the part is part of the song's id"
        );
    }
    // ⚠ A bass plays the Bass whatever is asked of a guitar.
    let bass = midi_track(&mut session, "Bass", false, 0, &[(0, 40)]);
    instrument(&mut session, bass, "factory.pluckbass", true);
    let asked = follow_with(&mut session, bass, json!({ "plays": "chords" }));
    assert_eq!(plays(&asked["song"]), "bass");
    // ⛔ What a guitar cannot be asked to play is refused.
    for part in [json!("bass"), json!("drums"), json!("Chords"), json!(1)] {
        let reply = ask_with(
            &mut session,
            Some(json!({ "trackId": line.to_string(), "plays": part })),
        );
        assert_eq!(reply["error"], refused(), "{part}");
    }
}

#[test]
fn the_hands_hammer_on_and_pull_off_a_fast_line() {
    // ⛔ Handscore's FR-067, through `stage_get`: a trill between A3 and B3 in
    // sixteenths is hammered on and pulled off — no stroke for a legato note.
    let mut session = session();
    let trill = Track::new(TrackKind::Midi, "Trill");
    let track = trill.id;
    commit(&mut session, ops::add_track(trill));
    let mut pattern = MidiSource::empty("Trill", BAR);
    let source = pattern.id;
    for k in 0..8_u64 {
        let pitch = if k % 2 == 0 { 57 } else { 59 };
        let note = ops::note(AuthorId::nil(), k * 240, 240, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(&mut session, ops::add_midi_source(pattern));
    commit(
        &mut session,
        ops::place_pattern(track, source, 0, BAR, "Trill"),
    );
    instrument(&mut session, track, "factory.electricguitar", true);
    let song = &follow(&mut session, track, None)["song"];
    let frets = song["handPlan"]["frets"].as_array().unwrap();
    assert_eq!(frets.len(), 8, "every note fretted: {frets:?}");
    let techniques: Vec<&str> = frets
        .iter()
        .map(|e| e["technique"].as_str().unwrap())
        .collect();
    assert!(
        techniques.contains(&"hammer") && techniques.contains(&"pull"),
        "{techniques:?}"
    );
    let legato = techniques.iter().filter(|t| **t != "pick").count();
    let strokes = song["handPlan"]["strokes"].as_array().unwrap().len();
    assert_eq!(strokes + legato, 8, "a legato note is never picked");
}

#[test]
fn a_bass_plays_its_line_on_four_strings_or_five() {
    // ⛔ Owner instruction 124 (Handscore's): a low phrase plays at its own
    // pitch on the 5-string and moves up an octave, as one, on the 4-string —
    // so the 4-string's low B0 is the B1 an octave up, and nothing is lost.
    let phrase = [(0, 23), (480, 28), (960, 31)];
    let pitches = |song: &Value| -> Vec<u64> {
        song["arrangement"]["parts"][0]["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["pitch"].as_u64().unwrap())
            .collect()
    };
    for (type_id, strings, model, tuning, want) in [
        ("factory.pluckbass", 4, "pluckBass", 4, vec![35, 40, 43]),
        ("factory.pluckbass", 5, "pluckBass5", 5, vec![23, 28, 31]),
        ("factory.slapbass", 5, "pluckBass5", 5, vec![23, 28, 31]),
        // ⚠ The upright has its four strings whatever is asked.
        ("factory.uprightbass", 5, "uprightBass", 4, vec![35, 40, 43]),
    ] {
        let mut session = session();
        let track = midi_track(&mut session, "Bass", false, 0, &phrase);
        instrument(&mut session, track, type_id, true);
        let answer = follow_with(&mut session, track, json!({ "strings": strings }));
        let song = &answer["song"];
        assert_eq!(
            song["stand"]["card"]["model"], model,
            "{type_id} on {strings}"
        );
        assert_eq!(
            song["stand"]["card"]["fretted"]["tuning"]
                .as_array()
                .map(Vec::len),
            Some(tuning),
            "{type_id} on {strings}"
        );
        assert_eq!(pitches(song), want, "{type_id} on {strings}");
        assert_eq!(song["stand"]["strings"], tuning, "{type_id} on {strings}");
        // ⛔ Every note on the neck, every one fretted.
        assert_eq!(song["handPlan"]["unreachable"], json!([]), "{type_id}");
        assert_eq!(
            song["handPlan"]["frets"].as_array().map(Vec::len),
            Some(3),
            "{type_id} on {strings}"
        );
    }
    // ⛔ Four is the default (Handscore's), and the strings are part of the song's id.
    let mut session = session();
    let track = midi_track(&mut session, "Bass", false, 0, &phrase);
    instrument(&mut session, track, "factory.pluckbass", true);
    let own = follow(&mut session, track, None);
    assert_eq!(own["song"]["stand"]["strings"], 4);
    assert_eq!(
        follow_with(&mut session, track, json!({ "strings": 4 }))["revision"],
        own["revision"]
    );
    assert_ne!(
        follow_with(&mut session, track, json!({ "strings": 5 }))["revision"],
        own["revision"]
    );
    for strings in [json!(3), json!(6), json!("5"), json!(4.5)] {
        let reply = ask_with(
            &mut session,
            Some(json!({ "trackId": track.to_string(), "strings": strings })),
        );
        assert_eq!(reply["error"], refused(), "{strings}");
    }
}

// ── The drums — TASK-376 ─────────────────────────────────────────────────────

/// ⛔ The drum machine (`drum_machine`, TASK-380) in `track`'s instrument slot.
fn drum_machine(session: &mut Session, track: TrackId) {
    add_stock(
        session,
        track,
        "drum_machine",
        Domain::Instrument,
        true,
        Vec::new(),
        0,
    );
}

/// A beat: kick, closed hat, snare, closed hat — and a crash on the one.
const BEAT: [(u64, u8); 5] = [(0, 36), (0, 49), (480, 42), (960, 38), (1440, 42)];

/// The pad controller as the bridge stands it with the common default layout:
/// notes 36–51 from the bottom-left pad (`wavelyne_score::padmap`).
fn default_pads() -> Value {
    json!({ "kind": "pads", "notes": (36..=51).collect::<Vec<u8>>() })
}

#[test]
fn a_track_on_the_drum_machine_stands_the_pad_controller_and_fingers_play_it() {
    // ⛔ The drum machine's track — flagged a drum kit or not: its notes are
    // its pads' — stands the 16-pad controller, its hits the drums.
    for kit in [true, false] {
        let mut session = session();
        let drums = midi_track(&mut session, "Beat", kit, 0, &BEAT);
        drum_machine(&mut session, drums);
        let song = &follow(&mut session, drums, None)["song"];
        assert_eq!(song["stand"], default_pads(), "drum kit: {kit}");
        assert_eq!(song["arrangement"]["parts"], json!([]));
        assert_eq!(
            song["arrangement"]["drums"]["notes"]
                .as_array()
                .map(Vec::len),
            Some(BEAT.len())
        );
        // ⛔ The finger planner's (PRD FR-139): every hit a pad, a hand and a
        // finger — the kick under a thumb, the snare under an index finger.
        let hits = song["handPlan"]["pads"].as_array().unwrap();
        assert_eq!(hits.len(), BEAT.len(), "every hit fingered: {hits:?}");
        let on = |pitch: u64| {
            hits.iter()
                .find(|hit| hit["pitch"] == pitch)
                .unwrap_or_else(|| panic!("a hit on {pitch}: {hits:?}"))
        };
        // The default layout: the pad is the note's place from 36 up.
        for (pitch, pad) in [(36, 0), (38, 2), (42, 6), (49, 13)] {
            assert_eq!(on(pitch)["pad"], pad, "{pitch}");
        }
        assert_eq!(on(36)["finger"], 1, "the kick under a thumb");
        assert_eq!(on(38)["finger"], 2, "the snare under an index finger");
        assert!(song["handPlan"].get("kit").is_none(), "no drummer");
    }
}

#[test]
fn the_header_stands_the_pads_or_the_kit_for_any_drums() {
    let mut session = session();
    let machine = midi_track(&mut session, "Machine", true, 0, &BEAT);
    drum_machine(&mut session, machine);
    let kit = midi_track(&mut session, "Kit", true, 0, &BEAT);
    // ⛔ The kit asked of the machine's track: the drummer plays it.
    let drummed = follow_as(&mut session, machine, "kit");
    assert_eq!(
        drummed["song"]["stand"],
        json!({ "kind": "kit", "leftHanded": false })
    );
    assert_eq!(
        drummed["song"]["handPlan"]["kit"]["events"]
            .as_array()
            .map(Vec::len),
        Some(BEAT.len())
    );
    assert_eq!(drummed["song"]["handPlan"]["pads"], json!([]));
    // ⛔ The pads asked of a kit's track: the fingers play them.
    let fingered = follow_as(&mut session, kit, "pads");
    assert_eq!(fingered["song"]["stand"], default_pads());
    assert_eq!(
        fingered["song"]["handPlan"]["pads"]
            .as_array()
            .map(Vec::len),
        Some(BEAT.len())
    );
    // …each its own song.
    assert_ne!(
        fingered["revision"],
        follow(&mut session, kit, None)["revision"]
    );
    // ⚠ Drums asked of a melodic track are not its notes' instrument: it stands
    // its own, as an instrument asked of drums leaves them the drums.
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    for asked in ["pads", "kit"] {
        assert_eq!(
            follow_as(&mut session, keys, asked)["song"]["stand"],
            json!({ "kind": "piano", "piano": "grand" }),
            "{asked}"
        );
    }
    assert_eq!(
        follow_as(&mut session, machine, "upright")["song"]["stand"],
        default_pads()
    );
    // A stand the stage has none of is refused, never guessed.
    for asked in ["drums", "padController", "Kit"] {
        let reply = ask_with(
            &mut session,
            Some(json!({ "trackId": machine.to_string(), "instrument": asked })),
        );
        assert_eq!(reply["error"], refused(), "{asked}");
    }
}

#[test]
fn a_left_handed_drummer_plays_the_kit_mirrored() {
    let mut session = session();
    let drums = midi_track(&mut session, "Drums", true, 0, &BEAT);
    let right = follow(&mut session, drums, None);
    let left = follow_with(&mut session, drums, json!({ "leftHanded": true }));
    assert_eq!(
        left["song"]["stand"],
        json!({ "kind": "kit", "leftHanded": true })
    );
    // ⛔ The drummer's plan, mirrored (Handscore's `KitOptions::left_handed`):
    // every limb its other side's — so another song to the page.
    assert_ne!(left["revision"], right["revision"]);
    let limbs = |answer: &Value| -> Vec<(u64, Value)> {
        answer["song"]["handPlan"]["kit"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| (whole(event, "startTick"), event["limb"].clone()))
            .collect()
    };
    let mirror = |limb: &Value| match limb.as_str() {
        Some("rightHand") => json!("leftHand"),
        Some("leftHand") => json!("rightHand"),
        Some("rightFoot") => json!("leftFoot"),
        Some("leftFoot") => json!("rightFoot"),
        _ => panic!("a limb: {limb}"),
    };
    let mirrored: Vec<(u64, Value)> = limbs(&right)
        .iter()
        .map(|(tick, limb)| (*tick, mirror(limb)))
        .collect();
    assert_eq!(limbs(&left), mirrored);
    // ⚠ A hand for anything but the kit changes nothing the bridge plans: a
    // guitar's is mirrored on the page (`input.ts`' `handed`), the pads'
    // fingers are the controller's (TASK-380C).
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    assert_eq!(
        follow_with(&mut session, keys, json!({ "leftHanded": true }))["revision"],
        follow(&mut session, keys, None)["revision"]
    );
    let machine = midi_track(&mut session, "Machine", true, 0, &BEAT);
    drum_machine(&mut session, machine);
    assert_eq!(
        follow_with(&mut session, machine, json!({ "leftHanded": true }))["song"]["stand"],
        default_pads()
    );
    let reply = ask_with(
        &mut session,
        Some(json!({ "trackId": drums.to_string(), "leftHanded": "yes" })),
    );
    assert_eq!(reply["error"], refused());
}

#[test]
fn arrangement_get_still_answers_the_four_parts_without_a_plan() {
    // ⛔ The grade and the page's song read it: TASK-372 leaves it as it was.
    let mut session = session();
    midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let body = json!({ "id": 3, "command": "arrangement_get" }).to_string();
    let answer = Bridge::shipped().handle(body.as_bytes(), &mut session, &Observed::default(), 1);
    let reply = serde_json::to_value(answer.response).unwrap();
    assert_eq!(reply["ok"]["handPlan"], Value::Null);
    assert_eq!(reply["ok"]["arrangement"]["parts"][0]["label"], "Keys");
}

/// ⛔⛔ **TASK-380C — THE PADS STAND ON THE PRODUCER'S CONTROLLER**: the layout
/// and the fingers Settings ▸ MIDI keeps (`midi.json`), asked by the page as
/// `padLayout` and `padFingers`. The stage colours its pads by the layout's
/// notes and the finger planner plans on both; each is another song (another
/// revision); and a name the stage does not know is refused, never guessed.
#[test]
fn the_pads_stand_on_the_controllers_layout_and_fingers() {
    let mut session = session();
    let drums = midi_track(&mut session, "Beat", true, 0, &BEAT);
    drum_machine(&mut session, drums);
    let common = follow(&mut session, drums, None);
    let asked = |session: &mut Session, layout: &str, fingers: &str| {
        ask_with(
            session,
            Some(json!({
                "trackId": drums.to_string(),
                "padLayout": layout,
                "padFingers": fingers,
            })),
        )
    };

    let performance = asked(&mut session, "performance", "full");
    assert!(performance.get("error").is_none(), "refused: {performance}");
    let song = &performance["ok"]["song"];
    assert_eq!(
        song["stand"]["notes"],
        json!([45, 36, 36, 41, 39, 38, 38, 37, 46, 42, 42, 46, 49, 50, 47, 51]),
        "⛔ the pads did not stand on the performance layout"
    );
    let hits = song["handPlan"]["pads"].as_array().unwrap();
    let kick = hits
        .iter()
        .find(|hit| hit["pitch"] == 36)
        .unwrap_or_else(|| panic!("a kick: {hits:?}"));
    assert!(
        kick["pad"] == 1 || kick["pad"] == 2,
        "⛔ the kick was not planned on the performance layout's kick pads: {kick}"
    );
    assert_ne!(
        performance["ok"]["revision"], common["revision"],
        "another layout is another song"
    );

    let thumbs = asked(&mut session, "performance", "thumbs");
    assert_ne!(
        thumbs["ok"]["revision"], performance["ok"]["revision"],
        "other fingers are another song"
    );
    let same = asked(&mut session, "default", "full");
    assert_eq!(
        same["ok"]["revision"], common["revision"],
        "the common default asked by name is the song with nothing asked"
    );

    for (layout, fingers) in [("sideways", "full"), ("default", "toes")] {
        let refused = asked(&mut session, layout, fingers);
        assert!(
            refused.get("error").is_some(),
            "an unknown {layout}/{fingers} was guessed at: {refused}"
        );
    }
}

// ── ⛔⛔ TASK-437J: the stage plays several parts at once ────────────────────

/// `tracks` as `stage_get`'s `tracks` names them.
fn ids(tracks: &[TrackId]) -> Vec<String> {
    tracks.iter().map(ToString::to_string).collect()
}

/// `stage_get` for `lead`, with the header's *Follow* ticking `ticked`.
fn follow_ticked(session: &mut Session, lead: TrackId, ticked: &[TrackId]) -> Value {
    let reply = ask_with(
        session,
        Some(json!({ "trackId": lead.to_string(), "tracks": ids(ticked) })),
    );
    assert!(
        reply.get("error").is_none(),
        "stage_get was refused: {reply}"
    );
    reply["ok"].clone()
}

/// The song's parts by the track each was read from: `label` → `kind`.
fn kinds_by_label(song: &Value) -> BTreeMap<String, String> {
    song["arrangement"]["parts"]
        .as_array()
        .unwrap_or_else(|| panic!("parts: {song}"))
        .iter()
        .map(|part| {
            (
                part["label"].as_str().unwrap_or_default().to_owned(),
                part["kind"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// `(label, kind)` pairs as [`kinds_by_label`] answers them.
fn kinds(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(label, kind)| (label.to_owned(), kind.to_owned()))
        .collect()
}

/// The hands the plan gave each part's notes: `kind` → the hands used.
fn hands_by_part(song: &Value) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for event in song["handPlan"]["events"]
        .as_array()
        .unwrap_or_else(|| panic!("a keyboard plan: {song}"))
    {
        out.entry(event["part"].as_str().unwrap_or_default().to_owned())
            .or_default()
            .insert(event["hand"].as_str().unwrap_or_default().to_owned());
    }
    out
}

/// ⛔ **A band of four for one piano** (the owner: *"select all 4 at the same
/// time, melody/chords/bassline/counter to play altogether"*), each track named
/// for its part. ⚠ The bass on the beat and the chords between, as a pianist's
/// left hand plays them.
fn band(session: &mut Session) -> [TrackId; 4] {
    let chords = midi_track(
        session,
        "Chords",
        false,
        0,
        &[
            (960, 48),
            (960, 52),
            (960, 55),
            (2880, 47),
            (2880, 50),
            (2880, 55),
        ],
    );
    let melody = midi_track(
        session,
        "Melody",
        false,
        0,
        &[(0, 72), (960, 76), (1920, 79), (2880, 76)],
    );
    let counter = midi_track(
        session,
        "Counter",
        false,
        0,
        &[(480, 67), (1440, 69), (2400, 71)],
    );
    let bass = midi_track(session, "Bass", false, 0, &[(0, 36), (1920, 43)]);
    [chords, melody, counter, bass]
}

/// ⛔ The four tracks ticked are four parts, each slotted by its name; the
/// bassline and the chords in the left hand, the melody and the counter in the
/// right; every note fingered.
#[test]
fn the_ticked_tracks_play_together_on_the_piano_each_its_own_part() {
    let mut session = session();
    let [chords, melody, counter, bass] = band(&mut session);
    let answer = follow_ticked(&mut session, melody, &[chords, melody, counter, bass]);
    let song = &answer["song"];
    assert_eq!(song["stand"]["kind"], "piano", "{song}");
    assert_eq!(
        kinds_by_label(song),
        kinds(&[
            ("Bass", "bass"),
            ("Chords", "chords"),
            ("Counter", "counter"),
            ("Melody", "melody"),
        ]),
        "⛔ the four ticked tracks were not four parts, each by its name"
    );
    let hands = hands_by_part(song);
    let only = |hand: &str| BTreeSet::from([hand.to_owned()]);
    assert_eq!(
        hands.get("bass"),
        Some(&only("left")),
        "the bassline: {hands:?}"
    );
    assert_eq!(
        hands.get("chords"),
        Some(&only("left")),
        "the chords: {hands:?}"
    );
    assert_eq!(
        hands.get("melody"),
        Some(&only("right")),
        "the melody: {hands:?}"
    );
    assert_eq!(
        hands.get("counter"),
        Some(&only("right")),
        "the counter: {hands:?}"
    );
    let notes: usize = song["arrangement"]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["notes"].as_array().map_or(0, Vec::len))
        .sum();
    assert_eq!(
        song["handPlan"]["events"].as_array().map(Vec::len),
        Some(notes),
        "every note of every part fingered"
    );
    assert_eq!(song["handPlan"]["unreachable"], json!([]));
}

/// ⛔ Unnamed tracks are slotted by where they sit: a track that strikes chords
/// the Chords, the lowest the Bass, the highest the Melody.
#[test]
fn unnamed_tracks_take_their_parts_from_where_they_sit() {
    let mut session = session();
    let low = midi_track(&mut session, "Track 1", false, 0, &[(0, 36), (1920, 43)]);
    let high = midi_track(&mut session, "Track 2", false, 0, &[(0, 72), (960, 76)]);
    let stabs = midi_track(
        &mut session,
        "Track 3",
        false,
        0,
        &[(960, 48), (960, 52), (960, 55), (2880, 47), (2880, 50)],
    );
    let answer = follow_ticked(&mut session, high, &[low, high, stabs]);
    assert_eq!(
        kinds_by_label(&answer["song"]),
        kinds(&[
            ("Track 1", "bass"),
            ("Track 2", "melody"),
            ("Track 3", "chords"),
        ]),
    );
}

/// ⛔ Only the ticked tracks play; a drum kit ticked is never a part of the
/// piano's song; a guitar still plays one part (its *Plays*, Handscore's
/// FR-063); and with nothing else ticked the song is the one track's, by name.
#[test]
fn only_the_ticked_melodic_tracks_join_and_a_neck_plays_one() {
    let mut session = session();
    let [chords, melody, counter, bass] = band(&mut session);
    let kit = midi_track(&mut session, "Beat", true, 0, &BEAT);
    let two = follow_ticked(&mut session, melody, &[melody, bass, kit]);
    assert_eq!(
        kinds_by_label(&two["song"]),
        kinds(&[("Bass", "bass"), ("Melody", "melody")]),
        "⛔ an unticked track played, or the kit stood in the piano's song"
    );
    assert!(
        two["song"]["arrangement"]["drums"].is_null(),
        "no drums on a piano"
    );

    let alone = follow(&mut session, melody, None);
    let ticked_alone = follow_ticked(&mut session, melody, &[melody]);
    assert_eq!(
        ticked_alone["revision"], alone["revision"],
        "⛔ one track ticked is the one track's song, by name"
    );
    assert_ne!(
        two["revision"], alone["revision"],
        "another band is another song"
    );

    let guitar = ask_with(
        &mut session,
        Some(json!({
            "trackId": chords.to_string(),
            "instrument": "guitar",
            "tracks": ids(&[chords, melody, counter, bass]),
        })),
    );
    let parts = guitar["ok"]["song"]["arrangement"]["parts"]
        .as_array()
        .unwrap_or_else(|| panic!("a guitar's song: {guitar}"));
    assert_eq!(parts.len(), 1, "⛔ a guitar plays one part: {guitar}");
}

/// ⛔ Another ticked track's edit is another song; an id that is not one is
/// refused, never guessed.
#[test]
fn another_ticked_tracks_edit_is_another_song_and_a_bad_id_is_refused() {
    let mut session = session();
    let ticked = band(&mut session);
    let [_, melody, _, bass] = ticked;
    let before = follow_ticked(&mut session, melody, &ticked);
    place(&mut session, bass, "More", BAR, &[(0, 38)]);
    let after = ask_with(
        &mut session,
        Some(json!({
            "trackId": melody.to_string(),
            "tracks": ids(&ticked),
            "known": before["revision"],
        })),
    );
    assert_ne!(
        after["ok"]["revision"], before["revision"],
        "⛔ the bass's edit was not seen"
    );
    assert!(!after["ok"]["song"].is_null(), "a new song is sent");

    let refused = ask_with(
        &mut session,
        Some(json!({ "trackId": melody.to_string(), "tracks": ["not a track"] })),
    );
    assert!(
        refused.get("error").is_some(),
        "a bad id was guessed at: {refused}"
    );
}

/// ⛔⛔ R1-1 (488.2): **a lead with no notes takes no part from the tracks that
/// play.** ▶ The selection leads, and a track just made is empty and selected:
/// it held one of the four slots, so the fourth ticked track left the stage.
#[test]
fn an_empty_lead_leaves_all_four_slots_to_the_tracks_that_play() {
    let mut session = session();
    let [chords, melody, counter, bass] = band(&mut session);
    let new = midi_track(&mut session, "New", false, 0, &[]);
    let answer = follow_ticked(&mut session, new, &[chords, melody, counter, bass, new]);
    assert_eq!(
        kinds_by_label(&answer["song"]),
        kinds(&[
            ("Bass", "bass"),
            ("Chords", "chords"),
            ("Counter", "counter"),
            ("Melody", "melody"),
        ]),
        "⛔ the empty lead took a slot from a ticked track that plays"
    );
}

/// ⛔ R1-1 (488.2): and unnamed, the empty lead took the Chords (an empty
/// track "strikes" Handscore's default) or, its pitchless middle the lowest,
/// the Bass — and the track that plays them was slotted elsewhere, its hands
/// leaning the other way.
#[test]
fn an_empty_lead_takes_no_part_by_where_it_sits() {
    let mut session = session();
    let low = midi_track(&mut session, "Track 1", false, 0, &[(0, 36), (1920, 43)]);
    let high = midi_track(&mut session, "Track 2", false, 0, &[(0, 72), (960, 76)]);
    let stabs = midi_track(
        &mut session,
        "Track 3",
        false,
        0,
        &[(960, 48), (960, 52), (960, 55), (2880, 47), (2880, 50)],
    );
    let empty = midi_track(&mut session, "Track 4", false, 0, &[]);
    let answer = follow_ticked(&mut session, empty, &[low, high, stabs, empty]);
    assert_eq!(
        kinds_by_label(&answer["song"]),
        kinds(&[
            ("Track 1", "bass"),
            ("Track 2", "melody"),
            ("Track 3", "chords"),
        ]),
        "⛔ the empty lead took the Chords or the Bass from the track that plays it"
    );
}

/// ⛔ R1-2 (488.2): ***All* names every MIDI track** (`follow.ts`), so a bound
/// below the project's own refused a large project outright — the stage dead,
/// and the page (which keeps what it has on a refusal) told nothing. The bound
/// is `sheets_get`'s: the project's 200 tracks (FR-013) four times over. ⚠ Past
/// it, still refused.
#[test]
fn every_track_ticked_in_a_large_project_is_still_answered() {
    let mut session = session();
    let melody = midi_track(&mut session, "Melody", false, 0, &[(0, 72), (960, 76)]);
    let bass = midi_track(&mut session, "Bass", false, 0, &[(0, 36)]);
    let mut ticked = vec![melody, bass];
    for n in 0..300 {
        let track = Track::new(TrackKind::Midi, format!("Empty {n}"));
        ticked.push(track.id);
        commit(&mut session, ops::add_track(track));
    }
    let answer = follow_ticked(&mut session, melody, &ticked);
    assert_eq!(
        kinds_by_label(&answer["song"]),
        kinds(&[("Bass", "bass"), ("Melody", "melody")]),
        "⛔ every MIDI track ticked was not answered as the band"
    );

    let past: Vec<String> = (0..1_025).map(|_| TrackId::new().to_string()).collect();
    let refused = ask_with(
        &mut session,
        Some(json!({ "trackId": melody.to_string(), "tracks": past })),
    );
    assert!(
        refused.get("error").is_some(),
        "a list past the bound was read: {refused}"
    );
}
