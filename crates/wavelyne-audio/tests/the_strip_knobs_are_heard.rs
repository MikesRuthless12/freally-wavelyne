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

// ⚠ An integration test binary links the whole crate's dependency list —
// see the note in `audio_thread.rs`.
use cpal as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChannelId, ChannelKind, Mixer, NoVoices};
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
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let vox = mixer.add(ChannelKind::Track, "Vox");
        let other = mixer.add(ChannelKind::Track, "Bass");
        match mixer.get_mut(vox) {
            Some(strip) => {
                strip.input = Some(0);
                strip.monitor = true;
                strip.fx = knobs;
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

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()))
}

fn energy(signal: &[f32]) -> f64 {
    signal.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

fn one(index: usize, value: f64) -> StripKnobs {
    let mut params = [0.0; KNOBS];
    params[index] = value;
    StripKnobs::from_params(params)
}

/// ⛔⛔ **AT ZERO THERE IS NO STRIP IN THE PLAN — AND A KNOB TURNED UP AND
/// BACK DOWN LEAVES THE SAME BITS AS ONE NEVER TOUCHED.**
#[test]
fn at_zero_the_plan_has_no_strip_and_the_mix_is_the_same_bits() {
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
        !touched.plan_has_a_strip(),
        "the strip stayed in the plan at zero"
    );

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
    // ⚠ And a lane at zero over a turned knob takes the stage out.
    rig.vox().fx = one(wavelyne_dsp::strip::HEAT, 0.5);
    rig.vox().fx_automation[wavelyne_dsp::strip::HEAT] = Some(0.0);
    rig.publish();
    assert!(!rig.plan_has_a_strip());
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
