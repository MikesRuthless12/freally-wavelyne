//! ⛔⛔ **A LATENCY THE MIX COUNTS IS A LATENCY THE TRACK IS DELAYED BY** —
//! TASK-368B, found by TASK-368 (2026-10-29).
//!
//! # The defect, measured at exactly 480 frames
//!
//! A hosted slot with no running instance — the missing-plugin placeholder of
//! `prd.md` § 2.6, a `.wavelyne` opened on a machine without the plugin, or an
//! export whose own instance would not start — **counted** its recorded latency
//! into the channel's figure and **inserted no delay** on its own track.
//! [`wavelyne_audio::mixer::Mixer::to_graph`] then levelled every OTHER track
//! to the figure, and the placeholder's track itself arrived early by it: live
//! and in every export.
//!
//! ⚠ **And a bypassed device was the same defect by another door.** The
//! projection counts a switched-off device's latency into `device_latency` on
//! purpose — *"a bypass that changed the track's delay would move every other
//! track relative to it"* — and the graph delayed nothing for it, so bypassing
//! a linear-phase EQ pulled its track forward by the EQ's delay.
//!
//! # Why a null and not a count of `Delay` nodes
//!
//! ⛔ `a_hosted_plugin_is_audible.rs` compared the *amount* of compensation with
//! and without the plugin, and the amounts were equal while the track was
//! early: the lines that level the others were all there, and the one that
//! stood in for the plugin was not. A count asks whether the arithmetic ran.
//! This asks whether the track **lines up**: the same signal through the
//! placeholder and, inverted, through a dry copy, summed at the master, must
//! cancel to the noise floor — the house's null test, TASK-072's
//! `plugin_delay_cancels.rs`, driven through the real mixer.

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelKind, HostedSlot, Mixer, Voices};
use wavelyne_audio::rack::ForeignDevice;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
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

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// ⛔ **The figure TASK-368 measured the defect at** — ten milliseconds at
/// 48 kHz, which is also an ordinary interface period, so a delay of it reads
/// as a buffer's worth of drift rather than as nothing.
const RECORDED: u32 = 480;

/// One block of frames.
const FRAMES: usize = 128;

/// How many blocks a render runs: well past the recorded delay.
const BLOCKS: usize = 40;

/// ⛔ **The noise floor.** ⚠ The two paths are the same multiplies in the same
/// order, so the null is exact in practice; the floor is there so a pan law
/// computed a different way one day is not mistaken for a misalignment, which
/// at a ramp of 1/97 per frame is a residual a thousand times larger.
const FLOOR: f32 = 1e-6;

/// The key of the plugin this machine does not have.
const MISSING: [u8; 16] = [3; 16];

/// The key of the dry copy's inverter.
const INVERTER: [u8; 16] = [9; 16];

/// ⛔ **The dry copy's polarity flip**, as a foreign device with no delay — the
/// gain of −1 a real null test puts on one side at the desk.
struct Invert;

impl ForeignDevice for Invert {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[wavelyne_dsp::device::TimedNote],
        _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        _context: wavelyne_dsp::device::Context,
    ) {
        for sample in samples.iter_mut() {
            *sample = -*sample;
        }
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Invert"
    }
}

/// ⛔ **This machine**: it has the inverter, and NOT the plugin.
struct ThisMachine;

impl Voices for ThisMachine {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == INVERTER).then(|| Box::new(Invert) as Box<dyn ForeignDevice>)
    }
}

/// ⚠ **The plugin, declaring what the file remembers** — for the structural
/// gate, which reads the plan and plays nothing through it.
struct Declares;

impl ForeignDevice for Declares {
    fn process_foreign(
        &mut self,
        _samples: &mut [f64],
        _notes: &[wavelyne_dsp::device::TimedNote],
        _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        _context: wavelyne_dsp::device::Context,
    ) {
    }

    fn latency_samples(&self) -> u32 {
        RECORDED
    }

    fn name(&self) -> &str {
        "Declares"
    }
}

/// ⛔ **The machine that HAS the plugin.**
struct ThePluginsMachine;

impl Voices for ThePluginsMachine {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            MISSING => Some(Box::new(Declares)),
            INVERTER => Some(Box::new(Invert)),
            _ => None,
        }
    }
}

/// A slot for a hosted device, with the delay the file remembers for it.
fn hosted(key: [u8; 16], latency: u32) -> ChainSlot {
    HostedSlot {
        key,
        name: "Plugin".to_owned(),
        latency,
    }
    .into()
}

/// ⛔ **Two tracks hearing the same live input**, both centred at unity into
/// the master: `wet` set up by `dress`, and a dry copy — inverted unless
/// `invert` says otherwise, which is the sabotage.
///
/// ⚠ **`dress` gets the wet strip**, so each gate states the one thing it puts
/// on it and nothing else differs between the two.
fn null_rig(dress: impl Fn(&mut wavelyne_audio::mixer::Channel), invert: bool) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let wet = mixer.add(ChannelKind::Track, "Wet");
    let dry = mixer.add(ChannelKind::Track, "Dry");
    for (id, inverted) in [(wet, false), (dry, true)] {
        let Some(strip) = mixer.get_mut(id) else {
            panic!("the channel that was just added is not there");
        };
        // ⚠ **The capture node only exists for a track monitoring an input**,
        // and without it both strips render silence — a null of nothing
        // against nothing, which cancels perfectly and proves nothing.
        strip.input = Some(0);
        strip.monitor = true;
        if inverted {
            if invert {
                strip.chain = vec![hosted(INVERTER, 0)];
            }
        } else {
            dress(strip);
        }
    }
    mixer
}

/// One track hearing the live input with `chain` on it — the halves of the
/// null, heard separately, so a cancellation is not two silences.
fn one_track(chain: Vec<ChainSlot>) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let track = mixer.add(ChannelKind::Track, "Alone");
    let Some(strip) = mixer.get_mut(track) else {
        panic!("the channel that was just added is not there");
    };
    strip.input = Some(0);
    strip.monitor = true;
    strip.chain = chain;
    mixer
}

/// Input frame `n`: a ramp, so every frame is its own value and a misalignment
/// of one sample is a difference rather than a lucky cancellation.
fn ramp(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let value = (n % 97) as f32 / 97.0 - 0.5;
    value
}

/// Renders the ramp through `mixer` and answers the left output.
fn render(mixer: &Mixer) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut ThisMachine) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let mut out = Vec::with_capacity(BLOCKS * FRAMES);
    for block in 0..BLOCKS {
        let input: Vec<f32> = (block * FRAMES..(block + 1) * FRAMES).map(ramp).collect();
        let mut output = vec![0.0_f32; FRAMES * 2];
        let rendered = plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        assert_eq!(rendered, FRAMES, "the plan rendered a short block");
        out.extend((0..FRAMES).map(|frame| output[frame * 2]));
    }
    out
}

/// The loudest sample of a render.
fn peak(signal: &[f32]) -> f32 {
    signal
        .iter()
        .fold(0.0_f32, |worst, sample| worst.max(sample.abs()))
}

/// ⛔ **Where the null first failed, if it did**: the frame and what it held.
fn first_residual(signal: &[f32]) -> Option<(usize, f32)> {
    signal
        .iter()
        .copied()
        .enumerate()
        .find(|(_, sample)| sample.abs() > FLOOR)
}

/// ⛔⛔ **THE GATE: A PLACEHOLDER TRACK LINES UP WITH A DRY COPY.**
///
/// ▶ Red before TASK-368B: the dry copy was delayed by the placeholder's 480
/// recorded frames to meet it, and the placeholder's own track was not — so
/// the two arrived 480 frames apart and the ramp did not cancel.
#[test]
fn a_placeholder_track_nulls_against_a_dry_copy() {
    // ⚠ Each half heard alone first, so the cancellation below is two signals
    // and not two silences.
    assert!(
        peak(&render(&one_track(vec![hosted(MISSING, RECORDED)]))) > 0.1,
        "the placeholder's track rendered silence alone, so a null proves nothing"
    );
    assert!(
        peak(&render(&one_track(vec![hosted(INVERTER, 0)]))) > 0.1,
        "the dry copy rendered silence alone, so a null proves nothing"
    );

    let summed = render(&null_rig(
        |wet| {
            wet.chain = vec![hosted(MISSING, RECORDED)];
        },
        true,
    ));
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ a track with a missing plugin on it does not line up with a dry copy: the mix \
         counted the plugin's {RECORDED} recorded frames and the track was never delayed by \
         them, so it arrives early against every other track"
    );
}

/// ⛔⛔ **A SWITCHED-OFF DEVICE KEEPS ITS TRACK'S DELAY — AND THE TRACK IS
/// DELAYED BY IT.**
///
/// ▶ `wavelyne_app::mixer` writes a bypassed, group-silenced or unbuildable
/// device's latency into `device_latency` so that bypassing it does not move
/// the track against the others. Red before TASK-368B for the placeholder's
/// reason: the figure was counted and nothing was delayed.
#[test]
fn a_bypassed_devices_delay_is_kept_on_its_own_track() {
    let summed = render(&null_rig(
        |wet| {
            wet.device_latency = RECORDED;
        },
        true,
    ));
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ a track whose switched-off device declares {RECORDED} frames does not line up \
         with a dry copy: the delay was counted and not applied"
    );
}

/// ⚠ **The sabotage, so the null is measuring something**: the same rig with
/// the dry copy NOT inverted is twice the signal, not silence.
#[test]
fn the_rig_without_the_inversion_does_not_cancel() {
    let mixer = null_rig(
        |wet| {
            wet.chain = vec![hosted(MISSING, RECORDED)];
        },
        false,
    );
    assert!(
        peak(&render(&mixer)) > 0.1,
        "the two tracks cancel without the inversion, so the null measures nothing"
    );
}

/// ⛔ **The stand-in is the recorded figure, once — and the levelling is the
/// same with the plugin and without it.**
///
/// ⚠ The structural half of the null: a later change that made the audio line
/// up for some other reason (delaying the dry copy less, say) still fails here.
#[test]
fn the_stand_in_is_the_recorded_delay_and_the_levelling_does_not_move() {
    let rig = null_rig(
        |wet| {
            wet.chain = vec![hosted(MISSING, RECORDED)];
        },
        true,
    );
    let build = |voices: &mut dyn Voices| match rig.to_graph(MAX_BLOCK_FRAMES, voices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let present = build(&mut ThePluginsMachine);
    let absent = build(&mut ThisMachine);

    assert_eq!(
        present.standin_delay_frames().collect::<Vec<_>>(),
        Vec::<u32>::new(),
        "a plugin that is here was stood in for as well as run"
    );
    assert_eq!(
        absent.standin_delay_frames().collect::<Vec<_>>(),
        vec![RECORDED],
        "⛔ the missing plugin's track is not delayed by exactly what the file remembers"
    );
    assert_eq!(
        present.total_delay_frames(),
        absent.total_delay_frames(),
        "the levelling around the plugin moved when the plugin went missing"
    );
    assert!(
        present.total_delay_frames() > 0,
        "nothing was levelled against the plugin, so this gate proves nothing"
    );

    let bypassed = null_rig(
        |wet| {
            wet.device_latency = RECORDED;
        },
        true,
    );
    match bypassed.to_graph(MAX_BLOCK_FRAMES, &mut ThisMachine) {
        Ok(plan) => assert_eq!(
            plan.standin_delay_frames().collect::<Vec<_>>(),
            vec![RECORDED],
            "⛔ a switched-off device's delay is not played on its own track"
        ),
        Err(error) => panic!("the plan did not build: {error:?}"),
    }
}
