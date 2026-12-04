//! ⛔⛔ **A SHOWN FACE READS WHAT ITS DEVICE MEASURED** — TASK-414 (FR-122).
//!
//! Every gate here runs the real thing end to end on this side of the seam: a
//! project's devices built through the one door (`Mixer::to_graph`), rendered
//! by the plan with the live stream's taps carrying a face bank, read back by
//! the poll (`FaceDesk::serve`) as the bytes a window receives, and decoded
//! here by the layout `src/lib/faceBridge.ts` decodes. One gate per kind of
//! reading a face draws:
//!
//! - **a spectrum and a curve** — a known tone through an EQ reads its level in
//!   and its level plus the EQ's own curve out;
//! - **a gain reduction** — a compressor fed a known level reports exactly
//!   what the same compressor, run beside it on the same blocks, took off;
//! - **a keyed gain reduction** — the ducker reports its key's duck, and
//!   nothing without one;
//! - **a correlation** — the doubler's falls as its spread widens;
//! - ⛔ and the two absences: a face nobody shows is not copied, and a render
//!   that is not the live stream's never draws into a shown face.

use std::time::Instant;

use wavelyne_audio::faces::FaceBank;
use wavelyne_audio::faceview::{
    FaceDesk, ENTRY_BYTES, FACE_HEADER_BYTES, HEADER_BYTES, NEED_SPECTRUM, NEED_STEREO,
    SPECTRUM_BANDS,
};
use wavelyne_audio::graph::{RenderPlan, MAX_BLOCK_FRAMES};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelId, ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::taps::Taps;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// One block of frames, as the live stream hands them.
const FRAMES: usize = 128;

/// The device whose face is shown.
const SHOWN: [u8; 16] = [0x41; 16];
/// The same device's id as a window writes it.
const SHOWN_ID: &str = "41414141-4141-4141-4141-414141414141";

/// ⛔ A bank of the test's own — see `FaceBank::global`'s note — kept for
/// the life of the test binary, as the product's is kept for the process.
fn bank() -> &'static FaceBank {
    Box::leak(Box::new(FaceBank::new()))
}

/// A device's controls: its defaults, with `set` (by id) over them.
fn controls(type_id: &str, set: &[(&str, f64)]) -> Vec<f64> {
    let Some(spec) = wavelyne_dsp::registry::find(type_id) else {
        panic!("{type_id} is not on the roster");
    };
    let mut values = spec.defaults();
    for (id, value) in set {
        match spec.params.iter().position(|param| param.id == *id) {
            Some(at) => values[at] = *value,
            None => panic!("{type_id} has no {id}"),
        }
    }
    values
}

/// One of Wavelyne's own devices, keyed so its face can be shown.
fn stock(type_id: &str, params: Vec<f64>, key: [u8; 16]) -> ChainSlot {
    StockSlot {
        type_id: type_id.to_owned(),
        params,
        state: Vec::new(),
        samples: Vec::new(),
        key: Some(key),
    }
    .into()
}

/// A track hearing the live input, with `chain` on it.
fn listening(mixer: &mut Mixer, name: &str, chain: Vec<ChainSlot>) -> ChannelId {
    let id = mixer.add(ChannelKind::Track, name);
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the channel that was just added is not there");
    };
    strip.input = Some(0);
    strip.monitor = true;
    strip.chain = chain;
    id
}

/// A project of one track carrying `chain`.
fn one_track(chain: Vec<ChainSlot>) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    listening(&mut mixer, "Track", chain);
    mixer
}

/// The plan, rolling.
fn plan_of(mixer: &Mixer) -> RenderPlan {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    plan
}

/// Renders `blocks` blocks of `input(frame)` through `plan` with `taps`.
fn render(
    plan: &mut RenderPlan,
    taps: &Taps,
    from: usize,
    blocks: usize,
    input: impl Fn(usize) -> f32,
) {
    let meters = Meters::new(8);
    let mut output = vec![0.0_f32; FRAMES * 2];
    for block in from..from + blocks {
        let samples: Vec<f32> = (block * FRAMES..(block + 1) * FRAMES).map(&input).collect();
        let rendered = plan.process(&samples, 1, &mut output, 2, FRAMES, &meters, taps);
        assert_eq!(rendered, FRAMES, "the plan rendered a short block");
    }
}

/// A sine of `amplitude` at `hz`, frame `n`.
fn sine(amplitude: f32, hz: f32) -> impl Fn(usize) -> f32 {
    move |n| {
        #[allow(clippy::cast_precision_loss)]
        let t = n as f32 / 48_000.0;
        amplitude * (std::f32::consts::TAU * hz * t).sin()
    }
}

/// One block's entry, as the window decodes it.
#[derive(Clone, Copy, Debug)]
struct Entry {
    level_in: f32,
    level_out: f32,
    reduction_db: f32,
}

/// One face, as the window decodes it.
#[derive(Debug, Default)]
struct Face {
    cursor: u64,
    entries: Vec<Entry>,
    bands_in: Vec<f32>,
    bands_out: Vec<f32>,
    correlation: f32,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn float(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(word(bytes, at))
}

fn count(bytes: &[u8], at: usize) -> usize {
    usize::try_from(word(bytes, at)).unwrap_or(usize::MAX)
}

/// ⛔ **The window's read of one poll**: every face in it, by the layout
/// `faceview` writes and `faceBridge.ts` reads.
fn decode(bytes: &[u8]) -> Vec<Face> {
    assert_eq!(word(bytes, 0), wavelyne_audio::faceview::FACES_MAGIC);
    let faces = count(bytes, 8);
    let mut at = HEADER_BYTES;
    let mut out = Vec::new();
    for _ in 0..faces {
        let mut cursor = [0_u8; 8];
        cursor.copy_from_slice(&bytes[at + 16..at + 24]);
        let entries = count(bytes, at + 24);
        let bands = count(bytes, at + 28);
        let points = count(bytes, at + 32);
        let mut face = Face {
            cursor: u64::from_le_bytes(cursor),
            correlation: float(bytes, at + 48),
            ..Face::default()
        };
        at += FACE_HEADER_BYTES;
        for entry in 0..entries {
            let base = at + entry * ENTRY_BYTES;
            face.entries.push(Entry {
                level_in: float(bytes, base + 4),
                level_out: float(bytes, base + 8),
                reduction_db: float(bytes, base + 12),
            });
        }
        at += entries * ENTRY_BYTES;
        face.bands_in = (0..bands).map(|band| float(bytes, at + band * 4)).collect();
        at += bands * 4;
        face.bands_out = (0..bands).map(|band| float(bytes, at + band * 4)).collect();
        at += bands * 4 + points * 8;
        out.push(face);
    }
    assert_eq!(
        at,
        bytes.len(),
        "the poll's bytes were not one whole layout"
    );
    out
}

/// ⛔ A window's poll for the shown device: its history since `since`.
fn poll(desk: &FaceDesk<'_>, since: u64, needs: u32) -> Face {
    let bytes = desk.serve(
        "main",
        &format!("d={SHOWN_ID}.{since}.{needs}"),
        Instant::now(),
    );
    match decode(&bytes).pop() {
        Some(face) => face,
        None => panic!("the shown face was not in the poll"),
    }
}

/// The 1/6-octave band centred on 1 kHz.
const BAND_1K: usize = 34;

#[test]
fn a_known_tone_through_an_eq_shows_its_spectrum_and_its_curve() {
    // ⛔ Wavelyne EQ, band 1 a bell at 1 kHz, +9 dB: a −20 dBFS 1 kHz tone in
    // reads −20 dB at 1 kHz going in and −20 dB + the curve coming out.
    let params = controls(
        "eq",
        &[
            ("shape1", 2.0),
            ("freq1", 1_000.0),
            ("gain1", 9.0),
            ("q1", 1.0),
        ],
    );
    let curve_1k = match wavelyne_dsp::registry::build_with(
        "eq",
        &params.iter().copied().enumerate().collect::<Vec<_>>(),
        RATE,
        MAX_BLOCK_FRAMES,
    ) {
        Some(device) => device.curve_db_at(1_000.0).unwrap_or(f64::NAN),
        None => panic!("the EQ was not built"),
    };
    assert!(
        curve_1k > 6.0,
        "the EQ's own curve at 1 kHz is {curve_1k} dB"
    );

    let bank = bank();
    let desk = FaceDesk::new(bank);
    let _ = poll(&desk, 0, NEED_SPECTRUM);
    let mut plan = plan_of(&one_track(vec![stock("eq", params, SHOWN)]));
    let taps = Taps::none().with_faces(bank);
    let amplitude = 10_f32.powf(-20.0 / 20.0);
    render(&mut plan, &taps, 0, 64, sine(amplitude, 1_000.0));
    let face = poll(&desk, 0, NEED_SPECTRUM);

    assert_eq!(face.bands_in.len(), SPECTRUM_BANDS);
    let went_in = face.bands_in[BAND_1K];
    let came_out = face.bands_out[BAND_1K];
    assert!(
        (went_in + 20.0).abs() <= 1.5,
        "1 kHz went in at {went_in} dBFS"
    );
    #[allow(clippy::cast_possible_truncation)]
    let gap = (came_out - went_in) - curve_1k as f32;
    assert!(
        gap.abs() <= 0.5,
        "⛔ the spectrum rose {} dB at 1 kHz and the EQ's curve says {curve_1k:.2}",
        came_out - went_in
    );
    // ⚠ And every block was seen: 64 of them, in order, the levels the tone's.
    assert_eq!(face.entries.len(), 64);
    assert!((face.entries[63].level_in - amplitude).abs() < 0.01);
}

#[test]
fn a_compressor_fed_a_known_level_reports_the_gain_it_took_off() {
    // ⛔ Wavelyne Compressor at −30 dB, 4:1, a hard knee and a fast attack, fed a
    // −6 dBFS tone: the face reads exactly what the same compressor, run beside
    // the graph on the same blocks, says it took off.
    let set = [
        ("threshold", -30.0),
        ("ratio", 4.0),
        ("knee", 0.0),
        ("attack", 1.0),
    ];
    let params = controls("compressor", &set);
    let bank = bank();
    let desk = FaceDesk::new(bank);
    let _ = poll(&desk, 0, 0);
    let mut plan = plan_of(&one_track(vec![stock("compressor", params.clone(), SHOWN)]));
    let taps = Taps::none().with_faces(bank);
    let tone = sine(0.5, 1_000.0);
    let blocks = 200;
    render(&mut plan, &taps, 0, blocks, &tone);
    let face = poll(&desk, 0, 0);
    assert_eq!(face.entries.len(), blocks);

    // The twin, the same blocks.
    let Some(mut twin) = wavelyne_dsp::registry::build_with(
        "compressor",
        &params.iter().copied().enumerate().collect::<Vec<_>>(),
        RATE,
        MAX_BLOCK_FRAMES,
    ) else {
        panic!("the compressor was not built");
    };
    let mut twins = Vec::with_capacity(blocks);
    for block in 0..blocks {
        let lane: Vec<f64> = (block * FRAMES..(block + 1) * FRAMES)
            .map(|n| f64::from(tone(n)))
            .collect();
        let mut samples: Vec<f64> = lane.iter().chain(&lane).copied().collect();
        let context = wavelyne_dsp::device::Context {
            sample_rate: RATE,
            tempo_bpm: 120.0,
            rolling: true,
            ..wavelyne_dsp::device::Context::default()
        };
        twin.process(&mut wavelyne_dsp::device::Block::split(
            &mut samples,
            context,
        ));
        twins.push(twin.reduction_db().unwrap_or(f64::NAN).abs());
    }
    for (block, (entry, twin)) in face.entries.iter().zip(&twins).enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let twin = *twin as f32;
        assert!(
            (entry.reduction_db - twin).abs() < 0.05,
            "⛔ block {block}: the face read {} dB and the compressor took {twin} dB",
            entry.reduction_db
        );
    }
    let settled = face.entries[blocks - 1].reduction_db;
    // ⚠ 24 dB over a 4:1 threshold: about 18 dB taken, by whatever its sensing.
    assert!(
        (12.0..24.0).contains(&settled),
        "the settled reduction read {settled} dB"
    );
    let last = face.entries[blocks - 1];
    assert!((last.level_in - 0.5).abs() < 0.01);
    // ⚠ And the two levels are the device's own: with no makeup, what came out
    // is what went in less what it says it took.
    let gap = 20.0 * (last.level_in / last.level_out).log10();
    assert!(
        (gap - settled).abs() < 1.0,
        "the levels differ by {gap} dB and the device says it took {settled} dB"
    );
}

#[test]
fn the_ducker_reports_its_keys_duck_and_nothing_without_one() {
    // ⛔ Wavelyne Ducker, 12 dB deep, keyed from a muted beat that hears the
    // same input: loud bursts duck the bass, the quiet between lets it go.
    let burst = |n: usize| {
        #[allow(clippy::cast_precision_loss)]
        let saw = 2.0 * ((n % 97) as f32 / 97.0) - 1.0;
        if n % 24_000 < 2_400 {
            0.6 * saw
        } else {
            0.01 * saw
        }
    };
    let rig = |keyed: bool| {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let beat = listening(&mut mixer, "Beat", Vec::new());
        let bass = listening(
            &mut mixer,
            "Bass",
            vec![stock(
                "ducker",
                controls("ducker", &[("depth", 12.0)]),
                SHOWN,
            )],
        );
        if let Some(strip) = mixer.get_mut(beat) {
            strip.mute = true;
        }
        if keyed {
            if let Some(strip) = mixer.get_mut(bass) {
                strip.key_from = Some(beat);
            }
        }
        mixer
    };
    for keyed in [true, false] {
        let bank = bank();
        let desk = FaceDesk::new(bank);
        let _ = poll(&desk, 0, 0);
        let mut plan = plan_of(&rig(keyed));
        let taps = Taps::none().with_faces(bank);
        // Through the second burst (24 000 – 26 400) and 300 ms past it.
        let blocks = 26_400 / FRAMES + 120;
        render(&mut plan, &taps, 0, blocks, burst);
        let face = poll(&desk, 0, 0);
        let under = face.entries[(24_000 + 1_200) / FRAMES].reduction_db;
        let after = face.entries[blocks - 1].reduction_db;
        if keyed {
            assert!(
                (9.0..=12.5).contains(&under),
                "⛔ under its key's burst the ducker's face read {under} dB, not about 12"
            );
            assert!(after < 1.0, "past the burst the face still read {after} dB");
        } else {
            let most = face
                .entries
                .iter()
                .fold(0.0_f32, |most, entry| most.max(entry.reduction_db));
            assert!(
                most < 0.01,
                "⛔ with no key the ducker's face read {most} dB"
            );
        }
    }
}

#[test]
fn the_doublers_correlation_follows_its_spread() {
    // ⛔ Wavelyne Doubler, four voices at full mix: centred it is one sound
    // (correlation 1); spread wide, its sides part and the correlation falls.
    let saw = |n: usize| {
        #[allow(clippy::cast_precision_loss)]
        let phase = (n % 109) as f32 / 109.0;
        0.4 * (2.0 * phase - 1.0)
    };
    let mut read = Vec::new();
    for spread in [0.0, 50.0, 100.0] {
        let params = controls(
            "doubler",
            &[("voices", 3.0), ("spread", spread), ("mix", 100.0)],
        );
        let bank = bank();
        let desk = FaceDesk::new(bank);
        let _ = poll(&desk, 0, NEED_STEREO);
        let mut plan = plan_of(&one_track(vec![stock("doubler", params, SHOWN)]));
        let taps = Taps::none().with_faces(bank);
        render(&mut plan, &taps, 0, 200, saw);
        read.push(poll(&desk, 0, NEED_STEREO).correlation);
    }
    assert!(
        read[0] > 0.98,
        "⛔ centred, the doubler correlated {}",
        read[0]
    );
    assert!(
        read[0] > read[1] && read[1] > read[2],
        "⛔ the correlation did not fall as the spread widened: {read:?}"
    );
}

#[test]
fn a_face_nobody_shows_costs_its_device_nothing_but_a_look() {
    // ⛔ The bank is there and the device is keyed, but no window asks: its
    // face receives nothing. Then a window asks, and it does.
    let bank = bank();
    let mut plan = plan_of(&one_track(vec![stock(
        "compressor",
        controls("compressor", &[]),
        SHOWN,
    )]));
    let taps = Taps::none().with_faces(bank);
    render(&mut plan, &taps, 0, 20, sine(0.5, 440.0));
    assert!(bank
        .face(wavelyne_audio::rack::DeviceKey::Device(SHOWN))
        .is_none());
    assert_eq!(bank.shown(), 0);
    let desk = FaceDesk::new(bank);
    let first = poll(&desk, 0, 0);
    assert!(
        first.entries.is_empty(),
        "a face showed blocks from before it was shown"
    );
    render(&mut plan, &taps, 20, 10, sine(0.5, 440.0));
    let next = poll(&desk, first.cursor, 0);
    assert_eq!(next.entries.len(), 10);
}

#[test]
fn a_render_that_is_not_the_live_streams_never_draws_into_a_face() {
    // ⛔ An export of the same project — the same device ids — renders with
    // `Taps::none()`: the face a window shows stays empty.
    let bank = bank();
    let desk = FaceDesk::new(bank);
    let _ = poll(&desk, 0, 0);
    let mut export = plan_of(&one_track(vec![stock(
        "compressor",
        controls("compressor", &[]),
        SHOWN,
    )]));
    render(&mut export, &Taps::none(), 0, 40, sine(0.5, 440.0));
    let face = poll(&desk, 0, 0);
    assert!(
        face.entries.is_empty(),
        "⛔ an export drew {} blocks into a face on screen",
        face.entries.len()
    );
}

#[test]
fn an_instrument_shows_the_spectrum_of_what_it_plays() {
    // ⛔⛔ **THE M12–M14 RELEASE-WINDOW PROBE** (2026-11-14): Wavelyne Wavetable's panel, open
    // while a phrase played, never drew its declared live spectrum. ▶ An instrument runs through
    // `DeviceRack::process_notes_out`, and that door took no face: the engine copied nothing for
    // any instrument, so every instrument's face drew its resting picture for ever. ⛔ The same
    // tap an effect has, on the same audio thread, into the same rings: the poll then reads the
    // spectrum of what the instrument played.
    use wavelyne_audio::live::{LiveNotes, Target};
    use wavelyne_audio::midi::Message;

    let bank = bank();
    let desk = FaceDesk::new(bank);
    let _ = poll(&desk, 0, NEED_SPECTRUM);
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let keys = mixer.add(ChannelKind::Track, "Keys");
    match mixer.get_mut(keys) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = Some(stock("wavetable", controls("wavetable", &[]), SHOWN));
        }
        None => panic!("the channel that was just added is not there"),
    }
    let target = Target::new(4);
    target.follow(&mixer);
    let Some(lane) = target.lane_of(keys) else {
        panic!("the track has no lane");
    };
    let mut plan = plan_of(&mixer);
    let live = std::sync::Arc::new(LiveNotes::new(4));
    plan.set_live(std::sync::Arc::clone(&live));
    // ⚠ A held A below middle C: its default patch, as a producer first hears it.
    assert!(live.push(lane, Message::note_on(57, 100)));
    let taps = Taps::none().with_faces(bank);
    let blocks = 96;
    render(&mut plan, &taps, 0, blocks, |_| 0.0);
    let face = poll(&desk, 0, NEED_SPECTRUM);

    assert_eq!(
        face.entries.len(),
        blocks,
        "⛔ the instrument's face received {} of {blocks} blocks — nothing copied what it played",
        face.entries.len()
    );
    let loudest_out = face
        .entries
        .iter()
        .fold(0.0_f32, |peak, entry| peak.max(entry.level_out));
    assert!(
        loudest_out > 0.01,
        "the instrument played nothing its face could see: a peak of {loudest_out}"
    );
    assert_eq!(face.bands_out.len(), SPECTRUM_BANDS);
    let loudest_band = face.bands_out.iter().copied().fold(f32::MIN, f32::max);
    assert!(
        loudest_band > -40.0,
        "⛔ the spectrum of what it played peaks at {loudest_band} dBFS"
    );
    // ⚠ And what went IN to an instrument is nothing: its input is silence.
    let loudest_in = face
        .entries
        .iter()
        .fold(0.0_f32, |peak, entry| peak.max(entry.level_in));
    assert!(
        loudest_in.abs() < 1e-6,
        "an instrument heard {loudest_in} going in"
    );
}
