//! `Wavelyne Tape Echo`'s own behaviour (TASK-642): the machine it always was, then the modes,
//! the rhythm, the styles and the style editor — each feature proved the way the task's Verify
//! asks (a planted impulse's place to a hundredth of a sample, a measured level, a counted
//! crossing).

use super::*;
use crate::device::{Context, TimedNote};
use crate::devices::echo::test_util::device;
use crate::registry;
use crate::testing::{render, GATE_RATE};

/// The Pristine style: a clean memory, so a time is a time.
const PRISTINE: f64 = 16.0;

/// A Tape Echo at its defaults with the movement and the noise out, free at `ms`, fully wet.
fn quiet(ms: f64) -> Box<dyn StockDevice> {
    let mut spool = device("tape_echo");
    spool.set_param(SYNC, 0.0);
    spool.set_param(TIME, ms);
    spool.set_param(MIX, 100.0);
    spool.set_param(WOW, 0.0);
    spool.set_param(FLUTTER, 0.0);
    spool.set_param(NOISE, -96.0);
    spool.settle();
    spool
}

/// [`quiet`] on the Pristine style, with `edits` on top.
fn clean(ms: f64, edits: &[(usize, f64)]) -> Box<dyn StockDevice> {
    let mut spool = quiet(ms);
    spool.set_param(STYLE, PRISTINE);
    for (index, value) in edits {
        spool.set_param(*index, *value);
    }
    spool.settle();
    spool
}

/// ⛔ **A stereo pair through `device` at `tempo`, in blocks of `block`**, with `notes` placed
/// in the block that holds each one's frame.
fn run(
    device: &mut dyn StockDevice,
    left: &[f64],
    right: &[f64],
    tempo: f64,
    block: usize,
    notes: &[(usize, NoteMessage)],
) -> (Vec<f64>, Vec<f64>) {
    let frames = left.len().min(right.len());
    let context = Context {
        sample_rate: GATE_RATE,
        tempo_bpm: tempo,
        rolling: true,
        ..Context::default()
    };
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut out = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        scratch[..take].copy_from_slice(&left[at..at + take]);
        scratch[block..block + take].copy_from_slice(&right[at..at + take]);
        let timed: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| *frame >= at && *frame < at + take)
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("in the block"),
                message: *message,
            })
            .collect();
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &timed,
                context,
            };
            device.process(&mut frame);
        }
        out.0.extend_from_slice(&scratch[..take]);
        out.1.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    out
}

/// ⛔ **A drum phrase at −1 dBFS**: a kick, a snare and hats on a two-step at 120 BPM — loud,
/// struck, the kind of source a four-head echo stacks up.
fn a_drum_phrase(frames: usize) -> Vec<f64> {
    let mut noise = crate::rng::stream(5, "test/tape-echo/drums");
    let mut out: Vec<f64> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = (n % 24_000) as f64 / GATE_RATE;
            let kick = (-t / 0.12).exp() * (core::f64::consts::TAU * 55.0 * t).sin();
            let snare_at = (t - 0.25).max(0.0);
            let snare = if t >= 0.25 {
                (-snare_at / 0.08).exp() * noise.bipolar()
            } else {
                0.0
            };
            #[allow(clippy::cast_precision_loss)]
            let hat_at = (n % 6_000) as f64 / GATE_RATE;
            kick + 0.7 * snare + 0.25 * (-hat_at / 0.02).exp() * noise.bipolar()
        })
        .collect();
    let peak = out.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    for sample in &mut out {
        *sample *= 0.89 / peak;
    }
    out
}

#[test]
fn no_setting_lets_the_echoes_past_full_scale() {
    // ⛔⛔ **SAFETY** (the M13 libraries' fault, 2026-11-15): four heads sum into the loop at
    // 1 + 0.6 + 0.6 + 0.6 = 2.8 times the Feedback, so the loop runs away from 36 % — what a
    // real multi-head echo does, and kept — but it ran away to its bound and four heads read it
    // back: a drum phrase through a preset of the library (four heads, 45 %, diffused in the loop)
    // came out at +6.6 dBFS. ⛔ **The ceiling**: the echoes never pass full scale. A drum phrase at
    // −1 dBFS, fully wet, through every style, one head and four, at 45 % and at the top of
    // Feedback, in the single, dual and rhythm modes, never comes out over 0 dBFS.
    let input = a_drum_phrase(72_000);
    let mut cases = Vec::new();
    for style in 0..45 {
        for heads in [0.0, 3.0] {
            for feedback in [45.0, 110.0] {
                for mode in [0.0, 1.0, 3.0] {
                    cases.push((f64::from(style), heads, feedback, mode));
                }
            }
        }
    }
    let over: Vec<String> =
        crate::testing::in_parallel(&cases, |(style, heads, feedback, mode)| {
            let mut echo = device("tape_echo");
            for (index, value) in [
                (STYLE, *style),
                (HEADS, *heads),
                (FEEDBACK, *feedback),
                (MODE, *mode),
                (TIME, 85.0),
                (PRIME, 1.0),
                (DIFFUSION, 70.0),
                (DIFFUSION_PLACE, 1.0),
                (MIX, 100.0),
            ] {
                echo.set_param(index, value);
            }
            echo.settle();
            let (left, right) = run(echo.as_mut(), &input, &input, 120.0, 480, &[]);
            let peak = left
                .iter()
                .chain(&right)
                .fold(0.0_f64, |top, x| top.max(x.abs()));
            (peak > 1.0).then(|| {
                format!(
                    "style {style}, heads {heads}, feedback {feedback}, mode {mode}: {:+.1} dBFS",
                    crate::level::to_db(peak)
                )
            })
        });
    assert!(
        over.is_empty(),
        "the echoes passed full scale:\n{}",
        over.join("\n")
    );
}

/// ⚠ **A quarter-scale impulse's height**: under the echoes' ceiling (Wavelyne Tape's rounded
/// top from −3 dBFS), where it is the identity — for the tests that read an echo's level exactly.
const UNDER_THE_CEILING: f64 = 0.25;

/// An impulse at frame `at`, `frames` long, `UNDER_THE_CEILING` high.
fn quiet_impulse(frames: usize, at: usize) -> Vec<f64> {
    let mut signal = impulse(frames, at);
    signal[at] = UNDER_THE_CEILING;
    signal
}

/// An impulse at frame `at`, `frames` long.
fn impulse(frames: usize, at: usize) -> Vec<f64> {
    let mut signal = vec![0.0; frames];
    signal[at] = 1.0;
    signal
}

/// ⛔ **Where an echo of an impulse sits**: the first moment of `signal` within `reach` of
/// `around`. ⚠ A fractional read's weights sum to one and its first moment is the delay asked
/// for exactly (a Lagrange read reproduces a straight line), so this is the echo's time to a
/// fraction of a sample, not to the nearest one.
fn moment(signal: &[f64], around: f64, reach: usize) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let centre = around.round() as usize;
    let (mut weighted, mut sum) = (0.0, 0.0);
    for (n, value) in signal
        .iter()
        .enumerate()
        .take(centre + reach + 1)
        .skip(centre - reach)
    {
        #[allow(clippy::cast_precision_loss)]
        let n = n as f64;
        weighted += n * value;
        sum += value;
    }
    weighted / sum
}

/// The loudest absolute value in `signal[from..to]`.
fn peak(signal: &[f64], from: usize, to: usize) -> f64 {
    signal[from..to.min(signal.len())]
        .iter()
        .fold(0.0_f64, |most, s| most.max(s.abs()))
}

/// The RMS of `signal[from..to]`.
fn rms(signal: &[f64], from: usize, to: usize) -> f64 {
    let window = &signal[from..to.min(signal.len())];
    #[allow(clippy::cast_precision_loss)]
    let count = window.len().max(1) as f64;
    (window.iter().map(|s| s * s).sum::<f64>() / count).sqrt()
}

/// A tone of `hz` at `amplitude`, `frames` long.
fn tone(hz: f64, amplitude: f64, frames: usize) -> Vec<f64> {
    crate::testing::sine(hz, amplitude, frames, GATE_RATE)
}

/// Seeded noise at `amplitude`.
fn noise(frames: usize, amplitude: f64, seed: u64) -> Vec<f64> {
    let mut stream = crate::rng::stream(seed, "test/spool/noise");
    (0..frames).map(|_| amplitude * stream.bipolar()).collect()
}

/// ⛔ **The frequency of `signal[from..to]`**: its upward zero crossings placed between samples,
/// the cycles between the first and the last over the time between them.
fn frequency(signal: &[f64], from: usize, to: usize) -> f64 {
    let mut first = None;
    let mut last = 0.0;
    let mut cycles = 0_u32;
    for n in from..to - 1 {
        let (a, b) = (signal[n], signal[n + 1]);
        if a < 0.0 && b >= 0.0 {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 + a / (a - b);
            if first.is_none() {
                first = Some(at);
            } else {
                cycles += 1;
            }
            last = at;
        }
    }
    let Some(first) = first else {
        return 0.0;
    };
    f64::from(cycles) / ((last - first) / GATE_RATE).max(1e-12)
}

/// The samples a beat holds at `tempo`.
fn beat(tempo: f64) -> f64 {
    60.0 / tempo * GATE_RATE
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// The controls
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn every_index_names_the_control_the_registry_has_there() {
    let spec = registry::find("tape_echo").expect("in the roster");
    assert_eq!(spec.params.len(), COUNT);
    let named = [
        (TIME, "time"),
        (SYNC, "sync"),
        (FEEDBACK, "feedback"),
        (MEDIUM, "medium"),
        (STAGES, "stages"),
        (HEADS, "heads"),
        (WOW, "wow"),
        (FLUTTER, "flutter"),
        (AGE, "age"),
        (SATURATION, "saturation"),
        (NOISE, "noise"),
        (MIX, "mix"),
        (STYLE, "style"),
        (MODE, "mode"),
        (TIME2, "time2"),
        (SYNC2, "sync2"),
        (RATIO, "ratio"),
        (BALANCE, "balance"),
        (CROSS_FEEDBACK, "cross_feedback"),
        (FEEDBACK_BALANCE, "feedback_balance"),
        (ROUTING, "routing"),
        (LINK, "link"),
        (WIDTH, "width"),
        (ECHO_OFFSET, "echo_offset"),
        (GROOVE, "groove"),
        (FEEL, "feel"),
        (ACCENT, "accent"),
        (ACCENT2, "accent2"),
        (REPEATS, "repeats"),
        (GRID, "grid"),
        (PATTERN_LENGTH, "pattern_length"),
        (TAP_SHAPE, "tap_shape"),
        (SHAPE_AMOUNT, "shape_amount"),
        (TAP_PAN, "tap_pan"),
        (LOW_CUT, "low_cut"),
        (HIGH_CUT, "high_cut"),
        (CUT_PLACE, "cut_place"),
        (LOW_SHELF, "low_shelf"),
        (LOW_DECAY, "low_decay"),
        (MID_GAIN, "mid_gain"),
        (MID_FREQUENCY, "mid_frequency"),
        (MID_DECAY, "mid_decay"),
        (HIGH_SHELF, "high_shelf"),
        (HIGH_DECAY, "high_decay"),
        (DIFFUSION, "diffusion"),
        (DIFFUSION_SIZE, "diffusion_size"),
        (DIFFUSION_PLACE, "diffusion_place"),
        (WOBBLE, "wobble"),
        (WOBBLE_RATE, "wobble_rate"),
        (WOBBLE_SHAPE, "wobble_shape"),
        (WOBBLE_TARGET, "wobble_target"),
        (WOBBLE_SYNC, "wobble_sync"),
        (WOBBLE_BALANCE, "wobble_balance"),
        (SATURATION_TYPE, "saturation_type"),
        (OUTPUT_SATURATION, "output_saturation"),
        (INPUT, "input"),
        (OUTPUT, "output"),
        (PRIME, "prime"),
        (TIME_CHANGE, "time_change"),
        (MULTIPLIER, "multiplier"),
        (ADJUST, "adjust"),
        (FREEZE, "freeze"),
        (AUTO_GAIN, "auto_gain"),
        (POLARITY, "polarity"),
        (PAN1, "pan1"),
        (PAN2, "pan2"),
        (DUCK, "duck"),
        (DUCK_RELEASE, "duck_release"),
        (MIDI_CONTROL, "midi_control"),
    ];
    assert_eq!(named.len(), COUNT, "every control named once");
    for (index, id) in named {
        assert_eq!(spec.params[index].id, id, "control {index}");
    }
    // ⛔ The Style selector offers exactly the styles the device can play: its own machine, the
    // primary reference's thirty-one and the other references' thirteen, every name ours.
    assert_eq!(spec.params[STYLE].choices.len(), styles::STYLES.len());
    assert_eq!(styles::STYLES.len(), 1 + 31 + 13);
    assert_eq!(spec.params[STYLE].choices[PRISTINE as usize], "Pristine");
    // ⚠ Every two-state control is Off, On.
    for index in [LINK, PRIME, FREEZE, AUTO_GAIN, MIDI_CONTROL] {
        assert_eq!(
            spec.params[index].choices,
            ["Off", "On"],
            "{}",
            spec.params[index].id
        );
    }
    // ⚠ The choices the device reads by number are the lists it was written against.
    assert_eq!(spec.params[GRID].choices.len(), GRID_BEATS.len());
    assert_eq!(
        spec.params[WOBBLE_SHAPE].choices.len(),
        6,
        "the wobble's six shapes"
    );
    assert_eq!(
        spec.params[SATURATION_TYPE].choices.len(),
        SAT_KINDS.len() + 1
    );
}

#[test]
fn the_old_controls_keep_their_ranges_and_defaults() {
    // ⛔ A project stores a control by its position and value: the twelve the device had
    // before TASK-642 mean what they meant (Sync and Heads grew at their ends only).
    let spec = registry::find("tape_echo").expect("in the roster");
    let p = |index: usize| {
        let param = spec.params[index];
        (param.min, param.max, param.default)
    };
    assert_eq!(p(TIME), (10.0, 4_000.0, 375.0));
    assert_eq!(p(FEEDBACK), (0.0, 110.0, 35.0));
    assert_eq!(p(WOW), (0.0, 100.0, 20.0));
    assert_eq!(p(FLUTTER), (0.0, 100.0, 25.0));
    assert_eq!(p(AGE), (0.0, 1.0, 0.4));
    assert_eq!(p(SATURATION), (0.0, 18.0, 4.0));
    assert_eq!(p(NOISE), (-96.0, -40.0, -84.0));
    assert_eq!(p(MIX), (0.0, 100.0, 30.0));
    assert_eq!(spec.params[HEADS].choices[..3], ["1", "2", "3"]);
    assert_eq!(spec.params[MEDIUM].choices, ["Tape", "BBD"]);
    // ⚠ The new controls start where the old device was: its own machine, one echo.
    assert_eq!(spec.params[STYLE].default, 0.0);
    assert_eq!(spec.params[MODE].default, 0.0);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// The machine it always was
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_tape_echo_gets_duller_every_time_round() {
    // ⛔ **The saturation and the gap loss are INSIDE the loop.** A tape echo whose repeats
    // came back identical would be a digital delay with hiss on it; the reason the fifth
    // repeat is a smear is that every one goes through the record stage and the head again.
    let mut spool = quiet(100.0);
    spool.set_param(FEEDBACK, 80.0);

    // A burst of 6 kHz, then silence long enough for several repeats.
    let mut input = vec![0.0_f64; 48_000];
    for (index, slot) in input.iter_mut().take(2_400).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let phase = core::f64::consts::TAU * 6_000.0 * index as f64 / GATE_RATE;
        *slot = 0.5 * phase.sin();
    }
    let output = render(spool.as_mut(), &input, 128);
    // ⚠ The first repeat lands at 100 ms = 4 800 samples; the fifth at 24 000.
    let first = rms(&output, 4_800, 7_200);
    let fifth = rms(&output, 24_000, 26_400);
    assert!(first > 1e-4, "there were no repeats at all: {first}");
    assert!(
        fifth < first * 0.5,
        "the fifth repeat held {fifth:.5} of 6 kHz against the first's {first:.5}"
    );
}

#[test]
fn a_bucket_echo_is_darker_than_a_tape_one_at_the_same_time() {
    // ⚠ The Medium selector has to be a different machine, not a label.
    let bright = |bucketed: bool| -> f64 {
        let mut spool = quiet(400.0);
        spool.set_param(MEDIUM, if bucketed { 1.0 } else { 0.0 });
        spool.set_param(FEEDBACK, 0.0);
        spool.set_param(AGE, 0.0);
        let output = render(spool.as_mut(), &tone(8_000.0, 0.5, 48_000), 128);
        peak(&output, 24_000, 48_000)
    };
    let tape = bright(false);
    let bbd = bright(true);
    assert!(
        bbd < tape * 0.6,
        "8 kHz came back at {tape:.4} on tape and {bbd:.4} on buckets"
    );
}

#[test]
fn a_bucket_brigade_with_three_heads_still_repeats_at_the_set_time() {
    // ⛔ **CRD15 — every extra head WROTE the line again.** A bucket line is one line; three
    // heads are three taps off it.
    let mut spool = quiet(100.0);
    spool.set_param(MEDIUM, 1.0);
    spool.set_param(STAGES, 2.0);
    spool.set_param(HEADS, 2.0);
    spool.set_param(FEEDBACK, 0.0);
    let input = noise(48_000, 0.3, 4);
    let output = render(spool.as_mut(), &input, 480);
    let correlation_at = |lag: usize| -> f64 {
        let mut cross = 0.0;
        let mut power_out = 0.0;
        let mut power_in = 0.0;
        for n in 12_000..48_000 {
            cross += output[n] * input[n - lag];
            power_out += output[n] * output[n];
            power_in += input[n - lag] * input[n - lag];
        }
        cross / (power_out * power_in).sqrt().max(1e-30)
    };
    let strongest_near = |ms: f64| -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let centre = (ms / 1_000.0 * GATE_RATE) as usize;
        (centre - 40..centre + 40)
            .map(|lag| correlation_at(lag).abs())
            .fold(0.0_f64, f64::max)
    };
    for ms in [100.0, 50.0, 75.0] {
        let found = strongest_near(ms);
        assert!(
            found > 0.15,
            "no head at {ms} ms (correlation {found:.3}); at a third of the time: {:.3}",
            strongest_near(ms / 3.0)
        );
    }
}

#[test]
fn a_fourth_head_reads_a_quarter_of_the_time() {
    // ⛔ TASK-642's fourth head (a four-head echo): a shorter tap of the same line.
    let mut spool = clean(200.0, &[(HEADS, 3.0), (FEEDBACK, 0.0)]);
    let input = quiet_impulse(24_000, 100);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    for (fraction, level) in line::HEADS {
        let at = 100.0 + 9_600.0 * fraction;
        let found = moment(&left, at, 8);
        assert!(
            (found - at).abs() < 0.01,
            "a head at {fraction}: {found} for {at}"
        );
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let heard: f64 = left[at as usize - 8..at as usize + 9].iter().sum();
        assert!(
            (heard - level * UNDER_THE_CEILING).abs() < 1e-6,
            "its level {heard} for {level}"
        );
    }
}

#[test]
fn the_machine_style_runs_the_one_tape_engine() {
    // ⛔⛔ **An upgrade on purpose** (the owner, 2026-11-14: old projects may sound different
    // where a circuit was upgraded): the Machine on tape now records through the ONE tape
    // engine (`devices::amp::tape_machine`), so its repeats carry the engine's own colour —
    // its gap loss, its oxide's saturation, its playback curve — where the old device ran a
    // one-pole and a `tanh`. ⚠ Pinned: a 12 kHz tone comes back below a 1 kHz one at Age 0
    // (the engine's gap loss at 15 ips), and a quiet tone comes back at its own level (the
    // engine's drive divided back out).
    let level_of = |hz: f64, amplitude: f64| {
        let mut spool = quiet(100.0);
        spool.set_param(FEEDBACK, 0.0);
        spool.set_param(AGE, 0.0);
        spool.settle();
        let output = render(spool.as_mut(), &tone(hz, amplitude, 24_000), 256);
        rms(&output, 12_000, 24_000) / (amplitude * core::f64::consts::FRAC_1_SQRT_2)
    };
    let low = level_of(1_000.0, 0.05);
    let high = level_of(12_000.0, 0.05);
    assert!(
        (low - 1.0).abs() < 0.25,
        "a quiet 1 kHz came back at {low:.3} of itself"
    );
    assert!(
        high < low * 0.9,
        "12 kHz {high:.3} against 1 kHz {low:.3}: no gap loss"
    );
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// Time: sample-accurate at any tempo (TASK-642's Verify)
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_synced_echo_lands_to_a_hundredth_of_a_sample_at_any_tempo() {
    // ⛔⛔ **TASK-642's Verify: tap times sample-accurate at any tempo.** A dotted eighth at
    // tempos no grid lines up with, each repeat's first moment within 0.01 sample of
    // `k × 0.75 × 60 / bpm × rate` — through the loop, so the error cannot add up repeat by
    // repeat — at two block sizes.
    for tempo in [61.7, 87.3, 120.0, 143.71, 199.9] {
        for block in [64, 480] {
            let mut spool = clean(375.0, &[(SYNC, 16.0), (FEEDBACK, 60.0)]);
            let period = 0.75 * beat(tempo);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (100.0 + period * 3.0) as usize + 400;
            let input = impulse(frames, 100);
            let (left, right) = run(spool.as_mut(), &input, &input, tempo, block, &[]);
            for repeat in 1..=3 {
                #[allow(clippy::cast_precision_loss)]
                let at = 100.0 + period * repeat as f64;
                for (side, lane) in [left.as_slice(), right.as_slice()].into_iter().enumerate() {
                    let found = moment(lane, at, 16);
                    assert!(
                        (found - at).abs() < 0.01,
                        "{tempo} bpm, block {block}, side {side}: repeat {repeat} at {found:.4}, \
                         expected {at:.4}"
                    );
                }
            }
        }
    }
}

#[test]
fn every_note_value_is_its_beats_at_the_sessions_tempo() {
    // ⚠ 1/64 to 1/2 dotted and triplet (TASK-642's appended values), each one echo at its
    // own place — read off the session's tempo, never a knob.
    let tempo = 133.0;
    for (choice, beats) in crate::devices::echo_kit::NOTE_BEATS
        .iter()
        .enumerate()
        .skip(1)
    {
        #[allow(clippy::cast_precision_loss)]
        let mut spool = clean(375.0, &[(SYNC, choice as f64), (FEEDBACK, 0.0)]);
        let period = beats * beat(tempo);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (100.0 + period) as usize + 400;
        let input = impulse(frames, 100);
        let (left, _) = run(spool.as_mut(), &input, &input, tempo, 256, &[]);
        let found = moment(&left, 100.0 + period, 8);
        assert!(
            (found - 100.0 - period).abs() < 0.01,
            "choice {choice}: {found} for {}",
            100.0 + period
        );
    }
}

#[test]
fn the_rhythm_taps_land_to_a_hundredth_of_a_sample_at_any_tempo() {
    // ⛔⛔ **The rhythm mode's half of the Verify**: four taps an eighth apart, each one's
    // first moment where the tempo puts it, at tempos that land between samples.
    for tempo in [72.5, 98.3, 128.0, 174.2] {
        let mut spool = clean(
            375.0,
            &[
                (MODE, 3.0),
                (SYNC, 5.0),
                (FEEDBACK, 0.0),
                (REPEATS, 4.0),
                (GRID, 1.0),
            ],
        );
        let step = 0.5 * beat(tempo);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (100.0 + step * 4.0) as usize + 400;
        let input = impulse(frames, 100);
        let (left, right) = run(spool.as_mut(), &input, &input, tempo, 128, &[]);
        for tap in 1..=4 {
            #[allow(clippy::cast_precision_loss)]
            let at = 100.0 + step * tap as f64;
            for lane in [&left, &right] {
                let found = moment(lane, at, 8);
                assert!(
                    (found - at).abs() < 0.01,
                    "{tempo} bpm: tap {tap} at {found} for {at}"
                );
            }
        }
        // ⚠ And nothing between them: a tap is a tap.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let between = (100.0 + step * 1.5) as usize;
        assert!(peak(&left, between - 100, between + 100) < 1e-9);
    }
}

#[test]
fn the_rhythms_downbeat_sounds_only_when_the_pattern_comes_round() {
    // ⛔ A tap on the downbeat is the dry note itself: with no feedback it is silent, and with
    // feedback it sounds as the pattern repeats, a pattern length on.
    let tempo = 120.0;
    let length = 2.0 * beat(tempo);
    let pattern = br#"{"version":1,"taps":[{"at":0,"db":0},{"at":0.5,"db":0}]}"#;
    let heard_at_length = |feedback: f64| {
        let mut spool = clean(
            375.0,
            &[
                (MODE, 3.0),
                (SYNC, 5.0),
                (FEEDBACK, feedback),
                (REPEATS, 2.0),
                (PATTERN_LENGTH, 2.0),
            ],
        );
        assert!(spool.load_state(pattern));
        assert_eq!(spool.recipe_leaves_out(), Some("echoPattern"));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (100.0 + length) as usize + 400;
        let input = impulse(frames, 100);
        let (left, _) = run(spool.as_mut(), &input, &input, tempo, 256, &[]);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = (100.0 + length) as usize;
        (peak(&left, at - 8, at + 8), left)
    };
    let (silent, left) = heard_at_length(0.0);
    assert!(
        silent < 1e-9,
        "the downbeat sounded with no feedback: {silent}"
    );
    // ⚠ The drawn half-beat tap is there either way.
    let half = 100.0 + 0.5 * beat(tempo);
    assert!((moment(&left, half, 8) - half).abs() < 0.01);
    let (sounding, _) = heard_at_length(50.0);
    assert!(
        (sounding - 0.5).abs() < 0.01,
        "the pattern came round at {sounding}, expected the feedback's 0.5"
    );
}

#[test]
fn a_swung_rhythm_tap_lands_a_third_of_a_step_late() {
    // ⛔ Groove at full swing: the off-beat grid steps a third of a step late, each exactly.
    let tempo = 111.0;
    let mut spool = clean(
        375.0,
        &[
            (MODE, 3.0),
            (SYNC, 5.0),
            (FEEDBACK, 0.0),
            (REPEATS, 2.0),
            (GROOVE, 100.0),
        ],
    );
    let step = 0.5 * beat(tempo);
    let input = impulse(48_000, 100);
    let (left, _) = run(spool.as_mut(), &input, &input, tempo, 256, &[]);
    let swung = 100.0 + step * (1.0 + 1.0 / 3.0);
    assert!(
        (moment(&left, swung, 8) - swung).abs() < 0.01,
        "the swung step"
    );
    let straight = 100.0 + step * 2.0;
    assert!(
        (moment(&left, straight, 8) - straight).abs() < 0.01,
        "the on-beat step"
    );
}

#[test]
fn a_tap_past_what_the_line_holds_is_dropped_not_misplaced() {
    // ⚠ Eight beats at 20 bpm is twenty-four seconds; the line holds what its power-of-two
    // buffer holds (about eleven). The taps that fit land where they belong; the rest are
    // silent rather than read at the line's end.
    let tempo = 20.0;
    let spec = registry::find("tape_echo").expect("in the roster");
    let mut spool = TapeEcho::new(spec);
    spool.prepare(GATE_RATE, 512);
    let reach = spool.lines[0].memory.max_time();
    for (index, value) in [
        (STYLE, PRISTINE),
        (MIX, 100.0),
        (WOW, 0.0),
        (FLUTTER, 0.0),
        (MODE, 3.0),
        (SYNC, 5.0),
        (FEEDBACK, 0.0),
        (REPEATS, 6.0),
        (GRID, 0.0),
        (PATTERN_LENGTH, 8.0),
    ] {
        spool.set_param(index, value);
    }
    spool.settle();
    let step = beat(tempo);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = (reach / step).floor() as usize;
    assert!(
        (2..6).contains(&fits),
        "the line holds {fits} taps at 20 bpm"
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (100.0 + step * (fits as f64 + 1.5)) as usize;
    let input = impulse(frames, 100);
    let (left, _) = run(&mut spool, &input, &input, tempo, 512, &[]);
    for tap in 1..=fits {
        #[allow(clippy::cast_precision_loss)]
        let at = 100.0 + step * tap as f64;
        assert!((moment(&left, at, 8) - at).abs() < 0.01, "tap {tap}");
    }
    // The next tap is past the line: silent, never read at the line's end.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let after = (100.0 + step * fits as f64) as usize + 1_000;
    assert!(peak(&left, after, left.len()) < 1e-9);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// Feedback: bounded at 100 % with the limiter inside the loop (TASK-642's Verify)
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn feedback_at_and_past_full_is_bounded_by_the_limiter_in_the_loop() {
    // ⛔⛔ **TASK-642's Verify.** At 100 % and at the control's 110 % top, a loud burst through
    // every mode stays finite and under the loop's ceiling for ten seconds: what recirculates
    // goes through `bound_feedback`, whose knee never passes 1.5, and each side is at most two
    // lines' worth of it. ⚠ And at 110 % it self-oscillates at a level rather than dying.
    for mode in [SINGLE, DUAL, PING_PONG, RHYTHM, RATIO_MODE] {
        for feedback in [100.0, 110.0] {
            #[allow(clippy::cast_precision_loss)]
            let mut spool = clean(
                60.0,
                &[
                    (MODE, mode as f64),
                    (FEEDBACK, feedback),
                    (SATURATION_TYPE, 1.0),
                ],
            );
            let mut input = tone(330.0, 1.5, 48_000 * 10);
            for sample in input.iter_mut().skip(9_600) {
                *sample = 0.0;
            }
            let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 480, &[]);
            // ⚠ Each line is held to 1.5; a side hears two lines, a rhythm its four taps and
            // its downbeat.
            let ceiling = if mode == RHYTHM { 1.5 * 5.0 } else { 3.0 };
            for lane in [&left, &right] {
                assert!(
                    lane.iter().all(|s| s.is_finite()),
                    "mode {mode} at {feedback} %"
                );
                let late = peak(lane, 48_000 * 9, lane.len());
                assert!(
                    late <= ceiling + 1e-9,
                    "mode {mode} at {feedback} %: the loop at {late}"
                );
                if feedback > 100.0 {
                    assert!(late > 0.05, "mode {mode} at {feedback} % died away: {late}");
                }
            }
        }
    }
}

#[test]
fn every_style_at_full_feedback_stays_finite_and_bounded() {
    for style in 0..styles::STYLES.len() {
        #[allow(clippy::cast_precision_loss)]
        let mut spool = quiet(90.0);
        #[allow(clippy::cast_precision_loss)]
        spool.set_param(STYLE, style as f64);
        spool.set_param(FEEDBACK, 110.0);
        spool.settle();
        let mut input = noise(48_000 * 3, 1.0, 9);
        for sample in input.iter_mut().skip(4_800) {
            *sample = 0.0;
        }
        let output = render(spool.as_mut(), &input, 512);
        assert!(output.iter().all(|s| s.is_finite()), "style {style}");
        let late = peak(&output, 48_000 * 2, output.len());
        // ⚠ Two lines at 1.5 each, under a style's own level and colour — and a diffused
        // style's all-passes, which keep the energy but not the crest factor.
        assert!(late < 16.0, "style {style}: the loop at {late}");
    }
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// The modes
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn dual_mode_gives_each_side_its_own_time() {
    let mut spool = clean(100.0, &[(MODE, 1.0), (TIME2, 150.0), (FEEDBACK, 0.0)]);
    let input = impulse(24_000, 100);
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((moment(&left, 4_900.0, 8) - 4_900.0).abs() < 0.01);
    assert!((moment(&right, 7_300.0, 8) - 7_300.0).abs() < 0.01);
    assert!(peak(&left, 7_200, 7_400) < 1e-9, "line 2 leaked left");
    assert!(peak(&right, 4_800, 5_000) < 1e-9, "line 1 leaked right");
}

#[test]
fn ratio_mode_sets_the_right_time_from_the_left() {
    let mut spool = clean(100.0, &[(MODE, 4.0), (RATIO, 1.5), (FEEDBACK, 0.0)]);
    let input = impulse(24_000, 100);
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((moment(&left, 4_900.0, 8) - 4_900.0).abs() < 0.01);
    assert!((moment(&right, 7_300.0, 8) - 7_300.0).abs() < 0.01);
}

#[test]
fn ping_pong_starts_left_then_crosses_at_the_sum_of_both_times() {
    // ⛔ The first echo always left at the first time; the next right at the sum of both; then
    // left again — the input summed to mono.
    let mut spool = clean(
        100.0,
        &[(MODE, 2.0), (TIME2, 50.0), (FEEDBACK, 50.0), (PAN1, 0.0)],
    );
    let silent = vec![0.0; 24_000];
    let input = impulse(24_000, 100);
    let (left, right) = run(spool.as_mut(), &silent, &input, 120.0, 256, &[]);
    let first = 100.0 + 4_800.0;
    let second = first + 2_400.0;
    let third = second + 4_800.0;
    assert!(
        (moment(&left, first, 8) - first).abs() < 0.01,
        "the first, left"
    );
    assert!(
        peak(&right, 4_800, 5_000) < 1e-9,
        "nothing right at the first"
    );
    assert!(
        (moment(&right, second, 8) - second).abs() < 0.01,
        "the second, right"
    );
    assert!(
        (moment(&left, third, 8) - third).abs() < 0.01,
        "the third, left"
    );
    // ⚠ Summed to mono: an input on the right only still starts on the left, at half.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = first as usize;
    let heard: f64 = left[at - 8..at + 9].iter().sum();
    assert!((heard - 0.5).abs() < 1e-6, "the mono sum {heard}");
}

#[test]
fn single_mode_offsets_the_right_side_by_the_echo_offset() {
    let mut spool = clean(100.0, &[(ECHO_OFFSET, 8.0), (FEEDBACK, 0.0)]);
    let input = impulse(24_000, 100);
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((moment(&left, 4_900.0, 8) - 4_900.0).abs() < 0.01);
    let offset = 4_900.0 + 384.0;
    assert!(
        (moment(&right, offset, 8) - offset).abs() < 0.01,
        "8 ms later on the right"
    );
}

#[test]
fn link_makes_line_two_follow_line_one() {
    let mut spool = clean(
        100.0,
        &[(MODE, 1.0), (TIME2, 300.0), (LINK, 1.0), (FEEDBACK, 0.0)],
    );
    let input = impulse(24_000, 100);
    let (_, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(
        (moment(&right, 4_900.0, 8) - 4_900.0).abs() < 0.01,
        "line 2 at line 1's time"
    );
}

#[test]
fn the_routings_send_each_return_where_they_say() {
    // ⛔ Dual, Crossed: an echo of the left comes back on the right at the next pass.
    let mut spool = clean(
        100.0,
        &[
            (MODE, 1.0),
            (TIME2, 100.0),
            (ROUTING, 1.0),
            (FEEDBACK, 50.0),
        ],
    );
    let silent = vec![0.0; 24_000];
    let input = impulse(24_000, 100);
    let (left, right) = run(spool.as_mut(), &input, &silent, 120.0, 256, &[]);
    // The first echo is left; its return crosses, so the second is right.
    assert!(peak(&left, 4_890, 4_910) > 0.9);
    assert!(peak(&right, 9_690, 9_710) > 0.4, "the crossed return");
    assert!(peak(&left, 9_690, 9_710) < 1e-6, "Crossed kept it left");
    // ⚠ Own with Cross Feedback at half: half each way.
    let mut spool = clean(
        100.0,
        &[
            (MODE, 1.0),
            (TIME2, 100.0),
            (CROSS_FEEDBACK, 50.0),
            (FEEDBACK, 100.0),
        ],
    );
    let (left, right) = run(spool.as_mut(), &input, &silent, 120.0, 256, &[]);
    let (l, r) = (peak(&left, 9_690, 9_710), peak(&right, 9_690, 9_710));
    assert!(
        (l - r).abs() < 1e-6 && l > 0.4,
        "half each way: {l} and {r}"
    );
}

#[test]
fn feedback_balance_turns_one_lines_feedback_down() {
    let mut spool = clean(
        100.0,
        &[
            (MODE, 1.0),
            (TIME2, 100.0),
            (FEEDBACK, 80.0),
            (FEEDBACK_BALANCE, 100.0),
        ],
    );
    let input = impulse(24_000, 100);
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    // ⚠ Balance toward line 2: line 1's feedback is gone, line 2's untouched.
    assert!(peak(&left, 9_690, 9_710) < 1e-9, "line 1 still fed back");
    assert!(
        (peak(&right, 9_690, 9_710) - 0.8).abs() < 0.05,
        "line 2's feedback moved"
    );
}

#[test]
fn polarity_pan_and_balance_place_each_line() {
    let input = quiet_impulse(24_000, 100);
    let q = UNDER_THE_CEILING;
    let mut spool = clean(
        100.0,
        &[
            (MODE, 1.0),
            (TIME2, 100.0),
            (FEEDBACK, 0.0),
            (POLARITY, 1.0),
        ],
    );
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(
        left[4_890..4_910].iter().sum::<f64>() < -0.99 * q,
        "line 1 inverted"
    );
    assert!(
        right[4_890..4_910].iter().sum::<f64>() > 0.99 * q,
        "line 2 not"
    );
    // ⚠ Both lines panned to the centre in Dual: each side hears both at the pan law.
    let mut spool = clean(
        100.0,
        &[
            (MODE, 1.0),
            (TIME2, 100.0),
            (FEEDBACK, 0.0),
            (PAN1, 0.0),
            (PAN2, 0.0),
        ],
    );
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let heard: f64 = left[4_890..4_910].iter().sum();
    assert!(
        (heard - core::f64::consts::SQRT_2 * q).abs() < 1e-6,
        "both at the centre: {heard}"
    );
    // ⚠ Balance hard left in Single: the right side is gone.
    let mut spool = clean(100.0, &[(FEEDBACK, 0.0), (BALANCE, -100.0)]);
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(peak(&left, 4_890, 4_910) > 0.99 * q && peak(&right, 4_890, 4_910) < 1e-12);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// Groove, feel and accent
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn groove_swings_every_other_repeat() {
    // ⛔ Full swing: the odd repeats a third of the time late, the even ones on the grid.
    let mut spool = clean(150.0, &[(FEEDBACK, 70.0), (GROOVE, 100.0)]);
    let input = impulse(48_000, 100);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let period = 7_200.0;
    let first = 100.0 + period * 4.0 / 3.0;
    let second = 100.0 + period * 2.0;
    let third = 100.0 + period * (2.0 + 4.0 / 3.0);
    for at in [first, second, third] {
        assert!(
            (moment(&left, at, 12) - at).abs() < 0.01,
            "a repeat at {at}"
        );
    }
    // ⚠ Shuffle is the other way: the odd ones early.
    let mut spool = clean(150.0, &[(FEEDBACK, 70.0), (GROOVE, -100.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let early = 100.0 + period * 2.0 / 3.0;
    assert!(
        (moment(&left, early, 12) - early).abs() < 0.01,
        "the shuffled repeat"
    );
}

#[test]
fn feel_moves_every_repeat_behind_or_ahead_of_the_beat() {
    let input = impulse(48_000, 100);
    for feel in [20.0, -20.0] {
        let mut spool = clean(150.0, &[(FEEDBACK, 70.0), (FEEL, feel)]);
        let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
        let shift = feel / 1_000.0 * GATE_RATE;
        for repeat in 1..=3 {
            #[allow(clippy::cast_precision_loss)]
            let at = 100.0 + 7_200.0 * repeat as f64 + shift;
            assert!(
                (moment(&left, at, 12) - at).abs() < 0.01,
                "feel {feel}: repeat {repeat} not at {at}"
            );
        }
    }
}

#[test]
fn accent_makes_the_odd_repeats_or_the_others_louder() {
    let input = quiet_impulse(48_000, 100);
    let level = |accent: f64, repeat: usize| {
        let mut spool = clean(150.0, &[(FEEDBACK, 100.0), (ACCENT, accent)]);
        let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
        let at = 100 + 7_200 * repeat;
        left[at - 10..at + 10].iter().sum::<f64>() / UNDER_THE_CEILING
    };
    // ⚠ At 100 % feedback every repeat is at one until Accent leans on them.
    assert!((level(0.0, 1) - 1.0).abs() < 1e-6 && (level(0.0, 2) - 1.0).abs() < 1e-6);
    assert!((level(100.0, 1) - 1.0).abs() < 1e-6 && (level(100.0, 2) - 0.25).abs() < 1e-6);
    assert!((level(-100.0, 1) - 0.25).abs() < 1e-6 && (level(-100.0, 2) - 1.0).abs() < 1e-6);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// Time changes, the multiplier, adjust and freeze
// ─────────────────────────────────────────────────────────────────────────────────────────────

/// A held tone's echo with the time moved from 200 to 100 ms at half a second, by `change`.
fn moved(change: f64) -> Vec<f64> {
    let mut spool = clean(200.0, &[(FEEDBACK, 0.0), (TIME_CHANGE, change)]);
    let input = tone(1_000.0, 0.5, 96_000);
    let (mut out, _) = run(
        spool.as_mut(),
        &input[..24_000],
        &input[..24_000],
        120.0,
        256,
        &[],
    );
    spool.set_param(TIME, 100.0);
    let (rest, _) = run(
        spool.as_mut(),
        &input[24_000..],
        &input[24_000..],
        120.0,
        256,
        &[],
    );
    out.extend(rest);
    out
}

#[test]
fn a_bent_time_bends_the_pitch_and_a_faded_one_does_not() {
    // ⛔ Bend glides the read like tape (a shorter time plays faster: the pitch rises while it
    // moves); Fade crossfades to the new place with no pitch at all; Jump lands at once.
    let bent = moved(0.0);
    let pitch = frequency(&bent, 24_200, 26_600);
    assert!(pitch > 1_050.0, "a bend left the pitch at {pitch}");
    let faded = moved(1.0);
    let pitch = frequency(&faded, 24_200, 26_600);
    assert!(
        (pitch - 1_000.0).abs() < 25.0,
        "a fade bent the pitch to {pitch}"
    );
    // ⚠ All three settle at the tone itself (a bend glides on for a while: 80 ms a step).
    for change in [0.0, 1.0, 2.0] {
        let out = moved(change);
        let settled = frequency(&out, 72_000, 96_000);
        assert!(
            (settled - 1_000.0).abs() < 10.0,
            "change {change} settled at {settled}"
        );
    }
}

#[test]
fn the_multiplier_doubles_the_time_and_adjust_sweeps_it() {
    let input = impulse(48_000, 100);
    let mut spool = clean(100.0, &[(FEEDBACK, 0.0), (MULTIPLIER, 1.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    // ⚠ ×2 keeps one sample in two behind a steep guard: the echo is at twice the time, its
    // guards' group delay on top (a few samples).
    let (at, _) = left
        .iter()
        .enumerate()
        .skip(1_000)
        .fold((0, 0.0_f64), |best, (n, s)| {
            if s.abs() > best.1 {
                (n, s.abs())
            } else {
                best
            }
        });
    assert!(at.abs_diff(9_700) < 60, "×2 echoed at {at}");
    // ⚠ Adjust +100 % is twice the time, smoothly (a sweep of both lines).
    let mut spool = clean(100.0, &[(FEEDBACK, 0.0), (ADJUST, 100.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!((moment(&left, 9_700.0, 8) - 9_700.0).abs() < 0.01);
}

#[test]
fn freeze_holds_the_loop_and_ignores_new_input() {
    let mut spool = clean(250.0, &[(FEEDBACK, 50.0)]);
    let primed = noise(24_000, 0.4, 3);
    let (_, _) = run(spool.as_mut(), &primed, &primed, 120.0, 256, &[]);
    spool.set_param(FREEZE, 1.0);
    // A loud tone arrives while frozen: the loop must not take it in.
    let arriving = tone(3_000.0, 0.8, 48_000 * 4);
    let (left, _) = run(spool.as_mut(), &arriving, &arriving, 120.0, 256, &[]);
    let early = rms(&left, 24_000, 48_000);
    let late = rms(&left, 48_000 * 3, 48_000 * 4);
    assert!(early > 0.05, "nothing held: {early}");
    assert!(
        (late / early - 1.0).abs() < 0.05,
        "the frozen loop moved from {early} to {late}"
    );
    assert!(
        crate::testing::magnitude_at(&left[48_000 * 3..], 3_000.0, GATE_RATE) < 0.01,
        "the frozen loop took in new input"
    );
}

#[test]
fn midi_notes_freeze_multiply_and_adjust_when_midi_control_is_on() {
    // ⛔ Today's graph gives notes only to instruments: proved with notes placed in the block.
    let mut spool = clean(100.0, &[(FEEDBACK, 30.0), (MIDI_CONTROL, 1.0)]);
    let input = noise(24_000, 0.3, 5);
    let notes = [
        (1_000, NoteMessage::on(24, 1.0)),
        (2_000, NoteMessage::on(37, 1.0)),
        (3_000, NoteMessage::on(72, 1.0)),
    ];
    let _ = run(spool.as_mut(), &input, &input, 120.0, 256, &notes);
    let mut readings = [0.0_f32; READINGS];
    assert!(spool.readings(&mut readings));
    assert!(
        (readings[reading::FROZEN] - 1.0).abs() < f32::EPSILON,
        "C1 froze it"
    );
    assert!(
        (readings[reading::MULTIPLIER] - 2.0).abs() < f32::EPSILON,
        "C♯2 chose ×2"
    );
    // ⚠ C5 is an adjust of +100 %: line 1 at twice 100 ms, and twice that again at ×2.
    assert!(
        (readings[reading::TIME1_MS] - 400.0).abs() < 0.5,
        "{}",
        readings[reading::TIME1_MS]
    );
    // ⚠ Off, the notes do nothing.
    let mut spool = clean(100.0, &[(FEEDBACK, 30.0)]);
    let _ = run(spool.as_mut(), &input, &input, 120.0, 256, &notes);
    assert!(spool.readings(&mut readings));
    assert!(readings[reading::FROZEN].abs() < f32::EPSILON);
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// The styles and the style editor
// ─────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn every_style_is_its_own_tone_model() {
    // ⛔ Thirty-two tone models, not thirty-two labels: a noise burst through each comes back
    // measurably unlike every other's.
    let input = {
        let mut signal = noise(36_000, 0.5, 11);
        for sample in signal.iter_mut().skip(4_800) {
            *sample = 0.0;
        }
        signal
    };
    let heard: Vec<Vec<f64>> = (0..styles::STYLES.len())
        .map(|style| {
            let mut spool = quiet(120.0);
            #[allow(clippy::cast_precision_loss)]
            spool.set_param(STYLE, style as f64);
            spool.set_param(FEEDBACK, 45.0);
            spool.settle();
            render(spool.as_mut(), &input, 256)
        })
        .collect();
    for (style, a) in heard.iter().enumerate() {
        let level = rms(a, 5_000, 36_000);
        assert!(level > 1e-3, "style {style} is silent: {level}");
        for (other, b) in heard.iter().enumerate().skip(style + 1) {
            let difference: f64 = a
                .iter()
                .zip(b)
                .skip(5_000)
                .map(|(x, y)| (x - y) * (x - y))
                .sum::<f64>()
                .sqrt();
            let scale = a.iter().skip(5_000).map(|x| x * x).sum::<f64>().sqrt();
            assert!(
                difference > 0.05 * scale,
                "styles {style} and {other} are one tone model ({difference} of {scale})"
            );
        }
    }
}

#[test]
fn a_style_is_deterministic_and_a_reset_replays_it() {
    // ⛔ § F-43: every random movement seeded. The choppy distant-signal style (a seeded
    // dropout and a stepped-random warble) renders the same twice, and after a reset.
    let input = noise(48_000, 0.4, 2);
    let take = |spool: &mut dyn StockDevice| run(spool, &input, &input, 120.0, 256, &[]).0;
    let mut first = quiet(80.0);
    first.set_param(STYLE, 14.0);
    first.set_param(FEEDBACK, 50.0);
    first.settle();
    let mut second = quiet(80.0);
    second.set_param(STYLE, 14.0);
    second.set_param(FEEDBACK, 50.0);
    second.settle();
    let a = take(first.as_mut());
    assert_eq!(a, take(second.as_mut()), "two instances drew differently");
    first.reset();
    assert_eq!(a, take(first.as_mut()), "a reset did not replay");
}

#[test]
fn the_per_repeat_eq_moves_the_first_repeat_and_keeps_moving_every_one_after() {
    // ⛔ The style editor's three-band echo EQ: a gain on the first repeat, and a decay that
    // goes on boosting or cutting each repeat — so the lows fall 6 dB more every pass.
    let input = {
        let mut signal = tone(100.0, 0.3, 48_000);
        for sample in signal.iter_mut().skip(2_400) {
            *sample = 0.0;
        }
        signal
    };
    let lows = |edits: &[(usize, f64)]| {
        let mut spool = clean(150.0, edits);
        let output = render(spool.as_mut(), &input, 256);
        [1, 2, 3].map(|repeat| rms(&output, 7_200 * repeat + 600, 7_200 * repeat + 2_000))
    };
    let flat = lows(&[(FEEDBACK, 100.0)]);
    let decayed = lows(&[(FEEDBACK, 100.0), (LOW_DECAY, -6.0)]);
    let shelved = lows(&[(FEEDBACK, 100.0), (LOW_SHELF, 6.0)]);
    let db = |a: f64, b: f64| crate::level::to_db(a / b);
    // ⚠ Each pass of the decay is the low shelf's −6 dB at 100 Hz (near its full depth).
    let first_cut = db(decayed[0], flat[0]);
    let third_cut = db(decayed[2], flat[2]);
    assert!(
        first_cut < -4.0 && third_cut < first_cut * 2.5,
        "{first_cut} then {third_cut}"
    );
    // ⚠ The first-repeat gain is the same lift on every repeat (it sits on the way out).
    let lift: Vec<f64> = (0..3).map(|n| db(shelved[n], flat[n])).collect();
    assert!(
        lift.iter().all(|l| (l - lift[0]).abs() < 0.3 && *l > 4.0),
        "{lift:?}"
    );
}

#[test]
fn diffusion_smears_each_repeat_and_more_each_pass_in_the_loop() {
    let input = impulse(48_000, 100);
    let spread = |signal: &[f64], from: usize| -> usize {
        let window = &signal[from..from + 6_000];
        let top = window.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        window.iter().filter(|s| s.abs() > top * 0.05).count()
    };
    let mut dry = clean(200.0, &[(FEEDBACK, 60.0)]);
    let (plain, _) = run(dry.as_mut(), &input, &input, 120.0, 256, &[]);
    let mut after = clean(200.0, &[(FEEDBACK, 60.0), (DIFFUSION, 80.0)]);
    let (smeared, _) = run(after.as_mut(), &input, &input, 120.0, 256, &[]);
    let mut inside = clean(
        200.0,
        &[(FEEDBACK, 60.0), (DIFFUSION, 80.0), (DIFFUSION_PLACE, 1.0)],
    );
    let (looped, _) = run(inside.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(
        spread(&plain, 9_600) <= 6,
        "an undiffused repeat is a click"
    );
    assert!(spread(&smeared, 9_600) > 50, "diffusion did not smear");
    // ⚠ After the echoes: every repeat the same smear; in the loop: each smears more.
    let (a1, a2) = (spread(&smeared, 9_600), spread(&smeared, 19_200));
    let (l1, l2) = (spread(&looped, 9_600), spread(&looped, 19_200));
    assert!(
        a2.abs_diff(a1) * 5 < a1,
        "after the echoes it grew: {a1} then {a2}"
    );
    assert!(
        l2 > l1 + l1 / 4,
        "in the loop it did not grow: {l1} then {l2}"
    );
}

#[test]
fn a_bigger_diffusion_size_smears_longer() {
    let input = impulse(48_000, 100);
    let tail = |size: f64| {
        let mut spool = clean(
            200.0,
            &[(FEEDBACK, 0.0), (DIFFUSION, 80.0), (DIFFUSION_SIZE, size)],
        );
        let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
        let window = &left[9_000..48_000];
        let top = window.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        let last = window
            .iter()
            .rposition(|s| s.abs() > top * 0.01)
            .unwrap_or(0);
        last
    };
    assert!(
        tail(100.0) > tail(25.0) * 2,
        "{} vs {}",
        tail(100.0),
        tail(25.0)
    );
}

#[test]
fn a_wobble_moves_the_pitch_and_its_target_chooses_where() {
    // ⛔ Wobble (tape-style pitch variation): a held tone's echo warbles; aimed at the feedback
    // only, the first echo is steady and the second carries it.
    let input = tone(1_000.0, 0.4, 48_000 * 2);
    let spread_of = |signal: &[f64], from: usize, to: usize| {
        let windows: Vec<f64> = (from..to)
            .step_by(2_400)
            .map(|at| frequency(signal, at, at + 2_400))
            .collect();
        let lowest = windows.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = windows.iter().copied().fold(0.0_f64, f64::max);
        #[allow(clippy::cast_precision_loss)]
        let mean = windows.iter().sum::<f64>() / windows.len() as f64;
        // ⚠ A ramp is a steady offset (its resets a whole number of cycles at 1 kHz): the
        // spread OR the offset from the tone is the movement.
        (highest - lowest).max((mean - 1_000.0).abs())
    };
    let mut both = clean(
        300.0,
        &[(FEEDBACK, 0.0), (WOBBLE, 100.0), (WOBBLE_RATE, 2.0)],
    );
    let (heard, _) = run(both.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(spread_of(&heard, 24_000, 96_000) > 30.0, "no warble");
    let mut feedback_only = clean(
        300.0,
        &[
            (FEEDBACK, 0.0),
            (WOBBLE, 100.0),
            (WOBBLE_RATE, 2.0),
            (WOBBLE_TARGET, 1.0),
        ],
    );
    let (steady, _) = run(feedback_only.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(
        spread_of(&steady, 24_000, 96_000) < 10.0,
        "the first echo warbled"
    );
    // ⚠ And every one of its six shapes moves it, the random ones seeded. ⚠ At 3.3 Hz, so a
    // stepped shape's steps never fall on the measuring windows' own edges.
    for shape in 0..6 {
        let mut spool = clean(
            300.0,
            &[
                (FEEDBACK, 0.0),
                (WOBBLE, 100.0),
                (WOBBLE_RATE, 3.3),
                (WOBBLE_SHAPE, f64::from(shape)),
            ],
        );
        let (heard, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
        let moved = spread_of(&heard, 24_000, 96_000);
        assert!(moved > 10.0, "shape {shape} did not move it: {moved}");
    }
}

#[test]
fn a_saturation_type_in_the_loop_and_at_the_output_bends_what_it_says() {
    // ⛔ The hard limiter: the Saturation control is its threshold, 12 dB down.
    let input = tone(220.0, 0.9, 24_000);
    let mut spool = clean(
        100.0,
        &[(FEEDBACK, 0.0), (SATURATION_TYPE, 6.0), (SATURATION, 12.0)],
    );
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let ceiling = crate::level::from_db(-12.0);
    assert!(
        peak(&left, 12_000, 24_000) <= ceiling + 1e-9,
        "the limiter let it past"
    );
    // ⚠ The output saturation sits after the loop: on the way out only.
    let mut spool = clean(100.0, &[(FEEDBACK, 0.0), (OUTPUT_SATURATION, 18.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let bent = peak(&left, 12_000, 24_000);
    assert!(
        bent < 0.9 * 0.9,
        "the output saturation did nothing: {bent}"
    );
}

#[test]
fn the_cuts_sit_in_the_loop_or_on_the_output() {
    // ⛔ In the loop every repeat goes through the cut again; on the output once.
    let input = {
        let mut signal = tone(200.0, 0.4, 48_000);
        for sample in signal.iter_mut().skip(2_400) {
            *sample = 0.0;
        }
        signal
    };
    let third = |place: f64| {
        let mut spool = clean(
            150.0,
            &[(FEEDBACK, 100.0), (LOW_CUT, 400.0), (CUT_PLACE, place)],
        );
        let output = render(spool.as_mut(), &input, 256);
        rms(&output, 7_200 * 3 + 600, 7_200 * 3 + 2_000)
    };
    assert!(
        third(0.0) < third(1.0) * 0.5,
        "{} vs {}",
        third(0.0),
        third(1.0)
    );
}

#[test]
fn width_echo_level_ducking_and_auto_gain_shape_only_the_echoes() {
    let input = impulse(24_000, 100);
    // ⚠ Width zero: the echoes are mono.
    let mut spool = clean(100.0, &[(FEEDBACK, 0.0), (WIDTH, 0.0)]);
    let silent = vec![0.0; 24_000];
    let (left, right) = run(spool.as_mut(), &input, &silent, 120.0, 256, &[]);
    assert!((peak(&left, 4_890, 4_910) - peak(&right, 4_890, 4_910)).abs() < 1e-12);
    // ⚠ Input and Output act on the echo path: the dry at half mix is untouched.
    let mut spool = clean(100.0, &[(FEEDBACK, 0.0), (INPUT, -12.0), (MIX, 50.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    assert!(
        (left[100] - 0.5).abs() < 1e-9,
        "the dry moved: {}",
        left[100]
    );
    let echo: f64 = left[4_890..4_910].iter().sum();
    assert!(
        (echo - 0.5 * crate::level::from_db(-12.0)).abs() < 1e-6,
        "{echo}"
    );
    // ⚠ Auto gain at 90 % feedback: the echoes brought back by √(1 − 0.81).
    let mut spool = clean(100.0, &[(FEEDBACK, 90.0), (AUTO_GAIN, 1.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let echo: f64 = left[4_890..4_910].iter().sum();
    assert!((echo - 0.19f64.sqrt()).abs() < 1e-3, "{echo}");
    // ⚠ Duck: a loud input pushes the echoes down while it plays.
    let loud = tone(500.0, 0.8, 48_000);
    let mut ducked = clean(100.0, &[(FEEDBACK, 0.0), (DUCK, 24.0)]);
    let mut open = clean(100.0, &[(FEEDBACK, 0.0)]);
    let (a, _) = run(ducked.as_mut(), &loud, &loud, 120.0, 256, &[]);
    let (b, _) = run(open.as_mut(), &loud, &loud, 120.0, 256, &[]);
    assert!(
        rms(&a, 24_000, 48_000) < rms(&b, 24_000, 48_000) * 0.2,
        "no ducking"
    );
}

#[test]
fn prime_spacing_stretches_each_line_by_its_own_prime() {
    let input = impulse(24_000, 100);
    let mut spool = clean(200.0, &[(FEEDBACK, 0.0), (PRIME, 1.0)]);
    let (left, right) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let at = |stretch: f64| 100.0 + 9_600.0 * stretch;
    assert!((moment(&left, at(PRIME_STRETCH[0]), 8) - at(PRIME_STRETCH[0])).abs() < 0.01);
    assert!((moment(&right, at(PRIME_STRETCH[1]), 8) - at(PRIME_STRETCH[1])).abs() < 0.01);
}

#[test]
fn a_drawn_pattern_is_refused_whole_when_it_is_not_one() {
    let mut spool = device("tape_echo");
    assert!(!spool.load_state(b"not json"));
    assert!(spool.recipe_leaves_out().is_none());
    assert!(spool.load_state(br#"{"version":1,"taps":[]}"#));
    assert!(
        spool.recipe_leaves_out().is_none(),
        "an empty pattern is the default"
    );
}

// ─────────────────────────────────────────────────────────────────────────────────────────────
// The other references' voicings
// ─────────────────────────────────────────────────────────────────────────────────────────────

/// The strongest partial of `signal[from..to]` between 100 Hz and 3 kHz, to the hertz.
fn strongest(signal: &[f64], from: usize, to: usize) -> f64 {
    let window = &signal[from..to];
    (100..3_000)
        .map(f64::from)
        .map(|hz| (hz, crate::testing::magnitude_at(window, hz, GATE_RATE)))
        .fold(
            (0.0, 0.0),
            |best, (hz, level)| if level > best.1 { (hz, level) } else { best },
        )
        .0
}

/// A Tape Echo on `style`, quiet, free at `ms`, with `edits` on top.
fn voiced(style: f64, ms: f64, edits: &[(usize, f64)]) -> Box<dyn StockDevice> {
    let mut spool = quiet(ms);
    spool.set_param(STYLE, style);
    for (index, value) in edits {
        spool.set_param(*index, *value);
    }
    spool.settle();
    spool
}

#[test]
fn the_climbing_style_shifts_every_repeat_by_its_hertz() {
    // ⛔ A frequency shifter in the loop (the ONE in `crate::freqshift`): the first repeat 7 Hz up.
    let input = tone(1_000.0, 0.3, 96_000);
    let mut spool = voiced(40.0, 100.0, &[(FEEDBACK, 0.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 256, &[]);
    let pitch = frequency(&left, 24_000, 96_000);
    assert!(
        (pitch - 1_007.0).abs() < 1.0,
        "the first repeat at {pitch} Hz"
    );
}

#[test]
fn the_pitched_styles_shift_in_the_loop_and_stay_on_time() {
    // ⛔ The ONE pitch shifter (`crate::shift`) in the loop: an octave up the first repeat, two
    // the second; a fifth for the ducked one; the reversed one keeps the pitch. ⚠ Within 25 Hz:
    // the shifter's taps slip up to half a cycle at each crossfade, its own sound.
    let burst = {
        let mut signal = tone(440.0, 0.4, 96_000);
        for sample in signal.iter_mut().skip(14_400) {
            *sample = 0.0;
        }
        signal
    };
    let mut spool = voiced(41.0, 400.0, &[(FEEDBACK, 100.0)]);
    let (left, _) = run(spool.as_mut(), &burst, &burst, 120.0, 512, &[]);
    let first = strongest(&left, 19_200 + 3_000, 19_200 + 12_000);
    let second = strongest(&left, 38_400 + 3_000, 38_400 + 12_000);
    assert!(
        (first - 880.0).abs() < 25.0,
        "the octave echo's first at {first}"
    );
    assert!(
        (second - 1_760.0).abs() < 0.04 * 1_760.0,
        "its second at {second}"
    );
    // ⚠ On time: the shifter's half grain taken off the line, so the echo of the burst's start
    // lands where the time puts it (within the grain's own fade-in).
    let onset = left[1_000..]
        .iter()
        .position(|s| s.abs() > 0.05)
        .map(|at| at + 1_000);
    let onset = onset.expect("an echo");
    assert!(
        onset.abs_diff(19_200) < 1_100,
        "the pitched echo began at {onset}"
    );
    let held = tone(1_000.0, 0.4, 48_000);
    let mut fifth = voiced(44.0, 100.0, &[(FEEDBACK, 0.0)]);
    let (left, _) = run(fifth.as_mut(), &held, &held, 120.0, 512, &[]);
    let found = strongest(&left, 12_000, 48_000);
    assert!((found - 1_498.0).abs() < 25.0, "the fifth at {found}");
    let mut backward = voiced(42.0, 100.0, &[(FEEDBACK, 0.0)]);
    let (left, _) = run(backward.as_mut(), &held, &held, 120.0, 512, &[]);
    let found = strongest(&left, 12_000, 48_000);
    // ⚠ Reversed, the grains turn twice as fast, so their crossfades slip twice as often: 4 %.
    assert!(
        (found - 1_000.0).abs() < 40.0,
        "reversed grains moved the pitch to {found}"
    );
    assert!(left.iter().all(|s| s.is_finite()));
}

#[test]
fn a_ducking_voicing_ducks_on_its_own() {
    // ⛔ The ducked fifth's own 9 dB, with the Duck control at zero: the repeats sit lower
    // while the input plays than once it stops.
    let mut input = tone(600.0, 0.5, 72_000);
    for sample in input.iter_mut().skip(48_000) {
        *sample = 0.0;
    }
    let mut spool = voiced(44.0, 300.0, &[(FEEDBACK, 0.0), (DUCK_RELEASE, 10.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 512, &[]);
    let under = rms(&left, 38_000, 47_000);
    let free = rms(&left, 50_000, 61_000);
    let db = crate::level::to_db(under / free.max(1e-12));
    assert!(
        db < -3.0,
        "the repeats under the input were only {db} dB down"
    );
}

#[test]
fn the_phase_echo_moves_its_notches() {
    let input = tone(700.0, 0.5, 192_000);
    let mut spool = voiced(39.0, 50.0, &[(FEEDBACK, 0.0)]);
    let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 512, &[]);
    let levels: Vec<f64> = left[48_000..]
        .chunks(4_000)
        .map(|slice| crate::testing::magnitude_at(slice, 700.0, GATE_RATE))
        .collect();
    let high = levels.iter().copied().fold(0.0_f64, f64::max);
    let low = levels.iter().copied().fold(f64::MAX, f64::min);
    assert!(high - low > 0.05, "the phaser did not move: {low}..{high}");
}

#[test]
fn a_band_outside_the_loop_never_darkens_the_repeats() {
    // ⛔ The bright digital style keeps its band on the way out: its third repeat at 7 kHz is
    // its first less only what its memory's hold takes; the telephone style's band
    // sits in the loop and takes far more.
    let input = {
        let mut signal = tone(7_000.0, 0.3, 96_000);
        for sample in signal.iter_mut().skip(4_800) {
            *sample = 0.0;
        }
        signal
    };
    let fall = |style: f64| {
        let mut spool = voiced(style, 200.0, &[(FEEDBACK, 100.0), (SATURATION_TYPE, 1.0)]);
        let (left, _) = run(spool.as_mut(), &input, &input, 120.0, 512, &[]);
        let at = |repeat: usize| {
            let from = 9_600 * repeat + 800;
            crate::testing::magnitude_at(&left[from..from + 3_200], 7_000.0, GATE_RATE)
        };
        crate::level::to_db(at(3) / at(1))
    };
    let outside = fall(37.0);
    let inside = fall(11.0);
    assert!(
        outside > -3.5,
        "outside the loop it fell {outside} dB in two passes"
    );
    assert!(
        inside < outside - 3.0,
        "inside it fell {inside}, outside {outside}"
    );
}
