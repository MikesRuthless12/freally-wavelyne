//! ⛔⛔ **THE STRIP'S SEVEN KNOBS GO PROJECT → RACK → PAGE, AND INTO THE EXPORT.**
//!
//! ▶ Freally Flipcopy's knob grid on Wavelyne's strips — Low, Mid, High, Room,
//! Echo, Heat, Pitch Mod — and the owner's rule that none of them is
//! decorative. The model's own tests prove a knob is saved, undone and shared;
//! the engine's prove it is heard. These prove the seam between them:
//!
//! 1. `Projection::apply` puts the track's knobs on its channel, and
//!    `Projection::state` hands them to the page — on every strip but the
//!    master, which (like Flipcopy's) has only its fader.
//! 2. An automation lane on a knob reaches the channel through
//!    `Projection::automate`, the sweep the playback worker and the bounce both
//!    run — and lets go when the lane goes.
//! 3. ⛔ **A bounce includes the strip**: an export is the mix, and the knobs
//!    are part of the mix — including a lane's move that falls between two
//!    beats (CRR-2).

use wavelyne_app::bounce::{self, BounceError};
use wavelyne_app::mixer::{strip_knobs, Projection};
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::automation::{AutomationMode, AutomationPoint, AutomationTarget};
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{
    Device, DeviceKind, Domain, StripFx, StripFxField, Track, TrackKind,
};
use wavelyne_project::{ops, AuthorId, NoteId, TrackId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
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

const RATE: u32 = 48_000;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

fn note(start_tick: u64, length_ticks: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity: 100,
        release_velocity: 64,
        chance: 100,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        channel: 0,
        expression: Default::default(),
        group: 0,
        author: AuthorId::nil(),
    }
}

/// A one-bar song: a grand piano playing four short notes, and nothing after.
fn a_song() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Strip", 0);
    let ppq = u64::from(project.ppq());
    let length = ppq * 4;
    let track = Track::new(TrackKind::Midi, "Keys");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let mut source = MidiSource::empty("Keys", length);
    for beat in 0..4 {
        let one = note(
            beat * ppq,
            ppq / 2,
            60 + u8::try_from(beat).unwrap_or(0) * 4,
        );
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, length, "Keys"),
        3,
    );
    let piano = Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "factory.grandpiano".to_owned(),
        },
        domain: Domain::Instrument,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let Some(held) = project.track(id) else {
        panic!("the track vanished");
    };
    match wavelyne_project::chain::add_device(held, piano, 0) {
        Ok(gesture) => commit(&mut project, gesture, 4),
        Err(refusal) => panic!("the chain refused an instrument: {refusal:?}"),
    }
    (project, id)
}

/// The project, wired the way the application wires it.
fn wired(project: &Project) -> (Mixer, Projection) {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    (mixer, projection)
}

fn mix(project: &Project, tail: usize) -> Result<Vec<f32>, BounceError> {
    let (mixer, projection) = wired(project);
    bounce::render(
        project,
        &mixer,
        &projection,
        RATE,
        None,
        bounce::Reading::Audible,
        tail,
        wavelyne_app::exporting::silent(),
    )
}

fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

/// ⛔ **The project's knob order is the engine's** — one conversion, and the
/// seven indices it lands on are the DSP's own.
#[test]
fn every_knob_lands_on_the_engines_index_for_it() {
    for (knob, index) in [
        (StripFxField::EqLowDb, wavelyne_dsp::strip::LOW),
        (StripFxField::EqMidDb, wavelyne_dsp::strip::MID),
        (StripFxField::EqHighDb, wavelyne_dsp::strip::HIGH),
        (StripFxField::Room, wavelyne_dsp::strip::ROOM),
        (StripFxField::Echo, wavelyne_dsp::strip::ECHO),
        (StripFxField::Heat, wavelyne_dsp::strip::HEAT),
        (StripFxField::PitchMod, wavelyne_dsp::strip::PITCH_MOD),
        // ⛔ TASK-423: Granular and the strip compressor's six.
        (StripFxField::Granular, wavelyne_dsp::strip::GRANULAR),
        (
            StripFxField::CompressorOn,
            wavelyne_dsp::strip::COMPRESSOR_ON,
        ),
        (
            StripFxField::CompressorThresholdDb,
            wavelyne_dsp::strip::COMPRESSOR_THRESHOLD,
        ),
        (
            StripFxField::CompressorRatio,
            wavelyne_dsp::strip::COMPRESSOR_RATIO,
        ),
        (
            StripFxField::CompressorAttackMs,
            wavelyne_dsp::strip::COMPRESSOR_ATTACK,
        ),
        (
            StripFxField::CompressorReleaseMs,
            wavelyne_dsp::strip::COMPRESSOR_RELEASE,
        ),
        (
            StripFxField::CompressorMakeupDb,
            wavelyne_dsp::strip::COMPRESSOR_MAKEUP,
        ),
        // ⛔ TASK-864: Heat's character.
        (
            StripFxField::HeatCharacter,
            wavelyne_dsp::strip::HEAT_CHARACTER,
        ),
        // ⛔ TASK-867: the compressor's source, and Tame.
        (
            StripFxField::CompressorSource,
            wavelyne_dsp::strip::COMPRESSOR_SOURCE,
        ),
        (StripFxField::Tame, wavelyne_dsp::strip::TAME),
    ] {
        let mut fx = StripFx::default();
        *knob.slot(&mut fx) = 0.5;
        let params = strip_knobs(&fx).params();
        assert_eq!(params.len(), StripFxField::ALL.len());
        for (at, value) in params.iter().enumerate() {
            // ⚠ Every other knob where the model rests it — which is the
            // engine's own default (the compressor's settings are not zero).
            let want = if at == index {
                0.5
            } else {
                wavelyne_dsp::strip::PARAMS[at].default
            };
            assert!(
                (value - want).abs() < 1e-12,
                "{knob:?} landed on engine index {at} rather than {index}"
            );
        }
        // ⚠ And the model's travel is the engine's, and so is its rest.
        let (low, high) = knob.range();
        let spec = &wavelyne_dsp::strip::PARAMS[index];
        assert!(
            (f64::from(knob.default_value()) - spec.default).abs() < 1e-9,
            "{knob:?}'s rest"
        );
        assert!(
            (f64::from(low) - spec.min).abs() < 1e-9,
            "{knob:?}'s bottom"
        );
        assert!((f64::from(high) - spec.max).abs() < 1e-9, "{knob:?}'s top");
    }
}

/// ⛔⛔ **THE PROJECTION CARRIES THE KNOBS — TO THE RACK AND TO THE PAGE** —
/// and, since TASK-423, the master's one knob, Granular.
#[test]
fn the_knobs_reach_the_rack_and_the_page_and_the_master_has_granular_alone() {
    let (mut project, keys) = a_song();
    let group = Track::new(TrackKind::Group, "Bus");
    let bus = group.id;
    commit(&mut project, ops::add_track(group), 5);
    commit(
        &mut project,
        ops::set_track_fx(keys, StripFxField::Room, 0.6),
        6,
    );
    commit(
        &mut project,
        ops::set_track_fx(keys, StripFxField::EqMidDb, -7.5),
        7,
    );
    commit(
        &mut project,
        ops::set_track_fx(bus, StripFxField::Heat, 0.25),
        8,
    );
    commit(&mut project, ops::set_master_granular(0.4), 9);

    let (mixer, projection) = wired(&project);
    let Some(channel) = projection.channel_of(keys).and_then(|id| mixer.get(id)) else {
        panic!("the track has no channel");
    };
    assert!(
        (channel.fx.room - 0.6).abs() < 1e-6,
        "the room did not reach the rack"
    );
    assert!(
        (channel.fx.eq_mid_db + 7.5).abs() < 1e-6,
        "the mid EQ did not reach the rack"
    );
    let Some(bus_channel) = projection.channel_of(bus).and_then(|id| mixer.get(id)) else {
        panic!("the group has no channel");
    };
    assert!(
        (bus_channel.fx.heat - 0.25).abs() < 1e-6,
        "a group strip lost its knobs"
    );
    // ⛔ The master's Granular reaches its strip, and nothing else of it moves.
    let Some(master_channel) = mixer.get(mixer.master()) else {
        panic!("no master");
    };
    let granular_alone = wavelyne_dsp::strip::StripKnobs {
        granular: f64::from(0.4_f32),
        ..wavelyne_dsp::strip::StripKnobs::default()
    };
    assert_eq!(master_channel.strip_knobs(), granular_alone);

    let state = projection.state(&project, &mixer, 8);
    let strip_of = |track: TrackId| {
        state
            .strips
            .iter()
            .find(|strip| strip.track_id.as_deref() == Some(track.to_string().as_str()))
    };
    let Some(keys_strip) = strip_of(keys) else {
        panic!("the page was not handed the track's strip");
    };
    assert_eq!(keys_strip.fx.map(|fx| fx.room), Some(0.6));
    assert_eq!(keys_strip.fx.map(|fx| fx.eq_mid_db), Some(-7.5));
    assert!(strip_of(bus).is_some_and(|strip| strip.fx.is_some()));
    let Some(master) = state.strips.iter().find(|strip| strip.track_id.is_none()) else {
        panic!("the page was not handed the master");
    };
    assert_eq!(
        master.fx,
        Some(StripFx {
            granular: 0.4,
            ..StripFx::default()
        }),
        "the master was handed knobs it does not have, or not its Granular"
    );

    // ⛔ **The shape the page reads**: camelCase knob names on a track strip,
    // and on the master its Granular (TASK-423).
    let Ok(json) = serde_json::to_value(keys_strip) else {
        panic!("a strip serialises");
    };
    for name in [
        "eqLowDb",
        "eqMidDb",
        "eqHighDb",
        "room",
        "echo",
        "heat",
        "pitchMod",
        "granular",
        "compressorOn",
        "compressorThresholdDb",
        "compressorRatio",
        "compressorAttackMs",
        "compressorReleaseMs",
        "compressorMakeupDb",
    ] {
        assert!(
            json["fx"].get(name).is_some(),
            "the page gets no `fx.{name}`"
        );
    }
    let Ok(json) = serde_json::to_value(master) else {
        panic!("a strip serialises");
    };
    assert_eq!(
        json["fx"]["granular"]
            .as_f64()
            .map(|value| (value * 1e4).round()),
        Some(4_000.0),
        "the master's strip carries no Granular"
    );
}

/// ⛔⛔ **A LANE ON A KNOB REACHES THE RACK — AND LETS GO WHEN IT GOES.**
#[test]
fn a_lane_on_a_knob_reaches_the_rack_through_the_sweep() {
    let (mut project, keys) = a_song();
    commit(
        &mut project,
        ops::set_track_fx(keys, StripFxField::EqLowDb, 3.0),
        5,
    );
    let lane = ops::set_automation(
        &project,
        keys,
        AutomationTarget::EqLowDb,
        vec![AutomationPoint {
            tick: 0,
            value: 0.25,
            curve: 0.0,
        }],
    );
    commit(&mut project, lane, 6);

    let (mut mixer, projection) = wired(&project);
    let channel_of = |mixer: &Mixer| match projection.channel_of(keys).and_then(|id| mixer.get(id))
    {
        Some(channel) => channel.clone(),
        None => panic!("the track has no channel"),
    };
    assert!(
        projection.automate(&project, &mut mixer, 0, 1_000),
        "the sweep saw no change"
    );
    let held = channel_of(&mixer);
    // ⚠ A quarter of ±18 dB's travel is −9 dB; the producer's +3 is under it.
    assert!(
        (held.strip_knobs().eq_low_db + 9.0).abs() < 1e-5,
        "{:?}",
        held.strip_knobs()
    );
    assert!(
        (held.fx.eq_low_db - 3.0).abs() < 1e-6,
        "the lane overwrote the producer's knob"
    );
    // ⚠ And the same pass again changes nothing — no plan for nothing.
    assert!(!projection.automate(&project, &mut mixer, 0, 1_000));

    // `Off`: the lane is ignored and the knob is where the producer left it.
    commit(
        &mut project,
        ops::set_automation_mode(keys, AutomationMode::Off),
        7,
    );
    assert!(projection.automate(&project, &mut mixer, 0, 1_000));
    assert!((channel_of(&mixer).strip_knobs().eq_low_db - 3.0).abs() < 1e-6);

    // Back on, then the lane deleted: it lets go on the very next pass.
    commit(
        &mut project,
        ops::set_automation_mode(keys, AutomationMode::Read),
        8,
    );
    let _ = projection.automate(&project, &mut mixer, 0, 1_000);
    commit(
        &mut project,
        ops::remove_automation(keys, AutomationTarget::EqLowDb),
        9,
    );
    assert!(projection.automate(&project, &mut mixer, 0, 1_000));
    assert!(channel_of(&mixer).fx_automation.iter().all(Option::is_none));
}

/// ⛔⛔ **A BOUNCE INCLUDES THE STRIP** — the knobs are part of the mix, so an
/// export without them is not the song the producer heard.
#[test]
fn a_bounce_carries_the_room_and_the_echo_into_the_tail() {
    let tail = RATE as usize; // a second past the last note
    let (dry_project, keys) = a_song();
    let dry = match mix(&dry_project, tail) {
        Ok(samples) => samples,
        Err(error) => panic!("the dry song did not render: {error:?}"),
    };
    let mut wet_project = dry_project.clone();
    commit(
        &mut wet_project,
        ops::set_track_fx(keys, StripFxField::Room, 1.0),
        10,
    );
    commit(
        &mut wet_project,
        ops::set_track_fx(keys, StripFxField::Echo, 0.8),
        11,
    );
    let wet = match mix(&wet_project, tail) {
        Ok(samples) => samples,
        Err(error) => panic!("the song with its strip did not render: {error:?}"),
    };
    assert_eq!(
        dry.len(),
        wet.len(),
        "the strip changed the export's length"
    );
    assert!(
        energy(&dry) > 0.0,
        "the dry song is silent, so this measures nothing"
    );
    // ⚠ The last second: the notes are over and what is left is the tails.
    let from = dry.len() - tail * 2;
    let (dry_tail, wet_tail) = (energy(&dry[from..]), energy(&wet[from..]));
    assert!(
        wet_tail > dry_tail * 2.0,
        "⛔⛔ the export's tail did not carry the strip's room and echo: {wet_tail} against {dry_tail}"
    );
    assert!(wet.iter().all(|sample| sample.is_finite()));
}

/// ⛔ **And a lane on a knob is in the export too**, through the bounce's own
/// sweep — a heat lane drives the song the dry one does not.
#[test]
fn a_bounce_follows_a_lane_on_a_knob() {
    let (dry_project, keys) = a_song();
    let dry = match mix(&dry_project, 0) {
        Ok(samples) => samples,
        Err(error) => panic!("the dry song did not render: {error:?}"),
    };
    let mut hot_project = dry_project.clone();
    let lane = ops::set_automation(
        &hot_project,
        keys,
        AutomationTarget::Heat,
        vec![AutomationPoint {
            tick: 0,
            value: 1.0,
            curve: 0.0,
        }],
    );
    commit(&mut hot_project, lane, 10);
    let hot = match mix(&hot_project, 0) {
        Ok(samples) => samples,
        Err(error) => panic!("the song with a heat lane did not render: {error:?}"),
    };
    let moved = dry
        .iter()
        .zip(&hot)
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
    assert!(
        moved > 1e-3,
        "⛔⛔ a heat lane did not reach the export: {moved}"
    );
}

/// ⛔⛔ **CRR-2 — A KNOB MOVE BETWEEN TWO BEATS IS IN THE EXPORT.**
///
/// ▶ The bounce read the strip knobs' lanes once a beat — the live worker reads
/// them fifty times a second — so a Heat throw from 1¼ to 1½ beats, in the
/// middle of the second note, fell between two reads: the export was the song
/// without it, bit for bit, while playback had the throw.
///
/// ⚠ **Against a lane that holds zero**, not against the dry song: a song with
/// a lane on a strip knob is rendered at the sweep's cadence, so the control
/// must be one too — and before the throw the two are the same bits, which is
/// what says the difference inside it is the throw and nothing else.
#[test]
fn a_bounce_hears_a_knob_move_between_two_beats() {
    let (song, keys) = a_song();
    let ppq = u64::from(song.ppq());
    let (on, off) = (ppq * 5 / 4, ppq * 3 / 2);
    let point = |tick: u64, value: f32| AutomationPoint {
        tick,
        value,
        curve: 0.0,
    };
    let with_heat_lane = |points: Vec<AutomationPoint>| -> Vec<f32> {
        let mut project = song.clone();
        let lane = ops::set_automation(&project, keys, AutomationTarget::Heat, points);
        commit(&mut project, lane, 10);
        match mix(&project, 0) {
            Ok(samples) => samples,
            Err(error) => panic!("the song with a heat lane did not render: {error:?}"),
        }
    };
    let held = with_heat_lane(vec![point(0, 0.0)]);
    // ⚠ Two points at one tick is a step — see `automation::value_at`.
    let thrown = with_heat_lane(vec![
        point(on, 0.0),
        point(on, 1.0),
        point(off, 1.0),
        point(off, 0.0),
    ]);
    assert_eq!(
        held.len(),
        thrown.len(),
        "the throw changed the export's length"
    );

    // ⚠ 120 BPM: a beat is half a second. Interleaved stereo, so two a frame.
    let beat = RATE as usize / 2;
    let before = ..beat * 2;
    assert!(
        held[before]
            .iter()
            .zip(&thrown[before])
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "the two songs differ before the throw, so this measures something else"
    );
    let window = (beat * 5 / 4 * 2)..(beat * 3 / 2 * 2);
    let moved = held[window.clone()]
        .iter()
        .zip(&thrown[window])
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
    assert!(
        moved > 1e-3,
        "⛔⛔ a heat throw between two beats did not reach the export: {moved}"
    );
}
