//! ⛔⛔ **EVERY ONE OF THE STRIP'S SEVEN KNOBS IS HEARD THROUGH THE REAL PLAN —
//! AND AT ZERO THE PLAN IS THE ONE IT ALWAYS WAS.**
//!
//! ▶ The owner's rule for Flipcopy's knob grid on Wavelyne's strips: *no knob
//! may be decorative.* `wavelyne_dsp::strip`'s own tests prove the DSP; these
//! drive the seam the application drives — `Mixer::to_graph_carrying` with the
//! scheduler's `carry()`, `Scheduler::publish`, `AudioSide::take_pending` and
//! `render` — so a knob that reached the model and not the plan would fail here.
//!
//! ⛔ **And the strip survives a rebuild.** A plan is rebuilt on every fader
//! move; a room whose tail reset each time would be a room nobody could use, so
//! the strip is carried by the rack exactly as a reverb on the chain is.
//!
//! ⛔⛔ **And it survives its own knobs going to zero** (CRR-1): turned down, it
//! rings out and glides rather than leaving the plan with its tail cut — and,
//! turned up for the first time during play, it glides IN rather than switching
//! on at full (B-2).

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
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelId, ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_dsp::strip::{StripKnobs, KNOBS, TYPE_ID};

const RATE: f64 = 48_000.0;
const FRAMES: usize = 256;

/// One session — a monitored track and a second, quiet one — with its own
/// scheduler and audio side.
struct Rig {
    mixer: Mixer,
    vox: ChannelId,
    other: ChannelId,
    scheduler: Scheduler<RenderPlan>,
    audio: AudioSide<RenderPlan>,
    meters: Meters,
}

impl Rig {
    fn new(knobs: StripKnobs) -> Self {
        Self::with_chain(knobs, |_| Vec::new())
    }

    /// The same, with `chain` — told the vox channel's id — on the vox strip.
    fn with_chain(knobs: StripKnobs, chain: impl FnOnce(ChannelId) -> Vec<ChainSlot>) -> Self {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let vox = mixer.add(ChannelKind::Track, "Vox");
        let other = mixer.add(ChannelKind::Track, "Bass");
        match mixer.get_mut(vox) {
            Some(strip) => {
                strip.input = Some(0);
                strip.monitor = true;
                strip.fx = knobs;
                strip.chain = chain(vox);
            }
            None => panic!("the channel that was just added is not there"),
        }
        let (scheduler, audio) = schedule::channel();
        let mut rig = Self {
            mixer,
            vox,
            other,
            scheduler,
            audio,
            meters: Meters::new(8),
        };
        rig.publish();
        rig
    }

    /// ⛔ What `src-tauri`'s `republish` does: collect, carry, build, publish.
    fn publish(&mut self) {
        self.scheduler.collect();
        match self
            .mixer
            .to_graph_carrying(FRAMES, &mut NoVoices, self.scheduler.carry())
        {
            Ok(plan) => self.scheduler.publish(Box::new(plan)),
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
    }

    fn plan_has_a_strip(&mut self) -> bool {
        self.audio.take_pending();
        self.audio
            .current()
            .is_some_and(|plan| plan.device_type_ids().contains(&TYPE_ID))
    }

    /// Renders `signal` into input lane 0 and answers both output lanes.
    fn render(&mut self, signal: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let mut left = Vec::with_capacity(signal.len());
        let mut right = Vec::with_capacity(signal.len());
        for chunk in signal.chunks(FRAMES) {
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
                left.push(output[frame * 2]);
                right.push(output[frame * 2 + 1]);
            }
        }
        (left, right)
    }

    fn vox(&mut self) -> &mut wavelyne_audio::mixer::Channel {
        match self.mixer.get_mut(self.vox) {
            Some(strip) => strip,
            None => panic!("the strip is not there"),
        }
    }
}

/// A second of something with lows, mids and highs in it.
fn music(seconds: f64) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (RATE * seconds) as usize;
    (0..frames)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / RATE;
            let tau = core::f64::consts::TAU;
            #[allow(clippy::cast_possible_truncation)]
            let sample = (0.3 * (tau * 90.0 * t).sin()
                + 0.2 * (tau * 1_100.0 * t).sin()
                + 0.1 * (tau * 9_000.0 * t).sin()) as f32;
            sample
        })
        .collect()
}

/// A steady cosine — at its peak on frame zero, and on every whole period.
fn tone(hz: f64, frames: usize, level: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / RATE;
            #[allow(clippy::cast_possible_truncation)]
            let sample = (level * (core::f64::consts::TAU * hz * t).cos()) as f32;
            sample
        })
        .collect()
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()))
}

/// The largest leap between two consecutive samples — a click, if it is big.
fn largest_step(signal: &[f32]) -> f32 {
    signal
        .windows(2)
        .fold(0.0_f32, |worst, pair| worst.max((pair[1] - pair[0]).abs()))
}

fn energy(signal: &[f32]) -> f64 {
    signal.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

fn one(index: usize, value: f64) -> StripKnobs {
    let mut params = [0.0; KNOBS];
    params[index] = value;
    StripKnobs::from_params(params)
}

/// How many compensation lines the plan that is playing has.
fn delay_lines(rig: &mut Rig) -> usize {
    rig.audio.take_pending();
    match rig.audio.current() {
        Some(plan) => plan
            .steps()
            .iter()
            .filter(|step| matches!(step.kind, wavelyne_audio::graph::NodeKind::Delay { .. }))
            .count(),
        None => panic!("no plan is playing"),
    }
}

/// ⛔⛔ **EVERY SOURCE OF THE COMPRESSOR'S, AND TAME, ARE HEARD THROUGH THE REAL
/// PLAN** — TASK-867, the owner's *"comp has general, vocal, guitar, bass,
/// synthesizer, drums - tame - resonator for harsh frequencies"*: no two of
/// the six sources are one sound and none makes the strip late; Tame reaches
/// the compensation with `Wavelyne Resonance`'s latency; and Tame turned up
/// from zero while the strip plays is a strip built fresh that goes on
/// playing, then a knob that is carried.
#[test]
fn every_compressor_source_and_tame_are_heard_and_tames_latency_is_compensated() {
    use wavelyne_dsp::strip::Source;

    let input = music(1.0);
    let squeezed = |source: Source| StripKnobs {
        compressor_on: 1.0,
        compressor_threshold_db: -30.0,
        compressor_ratio: 4.0,
        compressor_source: source.value(),
        ..StripKnobs::default()
    };
    // ⚠ A part whose level moves, eight times a second: two sources may
    // settle a steady tone at the same gain and differ in how they get there
    // (Bass and Synth do), which is what a source is.
    let phrased: Vec<f32> = input
        .iter()
        .enumerate()
        .map(|(n, sample)| {
            if (n / 6_000) % 2 == 0 {
                *sample
            } else {
                *sample * 0.1
            }
        })
        .collect();
    let mut heard: Vec<(Source, Vec<f32>)> = Vec::new();
    for source in Source::ALL {
        let mut rig = Rig::new(squeezed(source));
        assert!(rig.plan_has_a_strip(), "{source:?} did not reach the plan");
        assert_eq!(
            delay_lines(&mut rig),
            0,
            "⛔ {source:?}: a compressor that looks ahead at nothing made the strip late"
        );
        let (left, right) = rig.render(&phrased);
        assert!(
            left.iter().chain(&right).all(|sample| sample.is_finite()),
            "{source:?} put out something that is not a number"
        );
        assert!(energy(&left[24_000..]) > 1.0, "{source:?} is silent");
        heard.push((source, left));
    }
    for (index, (one, sound)) in heard.iter().enumerate() {
        for (other, theirs) in &heard[index + 1..] {
            assert!(
                largest_difference(&sound[24_000..], &theirs[24_000..]) > 1.0e-3,
                "⛔ {one:?} and {other:?} are the same sound"
            );
        }
    }

    // ── Tame: in the plan, as late as its device, and heard ─────────────────
    let tamed = |tame: f64| StripKnobs {
        tame,
        ..StripKnobs::default()
    };
    let (dry, _) = Rig::new(StripKnobs::default()).render(&input);
    let mut rig = Rig::new(tamed(1.0));
    assert!(rig.plan_has_a_strip(), "Tame did not reach the plan");
    assert!(
        delay_lines(&mut rig) > 0,
        "⛔ Tame: the compensation does not follow its latency"
    );
    let (left, right) = rig.render(&input);
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    assert!(energy(&left[24_000..]) > 1.0, "Tame is silent");
    assert!(
        largest_difference(&left[24_000..], &dry[24_000..]) > 1.0e-3,
        "⛔ Tame at full changed nothing"
    );

    // ── Turned up from zero while it plays: a fresh strip, still playing ────
    let mut rig = Rig::new(one(wavelyne_dsp::strip::LOW, 3.0));
    let (before, _) = rig.render(&input);
    assert_eq!(delay_lines(&mut rig), 0);
    rig.vox().fx.tame = 1.0;
    rig.publish();
    assert!(rig.plan_has_a_strip());
    assert!(
        delay_lines(&mut rig) > 0,
        "⛔ Tame turned up on a playing strip did not reach the compensation"
    );
    let (after, _) = rig.render(&input);
    assert!(after.iter().all(|sample| sample.is_finite()));
    assert!(
        largest_difference(&before[24_000..], &after[24_000..]) > 1.0e-3,
        "⛔ Tame turned up on a playing strip changed nothing"
    );
    // ⚠ And turned on from there it is carried, as any knob is — down to zero
    // too, where the strip stays as late as it said: never a click.
    let steady = tone(100.0, FRAMES * 40, 0.25);
    for tame in [0.4, 0.0, 0.7] {
        rig.vox().fx.tame = tame;
        rig.publish();
        assert!(
            delay_lines(&mut rig) > 0,
            "⛔ Tame at {tame}: the strip's latency moved under the knob"
        );
        let (turned, _) = rig.render(&steady);
        assert!(
            largest_step(&turned[FRAMES * 20..]) < 0.05,
            "⛔ Tame turned to {tame} clicked: {}",
            largest_step(&turned[FRAMES * 20..])
        );
    }
}

/// ⛔⛔ **EVERY CHARACTER OF HEAT'S IS HEARD THROUGH THE REAL PLAN** — TASK-864,
/// the owner's *"tape, tube, soft, clip for built-in"*: no two of the five are
/// one sound, the three that run a device reach the compensation with that
/// device's latency, and a character chosen while the strip plays is a strip
/// built fresh that goes on playing.
#[test]
fn every_heat_character_is_heard_and_a_devices_latency_is_compensated() {
    use wavelyne_dsp::strip::Character;

    let input = music(1.0);
    let heated = |character: Character| StripKnobs {
        heat: 0.6,
        heat_character: character.value(),
        ..StripKnobs::default()
    };

    let mut heard: Vec<(Character, Vec<f32>)> = Vec::new();
    for character in Character::ALL {
        let mut rig = Rig::new(heated(character));
        assert!(
            rig.plan_has_a_strip(),
            "{character:?} did not reach the plan"
        );
        // ⚠ A device's latency is levelled against the track beside it; the
        // strip's own drive and Soft answer in the same sample.
        assert_eq!(
            delay_lines(&mut rig) > 0,
            character.device().is_some(),
            "⛔ {character:?}: the compensation does not follow its latency"
        );
        let (left, right) = rig.render(&input);
        assert!(
            left.iter().chain(&right).all(|sample| sample.is_finite()),
            "{character:?} put out something that is not a number"
        );
        assert!(energy(&left[24_000..]) > 1.0, "{character:?} is silent");
        heard.push((character, left));
    }
    for (index, (one, sound)) in heard.iter().enumerate() {
        for (other, theirs) in &heard[index + 1..] {
            assert!(
                largest_difference(&sound[24_000..], &theirs[24_000..]) > 1.0e-3,
                "⛔ {one:?} and {other:?} are the same sound"
            );
        }
    }

    // ── Chosen while it plays: a fresh strip, still playing ──────────────────
    let mut rig = Rig::new(heated(Character::Heat));
    let (before, _) = rig.render(&input);
    assert_eq!(delay_lines(&mut rig), 0);
    rig.vox().fx.heat_character = Character::Tape.value();
    rig.publish();
    assert!(rig.plan_has_a_strip());
    assert!(
        delay_lines(&mut rig) > 0,
        "⛔ Tape chosen on a playing strip did not reach the compensation"
    );
    let (after, _) = rig.render(&input);
    assert!(after.iter().all(|sample| sample.is_finite()));
    assert!(
        largest_difference(&before[24_000..], &after[24_000..]) > 1.0e-3,
        "⛔ Tape chosen on a playing strip changed nothing"
    );
    // ⚠ And Heat turned on it is carried, as any knob is: the same device,
    // gliding, never a click.
    rig.vox().fx.heat = 0.9;
    rig.publish();
    let steady = tone(100.0, FRAMES * 40, 0.25);
    let (turned, _) = rig.render(&steady);
    assert!(
        largest_step(&turned[FRAMES * 20..]) < 0.05,
        "⛔ Heat turned on Tape clicked: {}",
        largest_step(&turned[FRAMES * 20..])
    );
}

/// ⛔⛔ **AT ZERO THERE IS NO STRIP IN THE PLAN — AND A KNOB TURNED UP AND
/// BACK DOWN, ONCE WHAT IT LEFT RINGING HAS RUNG OUT, LEAVES THE SAME BITS AS
/// ONE NEVER TOUCHED.**
///
/// ⚠ CRR-1: the strip turned back down STAYS in the plan — it rings out
/// rather than being cut (see `a_strip_turned_to_zero_rings_out`) — and, once
/// every stage has left its path, hands each block back untouched.
#[test]
fn a_strip_never_touched_is_not_in_the_plan_and_one_rung_out_is_the_same_bits() {
    let input = music(1.0);
    let mut untouched = Rig::new(StripKnobs::default());
    assert!(
        !untouched.plan_has_a_strip(),
        "a strip at rest was put in the plan"
    );

    let mut touched = Rig::new(one(wavelyne_dsp::strip::ROOM, 0.7));
    assert!(
        touched.plan_has_a_strip(),
        "a turned knob did not reach the plan"
    );
    let _ = touched.render(&input);
    touched.vox().fx = StripKnobs::default();
    touched.publish();
    assert!(
        touched.plan_has_a_strip(),
        "⛔ the strip left the plan with its room still ringing"
    );

    // ⚠ Eight seconds — the device test's figure, long enough for a 1.8 s
    // room to fall below the strip's floor and every stage to leave the path.
    let silence = vec![0.0_f32; FRAMES * 1_500];
    let _ = untouched.render(&silence);
    let _ = touched.render(&silence);

    let (a_left, a_right) = untouched.render(&input);
    let (b_left, b_right) = touched.render(&input);
    for (a, b) in a_left
        .iter()
        .zip(&b_left)
        .chain(a_right.iter().zip(&b_right))
    {
        assert_eq!(
            a.to_bits(),
            b.to_bits(),
            "⛔⛔ a strip at zero changed the mix"
        );
    }
    // ⚠ And the master never carries one: Flipcopy's master has only a fader.
    let master = untouched.mixer.master();
    assert!(untouched
        .mixer
        .get(master)
        .is_some_and(|channel| channel.strip_knobs().is_bypass()));
}

/// ⛔⛔ **EVERY KNOB CHANGES WHAT COMES OUT OF THE MIXER.**
#[test]
fn every_knob_changes_what_the_mix_sounds_like() {
    let input = music(1.0);
    let (dry_left, dry_right) = Rig::new(StripKnobs::default()).render(&input);
    for (index, value) in [
        (wavelyne_dsp::strip::LOW, 9.0),
        (wavelyne_dsp::strip::MID, -9.0),
        (wavelyne_dsp::strip::HIGH, 9.0),
        (wavelyne_dsp::strip::ROOM, 0.6),
        (wavelyne_dsp::strip::ECHO, 0.6),
        (wavelyne_dsp::strip::HEAT, 0.6),
        (wavelyne_dsp::strip::PITCH_MOD, 0.6),
    ] {
        let mut rig = Rig::new(one(index, value));
        assert!(
            rig.plan_has_a_strip(),
            "knob {index} did not reach the plan"
        );
        let (left, right) = rig.render(&input);
        let moved =
            largest_difference(&left, &dry_left).max(largest_difference(&right, &dry_right));
        assert!(
            moved > 1e-3,
            "⛔⛔ knob {index} at {value} is decorative: the mix moved by {moved}"
        );
        assert!(
            left.iter().chain(&right).all(|sample| sample.is_finite()),
            "knob {index} put a non-finite sample in the mix"
        );
    }
}

/// ⛔ **An automation lane's value wins over the knob**, for as long as it holds.
#[test]
fn a_lane_holds_a_knob_where_it_says() {
    let mut rig = Rig::new(StripKnobs::default());
    rig.vox().fx_automation[wavelyne_dsp::strip::HEAT] = Some(0.8);
    rig.publish();
    assert!(
        rig.plan_has_a_strip(),
        "a lane off zero did not put the strip in the plan"
    );
    assert!((rig.vox().strip_knobs().heat - 0.8).abs() < 1e-12);
    // ⚠ And a lane at zero over a turned knob holds it at zero — the lane wins.
    // ⛔ The strip stays in the plan (CRR-1): the stage glides out rather than
    // being cut off.
    rig.vox().fx = one(wavelyne_dsp::strip::HEAT, 0.5);
    rig.vox().fx_automation[wavelyne_dsp::strip::HEAT] = Some(0.0);
    rig.publish();
    assert!(
        rig.vox().strip_knobs().is_bypass(),
        "a lane at zero did not win over the knob"
    );
    assert!(
        rig.plan_has_a_strip(),
        "⛔ the strip was cut out of the plan rather than let glide out"
    );
}

/// ⛔⛔ **A FADER MOVE ON ANOTHER STRIP DOES NOT CUT THIS STRIP'S ROOM.**
///
/// Two identical sessions play an impulse into a long room; one is rebuilt
/// half way through the tail. With the strip carried, the two tails are the
/// same; built fresh, the rebuilt one would fall silent.
#[test]
fn a_rebuild_keeps_the_room_ringing() {
    let knobs = one(wavelyne_dsp::strip::ROOM, 1.0);
    let mut still = Rig::new(knobs);
    let mut rebuilt = Rig::new(knobs);
    let mut burst = vec![0.0_f32; FRAMES * 8];
    for (index, sample) in burst.iter_mut().take(FRAMES * 2).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let t = index as f32 / 48_000.0;
        *sample = 0.5 * (core::f32::consts::TAU * 440.0 * t).sin();
    }
    let _ = still.render(&burst);
    let _ = rebuilt.render(&burst);

    // ⚠ Somebody else's pan: a real rebuild that changes nothing on this strip.
    let other = rebuilt.other;
    if let Some(strip) = rebuilt.mixer.get_mut(other) {
        strip.pan = 0.5;
    }
    rebuilt.publish();

    let silence = vec![0.0_f32; FRAMES * 16];
    let (still_tail, _) = still.render(&silence);
    let (rebuilt_tail, _) = rebuilt.render(&silence);
    assert!(energy(&still_tail) > 1e-6, "the room left no tail to keep");
    assert!(
        largest_difference(&still_tail, &rebuilt_tail) < 1e-6,
        "⛔⛔ a rebuild cut or changed the strip's room: {}",
        largest_difference(&still_tail, &rebuilt_tail)
    );
}

/// A short 440 Hz burst, then silence: `frames` long.
fn a_burst(frames: usize) -> Vec<f32> {
    let mut signal = vec![0.0_f32; frames];
    for (index, sample) in signal.iter_mut().take(FRAMES * 2).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let t = index as f32 / 48_000.0;
        *sample = 0.5 * (core::f32::consts::TAU * 440.0 * t).sin();
    }
    signal
}

/// ⛔⛔ **CRR-1 (a) — THE LAST KNOB TO ZERO LETS THE ROOM RING OUT.**
///
/// ▶ The strip's own module note: *"turning either knob down stops feeding it,
/// and what is already ringing rings out"*. The node used to leave the plan
/// the moment all seven knobs were at zero — a drag, an undo, a lane, a peer —
/// and the running strip, with nothing to be carried into, was freed: the
/// tail stopped dead on the next block.
#[test]
fn a_strip_turned_to_zero_rings_out() {
    let mut rig = Rig::new(one(wavelyne_dsp::strip::ROOM, 1.0));
    let _ = rig.render(&a_burst(FRAMES * 8));
    rig.vox().fx = StripKnobs::default();
    rig.publish();
    let silence = vec![0.0_f32; FRAMES * 16];
    let (tail, _) = rig.render(&silence);
    assert!(
        energy(&tail) > 1e-6,
        "⛔⛔ turning the room down cut its tail: {}",
        energy(&tail)
    );
}

/// ⛔⛔ **CRR-1 (b) — THE LAST KNOB TO ZERO GLIDES; IT DOES NOT CLICK.**
///
/// ▶ Low at +18 dB on a bass note, then an undo: the strip left the plan and
/// the output stepped from the shelf to flat in one sample. ⚠ The plan-level
/// twin of the device test `a_knob_turned_mid_stream_glides_rather_than_clicks`,
/// which only ever covered a strip that stayed in the plan.
#[test]
fn the_last_knob_to_zero_glides_rather_than_clicks() {
    let input = tone(80.0, FRAMES * 64, 0.25);
    let mut rig = Rig::new(one(wavelyne_dsp::strip::LOW, 18.0));
    let (mut heard, _) = rig.render(&input[..FRAMES * 8]);
    rig.vox().fx = StripKnobs::default();
    rig.publish();
    let (after, _) = rig.render(&input[FRAMES * 8..]);
    heard.extend_from_slice(&after);
    // ⚠ An 80 Hz tone lifted by the shelf moves ~0.02 a sample at most; the
    // shelf switched out in one sample leaps by most of a unit.
    let worst = largest_step(&heard);
    assert!(
        worst < 0.1,
        "⛔⛔ a sample leapt by {worst} as the knob went to zero"
    );
}

/// ⛔⛔ **B-2 — A STRIP TURNED UP FOR THE FIRST TIME DURING PLAY GLIDES IN.**
///
/// ▶ A strip that was not in the plan was built fresh and SETTLED at its
/// knobs — CRD16's rule for a device nobody has heard. But a strip at zero
/// was being heard, as bypass, so Heat at 1.0 switched the waveform from
/// `x` to `tanh(10x)/2` on one sample. ⚠ Switched on at the tone's peak,
/// where that step is largest.
#[test]
fn a_strip_first_turned_up_during_play_glides_in() {
    // ⚠ 1 024 frames a period, so the switch — after eight blocks — lands on
    // a peak.
    let input = tone(RATE / 1_024.0, FRAMES * 64, 0.25);
    let mut rig = Rig::new(StripKnobs::default());
    assert!(!rig.plan_has_a_strip());
    let (mut heard, _) = rig.render(&input[..FRAMES * 8]);
    rig.vox().fx = one(wavelyne_dsp::strip::HEAT, 1.0);
    rig.publish();
    let (after, _) = rig.render(&input[FRAMES * 8..]);
    assert!(rig.plan_has_a_strip(), "the knob did not reach the plan");
    heard.extend_from_slice(&after);
    let worst = largest_step(&heard);
    assert!(
        worst < 0.1,
        "⛔⛔ a sample leapt by {worst} as the strip came in"
    );
}

/// ⛔ **B-2, through the rack's other door: two plans before one block.**
///
/// ▶ A plan the audio thread never took hands its freshly built devices to the
/// plan replacing it, and settles them there (`rack::hand_on`, CRD16) — right
/// for a device nobody has heard, and wrong for a strip built to glide in: a
/// knob turned while the previous plan was still waiting for a block would
/// have switched in at full after all.
#[test]
fn a_strip_turned_up_twice_before_a_block_still_glides_in() {
    let input = tone(RATE / 1_024.0, FRAMES * 64, 0.25);
    let mut rig = Rig::new(StripKnobs::default());
    let (mut heard, _) = rig.render(&input[..FRAMES * 8]);
    rig.vox().fx = one(wavelyne_dsp::strip::HEAT, 0.5);
    rig.publish();
    // ⚠ The second plan displaces the first before any block takes it.
    rig.vox().fx = one(wavelyne_dsp::strip::HEAT, 1.0);
    rig.publish();
    let (after, _) = rig.render(&input[FRAMES * 8..]);
    assert!(rig.plan_has_a_strip(), "the knob did not reach the plan");
    heard.extend_from_slice(&after);
    let worst = largest_step(&heard);
    assert!(
        worst < 0.1,
        "⛔⛔ a sample leapt by {worst} as a strip handed on unheard came in"
    );
}

/// ⛔⛔ **SEC-5 — A DEVICE CANNOT BE NAMED SO IT TAKES A STRIP'S PLACE.**
///
/// ▶ A strip used to be keyed by sixteen bytes made from its channel's id —
/// `b"oscillat\0-st"` and the id, little-endian — in the same space as the
/// project's device ids, which nothing holds to v4. A room peer or a crafted
/// file could give a device on the strip exactly those bytes: the device,
/// built first, took the key, and the strip — the second user of it — was
/// built fresh on every plan, so every fader move anywhere cut its room.
#[test]
fn a_device_named_like_a_strip_cannot_take_its_place() {
    let forged = |vox: ChannelId| -> Vec<ChainSlot> {
        let mut bytes = *b"wavelyne-strip\0\0";
        bytes[8] = 0;
        bytes[12..16].copy_from_slice(&vox.0.to_le_bytes());
        vec![StockSlot {
            type_id: "channel_strip".to_owned(),
            params: vec![20.0],
            state: Vec::new(),
            samples: Vec::new(),
            key: Some(bytes),
        }
        .into()]
    };
    let knobs = one(wavelyne_dsp::strip::ROOM, 1.0);
    let mut still = Rig::with_chain(knobs, forged);
    let mut rebuilt = Rig::with_chain(knobs, forged);
    let signal = a_burst(FRAMES * 8);
    let _ = still.render(&signal);
    let _ = rebuilt.render(&signal);

    // ⚠ Somebody else's pan: a rebuild that changes nothing on this strip.
    let other = rebuilt.other;
    if let Some(strip) = rebuilt.mixer.get_mut(other) {
        strip.pan = 0.5;
    }
    rebuilt.publish();

    let silence = vec![0.0_f32; FRAMES * 16];
    let (still_tail, _) = still.render(&silence);
    let (rebuilt_tail, _) = rebuilt.render(&silence);
    assert!(energy(&still_tail) > 1e-6, "the room left no tail to keep");
    assert!(
        largest_difference(&still_tail, &rebuilt_tail) < 1e-6,
        "⛔⛔ a device keyed like the strip cost the strip its room on a rebuild: {}",
        largest_difference(&still_tail, &rebuilt_tail)
    );
}
