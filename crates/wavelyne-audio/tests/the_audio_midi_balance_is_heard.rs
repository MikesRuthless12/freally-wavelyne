//! ⛔⛔ **THE AUDIO ↔ MIDI BALANCE IS HEARD THROUGH THE REAL PLAN** — TASK-393B
//! (owner, 2026-11-02, TASK-390: the tray's slider blends the project's audio
//! tracks against its MIDI tracks — left only the audio, right only the MIDI,
//! the centre both at full; heard at once as it moves).
//!
//! ▶ Driven through the seam the application drives — `Mixer::to_graph_carrying`,
//! `Scheduler::publish`, `AudioSide::take_pending` and `render` — with the
//! shared [`Balance`] attached the way `src-tauri`'s `publish_plan` attaches it.
//! Two tracks hear the same input: the audio one panned hard left, the MIDI
//! one hard right, so each output lane is one side of the balance.
//!
//! 1. **Each end silences the other kind, and the centre keeps both at full.**
//! 2. **A step from one end to the other glides** — no sample-to-sample leap
//!    bigger than the glide allows, live and across a rebuild mid-glide.
//! 3. **A plan with no balance attached — every export — plays both at full**,
//!    wherever the slider is.
//! 4. **A track the slider silences keys nothing** — the balance is one stage
//!    where the strip leaves its devices, so its fader, its pre-fader sends
//!    and a side-chain key taken from it all hear the one decision.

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

use std::sync::Arc;

use wavelyne_audio::balance::{Balance, Side, GLIDE_SECONDS};
use wavelyne_audio::graph::RenderPlan;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelKind, HostedSlot, Mixer, Voices};
use wavelyne_audio::rack::ForeignDevice;
use wavelyne_audio::schedule::{self, AudioSide, Scheduler};
use wavelyne_dsp::device::{Context, TimedNote};

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
/// What the input carries, every frame.
const LEVEL: f32 = 0.5;

/// The keyed stand-in's key: its output is its signal minus its side-chain.
const DUCKER: [u8; 16] = [7; 16];

/// ⛔ **A hosted plugin ducked by its key, all the way**: signal − key. With
/// the same input on both, a key heard in full leaves silence.
struct Ducker;

impl ForeignDevice for Ducker {
    fn process_foreign(
        &mut self,
        _samples: &mut [f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
    }

    fn process_foreign_keyed(
        &mut self,
        samples: &mut [f64],
        key: &[f64],
        _notes: &[TimedNote],
        _events_out: &mut Vec<TimedNote>,
        _context: Context,
    ) {
        for (sample, keyed) in samples.iter_mut().zip(key) {
            *sample -= *keyed;
        }
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn name(&self) -> &str {
        "Ducker"
    }
}

/// The rig's one plugin, by its key; every other slot is a placeholder.
struct Rack;

impl Voices for Rack {
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
        (key == DUCKER).then(|| Box::new(Ducker) as Box<dyn ForeignDevice>)
    }
}

/// ⚠ A session of two tracks on one input: the Vocal (audio) hard left, the
/// Keys (MIDI) hard right.
struct Rig {
    mixer: Mixer,
    scheduler: Scheduler<RenderPlan>,
    audio: AudioSide<RenderPlan>,
    meters: Meters,
    /// The slider, or `None` for a plan built the way an export builds one.
    balance: Option<Arc<Balance>>,
}

impl Rig {
    fn new(balance: Option<Arc<Balance>>) -> Self {
        Self::built(balance, false)
    }

    /// ⛔ **The side-chain rig**: the Vocal carries [`Ducker`], keyed from
    /// the Keys — the MIDI track the slider silences at −1.
    fn keyed(balance: Option<Arc<Balance>>) -> Self {
        Self::built(balance, true)
    }

    fn built(balance: Option<Arc<Balance>>, keyed: bool) -> Self {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(RATE);
        let keys = mixer.add(ChannelKind::Track, "Keys");
        let vocal = mixer.add(ChannelKind::Track, "Vocal");
        for (id, side, pan) in [(vocal, Side::Audio, -1.0), (keys, Side::Midi, 1.0)] {
            match mixer.get_mut(id) {
                Some(strip) => {
                    strip.input = Some(0);
                    strip.monitor = true;
                    strip.pan = pan;
                    strip.balance = Some(side);
                }
                None => panic!("the channel that was just added is not there"),
            }
        }
        if keyed {
            match mixer.get_mut(vocal) {
                Some(strip) => {
                    strip.chain = vec![ChainSlot::from(HostedSlot {
                        key: DUCKER,
                        name: "Ducker".to_owned(),
                        latency: 0,
                    })];
                    strip.key_from = Some(keys);
                }
                None => panic!("the vocal is not there"),
            }
        }
        let (scheduler, audio) = schedule::channel();
        let mut rig = Self {
            mixer,
            scheduler,
            audio,
            meters: Meters::new(8),
            balance,
        };
        rig.publish();
        rig
    }

    /// ⛔ What `src-tauri`'s `republish` and `publish_plan` do: collect, carry,
    /// build, attach the slider, publish.
    fn publish(&mut self) {
        self.scheduler.collect();
        match self
            .mixer
            .to_graph_carrying(FRAMES, &mut Rack, self.scheduler.carry())
        {
            Ok(mut plan) => {
                plan.set_sample_rate(RATE);
                if let Some(balance) = &self.balance {
                    plan.set_balance(Arc::clone(balance));
                }
                self.scheduler.publish(Box::new(plan));
            }
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
    }

    /// Renders `frames` of the steady input and answers both output lanes.
    fn render(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let input = vec![LEVEL; FRAMES];
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        let mut done = 0;
        while done < frames {
            let block = FRAMES.min(frames - done);
            self.audio.take_pending();
            let mut output = vec![0.0_f32; block * 2];
            let rendered = self.audio.render(
                &input[..block],
                1,
                &mut output,
                2,
                block,
                &self.meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            for frame in 0..rendered {
                left.push(output[frame * 2]);
                right.push(output[frame * 2 + 1]);
            }
            done += block;
        }
        (left, right)
    }

    fn slide(&self, to: f32) {
        match &self.balance {
            Some(balance) => balance.set(to),
            None => panic!("this rig has no slider"),
        }
    }
}

/// How far the glide may move one side between two samples, at `LEVEL`, with
/// a little room for the pan law's rounding.
fn most_per_sample() -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let glide = (GLIDE_SECONDS * RATE) as f32;
    LEVEL / glide * 1.01
}

fn largest_step(signal: &[f32]) -> f32 {
    signal
        .windows(2)
        .fold(0.0_f32, |worst, pair| worst.max((pair[1] - pair[0]).abs()))
}

/// ⚠ **Silent, to the pan law's own rounding.** A track panned hard right
/// still reaches the left lane by `cos(π/2)` in `f32` — about 4e-8 — so
/// "nothing on this lane" is below a millionth, not a bit-exact zero.
fn silent(sample: f32) -> bool {
    sample.abs() < 1e-6
}

/// The last sample of a lane — where it settled.
fn settled(signal: &[f32]) -> f32 {
    signal.last().copied().unwrap_or(f32::NAN)
}

/// ⚠ Long enough to finish any glide, twice over.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn past_the_glide() -> usize {
    (GLIDE_SECONDS * RATE * 2.0) as usize + FRAMES
}

/// ⛔⛔ **EACH END SILENCES THE OTHER KIND; THE CENTRE KEEPS BOTH AT FULL.**
#[test]
fn each_end_silences_the_other_kind_and_the_centre_keeps_both() {
    // ⚠ The reference: the same session with no slider at all.
    let mut plain = Rig::new(None);
    let (left, right) = plain.render(past_the_glide());
    let (full_left, full_right) = (settled(&left), settled(&right));
    assert!(
        full_left > 0.4 && full_right > 0.4,
        "the rig is not heard: {full_left} / {full_right}"
    );

    let mut rig = Rig::new(Some(Arc::new(Balance::new())));
    let (left, right) = rig.render(past_the_glide());
    assert!(
        (settled(&left) - full_left).abs() < 1e-6 && (settled(&right) - full_right).abs() < 1e-6,
        "⛔ the centre is not both at full: {} / {}",
        settled(&left),
        settled(&right)
    );

    rig.slide(-1.0);
    let (left, right) = rig.render(past_the_glide());
    assert!(
        silent(settled(&right)),
        "⛔⛔ only the audio: the MIDI track is still heard at {}",
        settled(&right)
    );
    assert!(
        (settled(&left) - full_left).abs() < 1e-6,
        "only the audio: the audio track moved to {}",
        settled(&left)
    );

    rig.slide(1.0);
    let (left, right) = rig.render(past_the_glide());
    assert!(
        silent(settled(&left)),
        "⛔⛔ only the MIDI: the audio track is still heard at {}",
        settled(&left)
    );
    assert!((settled(&right) - full_right).abs() < 1e-6);

    // ⚠ And in between, a straight line: −0.5 is the MIDI at half.
    rig.slide(-0.5);
    let (left, right) = rig.render(past_the_glide());
    assert!((settled(&left) - full_left).abs() < 1e-6);
    assert!(
        (settled(&right) - full_right * 0.5).abs() < 1e-5,
        "half way, the MIDI is at {} of {full_right}",
        settled(&right)
    );
}

/// ⛔⛔ **A STEP FROM ONE END TO THE OTHER GLIDES, NEVER CLICKS** — and it is
/// heard at once: the very next block starts moving.
#[test]
fn a_step_from_one_end_to_the_other_glides_without_a_click() {
    let mut rig = Rig::new(Some(Arc::new(Balance::new())));
    let (_, before) = rig.render(past_the_glide());
    let full = settled(&before);

    rig.slide(-1.0);
    let (_, right) = rig.render(past_the_glide());
    assert!(
        right[FRAMES - 1] < full,
        "the slider was not heard in the next block"
    );
    let mut lane = vec![full];
    lane.extend_from_slice(&right);
    let leap = largest_step(&lane);
    assert!(
        leap <= most_per_sample(),
        "⛔⛔ the MIDI side jumped {leap} in one sample — a click (the glide allows {})",
        most_per_sample()
    );
    // ⚠ And it arrives within the glide, plus the block it started in.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let by = (GLIDE_SECONDS * RATE) as usize + FRAMES;
    assert!(
        right[by..].iter().all(|sample| silent(*sample)),
        "the glide had not arrived {by} frames after the step"
    );

    // ⚠ And all the way back the other way.
    rig.slide(1.0);
    let (left, right) = rig.render(past_the_glide());
    assert!(largest_step(&left) <= most_per_sample());
    assert!(largest_step(&right) <= most_per_sample());
}

/// ⛔ **A rebuild in the middle of a glide goes on from where it was** — a
/// fader moved while the slider is still travelling must not jump it.
#[test]
fn a_rebuild_mid_glide_goes_on_from_where_it_was() {
    let mut rig = Rig::new(Some(Arc::new(Balance::new())));
    let (_, before) = rig.render(past_the_glide());
    rig.slide(-1.0);
    let (_, first) = rig.render(FRAMES * 2);
    assert!(
        settled(&first) > 0.0 && settled(&first) < settled(&before),
        "the glide was not part-way after two blocks"
    );
    // ⚠ A rebuild — what every commit does — mid-glide.
    rig.publish();
    let (_, second) = rig.render(past_the_glide());
    let mut lane = first;
    lane.extend_from_slice(&second);
    assert!(
        largest_step(&lane) <= most_per_sample(),
        "⛔ the rebuild jumped the glide by {}",
        largest_step(&lane)
    );
    assert!(silent(settled(&second)));
}

/// ⛔⛔ **A PLAN WITH NO BALANCE — AN EXPORT — PLAYS EVERY SIDE AT FULL.**
///
/// ▶ The owner's expectation: the slider is a listening aid. A bounce, a stem
/// and a freeze build their plans and never attach the slider, so the sides a
/// plan carries change nothing there.
#[test]
fn a_plan_with_no_balance_plays_every_side_at_full() {
    let slider = Arc::new(Balance::new());
    slider.set(-1.0);
    let mut live = Rig::new(Some(Arc::clone(&slider)));
    let mut export = Rig::new(None);
    let (_, live_right) = live.render(past_the_glide());
    let (_, export_right) = export.render(past_the_glide());
    assert!(
        silent(settled(&live_right)),
        "the live plan hears the slider"
    );
    assert!(
        settled(&export_right) > 0.4,
        "⛔⛔ a plan with no slider attached silenced the MIDI side: {}",
        settled(&export_right)
    );
}

/// ⛔⛔ **A TRACK THE SLIDER SILENCES KEYS NOTHING** — the balance is one stage
/// where the strip's signal leaves its devices (the altitude review of M4,
/// item 7).
///
/// ▶ It was a second multiplier on the FADER, and every tap between the
/// devices and the fader had to opt in by hand: the pre-fader send did, the
/// side-chain key did not — so a MIDI track the slider silenced went on
/// ducking the vocal keyed from it, a duck to something nobody could hear. ⚠
/// The Vocal's plugin subtracts its key from its signal, the same input on
/// both: a key heard in full leaves silence on the left, a key the slider took
/// away leaves the vocal whole.
#[test]
fn a_track_the_slider_silences_keys_nothing() {
    let slider = Arc::new(Balance::new());
    let mut rig = Rig::keyed(Some(Arc::clone(&slider)));
    // ⚠ The control: at the centre the key is heard, and ducks the vocal away.
    let (left, right) = rig.render(past_the_glide());
    assert!(settled(&right) > 0.4, "the keys are not heard");
    assert!(
        silent(settled(&left)),
        "the key does not duck the vocal at the centre, so this proves nothing: {}",
        settled(&left)
    );

    rig.slide(-1.0);
    let (left, right) = rig.render(past_the_glide());
    assert!(
        silent(settled(&right)),
        "only the audio: the keys are heard"
    );
    assert!(
        settled(&left) > 0.4,
        "⛔⛔ a MIDI track the slider silenced still ducks the vocal keyed from it: {}",
        settled(&left)
    );
}
