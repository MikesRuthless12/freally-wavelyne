//! ⛔ `Wavelyne Echo Reverb`'s own gates — TASK-651's *Verify* and every feature it builds.

use super::*;
use crate::device::{Block, Context};
use crate::registry;
use crate::testing::{magnitude_at, GATE_RATE};

/// The rate everything here runs at.
const RATE: f64 = GATE_RATE;

/// A frame count from seconds.
fn frames(seconds: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * RATE).round() as usize;
    frames
}

/// ⛔ The Mode control's value for the mode called `name`.
fn mode(name: &str) -> f64 {
    let spec = registry::find("echo_reverb").expect("on the roster");
    let at = spec.params[MODE]
        .choices
        .iter()
        .position(|choice| *choice == name)
        .unwrap_or_else(|| panic!("no mode called {name}"));
    #[allow(clippy::cast_precision_loss)]
    let at = at as f64;
    at
}

/// The device, built as the engine builds one, with `settings` saved on it.
fn device(settings: &[(usize, f64)]) -> Box<dyn StockDevice> {
    registry::build_with("echo_reverb", settings, RATE, 512).expect("it builds")
}

/// ⛔ A clean echo: everything off that would smear or move one, the cuts wide open, all
/// wet. `extra` goes on top.
fn clean(extra: &[(usize, f64)]) -> Vec<(usize, f64)> {
    let mut settings = vec![
        (MIX, 100.0),
        (WARP, 0.0),
        (DENSITY, 0.0),
        (MOD_DEPTH, 0.0),
        (LOW_CUT, 10.0),
        (HIGH_CUT, 20_000.0),
    ];
    settings.extend_from_slice(extra);
    settings
}

/// ⛔ `left` and `right` through `device` in 480-frame blocks at `tempo`, `before` handed the
/// device and the frame each block starts on.
fn play(
    device: &mut dyn StockDevice,
    left: &[f64],
    right: &[f64],
    tempo: f64,
    mut before: impl FnMut(&mut dyn StockDevice, usize),
) -> (Vec<f64>, Vec<f64>) {
    const BLOCK: usize = 480;
    let context = Context {
        sample_rate: RATE,
        tempo_bpm: tempo,
        rolling: true,
        ..Context::default()
    };
    let total = left.len().min(right.len());
    let mut lanes = vec![0.0_f64; BLOCK * CHANNELS];
    let (mut out_left, mut out_right) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let mut at = 0;
    while at < total {
        before(device, at);
        let take = BLOCK.min(total - at);
        lanes[..take].copy_from_slice(&left[at..at + take]);
        lanes[BLOCK..BLOCK + take].copy_from_slice(&right[at..at + take]);
        {
            let (head, rest) = lanes.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut block);
        }
        out_left.extend_from_slice(&lanes[..take]);
        out_right.extend_from_slice(&lanes[BLOCK..BLOCK + take]);
        at += take;
    }
    (out_left, out_right)
}

/// [`play`] at 120 BPM with nothing moved.
fn hear(device: &mut dyn StockDevice, left: &[f64], right: &[f64]) -> (Vec<f64>, Vec<f64>) {
    play(device, left, right, 120.0, |_, _| {})
}

/// One sample of `height` at frame 0, then `length` frames of silence.
fn impulse(length: usize, height: f64) -> Vec<f64> {
    let mut signal = vec![0.0; length];
    signal[0] = height;
    signal
}

/// Seeded noise at `amplitude` for `length` frames, then `silence` frames of nothing.
fn noise(length: usize, amplitude: f64, silence: usize, domain: &str) -> Vec<f64> {
    let mut stream = crate::rng::stream(651, domain);
    (0..length + silence)
        .map(|n| {
            if n < length {
                amplitude * stream.bipolar()
            } else {
                0.0
            }
        })
        .collect()
}

/// A sine at `freq` and `amplitude` for `length` frames, then `silence` frames of nothing.
fn tone(freq: f64, amplitude: f64, length: usize, silence: usize) -> Vec<f64> {
    (0..length + silence)
        .map(|n| {
            if n < length {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                amplitude * (core::f64::consts::TAU * freq * at).sin()
            } else {
                0.0
            }
        })
        .collect()
}

/// The sum of squares of `samples`.
fn energy(samples: &[f64]) -> f64 {
    samples.iter().map(|sample| sample * sample).sum()
}

/// The energy of `samples` in each whole `window`.
fn energies(samples: &[f64], window: usize) -> Vec<f64> {
    samples.chunks_exact(window).map(energy).collect()
}

/// Decibels of a ratio of energies.
fn db(ratio: f64) -> f64 {
    10.0 * ratio.max(1e-300).log10()
}

/// The first frame whose magnitude passes `threshold`.
fn first_past(samples: &[f64], threshold: f64) -> Option<usize> {
    samples.iter().position(|sample| sample.abs() > threshold)
}

// ─── The controls ───────────────────────────────────────────────────────────────────────────

#[test]
fn the_control_indices_name_the_controls_the_registry_has() {
    let spec = registry::find("echo_reverb").expect("on the roster");
    assert_eq!(spec.params.len(), COUNT);
    for (index, id) in [
        (MODE, "mode"),
        (MIX, "mix"),
        (DELAY, "delay"),
        (WARP, "warp"),
        (FEEDBACK, "feedback"),
        (DENSITY, "density"),
        (SYNC, "sync"),
        (DOTTED, "dotted"),
        (WIDTH, "width"),
        (LOW_CUT, "low_cut"),
        (HIGH_CUT, "high_cut"),
        (RESONANCE, "resonance"),
        (COLOUR, "colour"),
        (MOD_RATE, "mod_rate"),
        (MOD_DEPTH, "mod_depth"),
        (SHIMMER_MODE, "shimmer_mode"),
        (SHIMMER, "shimmer"),
        (SHIMMER_PITCH, "shimmer_pitch"),
        (FREEZE, "freeze"),
        (INPUT_MUTE, "input_mute"),
        (SWELL, "swell"),
        (PREDELAY, "predelay"),
        (PREDELAY_SYNC, "predelay_sync"),
        (PREDELAY_FEEDBACK, "predelay_feedback"),
        (ECHO_PATH, "echo_path"),
        (SPACE_LEVEL, "space_level"),
        (MONO_INPUT, "mono_input"),
    ] {
        assert_eq!(spec.params[index].id, id, "index {index}");
    }
    // ⚠ The ranges the reference's manual gives, where it gives one.
    assert_eq!(
        spec.params[DELAY].max, 2_000.0,
        "each line reaches two seconds"
    );
    assert_eq!(spec.params[FEEDBACK].max, 100.0);
    assert_eq!(spec.params[WIDTH].min, -100.0, "below zero the sides swap");
    assert_eq!(spec.params[SHIMMER_PITCH].min, -24.0);
    assert_eq!(spec.params[SHIMMER_PITCH].max, 24.0);
    // ⛔ And no latency: the pre-delay and the lines are the sound.
    assert_eq!(device(&[]).latency_samples(), 0);
}

// ─── Delay, Warp, Density, the topologies ───────────────────────────────────────────────────

#[test]
fn warp_and_density_at_zero_are_one_clean_echo_on_the_delay_falling_by_the_feedback() {
    // ⛔ The reference's Warp: at 0 % every line equals the Delay — one echo, on its time to
    // the sample, each repeat the Feedback of the one before (a mode whose decay is what
    // Feedback asks for: the shorter-decay modes scale it).
    let mut device = device(&clean(&[
        (MODE, mode("Echo Into Space")),
        (DELAY, 300.0),
        (FEEDBACK, 50.0),
    ]));
    let input = impulse(frames(1.3), 1.0);
    let (left, right) = hear(device.as_mut(), &input, &input);
    let delay = frames(0.3);
    assert_eq!(
        first_past(&left, 0.01),
        Some(delay),
        "the first echo is not on the Delay"
    );
    assert_eq!(first_past(&right, 0.01), Some(delay));
    let echo = |k: usize| energy(&left[k * delay - 8..k * delay + 64]);
    for k in 1..4 {
        let fall = echo(k + 1) / echo(k);
        assert!(
            (fall - 0.25).abs() < 0.0125,
            "echo {} came back {fall:.4} of echo {k}'s energy, not a quarter",
            k + 1
        );
    }
    // ⚠ And nothing between them.
    assert!(energy(&left[64..delay - 8]) < 1e-20);
    assert!(energy(&left[delay + 64..2 * delay - 8]) < 1e-12);
}

#[test]
fn a_synced_delay_lands_on_its_division_at_the_sessions_tempo_and_dotted_is_half_again() {
    for (tempo, dotted, seconds) in [
        (120.0, 0.0, 0.25),
        (120.0, 1.0, 0.375),
        (90.0, 0.0, 1.0 / 3.0),
    ] {
        // ⚠ Sync 3 is 1/8 in the one table every delay reads (`devices::DIVISIONS`).
        let mut device = device(&clean(&[
            (MODE, mode("Echo Into Space")),
            (SYNC, 3.0),
            (DOTTED, dotted),
            (FEEDBACK, 0.0),
        ]));
        let input = impulse(frames(0.6), 1.0);
        let (left, _) = play(device.as_mut(), &input, &input, tempo, |_, _| {});
        assert_eq!(
            first_past(&left, 0.01),
            Some(frames(seconds)),
            "1/8{} at {tempo} BPM",
            if dotted > 0.0 { " dotted" } else { "" }
        );
    }
}

#[test]
fn fourfold_is_an_echo_at_four_times_the_delay() {
    // ⛔ The reference's mode 18: with Warp and Density at 0 it sounds like a delay at four
    // times the shown Delay — four lines in a ring, fed at one end and heard at the other.
    let mut device = device(&clean(&[
        (MODE, mode("Fourfold")),
        (DELAY, 100.0),
        (FEEDBACK, 50.0),
    ]));
    let input = impulse(frames(1.0), 1.0);
    let (left, right) = hear(device.as_mut(), &input, &input);
    assert_eq!(first_past(&left, 0.01), Some(frames(0.4)));
    assert_eq!(first_past(&right, 0.01), Some(frames(0.4)));
}

#[test]
fn ping_pong_room_crosses_the_sides_every_pass() {
    // ⛔ The reference's mode 17: cross-channel feedback — at Density 0 a ping-pong.
    let mut device = device(&clean(&[
        (MODE, mode("Ping-Pong Room")),
        (DELAY, 200.0),
        (FEEDBACK, 70.0),
    ]));
    let left_only = impulse(frames(1.0), 1.0);
    let silent = vec![0.0; left_only.len()];
    let (left, right) = hear(device.as_mut(), &left_only, &silent);
    let delay = frames(0.2);
    for k in 1..=4 {
        let window = k * delay - 8..k * delay + 400;
        let (l, r) = (energy(&left[window.clone()]), energy(&right[window]));
        let (near, far) = if k % 2 == 1 { (l, r) } else { (r, l) };
        assert!(
            near > 0.0 && far < near * 1e-6,
            "echo {k}: {l:.3e} left and {r:.3e} right"
        );
    }
}

/// How many frames of `samples` stand above `threshold`.
fn arrivals(samples: &[f64], threshold: f64) -> usize {
    samples
        .iter()
        .filter(|sample| sample.abs() > threshold)
        .count()
}

#[test]
fn echo_into_space_is_a_clean_echo_until_density_brings_the_network_in() {
    // ⛔ The reference's modes 15 and 16: one line heard a side, so at Density 0 a clean
    // echo however the lines are spread; raising Density brings the whole network in.
    for name in ["Echo Into Space", "Echo Into Space Wide"] {
        let heard = |density: f64| {
            let mut device = device(&clean(&[
                (MODE, mode(name)),
                (WARP, 70.0),
                (DENSITY, density),
                (DELAY, 150.0),
                (FEEDBACK, 70.0),
            ]));
            let input = impulse(frames(1.2), 1.0);
            hear(device.as_mut(), &input, &input).0
        };
        let (apart, mixed) = (heard(0.0), heard(100.0));
        let (few, many) = (arrivals(&apart, 1e-3), arrivals(&mixed, 1e-3));
        assert!(
            many > few * 8,
            "{name}: {few} frames heard at Density 0 and {many} at 100 %"
        );
        if name == "Echo Into Space" {
            // ⚠ At Density 0, only the Delay's own repeats.
            let delay = frames(0.15);
            for (at, sample) in apart.iter().enumerate() {
                if sample.abs() > 1e-3 {
                    let offset = at % delay;
                    assert!(offset < 32, "a sound at frame {at}, off the Delay's grid");
                }
            }
        }
    }
}

#[test]
fn the_fixed_density_modes_run_sparse_to_dense() {
    // ⛔ The reference's fast-attack modes at a fixed LOW, MEDIUM and HIGH echo density: ours
    // mix pairs, fours, or all sixteen — the echoes heard in the first half second rise with
    // each, at any Density.
    let heard = |name: &str| {
        let mut device = device(&clean(&[
            (MODE, mode(name)),
            (WARP, 100.0),
            (DENSITY, 100.0),
            (DELAY, 300.0),
            (FEEDBACK, 80.0),
        ]));
        let input = impulse(frames(0.5), 1.0);
        arrivals(&hear(device.as_mut(), &input, &input).0, 1e-4)
    };
    let (low, medium, high) = (
        heard("Scatter"),
        heard("Echo Cluster"),
        heard("Quick Cloud"),
    );
    assert!(
        low < medium && medium < high,
        "echoes heard: {low} low, {medium} medium, {high} high"
    );
}

#[test]
fn density_turns_lines_apart_into_a_reverb() {
    let heard = |density: f64| {
        let mut device = device(&clean(&[
            (MODE, mode("Grain Room")),
            (WARP, 100.0),
            (DENSITY, density),
            (DELAY, 300.0),
            (FEEDBACK, 80.0),
        ]));
        let input = impulse(frames(1.5), 1.0);
        hear(device.as_mut(), &input, &input).0
    };
    let (apart, mixed) = (heard(0.0), heard(100.0));
    let (few, many) = (arrivals(&apart, 1e-4), arrivals(&mixed, 1e-4));
    assert!(many > few * 4, "{few} frames heard apart, {many} mixed");
}

// ─── Feedback, Freeze, Input Mute ───────────────────────────────────────────────────────────

#[test]
fn feedback_at_one_hundred_percent_is_bounded_under_a_loud_input_and_endless_after_a_quiet_one() {
    // ⛔⛔ TASK-651's Verify, its first half: Feedback goes to 100 % with the limiter in the
    // loop. Full-scale noise poured in for ten seconds cannot run it away...
    let settings = [
        (MIX, 100.0),
        (FEEDBACK, 100.0),
        (DENSITY, 100.0),
        (MOD_DEPTH, 0.0),
    ];
    let mut loud = device(&settings);
    let input = noise(frames(10.0), 1.0, frames(2.0), "test/echo-reverb/loud");
    let (left, right) = hear(loud.as_mut(), &input, &input);
    let peak = |from: f64, to: f64| {
        left[frames(from)..frames(to)]
            .iter()
            .chain(&right[frames(from)..frames(to)])
            .fold(0.0_f64, |most, sample| {
                assert!(sample.is_finite(), "the loop ran to {sample}");
                most.max(sample.abs())
            })
    };
    let (settled, later) = (peak(3.0, 5.0), peak(8.0, 10.0));
    assert!(later < 8.0, "full-scale noise at 100 % reached {later}");
    // ⚠ Bounded is not the same as slow: it must not still be climbing.
    assert!(
        later <= settled * 1.25,
        "the loop was still growing: {settled:.3} at 3–5 s, {later:.3} at 8–10 s"
    );

    // ...and a quiet sound held at 100 % does not decay: an endless tail.
    let mut quiet = device(&settings);
    let input = noise(frames(1.0), 0.05, frames(12.0), "test/echo-reverb/quiet");
    let (left, _) = hear(quiet.as_mut(), &input, &input);
    let seconds = energies(&left[frames(3.0)..], frames(1.0));
    let first = seconds[0];
    for (at, second) in seconds.iter().enumerate() {
        let moved = db(second / first);
        assert!(
            moved.abs() < 1.0,
            "second {at} after the sound stopped moved {moved:.2} dB: {seconds:?}"
        );
    }
}

#[test]
fn freeze_holds_its_energy_within_half_a_decibel_for_a_minute() {
    // ⛔⛔ TASK-651's Verify, its second half. Frozen with everything in the loop that loses
    // energy turned ON before it — modulation, Shimmer, Colour, the in-loop cuts of a mode that
    // has them — and the input still playing: Freeze takes every loss out and every input
    // away, and what is held stays within half a decibel for sixty seconds.
    for name in ["Quick Cloud", "Clear Space"] {
        let mut device = device(&[
            (MODE, mode(name)),
            (MIX, 100.0),
            (FEEDBACK, 70.0),
            (MOD_DEPTH, 60.0),
            (SHIMMER_MODE, 1.0),
            (SHIMMER, 50.0),
            (COLOUR, 2.0),
            (HIGH_CUT, 6_000.0),
            (LOW_CUT, 200.0),
        ]);
        let length = frames(63.0);
        let input = noise(length, 0.1, 0, "test/echo-reverb/freeze");
        let freeze_at = frames(1.0);
        let (left, right) = play(device.as_mut(), &input, &input, 120.0, |device, at| {
            if at == freeze_at {
                device.set_param(FREEZE, 1.0);
            }
        });
        let held: Vec<f64> = left
            .iter()
            .zip(&right)
            .map(|(l, r)| l.mul_add(*l, r * r))
            .collect();
        let start = freeze_at + frames(0.5);
        let seconds: Vec<f64> = held[start..start + frames(60.0)]
            .chunks_exact(frames(1.0))
            .map(|chunk| chunk.iter().sum())
            .collect();
        let most = seconds.iter().copied().fold(0.0_f64, f64::max);
        let least = seconds.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(least > 0.0, "{name}: the frozen tail went silent");
        let spread = db(most / least);
        assert!(
            spread < 0.5,
            "{name}: the frozen tail moved {spread:.3} dB over a minute: {seconds:?}"
        );
    }
}

#[test]
fn freeze_and_input_mute_take_nothing_new_in_and_let_go_cleanly() {
    // ⛔ The long-reverb reference's Freeze mutes the input while it holds, and its Kill mutes
    // the input with the tail playing on. A burst, then a loud tone that must not be heard.
    for (control, name) in [(FREEZE, "Freeze"), (INPUT_MUTE, "Input Mute")] {
        let mut device = device(&[(MODE, mode("Clean Hall")), (MIX, 100.0), (FEEDBACK, 85.0)]);
        let burst = noise(frames(0.3), 0.3, frames(0.2), "test/echo-reverb/hold");
        let mut input = burst.clone();
        input.extend(tone(3_000.0, 0.8, frames(3.0), 0));
        let switch_at = frames(0.48);
        let (left, _) = play(device.as_mut(), &input, &input, 120.0, |device, at| {
            if at == switch_at {
                device.set_param(control, 1.0);
            }
        });
        let late = &left[frames(1.5)..frames(3.5)];
        let tone_in = magnitude_at(late, 3_000.0, RATE);
        assert!(
            tone_in < 1e-3,
            "{name}: the tone played after it came through at {tone_in:.4}"
        );
        assert!(energy(late) > 1e-6, "{name}: the tail was lost");
    }
}

// ─── The modes' shapes: attack, decay, growth ───────────────────────────────────────────────

/// When `name`'s answer to an impulse is loudest, in seconds — by 50 ms windows.
fn loudest_at(name: &str) -> f64 {
    let mut device = device(&[
        (MODE, mode(name)),
        (MIX, 100.0),
        (DELAY, 250.0),
        (WARP, 60.0),
        (FEEDBACK, 80.0),
        (DENSITY, 100.0),
        (MOD_DEPTH, 0.0),
    ]);
    let input = impulse(frames(6.0), 1.0);
    let (left, right) = hear(device.as_mut(), &input, &input);
    let both: Vec<f64> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
    let windows = energies(&both, frames(0.05));
    let (at, _) = windows
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .expect("windows");
    #[allow(clippy::cast_precision_loss)]
    let seconds = at as f64 * 0.05;
    seconds
}

#[test]
fn the_slow_modes_build_and_the_fast_ones_do_not() {
    // ⛔ The reference's attacks: fast (its 1, 7, 8), medium (3, 5), slow (4) and the slowest
    // (6). Ours swell by crossing the network's two halves slowly: the slower the crossing, the
    // later the peak.
    let fast = loudest_at("Quick Cloud");
    let medium = loudest_at("Wide Cloud");
    let slow = loudest_at("Slow Wash");
    let slowest = loudest_at("Endless Bloom");
    assert!(fast <= 0.3, "the fast attack peaked at {fast} s");
    assert!(medium > fast, "medium {medium} s, fast {fast} s");
    assert!(slow > medium, "slow {slow} s, medium {medium} s");
    assert!(slowest > slow, "slowest {slowest} s, slow {slow} s");
}

/// The decay `name` measures at `settings`, in seconds: the time its tail's energy falls
/// 30 dB, by the backward energy integral, doubled.
fn decay_of(name: &str, settings: &[(usize, f64)]) -> f64 {
    let mut all = vec![(MODE, mode(name)), (MIX, 100.0), (MOD_DEPTH, 0.0)];
    all.extend_from_slice(settings);
    let mut device = device(&all);
    let input = impulse(frames(14.0), 1.0);
    let (left, right) = hear(device.as_mut(), &input, &input);
    let squared: Vec<f64> = left
        .iter()
        .zip(&right)
        .map(|(l, r)| l.mul_add(*l, r * r))
        .collect();
    let mut curve = vec![0.0; squared.len()];
    let mut running = 0.0;
    for (at, value) in squared.iter().enumerate().rev() {
        running += value;
        curve[at] = running;
    }
    let total = curve[0];
    let at = |level: f64| curve.iter().position(|value| db(value / total) <= level);
    let (Some(from), Some(to)) = (at(-5.0), at(-35.0)) else {
        panic!("{name}'s tail never fell 35 dB");
    };
    #[allow(clippy::cast_precision_loss)]
    let seconds = (to - from) as f64 / RATE * 2.0;
    seconds
}

#[test]
fn the_long_modes_decay_longer_than_the_short_ones_at_the_same_feedback() {
    // ⛔ The reference's shorter, longer and very long decays, each answering Feedback.
    let settings = [
        (DELAY, 200.0),
        (WARP, 80.0),
        (FEEDBACK, 70.0),
        (DENSITY, 100.0),
    ];
    let short = decay_of("Quick Cloud", &settings);
    let longer = decay_of("Wide Cloud", &settings);
    let very_long = decay_of("Long Haze", &settings);
    assert!(
        longer > short * 1.5,
        "longer {longer:.2} s, short {short:.2} s"
    );
    assert!(
        very_long > longer * 1.5,
        "very long {very_long:.2} s, longer {longer:.2} s"
    );
}

#[test]
fn a_growing_mode_lengthens_with_density_whatever_the_feedback() {
    // ⛔ The reference's modes 13 and 14: Density lengthens the decay strongly, whatever
    // Feedback is set to — here at 0 %.
    for name in ["Grow", "Grow Large"] {
        let tail = |density: f64| {
            let mut device = device(&[
                (MODE, mode(name)),
                (MIX, 100.0),
                (FEEDBACK, 0.0),
                (DENSITY, density),
                (DELAY, 200.0),
                (WARP, 60.0),
            ]);
            let input = impulse(frames(3.0), 1.0);
            let (left, _) = hear(device.as_mut(), &input, &input);
            energy(&left[frames(1.5)..])
        };
        let (sparse, dense) = (tail(0.0), tail(100.0));
        assert!(
            dense > sparse * 1_000.0 && dense > 1e-6,
            "{name}: {sparse:.3e} left after 1.5 s at Density 0, {dense:.3e} at 100 %"
        );
    }
}

#[test]
fn every_mode_makes_a_bounded_tail() {
    for name in registry::find("echo_reverb").expect("on the roster").params[MODE].choices {
        let mut device = device(&[(MODE, mode(name)), (MIX, 100.0), (FEEDBACK, 80.0)]);
        let input = noise(frames(0.3), 0.5, frames(2.0), "test/echo-reverb/modes");
        let (left, right) = hear(device.as_mut(), &input, &input);
        for sample in left.iter().chain(&right) {
            assert!(
                sample.is_finite() && sample.abs() < 8.0,
                "{name} reached {sample}"
            );
        }
        let late = energy(&left[frames(1.0)..]) + energy(&right[frames(1.0)..]);
        assert!(late > 1e-6, "{name} left nothing after a second");
    }
}

// ─── Width, the cuts, Resonance, Colour, Mono ───────────────────────────────────────────────

#[test]
fn width_spreads_folds_and_swaps() {
    let first_echo = |width: f64| {
        let mut device = device(&clean(&[
            (MODE, mode("Echo Into Space")),
            (DELAY, 100.0),
            (FEEDBACK, 0.0),
            (WIDTH, width),
        ]));
        let left_only = impulse(frames(0.2), 1.0);
        let silent = vec![0.0; left_only.len()];
        let (left, right) = hear(device.as_mut(), &left_only, &silent);
        (energy(&left), energy(&right))
    };
    let (l, r) = first_echo(100.0);
    assert!(l > 0.5 && r < 1e-20, "100 %: {l} left, {r} right");
    let (l, r) = first_echo(-100.0);
    assert!(r > 0.5 && l < 1e-20, "−100 %: {l} left, {r} right");
    let (l, r) = first_echo(0.0);
    assert!((l - r).abs() < 1e-12 && l > 0.1, "0 %: {l} left, {r} right");
}

/// The level, in dB, `settings` passes a steady `freq` at, one pass through the network.
fn one_pass_db(freq: f64, settings: &[(usize, f64)]) -> f64 {
    let mut all = clean(&[
        (MODE, mode("Echo Into Space")),
        (DELAY, 10.0),
        (FEEDBACK, 0.0),
    ]);
    all.extend_from_slice(settings);
    let mut device = device(&all);
    let input = tone(freq, 0.25, frames(1.0), 0);
    let (left, _) = hear(device.as_mut(), &input, &input);
    let settled = &left[frames(0.5)..];
    20.0 * (magnitude_at(settled, freq, RATE) / 0.25).log10()
}

#[test]
fn the_cuts_are_six_decibels_an_octave_on_the_output() {
    // ⛔ The reference's Low Cut and High Cut: gentle 6 dB/oct filters.
    let open = one_pass_db(1_000.0, &[]);
    assert!(open.abs() < 0.2, "the open path is {open:.2} dB");
    let high = |freq: f64| one_pass_db(freq, &[(HIGH_CUT, 1_000.0)]);
    let at_corner = high(1_000.0);
    assert!(
        (at_corner + 3.0).abs() < 0.6,
        "the high cut's corner is {at_corner:.2} dB"
    );
    let three_octaves = high(8_000.0);
    assert!(
        (three_octaves + 18.0).abs() < 2.0,
        "three octaves past the high cut is {three_octaves:.2} dB"
    );
    let low = |freq: f64| one_pass_db(freq, &[(LOW_CUT, 1_000.0)]);
    let at_corner = low(1_000.0);
    assert!(
        (at_corner + 3.0).abs() < 0.6,
        "the low cut's corner is {at_corner:.2} dB"
    );
    let three_below = low(125.0);
    assert!(
        (three_below + 18.0).abs() < 1.0,
        "three octaves under the low cut is {three_below:.2} dB"
    );
}

#[test]
fn resonance_lifts_both_corners() {
    // ⛔ The long-reverb reference's resonance on its two tone controls.
    for (control, corner) in [(HIGH_CUT, 2_000.0), (LOW_CUT, 400.0)] {
        let plain = one_pass_db(corner, &[(control, corner)]);
        let lifted = one_pass_db(corner, &[(control, corner), (RESONANCE, 100.0)]);
        assert!(
            lifted - plain > 10.0,
            "Resonance lifted the corner at {corner} Hz by {:.2} dB",
            lifted - plain
        );
    }
}

/// The share of the energy above `split` Hz in each echo of `name`'s answer to a burst of
/// noise — a first difference stands in for the top.
fn brightness_by_echo(settings: &[(usize, f64)]) -> Vec<f64> {
    let mut device = device(settings);
    let input = noise(frames(0.01), 0.5, frames(1.6), "test/echo-reverb/bright");
    let (left, _) = hear(device.as_mut(), &input, &input);
    let delay = frames(0.2);
    (1..=6)
        .map(|k| {
            let window = &left[k * delay..k * delay + frames(0.02)];
            let top: f64 = window
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).powi(2))
                .sum();
            top / energy(window).max(1e-300)
        })
        .collect()
}

#[test]
fn in_loop_cuts_darken_the_tail_pass_by_pass_and_output_cuts_do_not() {
    // ⛔ The reference's modes 17–22 put the cuts inside the feedback, so the decay darkens as
    // it fades; the others filter the output, and every echo keeps one colour.
    let base = |name: &str| {
        clean(&[
            (MODE, mode(name)),
            (DELAY, 200.0),
            (FEEDBACK, 90.0),
            (HIGH_CUT, 3_000.0),
        ])
    };
    let looped = brightness_by_echo(&base("Clean Hall"));
    let output = brightness_by_echo(&base("Echo Into Space"));
    assert!(
        looped[5] < looped[0] * 0.5,
        "in the loop, echo 6 is as bright as echo 1: {looped:?}"
    );
    assert!(
        (output[5] / output[0] - 1.0).abs() < 0.2,
        "on the output, the echoes changed colour: {output:?}"
    );
}

#[test]
fn colour_darkens_the_loop() {
    // ⛔ The shimmer reference's colour modes, bright to dark.
    let base = |colour: f64| {
        clean(&[
            (MODE, mode("Echo Into Space")),
            (DELAY, 200.0),
            (FEEDBACK, 90.0),
            (COLOUR, colour),
        ])
    };
    let bright = brightness_by_echo(&base(0.0));
    let darkest = brightness_by_echo(&base(3.0));
    assert!(
        darkest[5] < bright[5] * 0.25,
        "Darkest left echo 6 at {:.4} of the top against Bright's {:.4}",
        darkest[5],
        bright[5]
    );
}

#[test]
fn mono_input_puts_one_side_on_both() {
    let heard = |mono: f64| {
        let mut device = device(&clean(&[
            (MODE, mode("Echo Into Space")),
            (DELAY, 100.0),
            (FEEDBACK, 0.0),
            (MONO_INPUT, mono),
        ]));
        let left_only = impulse(frames(0.2), 1.0);
        let silent = vec![0.0; left_only.len()];
        let (left, right) = hear(device.as_mut(), &left_only, &silent);
        (energy(&left), energy(&right))
    };
    let (l, r) = heard(0.0);
    assert!(r < l * 1e-12, "stereo: {l} left, {r} right");
    let (l, r) = heard(1.0);
    assert!(
        (l - r).abs() < 1e-12 && r > 0.1,
        "mono: {l} left, {r} right"
    );
}

// ─── Modulation ─────────────────────────────────────────────────────────────────────────────

#[test]
fn modulation_moves_the_lines_and_without_it_the_network_holds_still() {
    // ⛔ The reference's Mod Rate and Depth: a multi-phase sine moving the lines. At a depth of
    // nothing the network is time-invariant — an impulse a thousand frames later answers the
    // same, a thousand frames later; with depth it does not.
    let answer = |depth: f64, late: usize| {
        let mut device = device(&[
            (MODE, mode("Clean Hall")),
            (MIX, 100.0),
            (FEEDBACK, 80.0),
            (MOD_DEPTH, depth),
            (MOD_RATE, 3.0),
        ]);
        let mut input = vec![0.0; frames(2.0)];
        input[late] = 1.0;
        let (left, _) = hear(device.as_mut(), &input, &input);
        left[late..late + frames(1.5)].to_vec()
    };
    let gap = |a: &[f64], b: &[f64]| {
        a.iter()
            .zip(b)
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
    };
    let still = gap(&answer(0.0, 0), &answer(0.0, 1_000));
    assert!(
        still < 1e-12,
        "without modulation the network moved: {still:e}"
    );
    let moving = gap(&answer(100.0, 0), &answer(100.0, 1_000));
    assert!(
        moving > 1e-3,
        "with modulation the network held still: {moving:e}"
    );
}

// ─── Shimmer ────────────────────────────────────────────────────────────────────────────────

/// ⛔ The energy of `signal` within ±15 % of `centre`. ⚠ A granular shift puts its energy on
/// sidebands a grain's rate apart around the interval — at ±24 semitones, reversed, a hundred
/// hertz apart — so the band is what is measured, never one exact frequency.
fn band(signal: &[f64], centre: f64) -> f64 {
    (-20..=20)
        .map(|step| {
            let at = centre * f64::from(step).mul_add(0.0075, 1.0);
            magnitude_at(signal, at, RATE).powi(2)
        })
        .sum()
}

/// The energy around `freq` in each of the first `echoes` repeats of a burst of `played` Hz
/// through `settings`, the Delay 500 ms.
fn shimmer_echoes_of(played: f64, settings: &[(usize, f64)], freq: f64, echoes: usize) -> Vec<f64> {
    let mut all = clean(&[(DELAY, 500.0), (FEEDBACK, 80.0), (SHIMMER, 100.0)]);
    all.extend_from_slice(settings);
    let mut device = device(&all);
    let input = tone(played, 0.5, frames(0.2), frames(0.5) * (echoes + 1));
    let (left, _) = hear(device.as_mut(), &input, &input);
    let delay = frames(0.5);
    (1..=echoes)
        .map(|k| {
            band(
                &left[k * delay + frames(0.06)..k * delay + frames(0.2)],
                freq,
            )
        })
        .collect()
}

/// [`shimmer_echoes_of`], both sides heard: a mode that hears one line a side (Echo Into
/// Space) shimmers one side up and the other down in Both Ways (Warp, which once laid every line
/// on the Delay, is retired).
fn shimmer_echoes_both_sides(settings: &[(usize, f64)], freq: f64, echoes: usize) -> Vec<f64> {
    let mut all = clean(&[(DELAY, 500.0), (FEEDBACK, 80.0), (SHIMMER, 100.0)]);
    all.extend_from_slice(settings);
    let mut device = device(&all);
    let input = tone(440.0, 0.5, frames(0.2), frames(0.5) * (echoes + 1));
    let (left, right) = hear(device.as_mut(), &input, &input);
    let delay = frames(0.5);
    (1..=echoes)
        .map(|k| {
            let window = k * delay + frames(0.06)..k * delay + frames(0.2);
            band(&left[window.clone()], freq) + band(&right[window], freq)
        })
        .collect()
}

#[test]
fn shimmer_climbs_by_its_interval_on_every_pass_and_only_on_what_comes_round() {
    // ⛔ The shimmer reference: the pitch moved inside the loop, so each pass climbs — and
    // the first echo, which has not been round yet, is as it was played. ⚠ Both ±12 and ±24
    // (TASK-651), each way and each smooth (every grain reversed).
    for (base, pitch, way) in [
        (440.0, 12.0, 1.0),
        (440.0, 12.0, 3.0),
        (440.0, -12.0, 1.0),
        (440.0, -12.0, 3.0),
        (220.0, 24.0, 1.0),
        (220.0, 24.0, 3.0),
        (3_520.0, -24.0, 1.0),
        (3_520.0, -24.0, 3.0),
    ] {
        let settings = [
            (MODE, mode("Echo Into Space")),
            (SHIMMER_MODE, way),
            (SHIMMER_PITCH, pitch),
        ];
        let ratio = 2f64.powf(pitch / 12.0);
        let played = shimmer_echoes_of(base, &settings, base, 3);
        let once = shimmer_echoes_of(base, &settings, base * ratio, 3);
        let twice = shimmer_echoes_of(base, &settings, base * ratio * ratio, 3);
        assert!(
            played[0] > once[0] * 10.0,
            "{pitch} st, way {way}: the first echo was already shifted ({:.4} at 440, {:.4} shifted)",
            played[0],
            once[0]
        );
        assert!(
            once[1] > played[1] * 4.0,
            "{pitch} st, way {way}: the second echo did not climb ({:.4} shifted, {:.4} at 440)",
            once[1],
            played[1]
        );
        assert!(
            twice[2] > once[2] * 2.0,
            "{pitch} st, way {way}: the third echo did not climb again ({:.4} twice, {:.4} once)",
            twice[2],
            once[2]
        );
    }
}

#[test]
fn both_ways_shimmers_up_and_down_at_once() {
    // ⛔ Both Ways: the first half of the shifted lines an octave up, the second half an octave
    // down, at once. ⚠ Read at the shimmer itself since Warp was retired (2026-12-07): no mode
    // now lays lines of both halves on the Delay side by side, which is how this was heard
    // through the device (Scatter at Warp 0).
    use super::shimmer::{Shimmer, Way, SHIFTED, SLOTS};
    let mut shimmer = Shimmer::new(RATE);
    shimmer.tune(Way::from_index(2), 12.0);
    let n = frames(1.0);
    let mut heard: Vec<Vec<f64>> = (0..LINES).map(|_| Vec::with_capacity(n)).collect();
    for at in 0..n {
        #[allow(clippy::cast_precision_loss)]
        let x = 0.5 * (core::f64::consts::TAU * 440.0 * at as f64 / RATE).sin();
        let mut state = [x; LINES];
        shimmer.run(&mut state, 1.0);
        for (line, sample) in state.iter().enumerate() {
            heard[line].push(*sample);
        }
    }
    for (slot, line) in SHIFTED.iter().enumerate() {
        let late = &heard[*line][frames(0.5)..];
        let (up, down) = (
            magnitude_at(late, 880.0, RATE),
            magnitude_at(late, 220.0, RATE),
        );
        if slot < SLOTS / 2 {
            assert!(
                up > 4.0 * down,
                "line {line} should go up: {up} against {down}"
            );
        } else {
            assert!(
                down > 4.0 * up,
                "line {line} should go down: {down} against {up}"
            );
        }
    }
}
#[test]
fn shimmer_at_no_feedback_is_no_shimmer() {
    // ⚠ Heard only when Feedback is above zero, as the reference has it.
    let settings = [
        (MODE, mode("Fourfold")),
        (DELAY, 125.0),
        (SHIMMER_MODE, 1.0),
        (SHIMMER_PITCH, 12.0),
        (FEEDBACK, 0.0),
    ];
    let shifted = shimmer_echoes_both_sides(&settings, 880.0, 2);
    assert!(shifted[1] < 1e-9, "a second echo came round: {shifted:?}");
}

// ─── Swell, the pre-delay, Space Level, Mix ─────────────────────────────────────────────────

#[test]
fn swell_rises_toward_its_end_and_stops() {
    // ⛔ The long-reverb reference's inverted decay: the tail swells like a reverse and stops.
    let mut device = device(&[
        (MODE, mode("Quick Cloud")),
        (MIX, 100.0),
        (DELAY, 200.0),
        (FEEDBACK, 70.0),
        (SWELL, 100.0),
        (MOD_DEPTH, 0.0),
    ]);
    let input = impulse(frames(4.0), 1.0);
    let (left, right) = hear(device.as_mut(), &input, &input);
    let both: Vec<f64> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
    // ⚠ The swell spans the decay Feedback asks for: 3 × 0.2 s ÷ −log10(0.7), halved by the
    // mode — 1.94 s.
    let span = frames(1.94);
    let early = energy(&both[..span / 3]);
    let late = energy(&both[2 * span / 3..span]);
    let after = energy(&both[span + frames(0.6)..]);
    assert!(
        late > early * 3.0,
        "the swell did not rise: {early:.3e} early, {late:.3e} late"
    );
    assert!(
        after < late * 1e-3,
        "the swell did not stop: {after:.3e} after, {late:.3e} at its top"
    );
}

#[test]
fn the_pre_delay_moves_the_space_back_and_its_echoes_repeat_on_it() {
    // ⛔ The long-reverb and room references' pre-delay, free or synced, with echoes of its own.
    for (settings, gap) in [
        (vec![(PREDELAY, 100.0)], 0.1),
        (vec![(PREDELAY_SYNC, 1.0)], 0.125),
    ] {
        let mut all = clean(&[
            (MODE, mode("Echo Into Space")),
            (SPACE_LEVEL, 0.0),
            (PREDELAY_FEEDBACK, 50.0),
        ]);
        all.extend(settings);
        let mut device = device(&all);
        let input = impulse(frames(0.6), 1.0);
        let (left, _) = hear(device.as_mut(), &input, &input);
        let step = frames(gap);
        assert_eq!(
            first_past(&left, 0.01),
            Some(step),
            "the pre-delay of {gap} s"
        );
        let echo = |k: usize| energy(&left[k * step - 4..k * step + 32]);
        let fall = echo(2) / echo(1);
        assert!(
            (fall - 0.25).abs() < 0.02,
            "the pre-delay's echo came back {fall:.4} of the first's energy"
        );
    }
}

#[test]
fn echoes_through_the_space_come_back_through_it() {
    // ⛔ The room reference's abstract space, in the pre-delay's feedback path: each echo goes
    // round through the space, so the repeats fall on the pre-delay PLUS the space's Delay.
    let arrivals_with = |path: f64| {
        let mut device = device(&clean(&[
            (MODE, mode("Echo Into Space")),
            (DELAY, 50.0),
            (FEEDBACK, 0.0),
            (PREDELAY, 100.0),
            (PREDELAY_FEEDBACK, 50.0),
            (ECHO_PATH, path),
        ]));
        let input = impulse(frames(0.4), 1.0);
        let (left, _) = hear(device.as_mut(), &input, &input);
        left
    };
    let (ahead, through) = (arrivals_with(0.0), arrivals_with(1.0));
    let loud = |samples: &[f64], at: f64| energy(&samples[frames(at) - 4..frames(at) + 32]);
    // Ahead of the space: the space hears 100, 200, 300 ms and answers 50 ms later.
    assert!(loud(&ahead, 0.25) > 0.1 && loud(&ahead, 0.3) < 1e-9);
    // Through it: the space's answer at 150 ms comes back 100 ms later and is answered at 300.
    assert!(loud(&through, 0.3) > 0.1 && loud(&through, 0.25) < 1e-9);
}

#[test]
fn space_level_weighs_the_space_against_the_pre_delays_echoes() {
    // ⛔ The room reference's reverb amount within the wet: at 0 the wet is the pre-delay's
    // own signal, here with no pre-delay the input itself.
    let mut device = device(&[(MIX, 100.0), (SPACE_LEVEL, 0.0)]);
    let input = noise(frames(0.5), 0.5, 0, "test/echo-reverb/space");
    let (left, _) = hear(device.as_mut(), &input, &input);
    for (out, played) in left.iter().zip(&input) {
        assert!((out - played).abs() < 1e-12);
    }
}

#[test]
fn the_mix_is_equal_power() {
    // ⛔ An equal-power mix: at 50 % the dry is at −3 dB, not −6.
    // ⚠ Every line at two seconds, so nothing wet arrives inside the first one.
    let mut device = device(&[
        (MODE, mode("Echo Into Space")),
        (MIX, 50.0),
        (DELAY, 2_000.0),
    ]);
    let input = noise(frames(1.5), 0.5, 0, "test/echo-reverb/mix");
    let (left, _) = hear(device.as_mut(), &input, &input);
    let half = core::f64::consts::FRAC_1_SQRT_2;
    for (out, played) in left.iter().zip(&input).take(frames(1.0)) {
        assert!((out - played * half).abs() < 1e-12, "{out} for {played}");
    }
}

// ─── Hygiene ────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_non_finite_input_is_one_bad_sample_and_never_a_poisoned_loop() {
    let mut device = device(&[(MIX, 100.0), (FEEDBACK, 90.0)]);
    let mut input = noise(frames(0.2), 0.3, frames(1.0), "test/echo-reverb/nan");
    input[100] = f64::NAN;
    input[200] = f64::INFINITY;
    let (left, right) = hear(device.as_mut(), &input, &input);
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    assert!(
        energy(&left[frames(0.5)..]) > 1e-6,
        "the tail was lost to the bad samples"
    );
}

#[test]
fn a_decayed_tail_is_silence_rather_than_subnormals() {
    let mut device = device(&[(MIX, 100.0), (FEEDBACK, 30.0), (DELAY, 50.0)]);
    let input = impulse(frames(30.0), 1.0);
    let (left, right) = hear(device.as_mut(), &input, &input);
    for sample in left.iter().chain(&right) {
        assert!(
            !sample.is_subnormal(),
            "a subnormal in the tail: {sample:e}"
        );
    }
    assert!(left[frames(29.0)..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_mode_switch_fades_the_wet_out_and_back_rather_than_clicking() {
    // ⚠ A switch empties the network (an old wiring's tail must not ring through a new one):
    // the wet fades to nothing first and back from it after.
    let mut device = device(&[(MIX, 100.0), (FEEDBACK, 90.0)]);
    let input = tone(220.0, 0.4, frames(3.0), 0);
    let switch_at = frames(1.5);
    let (left, _) = play(device.as_mut(), &input, &input, 120.0, |device, at| {
        if at == switch_at {
            device.set_param(MODE, mode("Clean Hall"));
        }
    });
    let steps: Vec<f64> = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .collect();
    let before = steps[frames(1.0)..switch_at]
        .iter()
        .copied()
        .fold(0.0_f64, f64::max);
    // ⚠ The fade down, the switch and the fade up — before the new wiring's first arrival,
    // which is a reverb hearing a held note for the first time, not the switch.
    let around = steps[switch_at..switch_at + SWITCH as usize + 64]
        .iter()
        .copied()
        .fold(0.0_f64, f64::max);
    assert!(
        around <= before * 1.5,
        "the switch stepped {around:.4} against {before:.4}"
    );
}

#[test]
#[ignore = "a measurement read by hand (`--ignored --nocapture`), not a gate: it reads the clock"]
fn what_the_heaviest_setting_costs() {
    // ⚠ TASK-655 sets the budget; this prints the number it will be held to. Every line
    // wandering, Shimmer both ways reversed, Swell, Resonance, the in-loop cuts and Colour, the
    // pre-delay's echoes through the space.
    let mut device = device(&[
        (MODE, mode("Deep Hall")),
        (MIX, 100.0),
        (FEEDBACK, 100.0),
        (MOD_DEPTH, 100.0),
        (SHIMMER_MODE, 4.0),
        (SHIMMER, 80.0),
        (SWELL, 50.0),
        (RESONANCE, 60.0),
        (COLOUR, 2.0),
        (PREDELAY, 200.0),
        (PREDELAY_FEEDBACK, 60.0),
        (ECHO_PATH, 1.0),
    ]);
    let input = noise(frames(10.0), 0.3, 0, "test/echo-reverb/cost");
    let started = std::time::Instant::now();
    let _ = hear(device.as_mut(), &input, &input);
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "Wavelyne Echo Reverb at its heaviest: {:.2} % of one core ({:.1} µs a 128-frame block)",
        seconds / 10.0 * 100.0,
        seconds / (frames(10.0) as f64 / 128.0) * 1e6
    );
}

#[test]
fn the_readings_say_what_the_network_is_doing() {
    let mut device = device(&[(SYNC, 3.0), (DOTTED, 1.0), (FREEZE, 1.0)]);
    let input = vec![0.0; 960];
    let _ = hear(device.as_mut(), &input, &input);
    let mut out = [0.0_f32; READINGS];
    assert!(device.readings(&mut out));
    assert!(
        (out[0] - 375.0).abs() < 0.1,
        "a dotted eighth at 120 BPM read {} ms",
        out[0]
    );
    assert!(out[2].is_infinite(), "a frozen decay read {} s", out[2]);
    assert!((out[3] - 1.0).abs() < 1e-6);
}

/// ⛔⛔ **Warp is retired** (the owner, 2026-12-07: *"Fixed ratios, Warp out (Recommended)"*):
/// it changed the delay lines' lengths, the room-size claim of US 10,559,295 B1 (claim 10, to
/// 2038-12-07). Each mode keeps one fixed set of line lengths (its `spread`), and a project
/// saved with any Warp sounds the same as with none.
#[test]
fn warp_is_retired_and_every_mode_keeps_its_own_fixed_lengths() {
    let spec = registry::find("echo_reverb").expect("on the roster");
    assert!(spec.params[WARP].retired, "Warp is still a control");
    let source = noise(frames(0.5), 0.3, frames(1.5), "warp");
    for at in [0.0, 6.0, 13.0, 18.0] {
        let render = |warp: f64| {
            let mut d = device(&[(MODE, at), (MIX, 100.0), (WARP, warp)]);
            hear(d.as_mut(), &source, &source)
        };
        assert_eq!(
            render(0.0),
            render(100.0),
            "mode {at}: Warp still moves the lines"
        );
    }
}
