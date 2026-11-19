//! `Wavelyne Stutter`'s tests: the random layer it always had, and every step lane, the bank,
//! the locks, the triggers and the seed (TASK-652).

use super::*;
use crate::device::{Place, TimedNote};
use crate::devices::character::test_util::device;
use crate::testing::{magnitude_at, render, sine, GATE_RATE};

/// Samples in a sixteenth at the default 120 BPM.
const SIXTEENTH: usize = 6_000;

/// The device itself, prepared.
fn concrete() -> Stutter {
    let spec = crate::registry::find("stutter").expect("in the roster");
    let mut it = Stutter::new(spec);
    it.prepare(GATE_RATE, 512);
    it
}

/// A device whose random layer is quiet and whose `lane` plays the blocks `blocks` (start, length
/// in steps) of pattern 1, its controls set to `settings`.
fn with_lane(which: usize, blocks: &[(usize, usize)], settings: &[(usize, f64)]) -> Stutter {
    let mut it = concrete();
    it.set_param(DENSITY, 0.0);
    it.set_param(MIX, 100.0);
    for (index, value) in settings {
        it.set_param(*index, *value);
    }
    let mut state = StutterState::default();
    for (start, length) in blocks {
        state.paint(0, which, *start, *length);
    }
    assert!(it.load_state(&state.encode()));
    it.settle();
    it
}

/// A seeded noise, `frames` long.
fn noise(frames: usize, amplitude: f64) -> Vec<f64> {
    let mut dice = rng::stream(9, "test/stutter/noise");
    (0..frames).map(|_| dice.bipolar() * amplitude).collect()
}

/// The largest difference between two takes over `range`.
fn apart(a: &[f64], b: &[f64], range: core::ops::Range<usize>) -> f64 {
    a[range.clone()]
        .iter()
        .zip(&b[range])
        .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
}

/// The root mean square over `range`.
fn rms(signal: &[f64], range: core::ops::Range<usize>) -> f64 {
    let slice = &signal[range];
    #[allow(clippy::cast_precision_loss)]
    let count = slice.len().max(1) as f64;
    (slice.iter().map(|x| x * x).sum::<f64>() / count).sqrt()
}

/// `device` over `input`, in blocks of 128, each block's context from `context` (by block
/// number) and its notes from `notes` (by block number).
fn render_with(
    device: &mut dyn StockDevice,
    input: &[f64],
    rolling: bool,
    notes: &[(usize, NoteMessage)],
) -> Vec<f64> {
    let block = 128;
    let mut out = Vec::with_capacity(input.len());
    let mut scratch = vec![0.0; block * 2];
    for (number, chunk) in input.chunks(block).enumerate() {
        let take = chunk.len();
        scratch[..take].copy_from_slice(chunk);
        scratch[block..block + take].copy_from_slice(chunk);
        let due: Vec<TimedNote> = notes
            .iter()
            .filter(|(at, _)| *at == number)
            .map(|(_, message)| TimedNote {
                frame: 0,
                message: *message,
            })
            .collect();
        let context = Context {
            sample_rate: GATE_RATE,
            rolling,
            ..Context::default()
        };
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &due,
                context,
            };
            device.process(&mut frame);
        }
        out.extend_from_slice(&scratch[..take]);
    }
    out
}

#[test]
fn a_stutter_fires_and_leaves_a_gap() {
    // ⚠ At full density with a short gate the output has to be quieter than the input
    // somewhere — a stutter that never gated would be a delay.
    let input = sine(440.0, 0.5, 48_000, GATE_RATE);
    let mut stutter = device("stutter");
    stutter.set_param(DENSITY, 100.0);
    stutter.set_param(GATE, 30.0);
    stutter.set_param(MIX, 100.0);
    let out = render(stutter.as_mut(), &input, 128);
    let window = 512;
    let mut quietest = f64::INFINITY;
    let mut loudest = 0.0_f64;
    let mut at = 24_000;
    while at + window <= out.len() {
        let peak = out[at..at + window]
            .iter()
            .fold(0.0_f64, |worst, s| worst.max(s.abs()));
        quietest = quietest.min(peak);
        loudest = loudest.max(peak);
        at += window;
    }
    assert!(loudest > 0.1, "the stutter played nothing: {loudest}");
    assert!(
        quietest < loudest * 0.2,
        "the gate left {quietest:.4} against a peak of {loudest:.4}"
    );
}

/// ⛔⛔ **FEINT'S SLICES ARE THE BEATS ITS LABELS NAME.** Asserted against the labels
/// `registry.rs` publishes, not a list retyped here.
#[test]
fn feints_slices_are_the_beats_its_labels_name() {
    let spec = crate::registry::find("stutter").expect("feint is in the roster");
    let slice = spec
        .params
        .iter()
        .find(|param| param.id == "slice")
        .expect("feint has a slice control");
    let named = |label: &str| -> f64 {
        match label {
            "1/4" => 1.0,
            "1/8" => 0.5,
            "1/16" => 0.25,
            "1/32" => 0.125,
            "1/8T" => 1.0 / 3.0,
            "1/16T" => 1.0 / 6.0,
            other => panic!("no beat is written down for the label {other}"),
        }
    };
    assert_eq!(slice.choices.len(), STUTTER_SLICES.len());
    for (at, label) in slice.choices.iter().enumerate() {
        assert!((STUTTER_SLICES[at] - named(label)).abs() < 1e-9, "{label}");
    }
    // ⚠ And the lanes' divisions are the beats theirs name.
    let lanes = &spec.params[STEP_LENGTH];
    assert_eq!(lanes.choices.len(), DIVISIONS.len());
    for (at, label) in lanes.choices.iter().enumerate() {
        if *label == "1 bar" {
            assert!((DIVISIONS[at] - 4.0).abs() < 1e-9);
            continue;
        }
        let (top, rest) = label.split_once('/').expect("a fraction");
        let triplet = rest.ends_with('T');
        let bottom: f64 = rest.trim_end_matches('T').parse().expect("a number");
        let top: f64 = top.parse().expect("a number");
        let beats = 4.0 * top / bottom * if triplet { 2.0 / 3.0 } else { 1.0 };
        assert!((DIVISIONS[at] - beats).abs() < 1e-9, "{label}");
    }
}

#[test]
fn every_control_index_names_the_registrys_control() {
    let spec = crate::registry::find("stutter").expect("in the roster");
    assert_eq!(spec.params.len(), COUNT);
    for (index, id) in [
        (DENSITY, "density"),
        (MIX, "mix"),
        (STEPS, "steps"),
        (SEED, "seed"),
        (REPEAT_SIZE, "repeat_size"),
        (REPEAT_CAPTURE, "repeat_capture"),
        (REVERSE_MODE, "reverse_mode"),
        (GATE_SMOOTH, "gate_smooth"),
        (STOP_CURVE, "stop_curve"),
        (STRETCH_WINDOW, "stretch_window"),
        (SCRATCH_FADER, "scratch_fader"),
        (PITCH_GLIDE, "pitch_glide"),
        (SHUFFLE_REVERSE, "shuffle_reverse"),
        (RING_LFO_AMOUNT, "ring_lfo_amount"),
        (CRUSH_DRIVE, "crush_drive"),
        (DISTORTION_TONE, "distortion_tone"),
        (VOWEL_BLEND, "vowel_blend"),
        (PHASER_DEPTH, "phaser_depth"),
        (MOD_DEPTH, "mod_depth"),
        (DELAY_FEEDBACK, "delay_feedback"),
        (REVERB_DECAY, "reverb_decay"),
        (TUNED_FEEDBACK, "tuned_feedback"),
        (SPECTRAL_SPREAD, "spectral_spread"),
        (LEVEL_LIMITER, "level_limiter"),
        (SCRATCH_POSITION, "scratch_position"),
    ] {
        assert_eq!(spec.params[index].id, id, "index {index}");
    }
    // ⚠ Every lane control belongs to exactly one lane, and every control after the sequencer's
    // belongs to one.
    let mut seen = std::collections::BTreeSet::new();
    for which in 0..LANES {
        for index in lane_controls(which) {
            assert!(seen.insert(*index), "{index} is in two lanes");
        }
    }
    assert_eq!(seen.len(), COUNT - REPEAT_SIZE);
    assert_eq!(spec.params[TUNED_CHORD].choices.len(), CHORDS.len());
    assert_eq!(spec.params[VOWEL].choices.len(), VOWELS.len());
    assert_eq!(spec.params[REPEAT_PATTERN].choices.len(), 9);
}

#[test]
fn the_random_layer_at_seed_zero_is_the_one_it_always_was() {
    // ⛔ Back-compat: with no pattern drawn the lanes never run, and at a Seed of zero the
    // streams are the old ones.
    let it = concrete();
    assert!(!it.any_blocks);
    assert_eq!(it.dice, rng::stream(0, "fx/feint"));
    assert_eq!(Stutter::mixed(0), 0);
    assert_eq!(it.recipe_leaves_out(), None);
}

#[test]
fn a_seed_re_renders_identically_and_another_seed_moves_it() {
    // ⛔⛔ **TASK-652's Verify: a seed re-renders identically** — the random layer and the
    // lanes that draw (the shuffle, the repeat's scatter, the stretch's jitter): the same seed
    // twice is the same bytes; another seed is another take.
    let input = noise(96_000, 0.4);
    let take = |seed: f64| -> Vec<f64> {
        let mut it = concrete();
        it.set_param(DENSITY, 60.0);
        it.set_param(REVERSE, 40.0);
        it.set_param(PITCH, 7.0);
        it.set_param(SHUFFLE_CHANCE, 80.0);
        it.set_param(REPEAT_SCATTER, 100.0);
        it.set_param(STRETCH_JITTER, 100.0);
        it.set_param(SEED, seed);
        let mut state = StutterState::default();
        state.paint(0, lane::SHUFFLE, 0, 4);
        state.paint(0, lane::REPEAT, 4, 4);
        state.paint(0, lane::HALF_TIME, 8, 4);
        assert!(it.load_state(&state.encode()));
        it.reset();
        render(&mut it, &input, 441)
    };
    let first = take(11.0);
    assert_eq!(first, take(11.0));
    assert!(apart(&first, &take(12.0), 0..96_000) > 1e-3);
}

#[test]
fn a_block_is_where_its_start_bit_or_a_gap_says_it_begins() {
    let on = 0b0111_0110;
    let start = 0b0001_0000;
    assert_eq!(block_at(on, start, 0, 16), None);
    assert_eq!(block_at(on, start, 1, 16), Some((1, 2)));
    assert_eq!(block_at(on, start, 2, 16), Some((1, 2)));
    assert_eq!(block_at(on, start, 4, 16), Some((4, 3)));
    assert_eq!(block_at(on, start, 6, 16), Some((4, 3)));
    // ⚠ The pattern's own length cuts a block.
    assert_eq!(block_at(on, start, 4, 5), Some((4, 1)));
    assert_eq!(block_at(on, start, 6, 5), None);
}

#[test]
fn the_editor_paints_fills_clears_copies_randomises_and_mutates() {
    let mut state = StutterState::default();
    state.paint(0, lane::GATE, 2, 3);
    assert_eq!(state.patterns[0].on[lane::GATE], 0b11100);
    assert_eq!(state.patterns[0].start[lane::GATE], 0b00100);
    state.fill(1, lane::RING, 4);
    assert_eq!(state.patterns[1].start[lane::RING].count_ones(), 8);
    state.copy(1, 5);
    assert_eq!(state.patterns[5], state.patterns[1]);
    state.clear(5, lane::RING);
    assert_eq!(state.patterns[5].on[lane::RING], 0);
    // ⛔ Randomise: seeded, at its strength, by its weights.
    let weights = [1_u8; LANES];
    let mut a = StutterState::default();
    let mut b = StutterState::default();
    a.randomise(3, 77, 2, &weights);
    b.randomise(3, 77, 2, &weights);
    assert_eq!(a, b, "one seed, two patterns");
    let lanes_used = a.patterns[3].on.iter().filter(|on| **on != 0).count();
    assert!(
        (1..=2).contains(&lanes_used),
        "{lanes_used} lanes at strength two"
    );
    let mut only_gate = [0_u8; LANES];
    only_gate[lane::GATE] = 1;
    let mut c = StutterState::default();
    c.randomise(0, 5, 3, &only_gate);
    assert!(c.patterns[0]
        .on
        .iter()
        .enumerate()
        .all(|(at, on)| at == lane::GATE || *on == 0));
    let mut d = a.clone();
    d.mutate(3, 9);
    let mut e = a.clone();
    e.mutate(3, 9);
    assert_eq!(d, e, "one seed, two mutations");
}

#[test]
fn the_bank_round_trips_and_a_corrupt_one_is_refused_whole() {
    let mut state = StutterState::default();
    state.paint(2, lane::DELAY, 0, 8);
    state.order.swap(0, 18);
    state.mixers[3] = LaneMixer {
        filter: 2,
        frequency: 400.0,
        q: 2.0,
        mix: 0.5,
        pan: -0.25,
        volume: 1.5,
        timing: 1,
    };
    state.locks.push(StepLock {
        pattern: 2,
        lane: 14,
        step: 0,
        slot: 1,
        source: 6,
        a: 0.5,
        b: 0.25,
        c: 2.0,
    });
    let bytes = state.encode();
    let back = StutterState::decode(&bytes).expect("it reads back");
    assert_eq!(back.patterns, state.patterns);
    assert_eq!(back.order, state.order);
    assert_eq!(back.locks.len(), 1);
    let mut it = concrete();
    assert!(it.load_state(&bytes));
    assert_eq!(it.recipe_leaves_out(), Some("stutterPatterns"));
    let mut doubled = bytes.clone();
    let order_at = 4 + PATTERNS * (4 + LANES * 8);
    doubled[order_at + 1] = doubled[order_at];
    assert!(!it.load_state(&doubled));
    assert!(!it.load_state(&bytes[..bytes.len() - 1]));
    let mut bad_lock = state.clone();
    bad_lock.locks[0].slot = 9;
    assert!(!it.load_state(&bad_lock.encode()));
}

#[test]
fn the_repeat_lane_loops_its_capture() {
    // ⛔ A one-sixteenth loop: its second pass is its first again.
    let input = noise(48_000, 0.4);
    let mut it = with_lane(lane::REPEAT, &[(0, 4)], &[(REPEAT_SIZE, 5.0)]);
    let out = render(&mut it, &input, 128);
    let best = (5_998..=6_002)
        .map(|lag| {
            (SIXTEENTH + 200..2 * SIXTEENTH - 200)
                .map(|t| (out[t] - input[t - lag]).abs())
                .fold(0.0_f64, f64::max)
        })
        .fold(f64::INFINITY, f64::min);
    assert!(best < 1e-6, "the second pass was not the first: {best}");
    // ⚠ After the block it is the input again.
    assert!(apart(&out, &input, 4 * SIXTEENTH + 400..5 * SIXTEENTH) < 1e-9);
}

#[test]
fn the_repeat_decays_ramps_and_runs_backward_when_its_pattern_says() {
    let input = noise(48_000, 0.4);
    let run = |settings: &[(usize, f64)]| -> Vec<f64> {
        let mut it = with_lane(lane::REPEAT, &[(0, 8)], settings);
        render(&mut it, &input, 128)
    };
    let plain = run(&[(REPEAT_SIZE, 7.0)]);
    let decayed = run(&[(REPEAT_SIZE, 7.0), (REPEAT_DECAY, 50.0)]);
    assert!(rms(&decayed, 30_000..46_000) < 0.5 * rms(&plain, 30_000..46_000));
    let backward = run(&[(REPEAT_SIZE, 7.0), (REPEAT_PATTERN, 8.0)]);
    assert!(apart(&plain, &backward, 3_000..46_000) > 0.05);
    let ramped = run(&[(REPEAT_SIZE, 5.0), (REPEAT_END, 8.0)]);
    assert!(apart(&plain, &ramped, 3_000..46_000) > 0.05);
    // ⚠ A whole bar is a division too — the hold that repeats the last bar.
    assert!((division(0) - 4.0).abs() < 1e-12);
    let pitched = run(&[(REPEAT_SIZE, 7.0), (REPEAT_PITCH, 5.0), (REPEAT_SPEED, 1.5)]);
    assert!(apart(&plain, &pitched, 3_000..46_000) > 0.05);
}

#[test]
fn the_reverse_lane_plays_its_segments_backwards() {
    let input = noise(36_000, 0.4);
    let mut it = with_lane(lane::REVERSE, &[(0, 4)], &[(REVERSE_SIZE, 5.0)]);
    let out = render(&mut it, &input, 128);
    let worst = (SIXTEENTH + 200..2 * SIXTEENTH - 200)
        .map(|t| {
            let within = t - SIXTEENTH;
            (out[t] - input[SIXTEENTH - within - 2]).abs()
        })
        .fold(0.0_f64, f64::max);
    assert!(
        worst < 1e-6,
        "the segment did not come back reversed: {worst}"
    );
}

#[test]
fn the_gate_lane_plays_its_sixteen_step_pattern() {
    let input = vec![0.5; 96_000];
    let mut it = with_lane(
        lane::GATE,
        &[(0, 16)],
        &[
            (GATE_PATTERN, 1.0),
            (super::GATE_RATE, 5.0),
            (GATE_SMOOTH, 0.0),
        ],
    );
    let out = render(&mut it, &input, 128);
    assert!(rms(&out, 200..5_800) > 0.45, "the first step was shut");
    assert!(rms(&out, 12_000..90_000) < 1e-9, "the shut steps leaked");
}

#[test]
fn the_tape_stop_lane_slows_to_nothing_and_its_orders_differ() {
    let input = sine(800.0, 0.5, 48_000, GATE_RATE);
    let run = |order: f64| -> Vec<f64> {
        let mut it = with_lane(lane::TAPE_STOP, &[(0, 4)], &[(STOP_ORDER, order)]);
        render(&mut it, &input, 128)
    };
    let stop = run(0.0);
    assert!(rms(&stop, 22_800..23_800) < 0.25 * rms(&stop, 300..2_400));
    let start = run(1.0);
    assert!(rms(&start, 300..2_400) < 0.5 * rms(&start, 21_000..23_800));
    assert!(apart(&run(2.0), &run(3.0), 0..24_000) > 0.05);
}

#[test]
fn half_time_stretches_without_moving_the_pitch() {
    let input = sine(1_000.0, 0.5, 96_000, GATE_RATE);
    let mut it = with_lane(lane::HALF_TIME, &[(0, 16)], &[(STRETCH_SPEED, 0.5)]);
    let out = render(&mut it, &input, 128);
    let kept = magnitude_at(&out[24_000..90_000], 1_000.0, GATE_RATE);
    let halved = magnitude_at(&out[24_000..90_000], 500.0, GATE_RATE);
    assert!(kept > 4.0 * halved, "{kept} at 1 kHz, {halved} at 500 Hz");
    // ⚠ Each of the seven windows is its own.
    let shapes: Vec<f64> = (0..7).map(|shape| window(shape, 0.2)).collect();
    for a in 0..7 {
        for b in a + 1..7 {
            assert!((shapes[a] - shapes[b]).abs() > 1e-6, "windows {a} and {b}");
        }
    }
}

#[test]
fn the_scratch_lane_pulls_the_record_and_its_fader_cuts() {
    let input = sine(500.0, 0.5, 48_000, GATE_RATE);
    let run = |fader: f64| -> Vec<f64> {
        let mut it = with_lane(lane::SCRATCH, &[(0, 4)], &[(SCRATCH_FADER, fader)]);
        render(&mut it, &input, 128)
    };
    let abrupt = run(0.0);
    assert!(apart(&abrupt, &input, 0..24_000) > 0.1);
    assert!(abrupt.iter().all(|x| x.is_finite()));
    assert!(apart(&abrupt, &run(2.0), 0..24_000) > 1e-3);
}

/// `device` over `input` in blocks of 128, the transport rolling at `bpm`.
fn render_at(device: &mut dyn StockDevice, input: &[f64], bpm: f64) -> Vec<f64> {
    let block = 128;
    let mut out = Vec::with_capacity(input.len());
    let mut scratch = vec![0.0; block * 2];
    for chunk in input.chunks(block) {
        let take = chunk.len();
        scratch[..take].copy_from_slice(chunk);
        scratch[block..block + take].copy_from_slice(chunk);
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: bpm,
            rolling: true,
            ..Context::default()
        };
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
        out.extend_from_slice(&scratch[..take]);
    }
    out
}

/// The smallest, over lags `-4 ..= 4`, of the largest difference between `out` from `at` and
/// `input` from `from`, over `span` samples — how nearly `out` there replays `input` there.
fn replays(out: &[f64], at: usize, input: &[f64], from: usize, span: usize) -> f64 {
    (-4_i64..=4)
        .map(|lag| {
            (0..span)
                .map(|k| {
                    #[allow(clippy::cast_possible_wrap, clippy::cast_sign_loss)]
                    let source = (from as i64 + k as i64 + lag) as usize;
                    (out[at + k] - input[source]).abs()
                })
                .fold(0.0_f64, f64::max)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn an_endless_repeat_still_plays_its_first_capture_bars_later() {
    // ⛔ Endless never recaptures: a block four seconds on (longer than any lane's rolling
    // ring) replays the sixteenth the first block caught, not whatever the ring holds by then.
    let input = noise(5 * 48_000, 0.4);
    let mut it = with_lane(
        lane::REPEAT,
        &[(0, 4)],
        &[(STEPS, 32.0), (REPEAT_SIZE, 5.0), (REPEAT_CAPTURE, 1.0)],
    );
    let out = render(&mut it, &input, 128);
    let bar_pair = 32 * SIXTEENTH;
    let worst = replays(&out, bar_pair + 1_000, &input, 1_000, 4_000);
    assert!(
        worst < 1e-6,
        "the second block lost the first capture: {worst}"
    );
}

#[test]
fn a_bar_long_repeat_holds_its_bar_at_a_slow_tempo() {
    // ⛔ At 80 BPM a bar is three seconds, longer than a lane's rolling ring: the repeat holds
    // what it caught, so its second pass is its first bar again, start to end.
    let bar = 144_000;
    let input = noise(2 * bar + 4_000, 0.4);
    let mut it = with_lane(
        lane::REPEAT,
        &[(0, 32)],
        &[(STEPS, 32.0), (REPEAT_SIZE, 0.0)],
    );
    let out = render_at(&mut it, &input, 80.0);
    for from in [2_000, 70_000, 138_000] {
        let worst = replays(&out, bar + from, &input, from, 2_000);
        assert!(
            worst < 1e-6,
            "{from} samples into the bar the repeat read {worst} off"
        );
    }
}

#[test]
fn a_previous_capture_repeats_what_came_before_the_block() {
    // ⛔ Previous: the block replays the sixteenth BEFORE it (the hold that repeats the last
    // bar, at any size), both passes.
    let input = noise(48_000, 0.4);
    let mut it = with_lane(
        lane::REPEAT,
        &[(4, 4)],
        &[(REPEAT_SIZE, 5.0), (REPEAT_CAPTURE, 2.0)],
    );
    let out = render(&mut it, &input, 128);
    let start = 4 * SIXTEENTH;
    for pass in 0..2 {
        let at = start + pass * SIXTEENTH + 500;
        let worst = replays(&out, at, &input, start - SIXTEENTH + 500, 5_000);
        assert!(
            worst < 1e-6,
            "pass {pass} did not replay the sixteenth before: {worst}"
        );
    }
}

#[test]
fn a_manual_scratch_holds_the_record_where_its_position_says() {
    // ⛔ Manual: the record sits where Scratch Position pulls it (a share of Scratch Amount),
    // so a controller or a step lock scratches by hand; at nothing it is the live input.
    let input = noise(48_000, 0.4);
    let run = |position: f64| -> Vec<f64> {
        let mut it = with_lane(
            lane::SCRATCH,
            &[(0, 8)],
            &[
                (SCRATCH_CURVE, 4.0),
                (SCRATCH_AMOUNT, 120.0),
                (SCRATCH_POSITION, position),
            ],
        );
        render(&mut it, &input, 128)
    };
    // 120 ms is 5 760 samples; half of it, and the two the read always keeps.
    let half = run(50.0);
    let worst = replays(&half, 12_000, &input, 12_000 - 2_882, 8_000);
    assert!(worst < 1e-6, "half way back read {worst} off");
    let none = run(0.0);
    let worst = replays(&none, 12_000, &input, 12_000 - 2, 8_000);
    assert!(
        worst < 1e-6,
        "at nothing it read {worst} off the live input"
    );
}

#[test]
fn the_pitch_lane_moves_the_pitch_on_the_splice_engine() {
    let input = sine(500.0, 0.5, 96_000, GATE_RATE);
    let mut it = with_lane(lane::PITCH, &[(0, 16)], &[(PITCH_SHIFT, 12.0)]);
    let out = render(&mut it, &input, 128);
    let up = magnitude_at(&out[24_000..90_000], 1_000.0, GATE_RATE);
    let home = magnitude_at(&out[24_000..90_000], 500.0, GATE_RATE);
    assert!(up > 2.0 * home, "{up} at 1 kHz, {home} at 500 Hz");
}

#[test]
fn the_shuffle_lane_plays_other_slices() {
    let input = noise(48_000, 0.4);
    let mut it = with_lane(
        lane::SHUFFLE,
        &[(4, 4)],
        &[(SHUFFLE_CHANCE, 100.0), (SHUFFLE_REPEAT, 0.0)],
    );
    let out = render(&mut it, &input, 128);
    assert!(apart(&out, &input, 4 * SIXTEENTH + 600..8 * SIXTEENTH - 600) > 0.1);
    assert!(apart(&out, &input, 0..4 * SIXTEENTH - 200) < 1e-9);
}

#[test]
fn the_ring_lane_modulates_with_its_carrier() {
    let input = sine(1_000.0, 0.5, 48_000, GATE_RATE);
    let mut it = with_lane(
        lane::RING,
        &[(0, 8)],
        &[(RING_FREQUENCY, 100.0), (RING_DEPTH, 100.0)],
    );
    let out = render(&mut it, &input, 128);
    let carrier_hz = magnitude_at(&out[2_400..45_600], 1_000.0, GATE_RATE);
    let side = magnitude_at(&out[2_400..45_600], 1_100.0, GATE_RATE);
    assert!(
        side > 5.0 * carrier_hz,
        "{side} at 1.1 kHz, {carrier_hz} at 1 kHz"
    );
    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
        assert!((carrier(a, 0.2) - carrier(b, 0.2)).abs() > 1e-3);
    }
}

#[test]
fn the_crush_lane_steps_the_signal() {
    let input = sine(300.0, 0.5, 24_000, GATE_RATE);
    let mut it = with_lane(
        lane::CRUSH,
        &[(0, 4)],
        &[(CRUSH_BITS, 4.0), (CRUSH_RATE, 48_000.0)],
    );
    let out = render(&mut it, &input, 128);
    let step = 1.0 / 8.0;
    let off = out[400..23_000]
        .iter()
        .filter(|sample| ((*sample / step) - (*sample / step).round()).abs() > 1e-6)
        .count();
    assert_eq!(off, 0, "{off} samples off the grid");
}

#[test]
fn the_distortion_lane_adds_harmonics_by_its_curve() {
    let input = sine(200.0, 0.5, 48_000, GATE_RATE);
    let run = |mode: f64| -> Vec<f64> {
        let mut it = with_lane(
            lane::DISTORTION,
            &[(0, 8)],
            &[
                (DISTORTION_MODE, mode),
                (DISTORTION_DRIVE, 24.0),
                (DISTORTION_TONE, 20_000.0),
            ],
        );
        render(&mut it, &input, 128)
    };
    let clipped = run(0.0);
    assert!(magnitude_at(&clipped[2_400..45_600], 600.0, GATE_RATE) > 0.05);
    for (a, b) in [(0.0, 1.0), (1.0, 2.0), (2.0, 3.0)] {
        assert!(apart(&run(a), &run(b), 2_400..45_600) > 1e-3);
    }
}

#[test]
fn the_filter_lane_is_oscillates_filter_and_its_vowels() {
    let input = sine(5_000.0, 0.5, 48_000, GATE_RATE);
    let mut it = with_lane(
        lane::FILTER,
        &[(0, 8)],
        &[(LANE_CUTOFF, 200.0), (LANE_FILTER_TYPE, 0.0)],
    );
    let out = render(&mut it, &input, 128);
    assert!(rms(&out, 12_000..45_000) < 0.1 * rms(&input, 12_000..45_000));
    let mut voiced = with_lane(lane::FILTER, &[(0, 8)], &[(VOWEL_BLEND, 100.0)]);
    let low = sine(800.0, 0.5, 48_000, GATE_RATE);
    let ah = render(&mut voiced, &low, 128);
    let mut ee = with_lane(
        lane::FILTER,
        &[(0, 8)],
        &[(VOWEL_BLEND, 100.0), (VOWEL, 2.0)],
    );
    assert!(apart(&ah, &render(&mut ee, &low, 128), 12_000..45_000) > 0.01);
}

#[test]
fn the_hosted_lanes_change_the_sound() {
    let input = noise(48_000, 0.3);
    for (which, settings) in [
        (lane::PHASER, vec![(PHASER_DEPTH, 100.0)]),
        (lane::MODULATION, vec![(MOD_MODE, 0.0)]),
        (lane::MODULATION, vec![(MOD_MODE, 1.0)]),
    ] {
        let mut it = with_lane(which, &[(0, 8)], &settings);
        let out = render(&mut it, &input, 128);
        assert!(
            apart(&out, &input, 6_000..40_000) > 0.01,
            "lane {which} changed nothing"
        );
    }
}

#[test]
fn the_delay_and_reverb_lanes_ring_past_their_blocks() {
    let mut click = vec![0.0; 48_000];
    click[100] = 1.0;
    let mut delay = with_lane(
        lane::DELAY,
        &[(0, 1)],
        &[(DELAY_TIME, 250.0), (DELAY_FEEDBACK, 30.0)],
    );
    let echoed = render(&mut delay, &click, 128);
    assert!(
        rms(&echoed, 11_800..13_000) > 0.005,
        "no echo after the block"
    );
    assert!(rms(&echoed, 7_000..11_500) < rms(&echoed, 11_800..13_000));
    let mut reverb = with_lane(lane::REVERB, &[(0, 1)], &[]);
    let tail = render(&mut reverb, &click, 128);
    assert!(rms(&tail, 8_000..20_000) > 1e-4, "no tail after the block");
}

#[test]
fn the_tuned_lane_rings_at_its_note() {
    let input = noise(48_000, 0.2);
    let mut it = with_lane(
        lane::TUNED,
        &[(0, 8)],
        &[
            (TUNED_NOTE, 57.0),
            (TUNED_CHORD, 0.0),
            (TUNED_FEEDBACK, 95.0),
        ],
    );
    let out = render(&mut it, &input, 128);
    let wet: Vec<f64> = out.iter().zip(&input).map(|(o, i)| o - i).collect();
    let at_note = magnitude_at(&wet[6_000..44_000], 220.0, GATE_RATE);
    let off_note = magnitude_at(&wet[6_000..44_000], 300.0, GATE_RATE);
    assert!(
        at_note > 3.0 * off_note,
        "{at_note} at 220 Hz, {off_note} at 300 Hz"
    );
}

#[test]
fn the_spectral_lane_answers_with_filtered_lines() {
    let mut click = vec![0.0; 48_000];
    click[100] = 1.0;
    let mut it = with_lane(lane::SPECTRAL, &[(0, 1)], &[(SPECTRAL_TIME, 200.0)]);
    let out = render(&mut it, &click, 128);
    assert!(
        rms(&out, 1_200..12_000) > 1e-4,
        "the lines answered nothing"
    );
    let mut falling = with_lane(
        lane::SPECTRAL,
        &[(0, 1)],
        &[(SPECTRAL_TIME, 200.0), (SPECTRAL_SPREAD, 1.0)],
    );
    assert!(apart(&out, &render(&mut falling, &click, 128), 1_200..12_000) > 1e-4);
}

#[test]
fn the_level_lane_sets_volume_pan_width_and_limits() {
    let input = vec![0.8; 24_000];
    let mut it = with_lane(lane::LEVEL, &[(0, 4)], &[(LEVEL_VOLUME, 50.0)]);
    let out = render(&mut it, &input, 128);
    assert!((out[12_000] - 0.4).abs() < 1e-9, "{}", out[12_000]);
    let mut limited = with_lane(
        lane::LEVEL,
        &[(0, 4)],
        &[(LEVEL_GAIN, 12.0), (LEVEL_LIMITER, 1.0)],
    );
    let out = render(&mut limited, &input, 128);
    assert!(out[12_000].abs() <= 1.0 + 1e-6, "{}", out[12_000]);
}

#[test]
fn the_lane_order_is_heard() {
    let input = sine(300.0, 0.7, 24_000, GATE_RATE);
    let run = |swap: bool| -> Vec<f64> {
        let mut it = concrete();
        it.set_param(DENSITY, 0.0);
        it.set_param(CRUSH_BITS, 3.0);
        it.set_param(CRUSH_RATE, 48_000.0);
        it.set_param(LEVEL_VOLUME, 30.0);
        let mut state = StutterState::default();
        state.paint(0, lane::CRUSH, 0, 4);
        state.paint(0, lane::LEVEL, 0, 4);
        if swap {
            state.order.swap(lane::CRUSH, lane::LEVEL);
        }
        assert!(it.load_state(&state.encode()));
        render(&mut it, &input, 128)
    };
    assert!(apart(&run(false), &run(true), 400..23_000) > 1e-3);
}

#[test]
fn a_lanes_mixer_blends_filters_and_places_it() {
    let input = vec![0.8; 24_000];
    let run = |mixer: LaneMixer| -> Vec<f64> {
        let mut it = concrete();
        it.set_param(DENSITY, 0.0);
        it.set_param(LEVEL_VOLUME, 50.0);
        let mut state = StutterState::default();
        state.paint(0, lane::LEVEL, 0, 4);
        state.mixers[lane::LEVEL] = mixer;
        assert!(it.load_state(&state.encode()));
        render(&mut it, &input, 128)
    };
    let none = run(LaneMixer {
        mix: 0.0,
        ..LaneMixer::default()
    });
    assert!((none[12_000] - 0.8).abs() < 1e-9);
    let doubled = run(LaneMixer {
        volume: 2.0,
        ..LaneMixer::default()
    });
    assert!((doubled[12_000] - 0.8).abs() < 1e-9);
    let filtered = run(LaneMixer {
        filter: 2,
        frequency: 1_000.0,
        ..LaneMixer::default()
    });
    assert!(
        filtered[12_000].abs() < 0.01,
        "a high-pass let the DC through"
    );
}

#[test]
fn a_step_lock_moves_its_lanes_control_on_its_step_only() {
    let input = vec![0.8; 48_000];
    let mut it = concrete();
    it.set_param(DENSITY, 0.0);
    let mut state = StutterState::default();
    state.paint(0, lane::LEVEL, 0, 2);
    state.paint(0, lane::LEVEL, 4, 2);
    state.locks.push(StepLock {
        pattern: 0,
        lane: u8::try_from(lane::LEVEL).expect("a lane"),
        step: 0,
        slot: 0,
        source: 0,
        a: 0.0,
        b: 0.0,
        c: 1.0,
    });
    assert!(it.load_state(&state.encode()));
    let out = render(&mut it, &input, 128);
    assert!(out[6_000].abs() < 1e-9, "the locked step was not silenced");
    assert!(
        (out[30_000] - 0.8).abs() < 1e-9,
        "the unlocked block was moved"
    );
}

#[test]
fn every_lock_source_has_its_own_shape() {
    let lock = |source: u8| StepLock {
        pattern: 0,
        lane: 0,
        step: 0,
        slot: 0,
        source,
        a: 0.8,
        b: 0.2,
        c: 2.0,
    };
    let curves: Vec<Vec<f64>> = (0..LOCK_SOURCES)
        .map(|source| {
            (0..32)
                .map(|n| lock_value(&lock(source), f64::from(n) / 32.0, 0.1))
                .collect()
        })
        .collect();
    for a in 0..curves.len() {
        assert!(curves[a].iter().all(|v| (0.0..=1.0).contains(v)));
        for b in a + 1..curves.len() {
            assert!(
                apart(&curves[a], &curves[b], 0..32) > 1e-3,
                "sources {a} and {b}"
            );
        }
    }
}

#[test]
fn the_triggers_follow_the_host_a_held_note_a_latched_one_or_nothing() {
    let input = vec![0.8; 48_000];
    let build = |trigger: f64| -> Stutter {
        let mut it = concrete();
        it.set_param(DENSITY, 0.0);
        it.set_param(LEVEL_VOLUME, 0.0);
        it.set_param(TRIGGER, trigger);
        let mut state = StutterState::default();
        state.paint(0, lane::LEVEL, 0, 16);
        assert!(it.load_state(&state.encode()));
        it
    };
    let silenced = |out: &[f64], at: usize| out[at].abs() < 1e-9;
    // Host: rolling plays, stopped does not.
    assert!(silenced(
        &render_with(&mut build(0.0), &input, true, &[]),
        24_000
    ));
    assert!(!silenced(
        &render_with(&mut build(0.0), &input, false, &[]),
        24_000
    ));
    // Free: plays stopped.
    assert!(silenced(
        &render_with(&mut build(3.0), &input, false, &[]),
        24_000
    ));
    // Held: only while the note is down.
    let on = NoteMessage::On {
        note: 36,
        velocity: 1.0,
        place: Place::CENTRE,
    };
    let off = NoteMessage::Off {
        note: 36,
        velocity: 0.5,
    };
    let held = render_with(&mut build(1.0), &input, true, &[(50, on), (150, off)]);
    assert!(!silenced(&held, 3_000));
    assert!(silenced(&held, 12_000));
    assert!(!silenced(&held, 30_000));
    // Latched: one pass from the note.
    let mut latched = build(2.0);
    latched.set_param(STEPS, 2.0);
    latched.settle();
    let out = render_with(&mut latched, &input, true, &[(10, on)]);
    assert!(silenced(&out, 1_280 + 3_000));
    assert!(!silenced(&out, 1_280 + 14_000));
}

#[test]
fn a_note_in_the_pattern_octave_picks_its_pattern() {
    let input = vec![0.8; 24_000];
    let mut it = concrete();
    it.set_param(DENSITY, 0.0);
    it.set_param(LEVEL_VOLUME, 0.0);
    let mut state = StutterState::default();
    state.paint(4, lane::LEVEL, 0, 16);
    assert!(it.load_state(&state.encode()));
    let pick = NoteMessage::On {
        note: 36 + 4,
        velocity: 1.0,
        place: Place::CENTRE,
    };
    let out = render_with(&mut it, &input, true, &[(0, pick)]);
    assert!(out[12_000].abs() < 1e-9, "the fifth pattern did not play");
    assert_eq!(it.pattern(), 4);
}

#[test]
fn the_mix_laws_and_the_master_pan_and_level() {
    let input = sine(300.0, 0.5, 24_000, GATE_RATE);
    let run = |law: f64, mix: f64| -> Vec<f64> {
        let mut it = device("stutter");
        it.set_param(DENSITY, 100.0);
        it.set_param(GATE, 50.0);
        it.set_param(MIX_LAW, law);
        it.set_param(MIX, mix);
        it.settle();
        render(it.as_mut(), &input, 128)
    };
    for a in 0..4 {
        for b in a + 1..4 {
            assert!(
                apart(
                    &run(f64::from(a), 50.0),
                    &run(f64::from(b), 50.0),
                    0..24_000
                ) > 1e-3,
                "laws {a} and {b}"
            );
        }
    }
    // ⚠ Wet only at no mix is silence; dry plus wet at no mix is the dry.
    assert!(apart(&run(3.0, 0.0), &vec![0.0; 24_000], 0..24_000) < 1e-12);
    assert!(apart(&run(2.0, 0.0), &input, 0..24_000) < 1e-12);
    let mut quiet = device("stutter");
    quiet.set_param(DENSITY, 0.0);
    quiet.set_param(OUTPUT, -6.0);
    quiet.set_param(PAN, 100.0);
    quiet.settle();
    let (left, right) = crate::testing::render_stereo(quiet.as_mut(), &input, &input, 128);
    assert!(
        left.iter().all(|x| x.abs() < 1e-12),
        "panned right, the left still played"
    );
    assert!((rms(&right, 0..24_000) - 0.5 * rms(&input, 0..24_000)).abs() < 0.01);
}

#[test]
fn a_live_note_starts_its_pattern_on_the_nearest_step() {
    // ⛔ Live notes are quantised: a held note a little after a step, or a little before one,
    // starts the pattern on the nearest step of the grid — never between two — and one a hair
    // early plays that step from its top.
    let on = NoteMessage::On {
        note: 36,
        velocity: 1.0,
        place: Place::CENTRE,
    };
    // A sixteenth is a quarter of a quarter note; block 50 begins 0.267 in, block 46 0.245 in.
    for block in [50, 46] {
        let mut it = concrete();
        it.set_param(TRIGGER, 1.0);
        let _ = render_with(&mut it, &vec![0.0; (block + 1) * 128], true, &[(block, on)]);
        let origin = it.origin.expect("a held note");
        assert!(
            (origin - 0.25).abs() < 1e-12,
            "block {block} began the pattern at {origin}"
        );
    }
    let mut it = concrete();
    it.set_param(TRIGGER, 1.0);
    let _ = render_with(&mut it, &vec![0.0; 47 * 128], true, &[(46, on)]);
    let (step, local, _) = it.position(0.246, true).expect("held");
    assert_eq!(step, 0);
    assert!(
        local.abs() < 1e-12,
        "an early note began its step {local} in"
    );
}

#[test]
fn the_swing_moves_every_second_step() {
    let it = {
        let mut it = concrete();
        it.set_param(SWING, 100.0);
        it
    };
    let (step, _, _) = it.position(0.26, true).expect("rolling");
    assert_eq!(step, 0, "a swung second step started on time");
    let (step, _, _) = it.position(0.36, true).expect("rolling");
    assert_eq!(step, 1);
}

#[test]
fn its_readings_say_where_the_pattern_is() {
    let mut it = with_lane(lane::LEVEL, &[(0, 16)], &[]);
    let _ = render(&mut it, &vec![0.5; 12_300], 123);
    let mut out = [0.0_f32; READINGS];
    assert!(it.readings(&mut out));
    assert!((out[0] - 2.0).abs() < 1e-6, "{}", out[0]);
    assert!((out[1] - 1.0).abs() < 1e-6, "{}", out[1]);
    assert!(
        (out[face::reading::PLACED] - 1.0).abs() < 1e-6,
        "rolling, it is placed"
    );
}

/// ⛔ TASK-654: an empty pattern still runs on the clock — the face's playhead crosses it while a
/// producer paints the first block.
#[test]
fn an_empty_pattern_is_placed_and_its_step_moves() {
    let mut it = with_lane(lane::LEVEL, &[], &[]);
    let _ = render(&mut it, &vec![0.5; 12_300], 123);
    let mut out = [0.0_f32; READINGS];
    assert!(it.readings(&mut out));
    assert!(
        (out[face::reading::PLACED] - 1.0).abs() < 1e-6,
        "{}",
        out[face::reading::PLACED]
    );
    assert!(
        (out[face::reading::STEP] - 2.0).abs() < 1e-6,
        "{}",
        out[face::reading::STEP]
    );
    assert!(out[face::reading::LANES_PLAYING].abs() < 1e-6);
}

/// ⛔ TASK-654: a stopped transport is not a pattern on its first step — the face draws no
/// playhead from it.
#[test]
fn a_stopped_pattern_is_not_placed() {
    let mut it = with_lane(lane::LEVEL, &[(0, 16)], &[]);
    let _ = render_with(&mut it, &vec![0.5; 12_300], false, &[]);
    let mut out = [0.0_f32; READINGS];
    assert!(it.readings(&mut out));
    assert!(
        out[face::reading::PLACED].abs() < 1e-6,
        "{}",
        out[face::reading::PLACED]
    );
    assert!(out[face::reading::STEP].abs() < 1e-6);
}

/// The drum phrase, both sides: what the Stutter's library is heard through
/// ([`crate::factory::Category::Drums`]).
fn drum_phrase() -> (Vec<f64>, Vec<f64>) {
    crate::factory::phrase::of(crate::factory::Category::Drums, GATE_RATE)
}

/// Integrated loudness of a stereo take, LUFS (the gate's own meter).
fn lufs_of(left: &[f64], right: &[f64]) -> f64 {
    crate::factory::gate::lufs(
        &crate::factory::gate::Rendered {
            left: left.to_vec(),
            right: right.to_vec(),
        },
        GATE_RATE,
    )
}

/// ⛔⛔ **The spectral lane can never run away, and its tail always dies** (TASK-653's fault).
/// ▶ Its band-passes peaked at their Q (+15.6 dB), so the loop passed unity at ordinary Feedback
/// and rang against the loop's bound: about +40 LU, +20 dBFS peaks, on the drum phrase. ⛔ Now,
/// at every Feedback from none to its most, one line to thirty-two, rising, falling or scattered,
/// short or long, a burst is answered no louder than twice (+6 dB) the burst's own peak, and once
/// the burst has stopped the tail's last half-second is at least 3 dB under its first.
#[test]
fn the_spectral_lane_never_runs_away_and_its_tail_dies() {
    let burst = 48_000;
    let mut input = noise(burst, 0.3);
    input.resize(4 * 48_000, 0.0);
    let loudest_in = input.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
    let mut cases = Vec::new();
    for lines in [1.0, 2.0, 4.0, 8.0, 32.0] {
        for (spread, seed) in [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 7.0)] {
            for time in [20.0, 150.0] {
                for feedback in [0.0, 25.0, 50.0, 75.0, 90.0, 95.0] {
                    cases.push((lines, spread, seed, time, feedback));
                }
            }
        }
    }
    let failures = crate::testing::in_parallel(&cases, |&(lines, spread, seed, time, feedback)| {
        let mut it = with_lane(
            lane::SPECTRAL,
            &[(0, 16)],
            &[
                (SPECTRAL_LINES, lines),
                (SPECTRAL_SPREAD, spread),
                (SEED, seed),
                (SPECTRAL_TIME, time),
                (SPECTRAL_FEEDBACK, feedback),
            ],
        );
        let out = render(&mut it, &input, 128);
        let wet: Vec<f64> = out.iter().zip(&input).map(|(o, i)| o - i).collect();
        let loudest = wet.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
        let first = rms(&wet, burst + 2_400..burst + 26_400);
        let last = rms(&wet, wet.len() - 24_000..wet.len());
        let what = format!(
            "{lines} lines, spread {spread}, seed {seed}, {time} ms, feedback {feedback} %"
        );
        if !loudest.is_finite() || loudest > 2.0 * loudest_in {
            Some(format!(
                "{what}: answered {:+.1} dB over the burst's peak",
                db(loudest / loudest_in)
            ))
        } else if last > first * 10f64.powf(-3.0 / 20.0) && last > 1e-9 {
            Some(format!(
                "{what}: the tail did not die ({:.2e} after the burst, {:.2e} at the end)",
                first, last
            ))
        } else {
            None
        }
    });
    assert!(
        failures.is_empty(),
        "{} of {} settings ran away:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// ⛔ **The spectral lane at its defaults is a send at a sane level** — its answer on the drum
/// phrase sits under the phrase, never over it.
#[test]
fn the_spectral_lane_at_its_defaults_sits_under_the_phrase() {
    let (left, right) = drum_phrase();
    let mut it = with_lane(lane::SPECTRAL, &[(0, 16)], &[]);
    let (out_l, out_r) = crate::testing::render_stereo(&mut it, &left, &right, 128);
    let wet_l: Vec<f64> = out_l.iter().zip(&left).map(|(o, i)| o - i).collect();
    let wet_r: Vec<f64> = out_r.iter().zip(&right).map(|(o, i)| o - i).collect();
    let dry = lufs_of(&left, &right);
    let wet = lufs_of(&wet_l, &wet_r);
    assert!(
        wet < dry,
        "the lines answered at {wet:.1} LUFS over a {dry:.1} LUFS phrase"
    );
    let whole = lufs_of(&out_l, &out_r);
    assert!(
        whole - dry < 3.0,
        "with its lines the phrase is {:+.1} LU",
        whole - dry
    );
}

/// Each vowel at full blend over `phrase`, its loudness against the phrase's own, LU.
fn vowels_over((left, right): (Vec<f64>, Vec<f64>)) -> Vec<f64> {
    let dry = lufs_of(&left, &right);
    (0..VOWELS.len())
        .map(|vowel| {
            #[allow(clippy::cast_precision_loss)]
            let mut it = with_lane(
                lane::FILTER,
                &[(0, 16)],
                &[(VOWEL_BLEND, 100.0), (VOWEL, vowel as f64)],
            );
            let (out_l, out_r) = crate::testing::render_stereo(&mut it, &left, &right, 128);
            lufs_of(&out_l, &out_r) - dry
        })
        .collect()
}

/// Each vowel's offset, for a message.
fn named(heard: &[f64]) -> String {
    heard
        .iter()
        .enumerate()
        .map(|(vowel, lu)| format!("{vowel}: {lu:+.1}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// ⛔⛔ **A vowel sits at the level of what it filters** (TASK-653's fault). ▶ Three band-passes
/// that peaked at their Q, weighted ×3, put the vowels about 12.5 LU over pink noise, and from
/// +1.7 to +11.6 LU over the drum phrase, +7.8 to +14.9 over the mix, +12.3 to +24.6 over a sung
/// line. ⛔ Now, over the drum phrase, a mix, a sung line and the stereo phrase, the default
/// vowel at full blend sits within 1 LU of the dry and every vowel within 2.
#[test]
fn a_vowel_sits_at_the_level_of_what_it_filters() {
    use crate::factory::{phrase, Category};
    for (name, dry) in [
        ("drum", drum_phrase()),
        ("mix", phrase::of(Category::Mix, GATE_RATE)),
        ("sung", phrase::of(Category::Vocal, GATE_RATE)),
        ("stereo", phrase::of(Category::Stereo, GATE_RATE)),
    ] {
        let heard = vowels_over(dry);
        assert!(
            heard[0].abs() <= 1.0,
            "the default vowel over the {name} phrase: {}",
            named(&heard)
        );
        assert!(
            heard.iter().all(|lu| lu.abs() <= 2.0),
            "every vowel over the {name} phrase: {}",
            named(&heard)
        );
    }
}

/// ⛔⛔ **A tone on a vowel's own formant is never louder than it came in** (TASK-653's fault). ▶
/// It was the worst case: "Ah"'s first formant peaked at 8, weighted ×3 — a tone on it came out
/// 24 times (+27.6 dB) its level. ⛔ Now, from its first frame, no sample is over twice (+6 dB)
/// the tone's peak, and once it has settled the vowel is within 1 dB of the tone.
#[test]
fn a_tone_on_a_vowels_own_formant_is_never_louder_than_it_came_in() {
    let tone = sine(800.0, 0.5, 96_000, GATE_RATE);
    let mut it = with_lane(lane::FILTER, &[(0, 16)], &[(VOWEL_BLEND, 100.0)]);
    let out = render(&mut it, &tone, 128);
    let loudest = out.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
    assert!(loudest <= 1.0 + 1e-9, "the tone came out at {loudest}");
    let settled = db(rms(&out, 72_000..96_000) / rms(&tone, 72_000..96_000));
    assert!(settled.abs() <= 1.0, "settled at {settled:+.2} dB");
}

/// Decibels of an amplitude ratio.
fn db(ratio: f64) -> f64 {
    20.0 * ratio.abs().max(1e-12).log10()
}

/// ⛔ Review of M13 (slice 6): **a pattern copied onto itself keeps its locks** — the copy
/// dropped the target's locks before reading the source's, and they were the same ones.
#[test]
fn a_pattern_copied_onto_itself_keeps_its_locks() {
    let mut state = StutterState::default();
    state.locks.push(StepLock {
        pattern: 1,
        lane: 0,
        step: 3,
        slot: 0,
        source: 0,
        a: 0.5,
        b: 0.5,
        c: 1.0,
    });
    let before = state.clone();
    state.copy(1, 1);
    assert_eq!(state, before, "copying pattern 1 onto itself changed it");
}

/// ⛔ TASK-679F, part 2: the census weighed every lane's ring in every Stutter (20 MB) whether or
/// not a pattern ever played the lane. A lane holds a ring only while some pattern plays it.
#[test]
fn a_lane_no_pattern_plays_holds_no_ring() {
    use crate::device::StockDevice;
    let spec = crate::registry::find("stutter").expect("in the roster");
    let mut device = Stutter::new(spec);
    device.prepare(48_000.0, 512);
    let held = |device: &Stutter| -> Vec<usize> {
        device
            .lanes
            .rings
            .iter()
            .map(|ring| ring[0].len())
            .collect()
    };
    assert!(
        held(&device).iter().all(|length| *length < 1_000),
        "an empty bank keeps rings: {:?}",
        held(&device)
    );
    // A block on the Reverse lane: its ring is built (off the audio thread), the rest stay tokens.
    let mut state = StutterState::default();
    state.paint(0, lane::REVERSE, 0, 4);
    assert!(device.load_state(&state.encode()));
    let reverse = CAPTURING
        .iter()
        .position(|which| *which == lane::REVERSE)
        .expect("a capturing lane");
    for (at, length) in held(&device).iter().enumerate() {
        if at == reverse {
            assert!(*length >= 120_000, "the Reverse lane's ring: {length}");
        } else {
            assert!(*length < 1_000, "lane {at} keeps a ring of {length}");
        }
    }
    // And played again with the block gone, it gives the ring back.
    assert!(device.load_state(&StutterState::default().encode()));
    assert!(held(&device).iter().all(|length| *length < 1_000));
}
