//! ⛔⛔ **A PLAN REBUILD MUST NOT RESET THE DEVICES THAT ARE PLAYING** — ST1 /
//! SPA5 / SP24, the most important audio defect the release gate found.
//!
//! ▶ Every plan rebuild built every stock device from scratch, and a plan is
//! rebuilt on every fader move, every knob, every seam read — and fifty times a
//! second while the transport rolls. So every reverb tail, every compressor
//! envelope and every held instrument voice was reset constantly during
//! playback.
//!
//! ⛔ **These drive the real seam**: `Mixer::to_graph_carrying` with the
//! scheduler's own `carry()`, `Scheduler::publish`, `AudioSide::take_pending`
//! and `render` — the path `src-tauri`'s `republish` takes — and compare what
//! comes out against the same session rendered with no rebuild at all.
//!
//! ⚠ **Watched red** (2026-09-24): with `Carry::carries` answering `None` —
//! every device built fresh, the old behaviour — every test here that asserts a
//! tail or a voice survives fails: the reverb's tail after the rebuild is
//! exactly zero and the held note is silence.

// ⚠ An integration test binary links the whole crate's dependency list —
// see the note in `audio_thread.rs`.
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

use std::sync::Arc;

use wavelyne_audio::automation::Curve;
use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::live::LiveNotes;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::midi::Message;
use wavelyne_audio::mixer::{ChainSlot, ChannelId, ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;

/// One block. ⚠ Also the plan's largest, which is part of what a carried
/// device must match.
const FRAMES: usize = 256;

/// The reverb's key, and the unrelated device's.
const REVERB: [u8; 16] = [1; 16];
const EQ: [u8; 16] = [2; 16];
const SYNTH: [u8; 16] = [3; 16];
const LIMITER: [u8; 16] = [4; 16];

/// A long, fully wet `Wavelyne Reverb` with its wander off, so two runs are identical.
/// ⚠ Panel order: size, decay, predelay, diffusion, damping, low decay,
/// modulation, width, low cut, high cut, freeze, mix.
fn reverb(mix: f64) -> ChainSlot {
    StockSlot {
        type_id: "reverb".to_owned(),
        params: vec![
            20.0, 4.0, 0.0, 80.0, 8.0, 1.2, 0.0, 100.0, 20.0, 20_000.0, 0.0, mix,
        ],
        state: Vec::new(),
        samples: Vec::new(),
        key: Some(REVERB),
    }
    .into()
}

/// `Wavelyne Channel Strip` with a high-pass at `cut` Hz. ⚠ Index 0 is its high-pass.
fn channel_strip(cut: f64) -> ChainSlot {
    StockSlot {
        type_id: "channel_strip".to_owned(),
        params: vec![cut],
        state: Vec::new(),
        samples: Vec::new(),
        key: Some(EQ),
    }
    .into()
}

/// One session, one scheduler, one audio thread — and a way to rebuild.
struct Rig {
    mixer: Mixer,
    /// The track with the reverb on it, fed from input lane 0.
    wet: ChannelId,
    /// A second track with an unrelated device and no input.
    other: ChannelId,
    scheduler: Scheduler<RenderPlan>,
    audio: AudioSide<RenderPlan>,
    live: Arc<LiveNotes>,
    meters: Meters,
}

impl Rig {
    fn new(wet_chain: Vec<ChainSlot>) -> Self {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let wet = mixer.add(ChannelKind::Track, "Vox");
        let other = mixer.add(ChannelKind::Track, "Bass");
        match mixer.get_mut(wet) {
            Some(strip) => {
                strip.input = Some(0);
                strip.monitor = true;
                strip.chain = wet_chain;
            }
            None => panic!("the channel that was just added is not there"),
        }
        match mixer.get_mut(other) {
            Some(strip) => strip.chain = vec![channel_strip(20.0)],
            None => panic!("the channel that was just added is not there"),
        }
        let (scheduler, audio) = schedule::channel();
        let mut rig = Self {
            mixer,
            wet,
            other,
            scheduler,
            audio,
            live: Arc::new(LiveNotes::new(8)),
            meters: Meters::new(8),
        };
        rig.publish();
        rig
    }

    /// ⛔ **What `src-tauri`'s `republish` does**: collect, carry, build, publish.
    fn publish(&mut self) {
        self.scheduler.collect();
        let mut plan =
            match self
                .mixer
                .to_graph_carrying(FRAMES, &mut NoVoices, self.scheduler.carry())
            {
                Ok(plan) => plan,
                Err(error) => panic!("the plan did not build: {error:?}"),
            };
        plan.set_live(Arc::clone(&self.live));
        self.scheduler.publish(Box::new(plan));
    }

    /// Renders `signal` (mono, lane 0 of the input) and answers the left output.
    fn render(&mut self, signal: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(signal.len());
        for chunk in signal.chunks(FRAMES) {
            // ⚠ The engine's order: take the pending plan, tell it the
            // transport, render.
            self.audio.take_pending();
            if let Some(plan) = self.audio.current() {
                plan.set_rolling(true);
            }
            let mut output = vec![0.0_f32; chunk.len() * 2];
            let rendered = self.audio.render(
                chunk,
                1,
                &mut output,
                2,
                chunk.len(),
                &self.meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            for frame in 0..rendered {
                out.push(output[frame * 2]);
            }
        }
        out
    }

    fn strip(&mut self, id: ChannelId) -> &mut wavelyne_audio::mixer::Channel {
        match self.mixer.get_mut(id) {
            Some(strip) => strip,
            None => panic!("the strip is not there"),
        }
    }
}

/// An impulse, then silence: `blocks` blocks of it.
fn impulse(blocks: usize) -> Vec<f32> {
    let mut signal = vec![0.0_f32; blocks * FRAMES];
    signal[0] = 1.0;
    signal
}

fn energy(signal: &[f32]) -> f64 {
    signal.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()))
}

/// ⛔ Plays an impulse into two identical sessions, rebuilds ONE of them with
/// `edit` half way through the tail, and answers the two tails after it.
fn tails_across_a_rebuild(edit: impl FnOnce(&mut Rig)) -> (Vec<f32>, Vec<f32>) {
    let mut still = Rig::new(vec![reverb(100.0)]);
    let mut rebuilt = Rig::new(vec![reverb(100.0)]);
    let _ = still.render(&impulse(24));
    let _ = rebuilt.render(&impulse(24));

    edit(&mut rebuilt);
    rebuilt.publish();

    let silence = vec![0.0_f32; 48 * FRAMES];
    (still.render(&silence), rebuilt.render(&silence))
}

fn assert_the_tail_survived(still: &[f32], rebuilt: &[f32], what: &str) {
    assert!(
        energy(still) > 1e-4,
        "the fixture's reverb is not ringing at all ({}), so this proves nothing",
        energy(still)
    );
    assert!(
        energy(rebuilt) > energy(still) * 0.5,
        "{what}: the reverb's tail was cut by the rebuild — {} left of {}",
        energy(rebuilt),
        energy(still)
    );
    assert!(
        largest_difference(still, rebuilt) < 1e-5,
        "{what}: the tail after the rebuild is not the tail that was ringing (off by {})",
        largest_difference(still, rebuilt)
    );
}

#[test]
fn a_reverb_tail_survives_a_republish_with_nothing_changed() {
    // ⛔ (i) The seam read that republished: nothing changed, and the tail
    // was reset anyway.
    let (still, rebuilt) = tails_across_a_rebuild(|_| {});
    assert_the_tail_survived(&still, &rebuilt, "an identical republish");
}

#[test]
fn a_reverb_tail_survives_a_knob_on_another_track() {
    // ⛔ (ii) A producer turns an EQ on the bass; the vocal's reverb died.
    let (still, rebuilt) = tails_across_a_rebuild(|rig| {
        let other = rig.other;
        rig.strip(other).chain = vec![channel_strip(90.0)];
    });
    assert_the_tail_survived(&still, &rebuilt, "a knob on an unrelated device");
}

#[test]
fn a_reverb_tail_survives_a_fader_move_on_its_own_track() {
    // ⛔ The commonest edit there is. ⚠ The fader moves the level, so the
    // comparison is of the SHAPE: the tail after is the tail before, scaled.
    let (still, rebuilt) = tails_across_a_rebuild(|rig| {
        let wet = rig.wet;
        rig.strip(wet).gain_db = -6.0;
    });
    let scale = wavelyne_audio::mixer::db_to_linear(-6.0);
    let scaled: Vec<f32> = still.iter().map(|sample| sample * scale).collect();
    assert_the_tail_survived(&scaled, &rebuilt, "a fader move");
}

#[test]
fn a_reverb_tail_survives_an_automation_pass() {
    // ⛔ (iii) The one that ran fifty times a second while the transport
    // rolled: a curve arrives, nothing else changes.
    let (still, rebuilt) = tails_across_a_rebuild(|rig| {
        let wet = rig.wet;
        rig.strip(wet).automation = Some(Curve::starting_at(0, 1.0));
    });
    assert_the_tail_survived(&still, &rebuilt, "an automation pass");
}

#[test]
fn a_knob_on_the_carried_reverb_reaches_its_output() {
    // ⛔ Carrying a device is only half of it: the NEW controls must reach the
    // device that was carried, or a knob would do nothing until something
    // happened to rebuild it fresh. Mix 100 % → 30 % on a tail with no dry
    // signal under it: the tail must still be there (carried) and quieter
    // (the knob arrived).
    let (still, rebuilt) = tails_across_a_rebuild(|rig| {
        let wet = rig.wet;
        rig.strip(wet).chain = vec![reverb(30.0)];
    });
    let ratio = energy(&rebuilt) / energy(&still);
    assert!(
        ratio > 0.02,
        "the tail was reset by the knob — {ratio} of it survived"
    );
    assert!(
        ratio < 0.7,
        "the mix knob never reached the carried reverb — the tail is {ratio} of what it was"
    );
}

#[test]
fn a_plan_nobody_heard_still_hands_the_devices_on() {
    // ⛔ Two publishes between two blocks — a fader drag — so the first plan
    // is displaced before the audio thread ever takes it. The second must
    // still take the running reverb over, through the first's claim on it.
    let mut still = Rig::new(vec![reverb(100.0)]);
    let mut rebuilt = Rig::new(vec![reverb(100.0)]);
    let _ = still.render(&impulse(24));
    let _ = rebuilt.render(&impulse(24));

    rebuilt.publish();
    // ⚠ And a device that appears only in the displaced plan and the one after
    // it: built for a plan nobody heard, it must be handed on, not lost.
    let other = rebuilt.other;
    rebuilt.strip(other).chain = vec![
        channel_strip(20.0),
        StockSlot {
            type_id: "utility".to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: Some([9; 16]),
        }
        .into(),
    ];
    rebuilt.publish();
    rebuilt.publish();

    let silence = vec![0.0_f32; 48 * FRAMES];
    let (still, carried) = (still.render(&silence), rebuilt.render(&silence));
    assert_the_tail_survived(&still, &carried, "two publishes before a block");
    assert!(
        !rebuilt.scheduler.latency_moved(),
        "a device the playing plan was promised could not be found"
    );
}

#[test]
fn a_held_note_keeps_sounding_across_a_rebuild() {
    // ⛔ A stock instrument holding a note, and a fader moved on the SAME
    // track. The instrument's controls did not change, so it is carried and
    // its voice keeps ringing; before, the rebuild built a fresh instrument
    // with no note held, and the pad simply stopped.
    let keyed = |rig: &mut Rig| -> ChannelId {
        let synth: ChainSlot = StockSlot {
            type_id: "modelled_synth".to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: Some(SYNTH),
        }
        .into();
        let keys = rig.mixer.add(ChannelKind::Track, "Keys");
        match rig.mixer.get_mut(keys) {
            Some(strip) => {
                strip.notes = Some(0);
                strip.instrument = Some(synth);
            }
            None => panic!("the channel that was just added is not there"),
        }
        let Some(index) = rig.mixer.index_of(keys) else {
            panic!("the keys track has no index");
        };
        rig.publish();
        let _ = rig.render(&vec![0.0; 4 * FRAMES]);
        assert!(rig.live.push(index, Message::note_on(60, 100)));
        keys
    };
    let mut still = Rig::new(Vec::new());
    let mut rebuilt = Rig::new(Vec::new());
    let _ = keyed(&mut still);
    let keys = keyed(&mut rebuilt);
    let held = still.render(&vec![0.0; 16 * FRAMES]);
    let _ = rebuilt.render(&vec![0.0; 16 * FRAMES]);
    assert!(
        energy(&held[held.len() - 4 * FRAMES..]) > 1e-4,
        "the held note never sounded, so this proves nothing"
    );

    // ⚠ −1 dB, so the voice that survives is 0.79 of the power it would have.
    rebuilt.strip(keys).gain_db = -1.0;
    rebuilt.publish();
    let silence = vec![0.0_f32; 4 * FRAMES];
    let (still, after) = (still.render(&silence), rebuilt.render(&silence));
    let ratio = energy(&after) / energy(&still);
    assert!(
        ratio > 0.6,
        "the held note stopped when the plan was rebuilt — {ratio} of it is left"
    );
}

#[test]
fn a_carried_devices_new_latency_reaches_the_compensation() {
    // ⛔ A look-ahead knob on a carried limiter. The plan it arrives in was
    // compensated with the latency the device had BEFORE the swap moved the
    // knob; the audio thread reads the new figure back, the scheduler says so,
    // and the next plan compensates the other track by it.
    let compressor = |lookahead_ms: f64| -> ChainSlot {
        let mut params: Vec<f64> = vec![-18.0, 4.0, 10.0, 100.0, 6.0, 0.0, 0.0, 0.0, 20.0];
        params.push(lookahead_ms);
        StockSlot {
            type_id: "compressor".to_owned(),
            params,
            state: Vec::new(),
            samples: Vec::new(),
            key: Some(LIMITER),
        }
        .into()
    };
    let mut rig = Rig::new(vec![compressor(1.0)]);
    let _ = rig.render(&vec![0.0; 2 * FRAMES]);
    let before = rig
        .audio
        .current()
        .map_or(0, |plan| plan.total_delay_frames());
    assert!(before > 0, "the fixture's limiter declares no latency");
    assert!(
        !rig.scheduler.latency_moved(),
        "a plan that changed nothing says its latency moved"
    );

    let wet = rig.wet;
    rig.strip(wet).chain = vec![compressor(4.0)];
    rig.publish();
    let _ = rig.render(&vec![0.0; FRAMES]);
    assert!(
        rig.scheduler.latency_moved(),
        "the carried limiter's new latency was never reported"
    );

    rig.publish();
    let _ = rig.render(&vec![0.0; FRAMES]);
    let after = rig
        .audio
        .current()
        .map_or(0, |plan| plan.total_delay_frames());
    assert!(
        after > before,
        "the compensation still uses the old latency: {after} frames, was {before}"
    );
    assert!(
        !rig.scheduler.latency_moved(),
        "the plan built with the new latency still says it moved"
    );
}

/// The compressor's key.
const COMPRESSOR: [u8; 16] = [5; 16];

/// `Wavelyne Compressor` doing nothing but its MAKEUP: threshold at the top, 1:1, no
/// look-ahead, fully wet — so what comes out is the input times the makeup.
/// ⚠ Panel order: threshold, ratio, attack, release, knee, cell, topology,
/// sense, sidechain HPF, look-ahead, mix, makeup.
fn compressor(makeup_db: f64) -> ChainSlot {
    StockSlot {
        type_id: "compressor".to_owned(),
        params: vec![
            0.0, 1.0, 10.0, 150.0, 0.0, 0.0, 0.0, 2.0, 20.0, 0.0, 100.0, makeup_db,
        ],
        state: Vec::new(),
        samples: Vec::new(),
        key: Some(COMPRESSOR),
    }
    .into()
}

/// A quiet 1 kHz tone, `blocks` blocks of it.
fn tone(blocks: usize) -> Vec<f32> {
    (0..blocks * FRAMES)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let phase = std::f32::consts::TAU * 1_000.0 * n as f32 / 48_000.0;
            0.1 * phase.sin()
        })
        .collect()
}

/// The loudest sample of the FIRST cycle — the first millisecond a producer
/// hears after the plan lands.
fn first_cycle_peak(signal: &[f32]) -> f32 {
    signal[..48]
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
}

/// ⚠ +12 dB, as a gain.
const PLUS_TWELVE: f32 = 3.981_072;

#[test]
fn a_freshly_built_device_starts_at_its_saved_makeup() {
    // ⛔⛔ CRD16. A device was built at its DEFAULTS and only then handed the
    // saved controls through `set_param` — which glides, as a dragged knob
    // must — so an `Wavelyne Compressor` saved at +12 dB of makeup came back twelve decibels
    // low and climbed, on every rebuild that built it. The door now settles it.
    // ⚠ Watched red (2026-09-24) without the settle: "a device saved at +12 dB
    // of makeup played its first cycle at 3.08 dB".
    let mut loud = Rig::new(vec![compressor(12.0)]);
    let mut flat = Rig::new(vec![compressor(0.0)]);
    let ratio = first_cycle_peak(&loud.render(&tone(2))) / first_cycle_peak(&flat.render(&tone(2)));
    assert!(
        (ratio - PLUS_TWELVE).abs() < 0.1,
        "a device saved at +12 dB of makeup played its first cycle at {:.2} dB",
        20.0 * ratio.log10()
    );
}

#[test]
fn a_device_nobody_heard_starts_at_the_controls_it_was_handed() {
    // ⛔ CRD16 through ST1's second door. A plan is displaced before the audio
    // thread takes it — a fader drag — so its freshly built device is handed
    // on to the next plan with that plan's controls, off the audio thread. It
    // has never processed a sample either, so it must START there too.
    // ⚠ Watched red (2026-09-24) without the settle in `rack::hand_on`: "a
    // device handed on unheard played its first cycle at 3.08 dB, not +12".
    let mut handed = Rig::new(vec![compressor(0.0)]);
    let wet = handed.wet;
    handed.strip(wet).chain = vec![compressor(12.0)];
    handed.publish();
    let mut flat = Rig::new(vec![compressor(0.0)]);
    let ratio =
        first_cycle_peak(&handed.render(&tone(2))) / first_cycle_peak(&flat.render(&tone(2)));
    assert!(
        (ratio - PLUS_TWELVE).abs() < 0.1,
        "a device handed on unheard played its first cycle at {:.2} dB, not +12",
        20.0 * ratio.log10()
    );
    assert!(
        !handed.scheduler.latency_moved(),
        "the unheard device was not handed on at all"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// TASK-378 — a device's own data (`StockSlot::state`, `StockDevice::load_state`)
// ─────────────────────────────────────────────────────────────────────────────

/// The reverb, holding `state` as its own data.
fn reverb_holding(state: &[u8]) -> ChainSlot {
    match reverb(100.0) {
        ChainSlot::Stock(mut stock) => {
            stock.state = state.to_vec();
            ChainSlot::Stock(stock)
        }
        other => other,
    }
}

/// Two rigs started from `start`, rung, then one republished after `edit`.
fn tails_from(start: &[u8], edit: impl FnOnce(&mut Rig)) -> (Vec<f32>, Vec<f32>) {
    let mut still = Rig::new(vec![reverb_holding(start)]);
    let mut rebuilt = Rig::new(vec![reverb_holding(start)]);
    let _ = still.render(&impulse(24));
    let _ = rebuilt.render(&impulse(24));
    edit(&mut rebuilt);
    rebuilt.publish();
    let silence = vec![0.0_f32; 48 * FRAMES];
    (still.render(&silence), rebuilt.render(&silence))
}

#[test]
fn a_device_handed_the_same_own_data_again_is_carried() {
    // ⛔ A republish whose block is the block the running device holds keeps
    // it: a drawn envelope does not cut a held note at every fader move.
    let (still, rebuilt) = tails_from(b"drawn", |rig| {
        let wet = rig.wet;
        rig.strip(wet).chain = vec![reverb_holding(b"drawn")];
    });
    assert_the_tail_survived(&still, &rebuilt, "the same own data again");
}

#[test]
fn a_device_whose_own_data_changed_is_built_fresh() {
    // ⛔ Its own data is never moved on the audio thread: a new drawing is a
    // new device, built off it and handed the new block (`rack_keyed`).
    let (still, rebuilt) = tails_from(b"drawn", |rig| {
        let wet = rig.wet;
        rig.strip(wet).chain = vec![reverb_holding(b"redrawn")];
    });
    assert!(energy(&still) > 1e-4, "the fixture's reverb is not ringing");
    assert!(
        energy(&rebuilt) < energy(&still) * 0.1,
        "⛔ a device whose own data changed was carried: {} of {} left",
        energy(&rebuilt),
        energy(&still)
    );
}

#[test]
fn a_fingerprint_tells_two_blocks_apart_and_the_empty_one_is_nothing() {
    use wavelyne_audio::rack::state_print;
    assert_eq!(state_print(&[]), 0);
    assert_ne!(state_print(b"drawn"), state_print(b"redrawn"));
    assert_eq!(state_print(b"drawn"), state_print(b"drawn"));
}

// ─────────────────────────────────────────────────────────────────────────────
// TASK-679D — a control kept off the audio thread (`StockDevice::param_is_realtime`)
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Limiter` in its multiband mode, its split in `phase` (0 Minimum, 1 Linear).
fn multiband_limiter(phase: f64) -> ChainSlot {
    let Some(spec) = wavelyne_dsp::registry::find("limiter") else {
        panic!("the limiter is not on the roster");
    };
    let mut params: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
    for (id, value) in [("multiband", 1.0), ("crossover_phase", phase)] {
        let Some(index) = spec.index_of(id) else {
            panic!("the limiter has no {id}");
        };
        params[index] = value;
    }
    StockSlot {
        type_id: "limiter".to_owned(),
        params,
        state: Vec::new(),
        samples: Vec::new(),
        key: Some(LIMITER),
    }
    .into()
}

#[test]
fn a_switch_that_builds_memory_builds_the_device_fresh_off_the_audio_thread() {
    // ⛔⛔ TASK-679D. Wavelyne Limiter holds its linear-phase bank (about 0.75 MB) only while
    // Crossover Phase is Linear, so building or letting it go must never happen on the audio
    // thread: the control answers no to `param_is_realtime`, and the plan that moves it builds
    // the limiter fresh rather than carrying it. ⚠ Red before: the limiter was carried, Linear
    // was switched on by the swap, and the compensation caught up a plan late.
    let mut rig = Rig::new(vec![multiband_limiter(0.0)]);
    let _ = rig.render(&vec![0.0; 2 * FRAMES]);
    let before = rig
        .audio
        .current()
        .map_or(0, |plan| plan.total_delay_frames());
    for (phase, frame) in [(1.0, 4_096), (0.0, 0)] {
        let wet = rig.wet;
        rig.strip(wet).chain = vec![multiband_limiter(phase)];
        rig.publish();
        let _ = rig.render(&vec![0.0; FRAMES]);
        assert!(
            !rig.scheduler.latency_moved(),
            "⛔ Crossover Phase {phase}: the limiter was carried and the control moved on the \
             audio thread"
        );
        let now = rig
            .audio
            .current()
            .map_or(0, |plan| plan.total_delay_frames());
        // ⚠ The plan's total is every compensation line's delay times its two channels: the
        // frame is in it once per line, on the first plan that asks for it.
        let added = now.checked_sub(before).unwrap_or(u64::MAX);
        assert!(
            if frame == 0 {
                added == 0
            } else {
                added > 0 && added.is_multiple_of(2 * frame)
            },
            "Crossover Phase {phase}: the compensation moved by {added}, not by the fresh \
             limiter's frame ({frame}) on each line"
        );
    }
}
