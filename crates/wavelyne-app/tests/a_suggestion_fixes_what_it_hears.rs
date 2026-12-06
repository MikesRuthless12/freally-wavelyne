//! ⛔⛔ **A SUGGESTION ON EVERY CARD FIXES WHAT IT HEARS** — Phase M6, TASK-420 (FR-128).
//!
//! TASK-420's Verify: *"tests that a suggestion is deterministic for a given mix; per kind of
//! card, a planted problem (a resonance, too much reduction, harsh sibilance, an out-of-phase
//! side) produces the suggestion that fixes it and Apply fixes it measurably."*
//!
//! Each test plants the problem in a part's file, puts the card on the part's track, asks the
//! card for its suggestion through the product's own path (`suggest::for_device`: the part
//! rendered offline up to the card, measured, read by the card's rule), applies it as the page
//! does (`suggest::device_gesture`: one `Operation`), renders what leaves the card again and
//! measures the problem gone. ⛔ And a suggestion asked twice of the same mix is the same
//! suggestion, to the bit.

// ⚠ The policy is already "expect is fine in a test" (`clippy.toml`); the lint cannot see it in
// the helpers outside a `#[test]`, so this says so where it can read it.
#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use wavelyne_app::suggest::listen::{self, Point, RATE, RATE_F32};
use wavelyne_app::suggest::{self, rules, Suggestion, WhyKind};
use wavelyne_audio::mixer::NoVoices;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, DeviceKind, Domain, StripFxField, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};
use wavelyne_studio::biquad::{Design, Shape, State};
use wavelyne_studio::suggest::{measure, window_levels, Measurement};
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

/// Seconds of every planted part.
const SECONDS: f32 = 6.0;

fn commit(project: &mut Project, gesture: (OpKind, Vec<wavelyne_project::Edit>)) {
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// A float WAV of `left`/`right` at [`RATE`], in the temp folder.
fn wav(name: &str, left: &[f32], right: &[f32]) -> PathBuf {
    // ⚠ A file of its own every time: the tests run at once, and two writing one name race.
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "wavelyne-suggest-{name}-{}-{made}.wav",
        std::process::id()
    ));
    let frames = u32::try_from(left.len()).expect("a short fixture");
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
    for (l, r) in left.iter().zip(right) {
        bytes.extend_from_slice(&l.to_le_bytes());
        bytes.extend_from_slice(&r.to_le_bytes());
    }
    std::fs::write(&path, bytes).expect("the fixture is written");
    path
}

/// A stock audio effect at its defaults, with `set` (control id, value) on top.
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

/// ⛔ A project of one audio track called `name` playing `left`/`right`, through `device`.
fn a_part(name: &str, left: &[f32], right: &[f32], device: Device) -> (Project, TrackId, DeviceId) {
    let path = wav(name, left, right);
    let mut project = Project::new(AuthorId::nil(), "Suggest", 0);
    let track = Track::new(TrackKind::Audio, name);
    let id = track.id;
    commit(&mut project, ops::add_track(track));
    place(&mut project, id, &path, left.len());
    let device_id = device.id;
    let held = project.track(id).expect("the track").clone();
    commit(
        &mut project,
        wavelyne_project::chain::add_device(&held, device, 0).expect("the chain takes it"),
    );
    (project, id, device_id)
}

/// `path` (`frames` long) placed on `track` from the top.
fn place(project: &mut Project, track: TrackId, path: &Path, frames: usize) {
    let ppq = u64::from(project.ppq());
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let ticks = (frames as f64 / f64::from(RATE) * 2.0 * ppq as f64).round() as u64;
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "part".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 2,
        sample_rate: RATE,
        frames: frames as u64,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(project, ops::import_audio(source, track, 0, ticks, "part"));
}

fn noise(seconds: f32, amplitude: f32, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (seconds * RATE_F32) as usize;
    (0..n).map(|_| amplitude * rng.next_bipolar()).collect()
}

fn sine(hz: f32, amplitude: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 / RATE_F32;
            amplitude * (std::f32::consts::TAU * hz * t).sin()
        })
        .collect()
}

fn ask(project: &Project, track: TrackId, device: DeviceId) -> Suggestion {
    suggest::for_device(
        project,
        track,
        device,
        &mut NoVoices,
        wavelyne_app::exporting::silent(),
    )
    .expect("a suggestion")
}

/// ⛔ Apply as the page does: one `Operation`, of its own kind.
fn apply(project: &mut Project, track: TrackId, device: DeviceId, suggestion: &Suggestion) {
    let held = project.track(track).expect("the track").clone();
    let gesture = suggest::device_gesture(&held, device, &suggest::applied(suggestion))
        .expect("Apply is a gesture");
    assert_eq!(gesture.0, OpKind::ApplySuggestion);
    assert_eq!(gesture.1.len(), 1, "one device, one edit");
    let before = project.log().operations().len();
    commit(project, gesture);
    assert_eq!(
        project.log().operations().len(),
        before + 1,
        "one operation"
    );
}

fn heard(project: &Project, track: TrackId, point: Point) -> (Vec<f32>, Vec<f32>) {
    let part = listen::listen(
        project,
        track,
        point,
        &mut NoVoices,
        wavelyne_app::exporting::silent(),
    )
    .expect("it renders")
    .expect("the point is there");
    (part.left, part.right)
}

fn measured(project: &Project, track: TrackId, point: Point) -> Measurement {
    let (left, right) = heard(project, track, point);
    measure(&left, &right, RATE_F32)
}

/// ⛔⛔ **A SUGGESTION NEVER READS WHAT A TRACK IS** — Landr's US 9,304,988 B2 (in force to
/// 2034-08-30) claims production settings assigned from stored records picked by what the audio
/// is (its *classification features*, from the track's name among others). The old role table
/// did exactly that: a name read as Kick, Vocal or Pad, and that role's stored reduction, floor,
/// echo and room. So the same part under four names gets the same suggestion on every kind of
/// card, and on the strip: every setting comes from the part's own sound and the song's tempo.
#[test]
fn a_suggestion_never_reads_what_the_track_is_called() {
    let voice = dynamic(41);
    let rumble = sine(40.0, 0.2, voice.len());
    let part: Vec<f32> = voice.iter().zip(&rumble).map(|(v, r)| v + r).collect();
    let names = ["Lead Vox", "Kick", "Warm Pad", "Track 7"];
    let cards: [(&str, &[(&str, f64)]); 5] = [
        ("eq", &[]),
        ("program_eq", &[]),
        ("compressor", &[("threshold", -50.0), ("ratio", 10.0)]),
        ("delay", &[]),
        ("reverb", &[]),
    ];
    for (type_id, set) in cards {
        let said: Vec<_> = names
            .iter()
            .map(|name| {
                let (project, track, device) = a_part(name, &part, &part, stock(type_id, set));
                let suggestion = ask(&project, track, device);
                (suggestion.reasons, suggestion.changes)
            })
            .collect();
        assert!(
            said.windows(2).all(|pair| pair[0] == pair[1]),
            "{type_id}: one part, four names, four suggestions: {said:#?}"
        );
    }
    let strips: Vec<_> = names
        .iter()
        .map(|name| {
            let (project, track, _) = a_part(name, &part, &part, stock("channel_strip", &[]));
            let suggestion = suggest::for_strip(
                &project,
                track,
                &mut NoVoices,
                wavelyne_app::exporting::silent(),
            )
            .expect("a suggestion");
            (suggestion.reasons, suggestion.changes)
        })
        .collect();
    assert!(
        strips.windows(2).all(|pair| pair[0] == pair[1]),
        "the strip: {strips:#?}"
    );
}

#[test]
fn a_suggestion_is_the_same_for_the_same_mix() {
    let hiss = noise(SECONDS, 0.1, 21);
    let part: Vec<f32> = hiss
        .iter()
        .zip(sine(2_500.0, 0.3, hiss.len()))
        .map(|(a, b)| a + b)
        .collect();
    let (project, track, device) = a_part("Keys", &part, &part, stock("eq", &[]));
    let first = ask(&project, track, device);
    let second = ask(&project, track, device);
    assert_eq!(first, second, "the same mix, the same suggestion");
    // ⛔ And a copy of the project — the same mix, another object — the same again.
    let third = ask(&project.clone(), track, device);
    assert_eq!(first, third);
}

#[test]
fn an_eq_levels_a_planted_resonance() {
    let hiss = noise(SECONDS, 0.1, 22);
    let part: Vec<f32> = hiss
        .iter()
        .zip(sine(2_500.0, 0.3, hiss.len()))
        .map(|(a, b)| a + b)
        .collect();
    let (mut project, track, device) = a_part("Keys", &part, &part, stock("eq", &[]));
    let suggestion = ask(&project, track, device);
    let lead = suggestion.reasons.first().expect("a reason");
    assert_eq!(lead.kind, WhyKind::Resonance, "{suggestion:?}");
    assert!((lead.hz.expect("where") - 2_500.0).abs() < 25.0, "{lead:?}");
    let gain = suggestion
        .changes
        .iter()
        .find(|change| change.id.starts_with("gain"))
        .expect("a band's gain moves");
    assert!(gain.to <= -3.0, "{gain:?}");

    let before = measured(&project, track, Point::After(device))
        .resonance()
        .expect("the ring passes the flat EQ");
    apply(&mut project, track, device, &suggestion);
    let after = measured(&project, track, Point::After(device)).resonance();
    let left = after.map_or(0.0, |found| found.excess_db);
    assert!(
        left <= before.excess_db - 6.0,
        "the resonance stood {} dB out and stands {left} dB after Apply",
        before.excess_db
    );
}

/// A part with loud and quiet moments: noise at −12 dBFS gated on and off, a body at −24.
fn dynamic(seed: u64) -> Vec<f32> {
    let loud = noise(SECONDS, 0.43, seed);
    loud.iter()
        .enumerate()
        .map(|(i, x)| {
            if (i / 12_000).is_multiple_of(2) {
                *x
            } else {
                0.25 * *x
            }
        })
        .collect()
}

#[test]
fn a_compressor_taking_too_much_is_brought_back_to_what_its_crest_asks() {
    let part = dynamic(23);
    let (mut project, track, device) = a_part(
        "Lead Vox",
        &part,
        &part,
        stock("compressor", &[("threshold", -50.0), ("ratio", 10.0)]),
    );
    let taken = |project: &Project| -> f64 {
        let (left, right) = heard(project, track, Point::Before(device));
        let held = project
            .track(track)
            .and_then(|t| t.chain.devices.iter().find(|d| d.id == device))
            .expect("the device")
            .clone();
        let spec = wavelyne_dsp::registry::find("compressor").expect("compressor");
        let mut values = held.params.clone();
        for (id, value) in [("makeup", 0.0), ("mix", 100.0)] {
            let at = spec.params.iter().position(|p| p.id == id).expect("there");
            values[at] = value;
        }
        let out = rules::run("compressor", &values, &left, &right, 120.0, 0).expect("it runs");
        rules::reduction_db((&left, &right), (&out.0, &out.1), 480)
    };
    let before = taken(&project);
    assert!(before > 15.0, "the planted compressor takes {before} dB");
    let suggestion = ask(&project, track, device);
    assert_eq!(
        suggestion.reasons[0].kind,
        WhyKind::Reduction,
        "{suggestion:?}"
    );
    assert!(suggestion
        .changes
        .iter()
        .any(|c| c.id == "threshold" && c.to > c.from));
    apply(&mut project, track, device, &suggestion);
    let after = taken(&project);
    // ⛔ The reduction the part's own crest asks (`rules::reduction_for`), never a role's.
    let crest = f64::from(measured(&project, track, Point::Before(device)).crest_db());
    let wanted = rules::reduction_for(crest);
    assert!(
        (after - wanted).abs() <= 1.5,
        "it took {before} dB and takes {after} dB after Apply; its crest asks {wanted} dB"
    );
}

/// A vowel with a burst of hiss band-passed at 7 kHz for 60 ms in every 300 ms.
fn sibilant(seed: u64) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (SECONDS * RATE_F32) as usize;
    let vowel: Vec<f32> = sine(220.0, 0.25, n)
        .iter()
        .zip(sine(660.0, 0.08, n))
        .map(|(a, b)| a + b)
        .collect();
    let band = Design::new(Shape::BandPass, 7_000.0, 3.0, 0.0, RATE_F32);
    let mut state = State::default();
    let hiss: Vec<f32> = noise(SECONDS, 0.9, seed)
        .into_iter()
        .map(|x| state.run(&band, x))
        .collect();
    vowel
        .iter()
        .zip(&hiss)
        .enumerate()
        .map(|(i, (v, h))| if i % 14_400 < 2_880 { 0.1 * v + h } else { *v })
        .collect()
}

#[test]
fn a_de_esser_takes_harsh_sibilance_down_and_leaves_the_vowels() {
    let part = sibilant(24);
    let (mut project, track, device) = a_part(
        "Lead Vox",
        &part,
        &part,
        stock("de_esser", &[("frequency", 3_000.0), ("threshold", 0.0)]),
    );
    let input = measured(&project, track, Point::Before(device));
    let mask = input.sibilant.clone();
    let vowels: Vec<bool> = input
        .levels
        .iter()
        .zip(&mask)
        .map(|(&level, &s)| !s && level > -40.0)
        .collect();
    let suggestion = ask(&project, track, device);
    assert_eq!(
        suggestion.reasons[0].kind,
        WhyKind::Sibilance,
        "{suggestion:?}"
    );
    let centre = suggestion
        .changes
        .iter()
        .find(|change| change.id == "frequency")
        .expect("the band moves to the hiss");
    assert!((centre.to - 7_000.0).abs() < 700.0, "{centre:?}");

    // ⚠ The hiss as the part brings it, and as the misplaced de-esser lets it through (it takes
    // a little: its band's skirt reaches 7 kHz).
    let sib_in = mean_db(&input.top_levels, &mask);
    let (left, right) = heard(&project, track, Point::After(device));
    let (_, tops) = window_levels(&left, &right, RATE_F32);
    let sib_planted = mean_db(&tops, &mask);
    apply(&mut project, track, device, &suggestion);
    let (left, right) = heard(&project, track, Point::After(device));
    let (levels, tops) = window_levels(&left, &right, RATE_F32);
    let sib_after = mean_db(&tops, &mask);
    // ⛔ The rule asks the de-esser for 6 dB off the hiss the part brings.
    assert!(
        sib_after <= sib_in - 5.0,
        "the hiss arrives at {sib_in} dB and leaves at {sib_after} dB after Apply: {suggestion:?}"
    );
    assert!(
        sib_after <= sib_planted - 1.0,
        "the misplaced de-esser let {sib_planted} dB through; after Apply {sib_after} dB"
    );
    let vowel_before = mean_db(&input.levels, &vowels);
    let vowel_after = mean_db(&levels, &vowels);
    assert!(
        (vowel_after - vowel_before).abs() <= 1.0,
        "the vowels moved from {vowel_before} to {vowel_after} dB"
    );
}

/// The power mean of the windows `mask` marks, dB.
fn mean_db(levels: &[f32], mask: &[bool]) -> f64 {
    let (mut sum, mut count) = (0.0f64, 0usize);
    for (&level, _) in levels.iter().zip(mask).filter(|(_, &m)| m) {
        sum += 10f64.powf(f64::from(level) / 10.0);
        count += 1;
    }
    assert!(count > 0, "no window marked");
    #[allow(clippy::cast_precision_loss)]
    let mean = sum / count as f64;
    10.0 * mean.log10()
}

#[test]
fn an_out_of_phase_side_is_made_mono_safe() {
    // ⛔ A side 1.2 times the mid, unrelated to it: the channels correlate at −0.18.
    let mid = noise(SECONDS, 0.15, 25);
    let side: Vec<f32> = noise(SECONDS, 0.18, 26);
    let left: Vec<f32> = mid.iter().zip(&side).map(|(m, s)| m + s).collect();
    let right: Vec<f32> = mid.iter().zip(&side).map(|(m, s)| m - s).collect();
    let (mut project, track, device) = a_part("Pad", &left, &right, stock("utility", &[]));
    let before = measured(&project, track, Point::After(device))
        .stereo
        .correlation();
    assert!(before < 0.0, "planted at {before}");
    let suggestion = ask(&project, track, device);
    assert_eq!(suggestion.reasons[0].kind, WhyKind::Width, "{suggestion:?}");
    apply(&mut project, track, device, &suggestion);
    let after = measured(&project, track, Point::After(device))
        .stereo
        .correlation();
    assert!(
        after >= rules::MONO_SAFE - 0.05,
        "the channels correlated at {before} and at {after} after Apply"
    );
}

#[test]
fn a_channel_turned_over_is_turned_back() {
    let take = noise(SECONDS, 0.3, 27);
    let left = take.clone();
    let right: Vec<f32> = take.iter().map(|x| -0.9 * x).collect();
    let (mut project, track, device) = a_part("Guitar", &left, &right, stock("utility", &[]));
    let suggestion = ask(&project, track, device);
    assert_eq!(
        suggestion.reasons[0].kind,
        WhyKind::Polarity,
        "{suggestion:?}"
    );
    apply(&mut project, track, device, &suggestion);
    let after = measured(&project, track, Point::After(device))
        .stereo
        .correlation();
    assert!(after > 0.9, "the channels correlate at {after} after Apply");
}

#[test]
fn a_delay_and_a_room_keep_time_with_the_song() {
    let part = dynamic(28);
    // 120 BPM (the project's own): a quarter is 500 ms, a 64th 31 ms, a bar 2 s.
    let (project, track, device) = a_part("Lead Vox", &part, &part, stock("delay", &[]));
    let echo = ask(&project, track, device);
    assert_eq!(echo.reasons[0].kind, WhyKind::Echo, "{echo:?}");
    let time = echo
        .changes
        .iter()
        .find(|c| c.id == "time")
        .expect("the time");
    assert!((time.to - 500.0).abs() < 0.1, "{time:?}");
    let sync = echo
        .changes
        .iter()
        .find(|c| c.id == "sync")
        .expect("synced");
    assert!(
        (sync.to - 5.0).abs() < f64::EPSILON,
        "1/4 is the sixth choice: {sync:?}"
    );

    let (project, track, device) = a_part("Lead Vox", &part, &part, stock("reverb", &[]));
    let room = ask(&project, track, device);
    assert_eq!(room.reasons[0].kind, WhyKind::Space, "{room:?}");
    let decay = room
        .changes
        .iter()
        .find(|c| c.id == "decay")
        .expect("the decay");
    assert!((decay.to - 2.0).abs() < 0.01, "a bar at 120 BPM: {decay:?}");
    let predelay = room
        .changes
        .iter()
        .find(|c| c.id == "predelay")
        .expect("the pre-delay");
    assert!((predelay.to - 31.0).abs() < 1.0, "{predelay:?}");
}

#[test]
fn the_strip_knobs_cut_a_planted_boom_and_compress_a_vocal_as_one_step() {
    // ⛔ A voice with its loud and quiet phrases, and a 60 Hz hum under it: over a quarter of the
    // part under 120 Hz, yet under half, so its weight is not down there. The strip's Low shelf
    // for the boom, and its compressor for what the part's crest asks.
    let voice = dynamic(31);
    let hum = sine(60.0, 0.2, voice.len());
    let part: Vec<f32> = voice.iter().zip(&hum).map(|(v, h)| v + h).collect();
    let (mut project, track, _) = a_part("Lead Vox", &part, &part, stock("channel_strip", &[]));
    let arriving = measured(&project, track, Point::Strip);
    assert!(
        !arriving.lives_low() && arriving.share_below(120.0) >= -6.0,
        "the planted boom: {} dB under 120 Hz",
        arriving.share_below(120.0)
    );
    let suggestion = suggest::for_strip(
        &project,
        track,
        &mut NoVoices,
        wavelyne_app::exporting::silent(),
    )
    .expect("a suggestion");
    assert!(
        suggestion
            .reasons
            .iter()
            .any(|why| why.kind == WhyKind::Boom),
        "{suggestion:?}"
    );
    assert!(suggestion
        .reasons
        .iter()
        .any(|why| why.kind == WhyKind::Reduction));
    let ids: Vec<&str> = suggestion.changes.iter().map(|c| c.id.as_str()).collect();
    assert!(
        ids.contains(&"eqLowDb") && ids.contains(&"compressorOn"),
        "{ids:?}"
    );

    // ⚠ The boom against the voice's own band, so the compressor (which moves both) cannot hide
    // the shelf's work.
    let boom = |m: &Measurement| m.share_below(120.0) - m.share_between(300.0, 6_000.0);
    let heard_before = measured(&project, track, Point::Part);
    let low_before = boom(&heard_before);
    let held = project.track(track).expect("the track").clone();
    let gesture = suggest::strip_gesture(&held, &suggest::applied(&suggestion)).expect("Apply");
    assert_eq!(gesture.0, OpKind::ApplySuggestion);
    let before = project.log().operations().len();
    commit(&mut project, gesture);
    assert_eq!(
        project.log().operations().len(),
        before + 1,
        "one operation"
    );
    let after = measured(&project, track, Point::Part);
    assert!(
        boom(&after) <= low_before - 3.0,
        "the boom stood {low_before} dB against the voice and stands {} dB after Apply",
        boom(&after)
    );
    // ⛔ And the compressor takes what the part's crest asks off the loud moments: the strip as
    // applied against the same strip with its compressor off, both with no makeup.
    let strip_with = |on: f32| -> (Vec<f32>, Vec<f32>) {
        let mut copy = project.clone();
        for (field, value) in [
            (StripFxField::CompressorOn, on),
            (StripFxField::CompressorMakeupDb, 0.0),
        ] {
            let _ = copy.commit(ops::set_track_fx(track, field, value), 2);
        }
        heard(&copy, track, Point::Part)
    };
    let (off, on) = (strip_with(0.0), strip_with(1.0));
    let taken = rules::reduction_db((&off.0, &off.1), (&on.0, &on.1), 480);
    let wanted = rules::reduction_for(f64::from(arriving.crest_db()));
    assert!(
        (taken - wanted).abs() <= 1.5,
        "the strip compressor takes {taken} dB off the loud moments: {suggestion:?}"
    );
}

#[test]
fn a_matter_of_taste_suggests_nothing_and_says_so() {
    let part = dynamic(29);
    let (project, track, device) = a_part("Keys", &part, &part, stock("granular_wash", &[]));
    let suggestion = ask(&project, track, device);
    assert_eq!(suggestion.reasons[0].kind, WhyKind::Taste);
    assert!(suggestion.changes.is_empty());
}

#[test]
fn a_hosted_plugin_or_a_gone_device_is_refused_in_words() {
    let part = dynamic(30);
    let (project, track, _) = a_part("Keys", &part, &part, stock("channel_strip", &[]));
    let refused = suggest::for_device(
        &project,
        track,
        DeviceId::new(),
        &mut NoVoices,
        wavelyne_app::exporting::silent(),
    );
    assert!(matches!(refused, Err(suggest::SuggestError::NoDevice)));
    let held = project.track(track).expect("there");
    let nonsense = [suggest::Applied {
        id: "no_such_control".to_owned(),
        value: 1.0,
    }];
    let device = held.chain.devices[0].id;
    assert!(matches!(
        suggest::device_gesture(held, device, &nonsense),
        Err(suggest::SuggestError::NoControl(_))
    ));

    // ⛔ 425.2: the hosted plugin the test is named for — measured and applied, both refused
    // in words, before anything renders.
    let mut project = project;
    let hosted = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Vst3 {
            identity: wavelyne_project::track::PluginIdentity {
                uid: "0123456789ABCDEF".to_owned(),
                name: "A Vendor's EQ".to_owned(),
                vendor: "A Vendor".to_owned(),
                version: "1.0.0".to_owned(),
            },
        },
        domain: Domain::Audio,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let hosted_id = hosted.id;
    let held = project.track(track).expect("there").clone();
    commit(
        &mut project,
        wavelyne_project::chain::add_device(&held, hosted, 1).expect("the chain takes it"),
    );
    let refused = suggest::for_device(
        &project,
        track,
        hosted_id,
        &mut NoVoices,
        wavelyne_app::exporting::silent(),
    );
    assert!(
        matches!(refused, Err(suggest::SuggestError::NotOurs)),
        "{refused:?}"
    );
    let held = project.track(track).expect("there");
    let applied = [suggest::Applied {
        id: "gain".to_owned(),
        value: 1.0,
    }];
    assert!(matches!(
        suggest::device_gesture(held, hosted_id, &applied),
        Err(suggest::SuggestError::NotOurs)
    ));
}
