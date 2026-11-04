//! ⛔⛔ **A HOSTED PLUGIN HEARS ANOTHER TRACK ON ITS SIDECHAIN — IN TIME** —
//! TASK-361H.
//!
//! # What was missing
//!
//! Freally Takelight, Wavelyne's stock vocal chain, hears the key for its
//! *Auto Key* from the beat on a side-chain bus. ▶ **A hosted plugin had no
//! second input at all**: `vst3.rs` described a side-chain bus and switched it
//! off, because nothing in the render graph could feed one, and the mixer had
//! no field to name a key track with.
//!
//! # Why every gate here is a null
//!
//! ⛔ **A key that arrives is not enough; it has to arrive at the same moment
//! as the signal it is keying.** The beat may carry a latent device and the
//! vocal may carry another before the keyed one, and each moves its own
//! signal later. So the keyed stand-in here outputs *signal − key*: with the
//! same ramp on both tracks, that is silence exactly when the two are level,
//! and a ramp-shaped residual one frame out of step.
//!
//! ⚠ **No real plugin**, for the reason every hosting gate gives: the claim is
//! about the graph — the order, the edge and the levelling — and a stub that
//! subtracts proves it better than a vocal chain would, because a misaligned
//! key in Takelight is a key that is guessed slightly worse, which nothing can
//! assert.

use std::collections::VecDeque;

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelId, ChannelKind, HostedSlot, Mixer, Voices};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_dsp::device::{Context, TimedNote};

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

/// One block of frames.
const FRAMES: usize = 128;

/// How many blocks a render runs: well past every delay below.
const BLOCKS: usize = 40;

/// ⛔ **The noise floor.** The two paths are the same samples in the same
/// order, so the null is exact; the floor keeps a rounding a later change
/// introduces from reading as a misalignment.
const FLOOR: f32 = 1e-6;

/// The keyed plugin: its output is its signal minus its key.
const SUBTRACTS: [u8; 16] = [1; 16];
/// A keyed plugin that passes its signal and only listens to its key.
const LISTENS: [u8; 16] = [2; 16];
/// A plugin with no side-chain input at all.
const UNKEYED: [u8; 16] = [3; 16];
/// A latent plugin on the beat: 480 frames, ten milliseconds.
const LATE_BEAT: [u8; 16] = [4; 16];
/// A latent plugin on the vocal, before the keyed one: 300 frames.
const LATE_VOCAL: [u8; 16] = [5; 16];
/// The dry copy's polarity flip.
const INVERTER: [u8; 16] = [9; 16];

/// What `LATE_BEAT` delays by.
const BEAT_DELAY: u32 = 480;
/// What `LATE_VOCAL` delays by.
const VOCAL_DELAY: u32 = 300;

/// ⛔ **The keyed stand-in.** `subtract` makes its output *signal − key*;
/// otherwise it passes the signal and the key is heard and ignored.
struct Keyed {
    subtract: bool,
    /// ⚠ Whether it says it has a side-chain input — `UNKEYED` says no.
    takes: bool,
}

impl ForeignDevice for Keyed {
    fn process_foreign(
        &mut self,
        _samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        // ⚠ Unkeyed: the signal passes untouched.
    }

    fn process_foreign_keyed(
        &mut self,
        samples: &mut [f64],
        key: &[f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        if self.subtract {
            for (sample, keyed) in samples.iter_mut().zip(key) {
                *sample -= *keyed;
            }
        }
    }

    fn takes_key(&self) -> bool {
        self.takes
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Keyed"
    }
}

/// ⛔ **A plugin that delays its signal by what it declares** — the honest
/// latent device the compensation exists for.
struct Late {
    frames: u32,
    /// One line per lane, primed with `frames` of silence.
    lines: [VecDeque<f64>; 2],
}

impl Late {
    fn new(frames: u32) -> Self {
        let line = || VecDeque::from(vec![0.0; frames as usize]);
        Self {
            frames,
            lines: [line(), line()],
        }
    }
}

impl ForeignDevice for Late {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        let frames = samples.len() / 2;
        for (lane, line) in self.lines.iter_mut().enumerate() {
            for frame in 0..frames {
                let at = lane * frames + frame;
                line.push_back(samples[at]);
                samples[at] = line.pop_front().unwrap_or(0.0);
            }
        }
    }

    fn latency_samples(&self) -> u32 {
        self.frames
    }

    fn name(&self) -> &str {
        "Late"
    }
}

/// ⛔ **The dry copy's polarity flip**, with no delay of its own.
struct Invert;

impl ForeignDevice for Invert {
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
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

/// Every plugin above, by key.
struct Rack;

impl Voices for Rack {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        match key {
            SUBTRACTS => Some(Box::new(Keyed {
                subtract: true,
                takes: true,
            })),
            LISTENS => Some(Box::new(Keyed {
                subtract: false,
                takes: true,
            })),
            UNKEYED => Some(Box::new(Keyed {
                subtract: true,
                takes: false,
            })),
            LATE_BEAT => Some(Box::new(Late::new(BEAT_DELAY))),
            LATE_VOCAL => Some(Box::new(Late::new(VOCAL_DELAY))),
            INVERTER => Some(Box::new(Invert)),
            _ => None,
        }
    }
}

/// A hosted slot.
fn hosted(key: [u8; 16]) -> ChainSlot {
    HostedSlot {
        key,
        name: "Plugin".to_owned(),
        latency: 0,
    }
    .into()
}

/// A track hearing the live input (the ramp), with `chain` on it.
fn listening(mixer: &mut Mixer, name: &str, chain: Vec<ChainSlot>) -> ChannelId {
    let id = mixer.add(ChannelKind::Track, name);
    let Some(strip) = mixer.get_mut(id) else {
        panic!("the channel that was just added is not there");
    };
    // ⚠ The capture node exists only for a monitoring track — without it
    // every strip is silence and a null of silences proves nothing.
    strip.input = Some(0);
    strip.monitor = true;
    strip.chain = chain;
    id
}

/// ⛔ **The key rig**: a MUTED beat (the ghost kick) carrying `beat`, and a
/// vocal carrying `vocal`, keyed from the beat when `keyed`. Only the vocal
/// reaches the master.
fn key_rig(beat: Vec<ChainSlot>, vocal: Vec<ChainSlot>, keyed: bool) -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let beat_id = listening(&mut mixer, "Beat", beat);
    let vocal_id = listening(&mut mixer, "Vocal", vocal);
    if let Some(strip) = mixer.get_mut(beat_id) {
        strip.mute = true;
    }
    if keyed {
        if let Some(strip) = mixer.get_mut(vocal_id) {
            strip.key_from = Some(beat_id);
        }
    }
    mixer
}

/// Input frame `n`: a ramp, so every frame is its own value and a sample out
/// of step is a difference rather than a lucky cancellation.
fn ramp(n: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let value = (n % 97) as f32 / 97.0 - 0.5;
    value
}

/// Renders the ramp through `mixer` and answers the left output.
fn render(mixer: &Mixer) -> Vec<f32> {
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut Rack) {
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

/// ⛔ **Where the null first failed, if it did**, skipping the frames before
/// the latest delay has filled — the opening silence is where both sides are
/// still zero, which cancels and proves nothing either way.
fn first_residual(signal: &[f32]) -> Option<(usize, f32)> {
    signal
        .iter()
        .copied()
        .enumerate()
        .find(|(_, sample)| sample.abs() > FLOOR)
}

/// ⚠ **The rig measures something**: the vocal with nothing keying it is the
/// ramp, so a silence below is the key and not a dead strip.
#[test]
fn the_vocal_alone_is_not_silence() {
    let unkeyed = render(&key_rig(Vec::new(), vec![hosted(SUBTRACTS)], false));
    assert!(
        peak(&unkeyed) > 0.1,
        "the keyed plugin's track rendered silence with no key, so a null proves nothing"
    );
}

/// ⛔⛔ **THE GATE: THE KEY REACHES THE PLUGIN, LEVEL WITH ITS SIGNAL.**
///
/// ▶ Red before TASK-361H: nothing fed a hosted plugin a second input, so
/// *signal − key* was the signal, and the ramp came out of the master whole.
#[test]
fn a_keyed_plugin_hears_its_key_in_time() {
    let summed = render(&key_rig(Vec::new(), vec![hosted(SUBTRACTS)], true));
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ the beat never reached the vocal's plugin on its sidechain — the plugin heard \
         silence where its key should be"
    );
}

/// ⛔⛔ **A LATE KEY: THE SIGNAL WAITS FOR IT.**
///
/// ▶ A beat with a 480-frame plugin on it reaches the vocal's plugin ten
/// milliseconds after the vocal does. Unlevelled, *signal − key* is the ramp
/// minus itself ten milliseconds ago — a residual the size of the ramp.
#[test]
fn a_key_from_a_late_track_is_met_by_a_delayed_signal() {
    let summed = render(&key_rig(
        vec![hosted(LATE_BEAT)],
        vec![hosted(SUBTRACTS)],
        true,
    ));
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ the beat carries a {BEAT_DELAY}-frame plugin and its key arrived that much after \
         the vocal it keys — the vocal was not held back to meet it"
    );
}

/// ⛔⛔ **A LATE SIGNAL: THE KEY WAITS FOR IT.**
///
/// ▶ The vocal's own 300-frame device runs before the keyed one, so the
/// signal reaches the keyed plugin after the key does. The key is delayed to
/// meet it.
#[test]
fn a_signal_late_by_its_own_chain_is_met_by_a_delayed_key() {
    let summed = render(&key_rig(
        Vec::new(),
        vec![hosted(LATE_VOCAL), hosted(SUBTRACTS)],
        true,
    ));
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ the vocal's own {VOCAL_DELAY}-frame device ran before the keyed one and the key \
         arrived that much early — it was not delayed to meet the signal"
    );
}

/// ⛔ **Both late, by different amounts**: the later of the two decides.
#[test]
fn both_late_meet_at_the_later_of_the_two() {
    let summed = render(&key_rig(
        vec![hosted(LATE_BEAT)],
        vec![hosted(LATE_VOCAL), hosted(SUBTRACTS)],
        true,
    ));
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ a {BEAT_DELAY}-frame key and a {VOCAL_DELAY}-frame signal did not meet"
    );
}

/// ⛔⛔ **AND PDC HOLDS ACROSS THE KEY**: the vocal held back to meet a late
/// key is later by it, and every other track is levelled to that.
///
/// ▶ The alignment delay above is real delay on the vocal's path. A mix that
/// did not count it would put the vocal behind a dry copy of itself by the
/// beat's 480 frames. ⚠ Here the keyed plugin passes its signal (`LISTENS`), a
/// dry copy inverted beside it, and the master is the null.
#[test]
fn the_vocal_held_for_its_key_stays_level_with_the_mix() {
    let mut mixer = key_rig(vec![hosted(LATE_BEAT)], vec![hosted(LISTENS)], true);
    listening(&mut mixer, "Dry", vec![hosted(INVERTER)]);
    let summed = render(&mixer);
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ the vocal was held back {BEAT_DELAY} frames to meet its key and the mix did not \
         count it, so the vocal no longer lines up with a dry copy of itself"
    );

    // ⚠ The sabotage: without the inversion the two add, which is not silence.
    let mut doubled = key_rig(vec![hosted(LATE_BEAT)], vec![hosted(LISTENS)], true);
    listening(&mut doubled, "Dry", Vec::new());
    assert!(
        peak(&render(&doubled)) > 0.1,
        "the vocal and an uninverted copy cancelled, so the null measures nothing"
    );
}

/// ⛔ **A PLUGIN WITH NO SIDECHAIN IS UNTOUCHED.**
///
/// ⚠ A key named on a track whose plugin cannot hear one routes nothing to it
/// and holds nothing back for it: the vocal sounds exactly as it did, level
/// with a dry copy, its late beat notwithstanding.
#[test]
fn a_plugin_with_no_sidechain_is_not_keyed_or_delayed() {
    let mut mixer = key_rig(vec![hosted(LATE_BEAT)], vec![hosted(UNKEYED)], true);
    listening(&mut mixer, "Dry", vec![hosted(INVERTER)]);
    let summed = render(&mixer);
    assert_eq!(
        first_residual(&summed),
        None,
        "⛔ a plugin with no sidechain input was keyed, or its track held back for a key it \
         cannot hear"
    );
}

/// ⛔ **TWO TRACKS KEYING EACH OTHER IS REFUSED, NOT RENDERED** — there is no
/// order to render them in, and choosing one would make one key a block late
/// for ever.
#[test]
fn a_key_routing_cycle_is_refused() {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let one = listening(&mut mixer, "One", vec![hosted(SUBTRACTS)]);
    let two = listening(&mut mixer, "Two", vec![hosted(SUBTRACTS)]);
    if let Some(strip) = mixer.get_mut(one) {
        strip.key_from = Some(two);
    }
    if let Some(strip) = mixer.get_mut(two) {
        strip.key_from = Some(one);
    }
    assert!(
        mixer.to_graph(MAX_BLOCK_FRAMES, &mut Rack).is_err(),
        "two tracks keying each other built a plan, which has no order to run in"
    );
    assert!(!mixer.orders(), "the mixer says a keyed loop has an order");
}

/// ⛔ **THE KEY'S SOURCE RENDERS FIRST**, whatever order the channels were
/// added in — the reader first here, so only the ordering edge can save it.
#[test]
fn the_key_is_this_blocks_whatever_the_channel_order() {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let vocal = listening(&mut mixer, "Vocal", vec![hosted(SUBTRACTS)]);
    let beat = listening(&mut mixer, "Beat", Vec::new());
    if let Some(strip) = mixer.get_mut(beat) {
        strip.mute = true;
    }
    if let Some(strip) = mixer.get_mut(vocal) {
        strip.key_from = Some(beat);
    }
    assert_eq!(
        first_residual(&render(&mixer)),
        None,
        "⛔ the vocal was rendered before the beat that keys it, so its key is a block late \
         (or last plan's) for ever"
    );
}

/// ⚠ **A key to a track that is gone is no key**, not a panic: a file is
/// untrusted input and can name a track this build does not have.
#[test]
fn a_key_from_a_removed_track_is_no_key() {
    let mut mixer = key_rig(Vec::new(), vec![hosted(SUBTRACTS)], true);
    let beat = mixer
        .channels()
        .iter()
        .find(|channel| channel.name == "Beat")
        .map(|channel| channel.id);
    let Some(beat) = beat else {
        panic!("the beat is not in the rig");
    };
    assert!(mixer.remove(beat));
    assert!(
        mixer
            .channels()
            .iter()
            .all(|channel| channel.key_from != Some(beat)),
        "a removed track is still named as a key"
    );
    assert!(
        peak(&render(&mixer)) > 0.1,
        "the vocal went silent when its key track was removed"
    );
}
