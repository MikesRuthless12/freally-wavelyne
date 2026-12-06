//! ⛔⛔ **THE INSTRUMENTS, ASKED TO DO WHAT THEIR PANELS SAY.**
//!
//! ▶ Every gate here was written against a defect the review found in a
//! shipped instrument, and each one fails on the code it was written against.
//! They are grouped by what a producer would notice:
//!
//! - **A drum that does not sound, or sounds twice.** `Wavelyne Drum Sampler` with Hold at
//!   zero rendered silence; a short Hold cut the attack short; a retrigger left
//!   the previous hit sustaining under the new one, 6 dB up.
//! - **A stop that clicks.** `Wavelyne Drum Machine` and `Wavelyne Drum Sampler` answered an all-off with a
//!   hard reset; a stolen sampler voice was spliced rather than faded.
//! - **A control that does nothing.** `Wavelyne Drums`'s clap ignored velocity;
//!   `Wavelyne FM Percussion`'s Feedback reached three of its eight algorithms; its
//!   oversampler filtered a signal that had already aliased.
//! - **A panic or a tail that should not be there.** `Wavelyne Multisampler` indexed past its
//!   map on a note above 127; `reset` left the synth engines' tails ringing.
//!
//! ⚠ **Every render goes through the same block splitter as the engine**: a
//! script in absolute frames, cut into 480-frame blocks — the host's own period
//! — so a note lands on its own frame whichever block it falls in.

// ⚠ The crate's own dependencies are not this test binary's. Same stanza as
// `the_gate_suite.rs`.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

use std::sync::Arc;

use wavelyne_dsp::device::{Block, Context, NoteMessage, Place, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::level;
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;
use wavelyne_dsp::testing::{magnitude_at, GATE_RATE};

/// ⚠ The host's period at 48 kHz.
const PERIOD: usize = 480;

/// ⛔ **Render `frames`, with `script` in ABSOLUTE frames**, cut into `block`s.
fn play_stereo(
    device: &mut dyn StockDevice,
    script: &[(usize, NoteMessage)],
    frames: usize,
    block: usize,
) -> (Vec<f64>, Vec<f64>) {
    let context = Context {
        sample_rate: GATE_RATE,
        rolling: true,
        ..Context::default()
    };
    let block = block.max(1);
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let mut notes: Vec<TimedNote> = Vec::with_capacity(script.len());
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        notes.clear();
        for (frame, message) in script {
            if *frame >= at && *frame < at + take {
                #[allow(clippy::cast_possible_truncation)]
                notes.push(TimedNote {
                    frame: (*frame - at) as u32,
                    message: *message,
                });
            }
        }
        scratch.fill(0.0);
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &notes,
                context,
            };
            device.process(&mut frame);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (left, right)
}

/// The left channel of [`play_stereo`], at the host's period.
fn play(device: &mut dyn StockDevice, script: &[(usize, NoteMessage)], frames: usize) -> Vec<f64> {
    play_stereo(device, script, frames, PERIOD).0
}

/// A note-on.
const fn on(note: u8, velocity: f32) -> NoteMessage {
    NoteMessage::on(note, velocity)
}

/// ⛔ **A control by its id**, so a panel reordering cannot point a test at the
/// wrong knob.
fn set(device: &mut dyn StockDevice, id: &str, value: f64) {
    let at = device
        .spec()
        .params
        .iter()
        .position(|param| param.id == id)
        .unwrap_or_else(|| panic!("{} has no control {id}", device.spec().type_id));
    device.set_param(at, value);
}

/// Built at the gate rate.
fn built(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).unwrap_or_else(|| panic!("{type_id} is built"))
}

/// ⛔ **A constant**, so the output of a sampler IS its envelope — and any step
/// in it is a step in the envelope, not the waveform's own slope.
fn dc(value: f32, frames: usize) -> Arc<SampleData> {
    let lane = vec![value; frames];
    Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
}

/// A sine in an arena at the gate rate.
fn tone(freq_hz: f64, frames: usize) -> Arc<SampleData> {
    let lane: Vec<f32> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 / GATE_RATE;
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * freq_hz * at).sin() as f32;
            value
        })
        .collect();
    Arc::new(SampleData::from_lanes(lane.clone(), lane, GATE_RATE))
}

/// The loudest sample.
fn peak(signal: &[f64]) -> f64 {
    signal.iter().fold(0.0_f64, |top, x| top.max(x.abs()))
}

/// ⛔ **The largest SECOND difference**, in dBFS — what a click is.
///
/// ▶ A step is a discontinuity in the waveform; a fade is a change in its
/// slope. The first difference cannot tell them apart on a moving signal, the
/// second difference can: a hard cut of a 0.7 constant is a second difference
/// of 0.7, a 5 ms smoothstep fade of it is under 10⁻⁴.
fn worst_click_db(signal: &[f64]) -> f64 {
    let worst = signal
        .windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0.0_f64, f64::max);
    level::to_db(worst.max(1e-12))
}

// ─────────────────────────────────────────────────────────────────────────────
// Hammer — CRD8 and CRD18
// ─────────────────────────────────────────────────────────────────────────────

/// An `Wavelyne Drum Sampler` over a constant, with its envelope set.
fn drum_sampler(attack_ms: f64, hold_ms: f64, decay_ms: f64) -> Box<dyn StockDevice> {
    let mut device = built("drum_sampler");
    device.load_sample(0, Some(dc(0.7, 4 * 48_000)));
    set(device.as_mut(), "attack", attack_ms);
    set(device.as_mut(), "hold", hold_ms);
    set(device.as_mut(), "decay", decay_ms);
    device
}

#[test]
fn a_drum_sampler_with_no_hold_still_sounds() {
    // ⛔⛔ **CRD8.** Hold at zero released the voice in the frame that struck
    // it, BEFORE it rendered — so the release ran from an envelope that had not
    // opened, and the drum was silent. ⚠ Zero is the bottom of the control and
    // exactly what a tight one-shot is set to.
    let mut device = drum_sampler(0.0, 0.0, 100.0);
    let out = play(device.as_mut(), &[(0, on(60, 1.0))], 9_600);
    let loudest = peak(&out[32..]);
    assert!(
        loudest > 0.5,
        "a hit with Hold at zero peaked at {loudest:.4} — it did not sound"
    );
    assert!(
        out[9_000].abs() < 0.01,
        "and it did not decay either: {:.4} after 190 ms",
        out[9_000]
    );
}

#[test]
fn a_short_hold_does_not_cut_the_attack_short() {
    // ⛔ **CRD8's other half.** The hold counted from the strike, so a 5 ms
    // hold on a 10 ms attack released the drum at under half its level. ⚠ A
    // hold is the plateau AFTER the attack — it starts when the envelope does.
    let mut device = drum_sampler(10.0, 5.0, 200.0);
    let out = play(device.as_mut(), &[(0, on(60, 1.0))], 9_600);
    let loudest = peak(&out);
    assert!(
        loudest > 0.68,
        "a 10 ms attack with a 5 ms hold peaked at {loudest:.4} of 0.7 — the hold cut it"
    );
}

#[test]
fn a_retriggered_drum_sampler_does_not_stack_its_hits() {
    // ⛔⛔ **CRD18.** `Wavelyne Drum Sampler` is one pad, one voice — and the second hit took
    // the pool's second voice while the first went on sustaining under it, its
    // release never scheduled because the hold counter had been handed to the
    // new note. Two hits of a constant summed to twice it: +6 dB for as long as
    // the sample lasted.
    for second in [60_u8, 62] {
        let mut device = drum_sampler(0.0, 1_000.0, 1_000.0);
        let out = play(
            device.as_mut(),
            &[(0, on(60, 1.0)), (4_800, on(second, 1.0))],
            14_400,
        );
        #[allow(clippy::cast_precision_loss)]
        let settled = out[9_600..14_400].iter().map(|x| x.abs()).sum::<f64>() / 4_800.0;
        let db = level::to_db(settled / 0.7);
        assert!(
            db.abs() < 0.1,
            "a retrigger on {second} left the pad at {db:+.2} dB of one hit — the first \
             hit is still sounding under it"
        );
    }
}

#[test]
fn a_retriggered_drum_sampler_fades_its_running_tail_without_a_click() {
    // ⛔⛔ **§ 2'S REALISM GATE, MEASURED AGAINST THE TAIL IT NAMES** — *"retrigger
    // click at or below −72 dBFS peak against the running tail."*
    //
    // ▶ **The old gate never saw the tail.** It measured the SUM from eight
    // frames after the retrigger, where two sustaining hits made a flat line —
    // the +6 dB stack above, measured as "no click". What is measured here is
    // the running tail itself: the render with both hits, minus the render of
    // the second hit alone, is exactly what the first hit did when the second
    // arrived.
    let script = [(0, on(60, 1.0)), (4_800, on(60, 1.0))];
    let mut both = drum_sampler(0.0, 1_000.0, 1_000.0);
    let mut alone = drum_sampler(0.0, 1_000.0, 1_000.0);
    let with = play(both.as_mut(), &script, 9_600);
    let without = play(alone.as_mut(), &script[1..], 9_600);
    let tail: Vec<f64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();

    assert!(
        tail[4_799] > 0.6,
        "the first hit was not sounding when the second arrived: {:.4}",
        tail[4_799]
    );
    assert!(
        tail[4_800 + PERIOD].abs() < 1e-6,
        "10 ms after the retrigger the first hit is still there at {:.4}",
        tail[4_800 + PERIOD]
    );
    let click = worst_click_db(&tail[4_790..6_000]);
    assert!(
        click < -72.0,
        "the running tail stepped by {click:.1} dBFS at the retrigger"
    );
}

#[test]
fn an_all_off_releases_a_drum_sampler_rather_than_cutting_it() {
    // ⛔ **An all-off is a transport stop, and a stop is not a panic.** `Wavelyne Drum Machine`
    // and `Wavelyne Drum Sampler` answered it with `reset` — every voice dead in one sample,
    // which is a click at full level on every stop and every locate. `Pool` has
    // `all_off` for exactly this; everything else here already used it.
    let mut hammer = drum_sampler(0.0, 1_000.0, 200.0);
    let out = play(
        hammer.as_mut(),
        &[(0, on(60, 1.0)), (4_800, NoteMessage::AllOff)],
        28_800,
    );
    assert!(
        out[4_799] > 0.6,
        "the hit was not sounding: {:.4}",
        out[4_799]
    );
    assert!(
        out[4_801] > out[4_799] * 0.9,
        "Hammer cut from {:.4} to {:.4} on an all-off",
        out[4_799],
        out[4_801]
    );
    assert!(
        out[28_000].abs() < 0.01,
        "and the release never finished: {:.4}",
        out[28_000]
    );

    let mut bench = built("drum_machine");
    bench.load_sample(0, Some(dc(0.7, 4 * 48_000)));
    let out = play(
        bench.as_mut(),
        &[(0, on(36, 1.0)), (4_800, NoteMessage::AllOff)],
        9_600,
    );
    assert!(
        out[4_799] > 0.6,
        "the pad was not sounding: {:.4}",
        out[4_799]
    );
    assert!(
        out[4_801] > out[4_799] * 0.9,
        "Bench cut from {:.4} to {:.4} on an all-off",
        out[4_799],
        out[4_801]
    );
    assert!(
        out[9_000].abs() < 0.01,
        "and the pad's release never finished: {:.4}",
        out[9_000]
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The sampler pool — CRD12 and the loop seam
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_stolen_voice_fades_out_under_the_new_note() {
    // ⛔⛔ **CRD12.** With every voice busy, the new note took the victim's
    // voice and re-initialised it in place: the old sound stopped in one
    // sample. The tail is measured the same way as `Wavelyne Drum Sampler`'s, as the render
    // with both notes minus the new note alone.
    let sampler = || {
        let mut device = built("sampler");
        device.load_sample(0, Some(dc(0.7, 4 * 48_000)));
        set(device.as_mut(), "voices", 1.0);
        set(device.as_mut(), "attack", 0.0);
        device
    };
    let script = [(0, on(60, 1.0)), (4_800, on(67, 1.0))];
    let with = play(sampler().as_mut(), &script, 9_600);
    let without = play(sampler().as_mut(), &script[1..], 9_600);
    let tail: Vec<f64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();

    assert!(
        tail[4_800] > 0.6,
        "the stolen voice was cut, not faded: it went from {:.4} to {:.4} in one sample",
        tail[4_799],
        tail[4_800]
    );
    assert!(
        tail[4_800 + PERIOD].abs() < 1e-6,
        "10 ms after the steal the old note is still there at {:.4}",
        tail[4_800 + PERIOD]
    );
    let click = worst_click_db(&tail[4_790..6_000]);
    assert!(click < -72.0, "the steal stepped by {click:.1} dBFS");
}

#[test]
fn the_quiet_voice_is_stolen_and_the_held_one_is_kept() {
    // ⛔⛔ **CRD12's wrong victim.** The pool scored a voice by its VELOCITY,
    // so a note struck hard and long since released — a whisper in its tail —
    // outranked a note held at half velocity, and a new note cut the held one.
    // ⚠ What a producer hears is the chord they are still holding losing a
    // note. The three notes are an octave apart so each can be heard alone.
    let mut device = built("sampler");
    device.load_sample(0, Some(tone(440.0, 6 * 48_000)));
    set(device.as_mut(), "voices", 2.0);
    set(device.as_mut(), "attack", 0.0);
    set(device.as_mut(), "release", 1_000.0);
    let out = play(
        device.as_mut(),
        &[
            // Hard, then let go: 1.5 s later it is 7 % of its level.
            (0, on(60, 1.0)),
            (4_800, NoteMessage::off(60)),
            // Held, at half velocity — 880 Hz.
            (9_600, on(72, 0.5)),
            // Needs a voice.
            (76_800, on(48, 1.0)),
        ],
        96_000,
    );
    let held = magnitude_at(&out[80_000..96_000], 880.0, GATE_RATE);
    assert!(
        held > 0.3,
        "the held note was stolen: 880 Hz is at {held:.4} after the third note"
    );
}

#[test]
fn a_loop_to_the_end_of_its_sample_does_not_dip() {
    // ⛔ **The loop seam, CRD20's "sampler loop dip".** The read head's kernel
    // reaches sixteen frames either side of where it reads, and it read those
    // frames from the ARENA — so a loop that ran to the end of its sample read
    // silence past the end and dipped toward half level every lap, and after
    // the wrap it read silence before the start. A loop is a circle; its taps
    // wrap with it.
    for (mode, name) in [(1.0, "forward"), (2.0, "ping-pong")] {
        let mut device = built("sampler");
        device.load_sample(0, Some(dc(0.5, 2_400)));
        set(device.as_mut(), "loop_mode", mode);
        set(device.as_mut(), "attack", 0.0);
        let out = play(device.as_mut(), &[(0, on(60, 1.0))], 12_000);
        // ⚠ From frame 64: the first sixteen frames of a one-shot's own start
        // genuinely have nothing before them.
        let low = out[64..].iter().copied().fold(f64::INFINITY, f64::min);
        let high = out[64..].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            low > 0.495 && high < 0.505,
            "a {name} loop over a constant 0.5 ranged {low:.4} to {high:.4}"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The modelled percussion — CRD18 and the Wavelyne FM Percussion oversampler
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_clap_answers_how_hard_it_was_struck() {
    // ⛔ **CRD18.** Every clap burst struck its noise at a fixed 0.9 — and the
    // first burst lands on the strike itself, overwriting the velocity the
    // strike had just set. A clap played softly was exactly as loud as one
    // played hard.
    let clap = |velocity: f32| -> f64 {
        let mut device = built("drums");
        set(device.as_mut(), "model", 3.0);
        peak(&play(device.as_mut(), &[(0, on(60, velocity))], 9_600))
    };
    let hard = clap(1.0);
    let soft = clap(0.25);
    assert!(hard > 1e-3, "a clap made no sound: {hard}");
    let ratio = soft / hard;
    assert!(
        (ratio - 0.25).abs() < 0.03,
        "a clap at velocity 0.25 was {ratio:.3} of one at 1.0"
    );
}

/// An `Wavelyne FM Percussion` with every operator a plain sine at `ratios`, summed.
fn additive_fm_percussion(ratios: [f64; 4]) -> Box<dyn StockDevice> {
    let mut device = built("fm_percussion");
    set(device.as_mut(), "algorithm", 3.0);
    for (id, ratio) in ["ratio_a", "ratio_b", "ratio_c", "ratio_d"]
        .iter()
        .zip(ratios)
    {
        set(device.as_mut(), id, ratio);
    }
    for id in ["level_a", "level_b", "level_c", "level_d"] {
        set(device.as_mut(), id, 0.0);
    }
    set(device.as_mut(), "feedback", 0.0);
    set(device.as_mut(), "bend", 0.0);
    set(device.as_mut(), "attack", 0.1);
    set(device.as_mut(), "decay", 8_000.0);
    set(device.as_mut(), "noise", -90.0);
    device
}

#[test]
fn sidebands_feedback_moves_every_algorithm() {
    // ⛔⛔ **CRD18: Feedback was inert on five of the eight algorithms.** It
    // was wired to operator D, and only fed back when D had no modulator — so
    // in the default algorithm, where C drives D, the knob turned and changed
    // nothing. ⚠ And the boundedness gate that sat beside it ran at the
    // default algorithm, so it was proving that a switched-off loop is stable.
    let mut inert = Vec::new();
    for algorithm in 0..8 {
        let render = |feedback: f64| -> Vec<f64> {
            let mut device = built("fm_percussion");
            set(device.as_mut(), "algorithm", f64::from(algorithm));
            set(device.as_mut(), "feedback", feedback);
            set(device.as_mut(), "decay", 8_000.0);
            play(device.as_mut(), &[(0, on(60, 1.0))], 48_000)
        };
        let off = render(0.0);
        let full = render(95.0);
        let moved = off
            .iter()
            .zip(&full)
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        if moved < 1e-3 * peak(&off).max(1e-9) {
            inert.push(algorithm + 1);
        }
        let loudest = peak(&full);
        assert!(
            loudest.is_finite() && loudest < 4.0,
            "algorithm {} at full feedback reached {loudest}",
            algorithm + 1
        );
    }
    assert!(
        inert.is_empty(),
        "Feedback changed nothing on algorithms {inert:?}"
    );
}

/// ⛔ **The magnitude at `freq_hz` through a Blackman-Harris window.**
///
/// ⚠ `testing::magnitude_at` is rectangular and leaks a strong tone at about
/// −51 dB, which is above where an alias floor has to be looked for; this
/// window's sidelobes are at −92.
fn windowed_magnitude(signal: &[f64], freq_hz: f64) -> f64 {
    let n = signal.len();
    #[allow(clippy::cast_precision_loss)]
    let length = n as f64;
    let tau = core::f64::consts::TAU;
    let omega = tau * freq_hz / GATE_RATE;
    let (mut real, mut imag, mut gain) = (0.0, 0.0, 0.0);
    for (index, sample) in signal.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let at = index as f64;
        let x = tau * at / (length - 1.0);
        let window =
            0.358_75 - 0.488_29 * x.cos() + 0.141_28 * (2.0 * x).cos() - 0.011_68 * (3.0 * x).cos();
        real += sample * window * (omega * at).cos();
        imag -= sample * window * (omega * at).sin();
        gain += window;
    }
    2.0 * real.hypot(imag) / gain
}

#[test]
fn fm_percussion_does_not_fold_its_sidebands_back_into_the_band() {
    // ⛔⛔ **The oversampler did nothing useful** (SD11, EXTENSIONS). The FM was
    // synthesised at the SESSION rate and the finished block was then sent up
    // and straight back down — so every sideband above Nyquist had already
    // folded before the filters saw it, and all they added was 48 samples of
    // delay. § 2 holds the sidebands 72 dB below the carrier.
    //
    // ▶ Operator A at 16× note 96 is 33.5 kHz — above 24 kHz, so synthesised
    // at 48 kHz it folds to 14.5 kHz at full level. The other three are the
    // fundamental, so there is a carrier to measure against.
    let note = 96_u8;
    let fundamental = 440.0 * ((f64::from(note) - 69.0) / 12.0).exp2();
    let folded = GATE_RATE - 16.0 * fundamental;
    let mut device = additive_fm_percussion([16.0, 1.0, 1.0, 1.0]);
    let out = play(device.as_mut(), &[(0, on(note, 1.0))], 24_000);
    let settled = &out[4_800..4_800 + 16_384];
    let carrier = windowed_magnitude(settled, fundamental);
    let alias = windowed_magnitude(settled, folded);
    assert!(carrier > 0.1, "the carrier did not sound: {carrier:.4}");
    let db = level::to_db(alias / carrier);
    assert!(
        db < -72.0,
        "33.5 kHz folded to {folded:.0} Hz at {db:.1} dB against the carrier"
    );
}

#[test]
fn fm_percussion_is_exactly_as_late_as_it_declares() {
    // ⛔ **A device's declared latency must equal its real one**, and for an
    // instrument nothing measured it: `measure_latency` fires an impulse into
    // the INPUT, which an instrument ignores. ⚠ Measured here as the lag of a
    // plain sine against the same sine started at the strike.
    let mut device = additive_fm_percussion([1.0; 4]);
    let declared = device.latency_samples();
    let note = 60_u8;
    let freq = 440.0 * ((f64::from(note) - 69.0) / 12.0).exp2();
    let out = play(device.as_mut(), &[(0, on(note, 1.0))], 16_000);
    let window = &out[4_800..14_400];
    let omega = core::f64::consts::TAU * freq / GATE_RATE;
    let (best, _) = (0..=96_usize)
        .map(|lag| {
            let score: f64 = window
                .iter()
                .enumerate()
                .map(|(index, sample)| {
                    #[allow(clippy::cast_precision_loss)]
                    let at = (index + 4_800) as f64 - lag as f64;
                    sample * (omega * at).sin()
                })
                .sum();
            (lag, score)
        })
        .fold((0, f64::NEG_INFINITY), |best, next| {
            if next.1 > best.1 {
                next
            } else {
                best
            }
        });
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let apart = (best as i64 - i64::from(declared)).abs();
    assert!(
        apart <= 1,
        "Wavelyne FM Percussion declares {declared} samples and sounds {best} late"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Multisampler, and the synth engines' reset
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn multisampler_survives_a_note_past_127() {
    // ⛔ **A `u8` note reaches 255**, and `Wavelyne Multisampler` indexed its 128×128 map with
    // it — out of bounds, on the audio thread. A transposing note device, a
    // corrupt file or a MIDI 2.0 source is all it takes.
    let mut device = built("multisampler");
    let clip = dc(0.5, 48_000);
    for slot in 0..device.spec().samples.len() {
        device.load_sample(slot, Some(Arc::clone(&clip)));
    }
    let out = play(
        device.as_mut(),
        &[(0, on(200, 1.0)), (100, NoteMessage::off(200))],
        4_800,
    );
    assert!(out.iter().all(|x| x.is_finite()));
}

#[test]
fn a_reset_synth_is_silent_at_once() {
    // ⛔ **`reset` is "empty every buffer"**, and the three instruments over
    // the imported engine answered it with `all_notes_off` — a release, into a
    // reverb and a delay that were never emptied. What came out after a reset
    // was the tail of whatever was playing before it.
    for type_id in ["modelled_synth", "section_player", "instrument_rack"] {
        let mut device = built(type_id);
        if type_id == "modelled_synth" {
            set(device.as_mut(), "macro_reverb", 100.0);
            set(device.as_mut(), "macro_delay", 100.0);
        }
        let sounding = play(device.as_mut(), &[(0, on(60, 1.0))], 9_600);
        assert!(peak(&sounding) > 1e-4, "{type_id} made no sound to reset");
        device.reset();
        let after = play(device.as_mut(), &[], 4_800);
        assert!(
            peak(&after) < 1e-12,
            "{type_id} still sounded at {:.3e} after a reset",
            peak(&after)
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-398C — a note's own pan and fine pitch, heard by the samplers
// ─────────────────────────────────────────────────────────────────────────────

/// A note struck at its own place: pan `-1.0 ..= 1.0`, fine pitch in
/// semitones.
const fn placed(note: u8, velocity: f32, pan: f32, fine: f32) -> NoteMessage {
    NoteMessage::On {
        note,
        velocity,
        place: Place { pan, fine },
    }
}

/// The worst gap between two renders.
fn worst_gap(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0_f64, f64::max)
}

/// An `Wavelyne Sampler` over a 440 Hz tone, opening at once.
fn sampler_tone() -> Box<dyn StockDevice> {
    let mut device = built("sampler");
    device.load_sample(0, Some(tone(440.0, 4 * 48_000)));
    set(device.as_mut(), "attack", 0.0);
    device
}

/// An `Wavelyne Drum Sampler` over a 440 Hz tone, held a second.
fn drum_sampler_tone() -> Box<dyn StockDevice> {
    let mut device = built("drum_sampler");
    device.load_sample(0, Some(tone(440.0, 4 * 48_000)));
    set(device.as_mut(), "attack", 0.0);
    set(device.as_mut(), "hold", 1_000.0);
    set(device.as_mut(), "decay", 1_000.0);
    device
}

#[test]
fn a_samplers_note_a_semitone_sharp_is_the_key_above() {
    // ⛔⛔ **TASK-398C: a step's fine pitch, heard.** `Wavelyne Sampler` and `Wavelyne Drum Sampler`
    // tune by the key, so +100 cents on 60 is 61 — the one ratio, read once.
    for (type_id, build) in [
        ("sampler", sampler_tone as fn() -> Box<dyn StockDevice>),
        ("drum_sampler", drum_sampler_tone),
    ] {
        let above = play(build().as_mut(), &[(0, on(61, 1.0))], 4_800);
        let fined = play(build().as_mut(), &[(0, placed(60, 1.0, 0.0, 1.0))], 4_800);
        let plain = play(build().as_mut(), &[(0, on(60, 1.0))], 4_800);
        assert!(peak(&above) > 0.1, "{type_id} was silent");
        let gap = worst_gap(&above, &fined);
        assert!(
            gap < 1e-6,
            "⛔ {type_id}: 60 a semitone sharp is not 61 (out by {gap:.3e})"
        );
        // ⚠ The negative control: the note in tune is not the key above.
        assert!(
            worst_gap(&above, &plain) > 0.1,
            "{type_id}: 60 and 61 sounded alike, so this proves nothing"
        );
    }
}

#[test]
fn a_samplers_note_panned_hard_left_is_silent_on_the_right() {
    // ⛔⛔ **TASK-398C: a step's pan, heard** — a balance inside the field the
    // instrument already sets, so hard left takes the right away and leaves
    // the left as it was.
    let multisampler = || {
        let mut device = built("multisampler");
        let clip = dc(0.5, 48_000);
        for slot in 0..device.spec().samples.len() {
            device.load_sample(slot, Some(Arc::clone(&clip)));
        }
        set(device.as_mut(), "attack", 0.0);
        device
    };
    for (type_id, build) in [
        ("sampler", sampler_tone as fn() -> Box<dyn StockDevice>),
        ("multisampler", multisampler),
    ] {
        let (centre_left, centre_right) =
            play_stereo(build().as_mut(), &[(0, on(60, 1.0))], 4_800, PERIOD);
        let (left, right) = play_stereo(
            build().as_mut(),
            &[(0, placed(60, 1.0, -1.0, 0.0))],
            4_800,
            PERIOD,
        );
        assert!(
            peak(&centre_right) > 0.1,
            "{type_id} was silent on the right"
        );
        assert!(
            peak(&right) < 1e-9,
            "⛔ {type_id}: a note panned hard left sounds on the right at {:.4}",
            peak(&right)
        );
        assert!(
            worst_gap(&left, &centre_left) < 1e-12,
            "⛔ {type_id}: hard left moved the left side too"
        );
    }
}

#[test]
fn a_drum_sampler_hit_panned_hard_left_is_silent_on_the_right() {
    // ⛔⛔ **TASK-398C: `Wavelyne Drum Sampler` drives one sound in mono and pans after**, so
    // a hit's pan is the device's own pan, moved by the hit — gliding over the
    // steal fade, so a retrigger panned elsewhere moves the fading tail with no
    // step. ⚠ After the glide, hard left is silent on the right.
    let (centre_left, centre_right) = play_stereo(
        drum_sampler_tone().as_mut(),
        &[(0, on(60, 1.0))],
        4_800,
        PERIOD,
    );
    let (left, right) = play_stereo(
        drum_sampler_tone().as_mut(),
        &[(0, placed(60, 1.0, -1.0, 0.0))],
        4_800,
        PERIOD,
    );
    assert!(
        peak(&centre_right[480..]) > 0.1,
        "hammer was silent on the right"
    );
    assert!(
        peak(&right[480..]) < 1e-9,
        "⛔ a hammer hit panned hard left sounds on the right at {:.4}",
        peak(&right[480..])
    );
    assert!(
        worst_gap(&left[480..], &centre_left[480..]) < 1e-9,
        "⛔ hard left moved the left side too"
    );
    // ⚠ A retrigger panned across clicks no more than one that is not: the
    // fading tail glides with the pan rather than jumping sides (a jump would
    // step the right side by the tail's whole level).
    let retrigger = |second: NoteMessage| {
        let script = [(0, on(60, 1.0)), (2_400, second)];
        play_stereo(drum_sampler_tone().as_mut(), &script, 4_800, PERIOD).1
    };
    let moved = worst_click_db(&retrigger(placed(60, 1.0, -1.0, 0.0))[2_300..2_900]);
    let still = worst_click_db(&retrigger(on(60, 1.0))[2_300..2_900]);
    assert!(
        moved <= still + 1.0,
        "⛔ panning a retrigger stepped by {moved:.1} dBFS against {still:.1} unpanned"
    );
}
