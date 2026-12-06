//! ⛔⛔ ***MIX IT FOR ME*** IS ONE UNDO, THE SAME EVERY TIME, AND LANDS — Phase M6, TASK-420
//! (FR-128).
//!
//! TASK-420's Verify: *"one undo reverts the whole of Mix it for me; the master after Mix it for
//! me lands on a ticked destination's loudness within its tolerance"*, and *"a suggestion is
//! deterministic for a given mix"*.
//!
//! A three-part song (a kick, a bass, a lead vocal through a compressor taking far too much) in
//! a session, *Mix it for me* planned for Spotify's row and committed as the page commits it;
//! then: every fader left where the producer set it (no level by role: US 9,304,988 B2), the
//! vocal's compressor brought back, a limiter on the master; the whole song rendered through the
//! product's renderer and measured on Spotify's −14 LUFS within its tolerance and under its
//! ceiling; one press of undo puts every card and the master back; and the same song planned
//! twice plans the same mix.

// ⚠ The policy is already "expect is fine in a test" (`clippy.toml`); the lint cannot see it in
// the helpers outside a `#[test]`, so this says so where it can read it.
#![allow(clippy::expect_used)]

use std::path::PathBuf;

use wavelyne_app::session::Session;
use wavelyne_app::suggest::listen::{self, RATE, RATE_F32};
use wavelyne_app::suggest::mixit::{self, MixPlan};
use wavelyne_audio::mixer::NoVoices;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::template::Template;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};
use wavelyne_studio::util::Rng;

use engine as _;
use freally_extract as _;
use freally_library as _;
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
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;

const SECONDS: f32 = 8.0;

fn wav(name: &str, samples: &[f32]) -> PathBuf {
    // ⚠ A file of its own every time: the tests run at once, and two writing one name race.
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "wavelyne-mixit-{name}-{}-{made}.wav",
        std::process::id()
    ));
    let frames = u32::try_from(samples.len()).expect("a short fixture");
    let data = frames * 8;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&3_u16.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 8).to_le_bytes());
    bytes.extend_from_slice(&8_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(&path, bytes).expect("the fixture is written");
    path
}

fn frames() -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (SECONDS * RATE_F32) as usize;
    n
}

/// A kick: a 55 Hz thump falling away, four to the bar at 120 BPM.
fn kick() -> Vec<f32> {
    (0..frames())
        .map(|i| {
            let at = i % 24_000;
            #[allow(clippy::cast_precision_loss)]
            let t = at as f32 / RATE_F32;
            0.8 * (-t * 18.0).exp() * (std::f32::consts::TAU * 55.0 * t).sin()
        })
        .collect()
}

/// A bass: 82 Hz with two harmonics, quieter.
fn bass() -> Vec<f32> {
    (0..frames())
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 / RATE_F32;
            let tau = std::f32::consts::TAU;
            0.05 * (tau * 82.0 * t).sin()
                + 0.02 * (tau * 164.0 * t).sin()
                + 0.01 * (tau * 246.0 * t).sin()
        })
        .collect()
}

/// A vocal: seeded noise shaped into phrases, loud and quiet.
fn vocal() -> Vec<f32> {
    let mut rng = Rng::new(31);
    (0..frames())
        .map(|i| {
            let x = 0.3 * rng.next_bipolar();
            if (i / 12_000).is_multiple_of(2) {
                x
            } else {
                0.3 * x
            }
        })
        .collect()
}

fn stock(type_id: &str, set: &[(&str, f64)]) -> Device {
    let spec = wavelyne_dsp::registry::find(type_id).expect("on the roster");
    let mut params = wavelyne_app::panel::defaults_of(type_id);
    for &(id, value) in set {
        let at = spec
            .params
            .iter()
            .position(|param| param.id == id)
            .expect("a control the device has");
        params[at] = value;
    }
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        params,
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    }
}

fn commit(session: &mut Session, gesture: (OpKind, Vec<wavelyne_project::Edit>)) {
    match session.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the session refused the gesture: {error}"),
    }
}

/// A part called `name` playing `samples`, at `gain_db`, through `devices`.
fn a_part(
    session: &mut Session,
    name: &str,
    samples: &[f32],
    gain_db: f32,
    devices: Vec<Device>,
) -> TrackId {
    let path = wav(name, samples);
    let mut track = Track::new(TrackKind::Audio, name);
    track.gain_db = gain_db;
    let id = track.id;
    commit(session, ops::add_track(track));
    let ppq = u64::from(session.project().ppq());
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let ticks = (f64::from(SECONDS) * 2.0 * ppq as f64).round() as u64;
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: name.to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 2,
        sample_rate: RATE,
        frames: samples.len() as u64,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(session, ops::import_audio(source, id, 0, ticks, name));
    for (at, device) in devices.into_iter().enumerate() {
        let held = session.project().track(id).expect("the track").clone();
        commit(
            session,
            wavelyne_project::chain::add_device(&held, device, at).expect("the chain takes it"),
        );
    }
    id
}

/// The three-part song, in a session; the vocal's compressor at a −50 dB threshold, 10:1.
fn song() -> (Session, [TrackId; 3]) {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let kick = a_part(&mut session, "Kick", &kick(), -6.0, Vec::new());
    let bass = a_part(&mut session, "Bass", &bass(), 3.0, Vec::new());
    let vox = a_part(
        &mut session,
        "Lead Vox",
        &vocal(),
        -10.0,
        vec![stock(
            "compressor",
            &[("threshold", -50.0), ("ratio", 10.0)],
        )],
    );
    (session, [kick, bass, vox])
}

fn spotify() -> wavelyne_app::loudness::LoudnessTarget {
    let (rows, _) = wavelyne_app::loudness::table_and_date().expect("the table parses");
    let ticked = vec!["spotify".to_owned(), "cd".to_owned()];
    mixit::first_ticked(&rows, &ticked)
        .expect("Spotify comes before the CD in the table")
        .clone()
}

fn plan(project: &wavelyne_project::Project, name: &str) -> MixPlan {
    let spool =
        std::env::temp_dir().join(format!("wavelyne-mixit-{name}-{}.part", std::process::id()));
    mixit::plan(project, &spotify(), &mut NoVoices, &spool, &|_, _| {}).expect("a mix")
}

/// What the session's mix is: every fader, every device's controls, the master.
fn state_of(project: &wavelyne_project::Project) -> (Vec<f32>, Vec<Vec<f64>>, usize, f32) {
    let tracks = project.tracks();
    (
        tracks.iter().map(|track| track.gain_db).collect(),
        tracks
            .iter()
            .flat_map(|track| {
                track
                    .chain
                    .devices
                    .iter()
                    .map(|device| device.params.clone())
            })
            .collect(),
        project.master_chain().devices.len(),
        project.master_gain_db(),
    )
}

#[test]
fn mix_it_for_me_lands_the_master_and_one_undo_puts_the_mix_back() {
    let (mut session, _) = song();
    let before = state_of(session.project());
    let planned = plan(session.project(), "lands");
    let row = spotify();
    assert_eq!(planned.report.destination, "spotify");
    assert!(
        planned.report.cards >= 1,
        "the vocal's compressor took its suggestion"
    );
    let gesture = mixit::gesture(session.project(), &planned);
    assert_eq!(gesture.0, OpKind::MixItForMe);
    commit(&mut session, gesture);
    let after = state_of(session.project());
    assert_ne!(before, after, "the mix moved");
    assert_eq!(before.0, after.0, "every fader where the producer left it");
    assert_eq!(after.2, 1, "a limiter at the end of the master's chain");

    // ⛔ The master as it now plays — the whole song through the product's renderer.
    let project = session.project();
    let (mixer, projection) = listen::wired(project);
    let mix = wavelyne_app::bounce::render(
        project,
        &mixer,
        &projection,
        RATE,
        None,
        wavelyne_app::bounce::Reading::Audible,
        0,
        wavelyne_app::exporting::silent(),
    )
    .expect("the song renders");
    let left: Vec<f32> = mix.chunks_exact(2).map(|f| f[0]).collect();
    let right: Vec<f32> = mix.chunks_exact(2).map(|f| f[1]).collect();
    let measured = wavelyne_studio::loudness::measure(&left, &right, RATE_F32);
    let tolerance = row.tolerance.unwrap_or(0.5);
    assert!(
        (f64::from(measured.integrated) - row.lufs).abs() <= tolerance,
        "the master reads {} LUFS against {} ± {tolerance}",
        measured.integrated,
        row.lufs
    );
    let ceiling = row.true_peak.unwrap_or(-1.0);
    assert!(
        f64::from(measured.true_peak_db) <= ceiling + 0.1,
        "the master peaks at {} dBTP over its {ceiling} dBTP ceiling",
        measured.true_peak_db
    );
    assert!(planned.report.lands, "{:?}", planned.report);

    // ⛔ ONE press of undo, and the whole mix is back.
    session
        .undo(2)
        .expect("undo")
        .expect("there is a step to undo");
    assert_eq!(
        state_of(session.project()),
        before,
        "one undo puts every fader, card and the master back"
    );
}

#[test]
fn the_same_song_mixes_the_same_way_every_time() {
    let (session, _) = song();
    let first = plan(session.project(), "first");
    let second = plan(&session.project().clone(), "second");
    assert_eq!(mixit::settings_of(&first), mixit::settings_of(&second));
    assert_eq!(first.report, second.report);
}

#[test]
fn a_locked_part_is_left_as_it_is() {
    let (mut session, [_, _, vox]) = song();
    commit(&mut session, ops::set_track_locked(vox, true));
    let planned = plan(session.project(), "locked");
    assert!(
        !planned.devices.iter().any(|(track, _, _)| *track == vox),
        "a locked part's cards are left alone"
    );
    assert!(planned
        .report
        .left_alone
        .iter()
        .any(|name| name == "Lead Vox"));
}

/// ⛔ 425.2 (G-R1): the master's limiter is the one the stock door makes — its defaults, its
/// slots and ⛔ its latency — so the saved project carries the delay the device really has. It was
/// built by hand with a latency of 0.
#[test]
fn the_masters_limiter_is_the_one_the_stock_door_makes() {
    let (session, _) = song();
    let planned = plan(session.project(), "door");
    let limiter = planned
        .master_chain
        .devices
        .last()
        .expect("a limiter at the end of the master's chain");
    let door =
        wavelyne_app::plugins::stock_device("limiter").expect("the Wavelyne Limiter is stock");
    assert!(door.latency_samples > 0, "the Wavelyne Limiter looks ahead");
    assert_eq!(
        limiter.latency_samples, door.latency_samples,
        "the saved latency is the device's"
    );
    assert_eq!(limiter.kind, door.kind);
    assert_eq!(limiter.domain, door.domain);
    assert_eq!(limiter.samples, door.samples);
    assert_eq!(limiter.params.len(), door.params.len());
}

/// ⛔ 425.2 (G-R2): a solo is the producer listening, not the mix. Every part is levelled soloed
/// or not, so the master lands the WHOLE mix — the same plan, to the bit, as with nothing soloed.
/// It landed the soloed part alone, and said it landed.
#[test]
fn a_solo_is_listening_and_the_master_lands_the_whole_mix() {
    let (mut session, [kick, _, _]) = song();
    let whole = plan(session.project(), "whole");
    commit(
        &mut session,
        ops::set_track_flag(kick, wavelyne_project::op::TrackField::Soloed, true),
    );
    let soloed = plan(session.project(), "soloed");
    assert_eq!(
        mixit::settings_of(&soloed),
        mixit::settings_of(&whole),
        "the kick soloed moved the mix"
    );
    assert_eq!(soloed.report, whole.report);
}

/// ⛔ TASK-869: **the master's effects held off, *Mix it for me* brings them back on.** The
/// limiter it sets is what makes the mix land, and a master holding its effects off would not
/// play it. The plan is the one it makes with the effects on; one undo holds them off again.
#[test]
fn the_masters_effects_held_off_are_brought_back_by_the_landing() {
    let (mut session, _) = song();
    let whole = plan(session.project(), "effects-on");
    let held = wavelyne_project::project::ProjectSettings {
        master_effects_off: true,
        ..session.project().settings().clone()
    };
    commit(&mut session, ops::set_settings(held));
    let from_held = plan(session.project(), "effects-held");
    assert_eq!(
        mixit::settings_of(&from_held),
        mixit::settings_of(&whole),
        "⛔ the effects held off moved the mix"
    );
    assert_eq!(from_held.report, whole.report);

    let landing = mixit::gesture(session.project(), &from_held);
    commit(&mut session, landing);
    assert!(
        !session.project().settings().master_effects_off,
        "⛔ the mix landed on a master that does not play its limiter"
    );
    session.undo(2).expect("one undo");
    assert!(
        session.project().settings().master_effects_off,
        "⛔ one undo did not put the master back as it was held"
    );
}

/// ⛔ 425.2 (G-R4): a card its group switched off is not heard — `silenced_by_group`, the one
/// answer the mixer, the rack and the bounce share — so *Mix it for me* leaves it as it is, as it
/// leaves a card switched off on its own. Its part is still levelled.
#[test]
fn a_card_its_group_switched_off_is_left_as_it_is() {
    let (mut session, [_, _, vox]) = song();
    let held = session.project().track(vox).expect("the vocal").clone();
    let compressor = held.chain.devices[0].id;
    let eq = stock("channel_strip", &[]);
    let eq_id = eq.id;
    commit(
        &mut session,
        wavelyne_project::chain::add_device(&held, eq, 1).expect("the chain takes it"),
    );
    let grouped = wavelyne_project::groups::group_devices(
        session.project(),
        vox,
        &[compressor, eq_id],
        "Glue",
    )
    .expect("the two group");
    commit(&mut session, grouped);
    let group = session
        .project()
        .track(vox)
        .expect("the vocal")
        .device_groups[0]
        .id;
    let off = wavelyne_project::groups::set_group_enabled(session.project(), vox, group, false)
        .expect("the group switches off");
    commit(&mut session, off);

    let planned = plan(session.project(), "group-off");
    assert!(
        !planned.devices.iter().any(|(track, _, _)| *track == vox),
        "a card its group switched off took a suggestion: {:?}",
        planned.devices
    );
}

/// ⛔⛔ ***Mix it for me* keeps the producer's balance** — no part's fader and no group's moves.
/// Each part's level by its role read a stored target loudness per kind of part from the track's
/// name: Landr's US 9,304,988 B2 (in force to 2034-08-30) claims exactly that, production
/// settings assigned from stored records picked by what the audio is. Only the master moves.
#[test]
fn mix_it_for_me_moves_no_fader() {
    let (session, _) = song();
    let planned = plan(session.project(), "no-fader");
    let gesture = mixit::gesture(session.project(), &planned);
    let faders: Vec<_> = gesture
        .1
        .iter()
        .filter(|edit| {
            matches!(
                edit.target,
                wavelyne_project::op::Target::TrackField {
                    field: wavelyne_project::op::TrackField::GainDb,
                    ..
                }
            )
        })
        .collect();
    assert!(faders.is_empty(), "a fader moved: {faders:?}");
}

#[test]
fn nothing_ticked_is_said() {
    let (rows, _) = wavelyne_app::loudness::table_and_date().expect("the table parses");
    assert!(mixit::first_ticked(&rows, &[]).is_none());
}
