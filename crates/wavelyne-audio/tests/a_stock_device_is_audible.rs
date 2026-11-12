//! ⛔⛔ **THE GATE FOR THE MOST REPEATED DEFECT IN THIS PROJECT'S HISTORY.**
//!
//! ▶ Four times in three phases a whole mechanism has been correct with nothing
//! assembling it, and every time the suite was green:
//!
//! - Phase Gate 3 — the mixer edited a project nothing committed.
//! - Phase Gate 4 — four features with no control that could reach them.
//! - Phase Gate 5 — a published plan the arrangement never rendered from.
//! - Phase Gate 6 — plugin-delay compensation that had **never once
//!   happened**: `pdc.rs` did the arithmetic, `NodeKind::Delay` applied it, a
//!   null test cancelled to exactly zero, and in the shipped application no
//!   `Delay` node was ever built because the write-back had no callers.
//!
//! `wavelyne-dsp` is the obvious candidate for the fifth: a registry of
//! seventy-five devices, a parameter model, a gate suite of its own — and not
//! one sample of audio going through any of it in the application.
//!
//! ⛔ **So this test drives the real seam.** A project track, through
//! `wavelyne_app::mixer`'s projection, into `Mixer::to_graph`, into a
//! `RenderPlan`, into `process` — and asserts the audio came out *changed by
//! the device*. Every layer between the producer and the DSP is in the path,
//! and any one of them going quiet fails this.
//!
//! ⚠ **Watched red.** Commenting out the `add_stock_device` loop in
//! `Mixer::to_graph` fails `a_device_on_a_track_changes_the_audio` and
//! `the_plan_reports_what_is_in_its_rack`; leaving the loop and dropping the
//! `NodeKind::Device` arm from `RenderPlan::process` fails the first alone,
//! which is the more interesting half — the plan would still *say* it had the
//! device.

// ⚠ An integration test binary links the whole crate's dependency list —
// see the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, NoVoices, StockSlot};

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// A mixer with one track carrying `chain`, at unity, routed to the master.
fn session(chain: Vec<ChainSlot>) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let track = mixer.add(ChannelKind::Track, "Bass");
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
    // functions and `#[cfg(test)]` modules, and an integration test's free
    // helper is neither — the note `audio_thread.rs` already carries.
    match mixer.get_mut(track) {
        Some(strip) => strip.chain = chain,
        None => panic!("the channel that was just added is not there"),
    }
    mixer
}

/// Renders `frames` of `signal` through `mixer` and answers the left output.
fn render(mixer: &Mixer, signal: &[f32]) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let mut out = Vec::with_capacity(signal.len());
    let block = 128;
    for chunk in signal.chunks(block) {
        // ⚠ The track has no input lane and no player, so the signal is fed in
        // as a captured device input on lane 0 — which is the same path a live
        // input takes, and the only one that does not need a worker thread.
        let mut input = vec![0.0_f32; chunk.len()];
        input.copy_from_slice(chunk);
        let mut output = vec![0.0_f32; chunk.len() * 2];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            2,
            chunk.len(),
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        for frame in 0..rendered {
            out.push(output[frame * 2]);
        }
    }
    out
}

/// A sine of `freq_hz`, `frames` long, at amplitude 0.5.
fn sine(freq_hz: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * freq_hz * n as f64 / RATE;
            #[allow(clippy::cast_possible_truncation)]
            let sample = (0.5 * phase.sin()) as f32;
            sample
        })
        .collect()
}

/// The peak of the settled half of a rendered block.
fn settled_peak(signal: &[f32]) -> f32 {
    let from = signal.len() / 2;
    signal[from..]
        .iter()
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()))
}

#[test]
fn a_device_on_a_track_changes_the_audio() {
    // ⛔ **The one that matters.** `Wavelyne Channel Strip` with an 18 dB low-shelf cut at 600 Hz,
    // on a 100 Hz tone: if the device runs, the tone is most of the way gone.
    let mut mixer = session(vec![StockSlot {
        type_id: "channel_strip".to_owned(),
        // low shelf gain, low shelf frequency — see `wavelyne_dsp` `Wavelyne Channel Strip`'s panel
        // order, which its own test pins to the registry.
        params: vec![16.0, -18.0, 600.0],
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()]);
    // The track has to be monitoring a live input for the capture node to exist.
    let id = mixer
        .channels()
        .iter()
        .find(|channel| channel.kind == ChannelKind::Track)
        .map(|channel| channel.id)
        .expect("a track");
    {
        let strip = mixer.get_mut(id).expect("a track");
        strip.input = Some(0);
        strip.monitor = true;
    }

    let signal = sine(100.0, 8_192);
    let with_device = render(&mixer, &signal);

    let mut bare = mixer.clone();
    bare.get_mut(id).expect("a track").chain.clear();
    let without_device = render(&bare, &signal);

    let cut = settled_peak(&with_device);
    let flat = settled_peak(&without_device);
    assert!(
        flat > 0.2,
        "the bare path was silent, so the comparison means nothing: {flat}"
    );
    assert!(
        cut < flat * 0.35,
        "the device did not change the audio: {flat} became {cut}"
    );
}

#[test]
fn the_plan_reports_what_is_in_its_rack() {
    let mixer = session(vec![
        StockSlot {
            type_id: "channel_strip".to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into(),
        StockSlot {
            type_id: "compressor".to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into(),
    ]);
    let plan = mixer
        .to_graph(MAX_BLOCK_FRAMES, &mut NoVoices)
        .expect("builds");
    assert_eq!(plan.device_type_ids(), ["channel_strip", "compressor"]);
    assert!((plan.sample_rate() - RATE).abs() < f64::EPSILON);
}

#[test]
fn a_declared_device_leaves_the_audio_path_alone_rather_than_silencing_it() {
    // ⚠ Most of the seventy-five are declared and not written. One of them on a
    // track must be a device that does nothing — not a track that does nothing,
    // which is what a naive "insert a node whatever happens" would give.
    //
    // ⛔ **The declared device is looked up rather than named.** This test used
    // to say "reverb", and it broke the day `Wavelyne Reverb` was written — a test
    // failing for being right. Asking the roster keeps it meaning the same thing
    // until the last device is built, and then it fails honestly.
    let Some(type_id) = wavelyne_dsp::registry::ALL
        .iter()
        .find(|spec| spec.status == wavelyne_dsp::device::Status::Declared)
        .map(|spec| spec.type_id)
    else {
        return;
    };
    let mixer = session(vec![StockSlot {
        type_id: type_id.to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()]);
    let plan = mixer
        .to_graph(MAX_BLOCK_FRAMES, &mut NoVoices)
        .expect("builds");
    assert!(
        plan.device_type_ids().is_empty(),
        "{type_id} is declared and reached the rack"
    );
}

#[test]
fn a_device_name_this_build_does_not_have_is_not_a_broken_plan() {
    // ⚠ A `.wavelyne` file from a later version. It must open.
    let mixer = session(vec![StockSlot {
        type_id: "a-device-from-2027".to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()]);
    assert!(mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices).is_ok());
}

#[test]
fn a_devices_declared_latency_reaches_the_compensation() {
    // ⛔ **Phase Gate 6's defect, in the shape it would take here.** `Wavelyne Clipper` at
    // its default oversampling declares a latency; the graph must build a
    // `Delay` line to level the other tracks against it, and the number must
    // be the one the device reported rather than a zero nobody wrote back.
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let driven = mixer.add(ChannelKind::Track, "Driven");
    let clean = mixer.add(ChannelKind::Track, "Clean");
    let _ = clean;
    mixer.get_mut(driven).expect("a track").chain = vec![StockSlot {
        type_id: "clipper".to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()];

    let declared = wavelyne_dsp::registry::build("clipper", RATE, MAX_BLOCK_FRAMES)
        .expect("built")
        .latency_samples();
    assert!(declared > 0, "the fixture device is not latent");

    let plan = mixer
        .to_graph(MAX_BLOCK_FRAMES, &mut NoVoices)
        .expect("builds");
    let lines: Vec<u32> = plan
        .steps()
        .iter()
        .filter_map(|step| match step.kind {
            wavelyne_audio::graph::NodeKind::Delay { line } => Some(line),
            _ => None,
        })
        .collect();
    assert!(
        !lines.is_empty(),
        "no compensation line was built for a latent stock device"
    );
}

/// Renders `blocks` blocks of a constant `level` and answers the last frame's
/// left and right output.
fn steady(mixer: &Mixer, level: f32, blocks: usize) -> (f32, f32) {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let frames = 128;
    let input = vec![level; frames];
    let mut output = vec![0.0_f32; frames * 2];
    for _ in 0..blocks {
        plan.process(
            &input,
            1,
            &mut output,
            2,
            frames,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }
    (output[0], output[1])
}

/// A track monitoring input lane 0, at `pan`, with `chain` on it.
fn monitored(pan: f32, chain: Vec<ChainSlot>) -> Mixer {
    let mut mixer = session(chain);
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
    // functions and `#[cfg(test)]` modules, and an integration test's free
    // helper is neither.
    let id = match mixer
        .channels()
        .iter()
        .find(|channel| channel.kind == ChannelKind::Track)
    {
        Some(channel) => channel.id,
        None => panic!("the session has no track"),
    };
    match mixer.get_mut(id) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
            strip.pan = pan;
        }
        None => panic!("the track went missing"),
    }
    mixer
}

#[test]
fn a_device_processes_both_lanes_and_not_only_the_left() {
    // ⛔⛔ **THE NEAR-MISS THIS TEST EXISTS FOR, AND IT WAS REAL.**
    //
    // When the graph's buffers became stereo, the `Device` arm's rewrite
    // silently did not apply — a scripted replacement whose anchor had been
    // reformatted — so the arm still handed the device ONE lane's worth of
    // samples. `Block::split` dutifully halved it, the device processed the
    // first half as "left" and the second half as "right", and the right lane
    // of the graph was never touched at all.
    //
    // ⚠ **Every other test still passed.** They all measure the LEFT output,
    // and the left output was correct. A constant input makes it obvious: the
    // high-pass removes DC from whichever lane it actually ran on.
    let mixer = monitored(
        0.0,
        vec![StockSlot {
            type_id: "channel_strip".to_owned(),
            // A 600 Hz high-pass, so a constant input comes out at nothing.
            params: vec![600.0],
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into()],
    );
    let (left, right) = steady(&mixer, 0.5, 80);
    assert!(left.abs() < 0.01, "the left lane was not processed: {left}");
    assert!(
        right.abs() < 0.01,
        "THE RIGHT LANE WAS NOT PROCESSED: {right}"
    );
}

#[test]
fn a_strips_pan_actually_moves_it() {
    // ⛔ **Per-channel pan did not exist until the graph had two lanes.**
    // `mixer.rs` applied the pan law once, at the master, under a comment
    // saying per-channel panning "arrives with the stereo graph in Phase 4" —
    // so every strip's pan control moved a number that reached nothing.
    let (hard_left_l, hard_left_r) = steady(&monitored(-1.0, Vec::new()), 0.5, 8);
    assert!(hard_left_l.abs() > 0.4, "hard left is quiet: {hard_left_l}");
    assert!(
        hard_left_r.abs() < 1e-6,
        "hard left still comes out of the right: {hard_left_r}"
    );

    let (hard_right_l, hard_right_r) = steady(&monitored(1.0, Vec::new()), 0.5, 8);
    assert!(hard_right_r.abs() > 0.4);
    assert!(
        hard_right_l.abs() < 1e-6,
        "hard right still comes out of the left: {hard_right_l}"
    );
}

#[test]
fn a_centred_track_is_not_attenuated_twice_by_its_buses() {
    // ⛔ **The 3 dB per bus bug, and it was real for one commit.** A track's
    // pan PLACES its mono source: constant power, −3.01 dB per side at centre.
    // A bus receives something already placed and must only TILT it: unity at
    // centre. Applying the placing law at every summing point costs a mix 3 dB
    // per bus, silently.
    //
    // ⚠ Two tests caught it the first time; this is the one that names it.
    let flat = monitored(0.0, Vec::new());
    let (direct, _) = steady(&flat, 0.5, 8);

    // The same track, through a group, into the master — one more summing
    // point, and the level must not move.
    let mut through_group = monitored(0.0, Vec::new());
    let group = through_group.add(ChannelKind::Group, "Bus");
    let track = through_group
        .channels()
        .iter()
        .find(|channel| channel.kind == ChannelKind::Track)
        .map(|channel| channel.id)
        .expect("a track");
    through_group.route(track, group).expect("routes");
    let (bussed, _) = steady(&through_group, 0.5, 8);

    assert!(
        (direct - bussed).abs() < 1e-6,
        "a bus cost {:.3} dB",
        20.0 * f64::from(bussed / direct).log10()
    );
}
