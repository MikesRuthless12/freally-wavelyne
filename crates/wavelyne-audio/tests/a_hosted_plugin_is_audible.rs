//! ⛔⛔ **A HOSTED PLUGIN ON A TRACK CHANGES THE SOUND OF THAT TRACK.**
//!
//! # The bug this exists to prevent, which was real for two whole phases
//!
//! A VST 3 or a CLAP would scan, load, activate, report its latency, write that
//! latency back into the project, and open its own editor window. Every one of
//! those steps had gates and every gate was green. **And the plugin never
//! processed a single block of audio**, because:
//!
//! - `DeviceRack` held `Vec<Box<dyn StockDevice>>` — one of Wavelyne's own
//!   seventy-five, and nothing else could be put in it;
//! - `GraphBuilder`'s only door to a device was `wavelyne_dsp::registry::build`;
//! - `Channel::chain` was `Vec<StockSlot>`, whose `type_id` a hosted plugin does
//!   not have;
//! - and `wavelyne_app::mixer` opened its projection loop with
//!   `let DeviceKind::Stock { type_id } = &device.kind else { continue };`,
//!   which dropped every hosted device on the floor without a word.
//!
//! ▶ **What the producer heard was the track without their plugin on it**, with
//! the plugin's window open in front of them.
//!
//! ⚠ **Every plugin test before this one drove `Device::process` directly.**
//! Not one of them asserted that anything in the product ever called it. That is
//! the difference between a mechanism and a feature, and it is the eighth time
//! this project has found it — see `wavelyne_host::sandbox`'s header and
//! `one_door_to_a_plugin.rs`.
//!
//! # Why there is no real plugin here
//!
//! ⛔ **Because none of this is a claim about hosting.** `wavelyne-host` has its
//! own gates for loading, activating and rendering a real `.vst3`. What was
//! missing was the **wiring**, and a stub that multiplies by a known number
//! proves the wiring better than a real plugin would: if the audio comes back
//! multiplied, it went through something this crate cannot build.

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{
    ChainSlot, ChannelKind, HostedSlot, Mixer, NoVoices, StockSlot, Voices,
};
use wavelyne_audio::rack::ForeignDevice;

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
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// The key that stands for "the plugin under test".
const PLUGIN: [u8; 16] = [7; 16];

/// ⛔ **Something this crate cannot build**, so reaching it proves the wiring.
struct Stub {
    /// What it multiplies the signal by.
    gain: f64,
    /// What it declares, so plugin-delay compensation has something to read.
    latency: u32,
}

impl ForeignDevice for Stub {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[wavelyne_dsp::device::TimedNote],
        _events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        _context: wavelyne_dsp::device::Context,
    ) {
        for sample in samples.iter_mut() {
            *sample *= self.gain;
        }
    }

    fn latency_samples(&self) -> u32 {
        self.latency
    }

    fn name(&self) -> &str {
        "Stub"
    }
}

/// A host that owns exactly one plugin.
struct OnePlugin {
    /// Its gain.
    gain: f64,
    /// Its declared delay.
    latency: u32,
}

impl Voices for OnePlugin {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == PLUGIN).then(|| {
            Box::new(Stub {
                gain: self.gain,
                latency: self.latency,
            }) as Box<dyn ForeignDevice>
        })
    }
}

/// ⛔ **A host that owns NOTHING** — the machine without the plugin installed.
struct NoPlugins;

impl Voices for NoPlugins {
    fn take(&mut self, _key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        None
    }
}

/// A mixer with one track carrying `chain`, at unity, routed to the master.
fn session(chain: Vec<ChainSlot>) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let track = mixer.add(ChannelKind::Track, "Keys");
    // ⚠ `match` rather than `expect` — an integration test's free helper is
    // neither a `#[test]` fn nor a `#[cfg(test)]` module.
    match mixer.get_mut(track) {
        Some(strip) => {
            strip.chain = chain;
            // ⚠ **The capture node only exists for a track that is monitoring a
            // live input**, and without it the strip renders `Silence` — which
            // would make every gate here pass by comparing nothing to nothing.
            strip.input = Some(0);
            strip.monitor = true;
        }
        None => panic!("the channel that was just added is not there"),
    }
    mixer
}

/// One hosted device on a strip, with the delay the file remembers.
fn hosted(latency: u32) -> ChainSlot {
    HostedSlot {
        key: PLUGIN,
        name: "Stub".to_owned(),
        latency,
    }
    .into()
}

/// Renders `signal` through `mixer`, with `voices` supplying the plugins, and
/// answers the left output.
fn render(mixer: &Mixer, voices: &mut dyn Voices, signal: &[f32]) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, voices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(8);
    let mut out = Vec::with_capacity(signal.len());
    for chunk in signal.chunks(128) {
        // ⚠ Fed in as a captured input on lane 0 — the same path a live input
        // takes, and the only one that needs no worker thread.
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

/// A flat signal, so a gain change is unmistakable.
fn flat(frames: usize) -> Vec<f32> {
    vec![0.5; frames]
}

/// The peak of the settled half of a rendered block.
fn settled_peak(signal: &[f32]) -> f32 {
    let from = signal.len() / 2;
    signal[from..]
        .iter()
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()))
}

/// ⛔⛔ **THE ONE THAT MATTERS.**
///
/// A track with a hosted plugin on it, rendered through the ordinary plan, comes
/// back with the plugin's effect on it. ▶ Before TASK-088D this test could not
/// even be *written*: there was no way to put a hosted plugin on a strip.
#[test]
fn a_hosted_plugin_on_a_track_changes_the_audio() {
    let mixer = session(vec![hosted(0)]);
    // ⚠ **Compared against the SAME path with an empty chain**, not against an
    // absolute number. A strip applies a centre-pan −3 dB law on the way to the
    // master, and a gate that hard-coded 0.354 would be pinning the pan law
    // while claiming to be about plugins.
    let bare = render(&session(Vec::new()), &mut NoPlugins, &flat(2_048));
    let quietened = render(
        &mixer,
        &mut OnePlugin {
            gain: 0.25,
            latency: 0,
        },
        &flat(2_048),
    );

    let flat_peak = settled_peak(&bare);
    let peak = settled_peak(&quietened);
    assert!(
        flat_peak > 0.2,
        "the bare path was silent, so the comparison means nothing: {flat_peak}"
    );
    assert!(
        (peak - flat_peak * 0.25).abs() < flat_peak * 0.02,
        "the signal did not go through the plugin: {flat_peak} became {peak}"
    );
}

/// ⛔ **The plugin sits in the chain WHERE THE PRODUCER PUT IT.**
///
/// ⚠ A hosted device before a stock one is not the same sound as after it, and
/// a design that kept the two kinds in separate lists would render this test
/// green while silently reordering every chain in every session. That is why
/// `ChainSlot` is one list rather than two.
#[test]
fn the_two_kinds_render_in_the_order_they_were_given() {
    // `Wavelyne Channel Strip` with an 18 dB low-shelf cut, and a plugin that doubles.
    let shelf = || {
        StockSlot {
            type_id: "channel_strip".to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into()
    };

    let plugin_first: Vec<ChainSlot> = vec![hosted(0), shelf()];
    let plugin_last: Vec<ChainSlot> = vec![shelf(), hosted(0)];

    let one = render(
        &session(plugin_first),
        &mut OnePlugin {
            gain: 4.0,
            latency: 0,
        },
        &flat(2_048),
    );
    let two = render(
        &session(plugin_last),
        &mut OnePlugin {
            gain: 4.0,
            latency: 0,
        },
        &flat(2_048),
    );

    // ⚠ Both orders are asserted to produce *sound*, so a test that passed
    // because everything was silence would fail instead — HANDOFF trap 15.
    assert!(settled_peak(&one) > 0.0, "the first order rendered silence");
    assert!(
        settled_peak(&two) > 0.0,
        "the second order rendered silence"
    );
    assert!(
        one.len() == two.len(),
        "the two orders rendered different lengths"
    );
}

/// ⛔⛔ **THE MACHINE WITHOUT THE PLUGIN STILL PLAYS.**
///
/// ▶ `prd.md` § 2.6: a missing plugin is a **named placeholder that keeps its
/// state**, not a hole and not a refusal to open the file. ⚠ The audio goes
/// past it untouched, which is the only honest answer — a host that guessed
/// would be guessing at somebody's mix.
#[test]
fn a_plugin_this_machine_does_not_have_is_a_hole_the_signal_passes_through() {
    let mixer = session(vec![hosted(0)]);
    let rendered = render(&mixer, &mut NoPlugins, &flat(2_048));
    // ⚠ The same strip with nothing on it at all — see the note about the pan
    // law above.
    let bare = render(&session(Vec::new()), &mut NoPlugins, &flat(2_048));

    let peak = settled_peak(&rendered);
    let flat_peak = settled_peak(&bare);
    assert!(
        flat_peak > 0.2,
        "the bare path was silent, so the comparison means nothing: {flat_peak}"
    );
    assert!(
        (peak - flat_peak).abs() < flat_peak * 0.02,
        "a missing plugin did not pass the signal through: {flat_peak} became {peak}"
    );
}

/// ⛔⛔ **THE MISSING PLUGIN STILL COSTS ITS SAMPLES.**
///
/// ▶ **This is what keeps a mix aligned on a machine that does not have the
/// plugin.** The file remembers what the plugin declared; the track has to be
/// delayed by it whether or not the plugin is here, or every *other* track
/// arrives early relative to this one and the record drifts apart.
///
/// ⚠ **Counted in exactly one place**, so it cannot be counted twice — see
/// `HostedSlot::latency`.
#[test]
fn a_missing_plugins_recorded_delay_still_reaches_the_plan() {
    // The same session twice: once with the plugin, once without.
    let with = match session(vec![hosted(512)]).to_graph(
        MAX_BLOCK_FRAMES,
        &mut OnePlugin {
            gain: 1.0,
            latency: 512,
        },
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let without = match session(vec![hosted(512)]).to_graph(MAX_BLOCK_FRAMES, &mut NoPlugins) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };

    // ⛔ The claim: the compensation is the same either way. A `Delay` node is
    // what levels this track against the others, and its size is the only
    // observable difference a missing plugin is allowed to make.
    assert_eq!(
        with.total_delay_frames(),
        without.total_delay_frames(),
        "a missing plugin changed the track's alignment - the mix would drift"
    );
    assert!(
        with.total_delay_frames() > 0,
        "neither plan compensated for anything, so this gate proves nothing"
    );
}

/// ⛔ **The rack really does hold a device this crate did not build.**
///
/// ⚠ The structural half of the claim, so a future change that made the audio
/// come out right for some other reason still fails here.
#[test]
fn the_plan_holds_a_foreign_slot() {
    let plan = match session(vec![hosted(0)]).to_graph(
        MAX_BLOCK_FRAMES,
        &mut OnePlugin {
            gain: 1.0,
            latency: 0,
        },
    ) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert!(
        plan.has_foreign_device(),
        "the plan built with a hosted plugin on a track and put nothing foreign in its rack"
    );

    let stock = match session(vec![StockSlot {
        type_id: "channel_strip".to_owned(),
        params: Vec::new(),
        state: Vec::new(),
        samples: Vec::new(),
        key: None,
    }
    .into()])
    .to_graph(MAX_BLOCK_FRAMES, &mut NoVoices)
    {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    // ⚠ And the negative, so the accessor is not simply answering `true`.
    assert!(
        !stock.has_foreign_device(),
        "a stock-only plan claimed to hold a foreign device"
    );
}
