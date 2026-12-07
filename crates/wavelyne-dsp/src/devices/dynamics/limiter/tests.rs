//! `Wavelyne Limiter`'s own gates: the old characters to the bit, the true-peak test set at
//! every factor, the BS.1770 / EBU Tech 3341 and 3342 cases on its meter, delta nulling, and a
//! test for every feature TASK-624 added.

use super::*;
use crate::device::{Context, StockDevice};
use crate::oversample::Oversampler;
use crate::registry;
use crate::testing::{measure_latency, render, render_stereo, sine, GATE_RATE};
use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// The limiter through the one door, its controls applied and settled.
fn limiter(controls: &[(usize, f64)]) -> Box<dyn StockDevice> {
    registry::build_with("limiter", controls, GATE_RATE, 512).expect("it builds")
}

/// `frames` of a seeded stereo programme: two tones, noise and a transient every 100 ms, loud.
fn programme(frames: usize, level: f64) -> (Vec<f64>, Vec<f64>) {
    let mut noise = rng::stream(5, "test/limiter/programme");
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for n in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let t = n as f64 / GATE_RATE;
        let hit = if n % 4_800 < 96 {
            #[allow(clippy::cast_precision_loss)]
            let decay = (-((n % 4_800) as f64) / 20.0).exp();
            2.5 * decay
        } else {
            0.0
        };
        let l =
            0.5 * (TAU * 110.0 * t).sin() + 0.2 * (TAU * 2_300.0 * t).sin() + 0.1 * noise.bipolar();
        let r = 0.45 * (TAU * 165.0 * t).sin()
            + 0.15 * (TAU * 3_700.0 * t).sin()
            + 0.1 * noise.bipolar();
        left.push(level * (l + hit));
        right.push(level * (r - 0.7 * hit));
    }
    (left, right)
}

/// The highest magnitude read by an interpolator at `factor` points a sample, over both lanes.
fn true_peak_at(factor: usize, lanes: [&[f64]; 2]) -> f64 {
    let mut peak = 0.0_f64;
    for lane in lanes {
        let mut meter = TruePeak::with_factor(factor);
        for sample in lane
            .iter()
            .chain(core::iter::repeat_n(&0.0, TruePeak::DELAY))
        {
            #[allow(clippy::cast_possible_truncation)]
            let read = meter.push(*sample as f32);
            peak = peak.max(f64::from(read));
        }
    }
    level::to_db(peak)
}

/// ⛔ **The limiter as it was** (02b8201a, before TASK-624), its loop verbatim — the reference
/// an old project's sound is held to. The ramp is that version's own running mean.
#[allow(clippy::too_many_arguments)]
fn legacy(
    left: &[f64],
    right: &[f64],
    ceiling_db: f64,
    gain_db: f64,
    release_ms: f64,
    lookahead_ms: f64,
    character: usize,
    oversample: usize,
    delta: bool,
) -> (Vec<f64>, Vec<f64>) {
    /// The old ramp: the mean of the last `window`, re-summed on a move and once a lap.
    struct Mean {
        values: Vec<f64>,
        cursor: usize,
        mask: usize,
        window: usize,
        sum: f64,
    }
    impl Mean {
        fn resum(&self, window: usize) -> f64 {
            (1..=window)
                .map(|back| self.values[(self.cursor + self.values.len() - back) & self.mask])
                .sum()
        }
        fn push(&mut self, value: f64, window: usize) -> f64 {
            let window = window.clamp(1, self.values.len());
            if window != self.window {
                self.window = window;
                self.sum = self.resum(window);
            }
            let leaving = self.values[(self.cursor + self.values.len() - window) & self.mask];
            self.values[self.cursor] = value;
            self.sum += value - leaving;
            self.cursor = (self.cursor + 1) & self.mask;
            if self.cursor == 0 {
                self.sum = self.resum(window);
            }
            #[allow(clippy::cast_precision_loss)]
            let mean = self.sum / window as f64;
            mean.min(1.0)
        }
    }
    let rate = GATE_RATE;
    let longest = ms_to_samples(MAX_LOOKAHEAD_MS, rate).max(TruePeak::SPAN + 1);
    let size = (longest + 3).next_power_of_two();
    let mut ramp = Mean {
        values: vec![1.0; size],
        cursor: 0,
        mask: size - 1,
        window: 1,
        sum: 1.0,
    };
    let mut hold = envelope::WindowMin::default();
    hold.prepare(longest + 2);
    let mut delay: [DryPath; 2] = core::array::from_fn(|_| DryPath::default());
    let mut detectors: [TruePeak; 2] =
        core::array::from_fn(|_| TruePeak::with_factor([1, 2, 4, 8][oversample]));
    let lookahead = ms_to_samples(lookahead_ms, rate).max(TruePeak::SPAN + 1);
    for path in &mut delay {
        path.prepare(longest + 2);
        path.set_delay(lookahead);
    }
    let ceiling_linear = level::from_db(ceiling_db);
    let target = level::from_db(ceiling_db - CEILING_MARGIN_DB);
    let input_gain = level::from_db(gain_db);
    let release_s = release_ms / 1_000.0;
    let release_scale = match character {
        1 => 0.4,
        2 => 2.5,
        _ => 1.0,
    };
    let coefficient = (-1.0 / (release_s * release_scale * rate)).exp();
    let mut smoothing = [1.0_f64; 2];
    let (mut out_left, mut out_right) = (Vec::new(), Vec::new());
    for (l, r) in left.iter().zip(right) {
        let inputs = [l * input_gain, r * input_gain];
        #[allow(clippy::cast_possible_truncation)]
        let peak = inputs
            .iter()
            .zip(detectors.iter_mut())
            .map(|(input, detector)| f64::from(detector.push(*input as f32)))
            .fold(0.0_f64, f64::max);
        let required = if peak > target { target / peak } else { 1.0 };
        let held = hold.push(required, lookahead + 1);
        for stage in &mut smoothing {
            *stage = if held < *stage {
                held
            } else {
                coefficient.mul_add(*stage - held, held)
            };
        }
        let gain = ramp.push(smoothing[1], lookahead - TruePeak::SPAN).min(1.0);
        let mut outs = [0.0; 2];
        for (channel, out) in outs.iter_mut().enumerate() {
            let delayed = delay[channel].tick(inputs[channel]);
            let limited = (delayed * gain).clamp(-ceiling_linear, ceiling_linear);
            *out = if delta { delayed - limited } else { limited };
        }
        out_left.push(outs[0]);
        out_right.push(outs[1]);
    }
    (out_left, out_right)
}

#[test]
fn the_three_old_characters_render_as_they_always_did() {
    // ⛔⛔ **An old project opens sounding as it was saved**: its seven controls at their values,
    // everything appended at its default — bit for bit against the old loop, at several settings
    // of each of the three characters it had, at the host's period.
    let (left, right) = programme(24_000, 1.0);
    for character in 0..3_usize {
        for (ceiling, gain, release, lookahead, oversample, delta) in [
            (-1.0, 12.0, 60.0, 1.5, 3_usize, false),
            (-0.3, 6.0, 200.0, 5.0, 2, false),
            (-6.0, 18.0, 15.0, 0.4, 0, true),
            (-1.0, 9.0, 600.0, 10.0, 1, false),
        ] {
            #[allow(clippy::cast_precision_loss)]
            let controls = [
                (CEILING, ceiling),
                (GAIN, gain),
                (RELEASE, release),
                (LOOKAHEAD, lookahead),
                (CHARACTER, character as f64),
                (OVERSAMPLE, oversample as f64),
                (DELTA, if delta { 1.0 } else { 0.0 }),
            ];
            let mut device = limiter(&controls);
            let (now_left, now_right) = render_stereo(device.as_mut(), &left, &right, 480);
            let (then_left, then_right) = legacy(
                &left, &right, ceiling, gain, release, lookahead, character, oversample, delta,
            );
            assert!(
                now_left == then_left && now_right == then_right,
                "character {character} at {controls:?} no longer renders as it did"
            );
        }
    }
}

#[test]
fn the_limiter_holds_its_ceiling_and_reports_its_latency() {
    // ⛔ § 4 gate 2 for a device whose latency is a control: the declared figure and the
    // measured one are the same number.
    let mut device = limiter(&[(CEILING, -1.0), (GAIN, 12.0), (LOOKAHEAD, 2.0)]);
    let declared = device.latency_samples() as usize;
    let measured = measure_latency(device.as_mut(), 8_192).expect("it made a sound");
    assert_eq!(
        declared, measured,
        "declared {declared}, measured {measured}"
    );

    device.reset();
    let input = sine(220.0, 0.9, 24_000, GATE_RATE);
    let output = render(device.as_mut(), &input, 128);
    let ceiling_linear = level::from_db(-1.0);
    let worst = output[2_000..]
        .iter()
        .fold(0.0_f64, |acc, sample| acc.max(sample.abs()));
    assert!(
        worst <= ceiling_linear + 1e-6,
        "it let {worst} through against a ceiling of {ceiling_linear}"
    );
}

#[test]
fn a_limiter_does_not_duck_before_the_look_ahead_can_see_the_peak() {
    // ⛔⛔ **CRD10 — ONE GAIN A BLOCK, FROM THE WHOLE BLOCK'S PEAK.** A peak at the end of a
    // 480-frame block ducked everything from the block's first sample. Now at every algorithm.
    for character in 0..VOICINGS.len() {
        #[allow(clippy::cast_precision_loss)]
        let mut device = limiter(&[
            (CEILING, -1.0),
            (LOOKAHEAD, 1.5),
            (CHARACTER, character as f64),
        ]);
        let latency = device.latency_samples() as usize;
        let lookahead = ms_to_samples(1.5, GATE_RATE);
        let onset = 10_000;
        let mut input = sine(500.0, 0.1, 20_000, GATE_RATE);
        for sample in &mut input[onset..] {
            *sample *= 18.0;
        }
        // ⚠ Silence after, so the output holds the whole of it (a cut-off output rings in a
        // meter at a stop the limiter never saw).
        input.resize(22_048, 0.0);
        let output = render(device.as_mut(), &input, 480);
        let untouched_until = onset - lookahead - 2;
        let mut worst = 0.0_f64;
        for index in 1_000..untouched_until {
            worst = worst.max((output[index + latency] - input[index]).abs());
        }
        assert!(
            worst < 1e-6,
            "algorithm {character} moved a quiet tone by {worst:.5} before the peak was in sight"
        );
        // ⚠ And the peak itself is held — as a TRUE peak, read by an oversampler of its own over
        // the whole output (the quiet tone before the onset is far under the ceiling). ⛔ Never
        // over a slice from the onset: a meter reads the cut as a step that was never played.
        let mut meter = Oversampler::new(8, 480);
        let mut true_peak = 0.0_f64;
        let mut held = output.clone();
        for chunk in held.chunks_mut(480) {
            let _ = meter.run(chunk, |over| {
                for sample in over.iter() {
                    true_peak = true_peak.max(sample.abs());
                }
            });
        }
        let true_peak_db = level::to_db(true_peak);
        let standard = true_peak_at(4, [&output, &output]);
        println!(
            "algorithm {character}: held peak {true_peak_db:.3} (half-band 8x), {standard:.3} \
             (BS.1770), {:.3} (32x)",
            true_peak_at(32, [&output, &output])
        );
        assert!(
            true_peak_db < -0.9,
            "algorithm {character}: the held peak reached {true_peak_db:.2} dBTP against -1"
        );
        assert!(
            standard <= -0.995,
            "algorithm {character}: BS.1770 read {standard:.3} dBTP"
        );
    }
}

#[test]
fn the_limiter_declares_its_latency_at_every_setting_and_in_every_mode() {
    // ⛔ Declared against measured at every factor, every algorithm, wideband and multiband, at
    // the host's own period. ⚠ The multiband split is an all-pass of the input, whose impulse
    // peaks a sample or two after it starts.
    for multiband in [0.0, 1.0] {
        for character in 0..VOICINGS.len() {
            for (choice, factor) in FACTORS.iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let mut device = limiter(&[
                    (OVERSAMPLE, choice as f64),
                    (CHARACTER, character as f64),
                    (MULTIBAND, multiband),
                    (GAIN, 12.0),
                ]);
                let declared = device.latency_samples() as usize;
                let mut input = vec![0.0_f64; 8_192];
                input[1_000] = 1.0;
                let output = render(device.as_mut(), &input, 441);
                let (peak, _) = output
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                    .expect("an output");
                let slack = if multiband > 0.0 { 4 } else { 0 };
                assert!(
                    (peak - 1_000).abs_diff(declared) <= slack,
                    "multiband {multiband}, algorithm {character}, factor {factor}: declared \
                     {declared}, peaked at {}",
                    peak - 1_000
                );
            }
        }
    }
    // ⚠ The modes' latencies, for the record: the look-ahead, and the clipper's 4× round trip.
    let wide = limiter(&[(LOOKAHEAD, 1.5)]).latency_samples();
    let dense = limiter(&[(LOOKAHEAD, 1.5), (CHARACTER, 5.0)]).latency_samples();
    let multi = limiter(&[(LOOKAHEAD, 1.5), (MULTIBAND, 1.0)]).latency_samples();
    assert_eq!(wide, 72);
    assert_eq!(dense, 72 + 48);
    assert_eq!(multi, 72 + 48);
}

#[test]
fn the_oversample_selector_chooses_how_the_true_peak_is_measured() {
    // ⛔ **CRD10 — the selector's branch was EMPTY.** At 1× the limiter reads the samples alone,
    // and a quarter-rate sine at 45° goes past the ceiling by three decibels between them.
    let inter_sample_peak = |choice: f64| -> f64 {
        let mut device = limiter(&[(CEILING, -6.0), (OVERSAMPLE, choice)]);
        let input: Vec<f64> = (0..24_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = FRAC_PI_2 * n as f64 + FRAC_PI_4;
                0.9 * phase.sin()
            })
            .collect();
        let output = render(device.as_mut(), &input, 480);
        true_peak_at(16, [&output[8_000..], &output[8_000..]])
    };
    let at_one = inter_sample_peak(0.0);
    let at_eight = inter_sample_peak(3.0);
    assert!(
        at_eight < -5.8,
        "at 8x the true peak reached {at_eight:.2} dBTP against -6"
    );
    assert!(
        at_one > at_eight + 1.5,
        "1x and 8x measured the same thing ({at_one:.2} and {at_eight:.2} dBTP)"
    );
}

/// ⛔ **The true-peak test set**: what makes peaks between samples, each stereo, each loud.
fn true_peak_set() -> Vec<(&'static str, Vec<f64>, Vec<f64>)> {
    let frames = 9_600;
    let mut set = Vec::new();
    for (name, phase) in [
        ("fs/4 at 0°", 0.0),
        ("fs/4 at 22.5°", PI / 8.0),
        ("fs/4 at 45°", FRAC_PI_4),
        ("fs/4 at 67.5°", 3.0 * PI / 8.0),
    ] {
        let wave: Vec<f64> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = FRAC_PI_2 * n as f64 + phase;
                2.0 * at.sin()
            })
            .collect();
        set.push((name, wave.clone(), wave));
    }
    for (name, hz) in [
        ("997 Hz", 997.0),
        ("5 kHz", 5_000.0),
        ("10 kHz", 10_000.0),
        ("15 kHz", 15_000.0),
        ("19 kHz", 19_000.0),
    ] {
        let wave = sine(hz, 2.8, frames, GATE_RATE);
        let other = sine(hz * 1.01, 2.0, frames, GATE_RATE);
        set.push((name, wave, other));
    }
    // A band-limited square: its peaks sit between the samples.
    let square: Vec<f64> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            (0..20)
                .map(|k| {
                    let harmonic = f64::from(2 * k + 1);
                    if 1_000.0 * harmonic < 20_000.0 {
                        (TAU * 1_000.0 * harmonic * t).sin() / harmonic
                    } else {
                        0.0
                    }
                })
                .sum::<f64>()
                * 2.5
        })
        .collect();
    set.push(("band-limited square", square.clone(), square));
    // Clicks: single samples, alternating, then a programme with transients.
    let mut clicks = vec![0.0; frames];
    for (index, click) in clicks.iter_mut().enumerate().step_by(331) {
        *click = if index.is_multiple_of(2) { 4.0 } else { -4.0 };
    }
    set.push(("clicks", clicks.clone(), clicks));
    let (left, right) = programme(frames, 2.0);
    set.push(("programme +6 dB", left, right));
    // ⚠ Each followed by silence longer than any latency, so the output holds the whole of it:
    // an output cut off mid-signal is a stop the limiter never saw, and rings in a meter.
    for (_, left, right) in &mut set {
        left.resize(frames + 2_048, 0.0);
        right.resize(frames + 2_048, 0.0);
    }
    set
}

#[test]
fn no_inter_sample_peak_passes_the_ceiling_at_any_true_peak_setting() {
    // ⛔⛔ **TASK-624's Verify.** Every algorithm, at every true-peak setting (4×, 8×, 16×, 32×),
    // over the true-peak test set: the output's true peak as BS.1770's own meter reads it, and as
    // an interpolator at the setting's own factor reads it, never over the ceiling.
    // ⚠ 1× and 2× are the sample and halfway domains: each holds what it reads.
    let ceiling = -1.0;
    let set = true_peak_set();
    let mut worst = f64::NEG_INFINITY;
    for character in 0..VOICINGS.len() {
        for (choice, &factor) in FACTORS.iter().enumerate() {
            for (name, left, right) in &set {
                #[allow(clippy::cast_precision_loss)]
                let mut device = limiter(&[
                    (CEILING, ceiling),
                    (OVERSAMPLE, choice as f64),
                    (CHARACTER, character as f64),
                    (RELEASE, 30.0),
                ]);
                let (out_left, out_right) = render_stereo(device.as_mut(), left, right, 480);
                let read_at_own = true_peak_at(factor, [&out_left, &out_right]);
                assert!(
                    read_at_own <= ceiling + 0.005,
                    "algorithm {character} at {factor}x let {read_at_own:.3} dB through on {name}"
                );
                if factor >= 4 {
                    let standard = true_peak_at(4, [&out_left, &out_right]);
                    worst = worst.max(standard);
                    assert!(
                        standard <= ceiling + 0.005,
                        "algorithm {character} at {factor}x: BS.1770's meter read \
                         {standard:.3} dBTP on {name}"
                    );
                }
            }
        }
    }
    // ⚠ The presence half: the set did drive it to the ceiling.
    assert!(
        worst > ceiling - 0.5,
        "the test set never reached the ceiling ({worst:.2})"
    );
}

#[test]
fn the_multiband_mode_with_no_separation_holds_the_ceiling_as_the_wideband_one_does() {
    // ⛔ D6b: every band's detector hears the whole input, every band releases alike, so the
    // five gains are one and the sum is held by the envelope — the guard has nothing to do.
    let ceiling = -1.0;
    for (name, left, right) in true_peak_set() {
        let mut device = limiter(&[
            (CEILING, ceiling),
            (MULTIBAND, 1.0),
            (SEPARATION, 0.0),
            (OVERSAMPLE, 3.0),
        ]);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);
        let read = true_peak_at(8, [&out_left, &out_right]);
        assert!(read <= ceiling + 0.005, "{name}: {read:.3} dBTP");
    }
}

#[test]
fn with_separation_the_guard_holds_the_sum() {
    // ⛔ D6b's honest limit, measured. Bands limited apart can sum over the ceiling, and the only
    // stage after the sum is the static guard (a soft clip at 4×, no gain of its own, placed
    // under the ceiling by the Separation) and the backstop: every SAMPLE is held exactly, and
    // the programme's TRUE peak (BS.1770) is held. ⚠ The test set's pathological signals — full-
    // scale clicks and quarter-rate sines, every band at the ceiling summed — can still ring
    // past it through the guard's downsampler: printed for the report, never hidden.
    let ceiling = -1.0;
    for separation in [25.0, 50.0, 100.0] {
        let mut worst = f64::NEG_INFINITY;
        for (name, left, right) in true_peak_set() {
            let mut device = limiter(&[
                (CEILING, ceiling),
                (MULTIBAND, 1.0),
                (SEPARATION, separation),
            ]);
            let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);
            let samples = out_left
                .iter()
                .chain(&out_right)
                .fold(0.0_f64, |most, sample| most.max(sample.abs()));
            assert!(
                samples <= level::from_db(ceiling) + 1e-12,
                "{name}: a sample passed"
            );
            let read = true_peak_at(4, [&out_left, &out_right]);
            worst = worst.max(read);
            println!("multiband, separation {separation}: {name} {read:.3} dBTP");
            if name.starts_with("programme") {
                assert!(
                    read <= ceiling + 0.005,
                    "{name}: the guard let {read:.3} dBTP through"
                );
            }
        }
        println!("multiband, separation {separation}: worst of the set {worst:.3} dBTP");
    }
}

/// One stereo signal of `(dBFS, seconds)` 1 kHz segments, as Tech 3341 builds its cases.
fn tone_segments(segments: &[(f64, f64)]) -> Vec<f64> {
    let mut out = Vec::new();
    for &(db, seconds) in segments {
        let amplitude = level::from_db(db);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (seconds * GATE_RATE).round() as usize;
        let start = out.len();
        out.extend((start..start + n).map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / GATE_RATE;
            amplitude * (TAU * 1_000.0 * t).sin()
        }));
    }
    out
}

/// The limiter's eight readings after `signal` (both sides) has played through it untouched.
fn readings_after(signal: &[f64]) -> [f32; READINGS] {
    let mut device = limiter(&[(CEILING, 0.0)]);
    let _ = render_stereo(device.as_mut(), signal, signal, 4_800);
    let mut out = [0.0_f32; READINGS];
    assert!(device.readings(&mut out));
    out
}

#[test]
fn the_meter_reads_the_tech_3341_cases() {
    // ⛔⛔ **TASK-624's Verify: the loudness against the BS.1770 / EBU Tech 3341 cases**,
    // synthesised: cases 1 and 2 (steady tones read their level, momentary, short-term and
    // integrated) and 3 to 5 (the gating takes the quiet parts out). The meter is the studio's;
    // what is proved here is that the limiter feeds it its output and hands its readings over.
    for db in [-23.0, -33.0] {
        let read = readings_after(&tone_segments(&[(db, 20.0)]));
        #[allow(clippy::cast_possible_truncation)]
        let want = db as f32;
        for at in [reading::MOMENTARY, reading::SHORT_TERM, reading::INTEGRATED] {
            assert!(
                (read[at] - want).abs() < 0.1,
                "{db} dBFS: reading {at} was {}",
                read[at]
            );
        }
        assert!((read[reading::TRUE_PEAK] - want).abs() < 0.1);
        assert!(
            read[reading::PLR].abs() < 0.2,
            "a steady sine's PLR is nothing"
        );
    }
    let cases: [&[(f64, f64)]; 3] = [
        &[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)],
        &[
            (-72.0, 10.0),
            (-36.0, 10.0),
            (-23.0, 60.0),
            (-36.0, 10.0),
            (-72.0, 10.0),
        ],
        &[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)],
    ];
    for (index, case) in cases.iter().enumerate() {
        let read = readings_after(&tone_segments(case));
        assert!(
            (read[reading::INTEGRATED] + 23.0).abs() < 0.1,
            "case {}: {}",
            index + 3,
            read[reading::INTEGRATED]
        );
    }
}

#[test]
fn the_meter_reads_the_tech_3342_loudness_ranges_and_the_loudest_moments() {
    let cases: [(&[(f64, f64)], f32); 3] = [
        (&[(-20.0, 20.0), (-30.0, 20.0)], 10.0),
        (&[(-20.0, 20.0), (-15.0, 20.0)], 5.0),
        (&[(-40.0, 20.0), (-20.0, 20.0)], 20.0),
    ];
    for (case, want) in cases {
        let read = readings_after(&tone_segments(case));
        assert!(
            (read[reading::RANGE] - want).abs() < 1.0,
            "{want} LU read {}",
            read[reading::RANGE]
        );
    }
    // ⚠ The loudest 400 ms and 3 s: four loud seconds in twenty quiet ones.
    let read = readings_after(&tone_segments(&[
        (-30.0, 10.0),
        (-12.0, 4.0),
        (-30.0, 10.0),
    ]));
    assert!((read[reading::LOUDEST_MOMENTARY] + 12.0).abs() < 0.2);
    assert!((read[reading::LOUDEST_SHORT_TERM] + 12.0).abs() < 0.2);
    // PLR: the true peak less the integrated loudness — one click on a quiet tone is a peak
    // the loudness barely notices.
    let mut clicked = tone_segments(&[(-30.0, 10.0)]);
    clicked[240_000] = 0.9;
    let read = readings_after(&clicked);
    let plr = read[reading::TRUE_PEAK] - read[reading::INTEGRATED];
    assert!((read[reading::PLR] - plr).abs() < 1e-4);
    assert!(
        (read[reading::PLR] - 29.1).abs() < 0.3,
        "PLR {}",
        read[reading::PLR]
    );
}

/// Run `signal` through `device` with the transport `rolling`, at 4 800 frames a block.
fn run_rolling(device: &mut dyn StockDevice, signal: &[f64], rolling: bool) {
    let mut scratch = vec![0.0_f64; 9_600];
    for chunk in signal.chunks(4_800) {
        let take = chunk.len();
        scratch[..take].copy_from_slice(chunk);
        scratch[4_800..4_800 + take].copy_from_slice(chunk);
        let (head, rest) = scratch.split_at_mut(4_800);
        let mut block = Block {
            lanes: [&mut head[..take], &mut rest[..take]],
            notes: &[],
            context: Context {
                sample_rate: GATE_RATE,
                rolling,
                ..Context::default()
            },
        };
        device.process(&mut block);
    }
}

#[test]
fn the_meter_pauses_resets_and_starts_again_with_playback() {
    let integrated = |device: &dyn StockDevice| {
        let mut out = [0.0_f32; READINGS];
        device.readings(&mut out);
        out[reading::INTEGRATED]
    };
    let loud = tone_segments(&[(-14.0, 6.0)]);
    let quiet = tone_segments(&[(-30.0, 6.0)]);
    let mut device = limiter(&[(CEILING, 0.0)]);
    run_rolling(device.as_mut(), &loud, true);
    assert!((integrated(device.as_ref()) + 14.0).abs() < 0.1);
    // Paused: the quiet part is not measured.
    device.set_param(METER, 1.0);
    run_rolling(device.as_mut(), &quiet, true);
    assert!(
        (integrated(device.as_ref()) + 14.0).abs() < 0.1,
        "a paused meter measured"
    );
    // Stopped and started again: Auto Reset starts the measurement over.
    device.set_param(METER, 0.0);
    run_rolling(device.as_mut(), &quiet[..4_800], false);
    run_rolling(device.as_mut(), &quiet, true);
    assert!(
        (integrated(device.as_ref()) + 30.0).abs() < 0.1,
        "playback did not reset it"
    );
    // ⚠ A transport stop (the device's `reset`) keeps the reading.
    device.reset();
    assert!(
        (integrated(device.as_ref()) + 30.0).abs() < 0.1,
        "a stop emptied the meter"
    );
    // Without Auto Reset, a new play carries on measuring: six seconds at −24 after six at −30
    // read about −26, where a reset would read −24.
    device.set_param(AUTO_RESET, 0.0);
    run_rolling(device.as_mut(), &quiet[..4_800], false);
    run_rolling(device.as_mut(), &tone_segments(&[(-24.0, 6.0)]), true);
    let both = integrated(device.as_ref());
    assert!(
        both > -29.5 && both < -24.5,
        "it reset without Auto Reset ({both})"
    );
    // Reset, held, empties it.
    device.set_param(METER, 2.0);
    run_rolling(device.as_mut(), &loud[..4_800], true);
    assert!(integrated(device.as_ref()) <= wavelyne_studio::util::FLOOR_DB);
}

#[test]
fn delta_nulls_with_the_output_against_the_input() {
    // ⛔⛔ **TASK-624's Verify.** The output and the delta, rendered apart, sum to the input at
    // the output's delay (after the gain, at unity gain's level) — at every algorithm, wideband
    // and multiband, with the dither and the DC filter on: delta is exactly what was taken off.
    let (left, right) = programme(19_200, 1.0);
    for multiband in [0.0, 1.0] {
        for character in 0..VOICINGS.len() {
            for (unity, bits) in [(0.0, 0.0), (1.0, 5.0)] {
                #[allow(clippy::cast_precision_loss)]
                let controls = vec![
                    (CEILING, -1.0),
                    (GAIN, 9.0),
                    (CHARACTER, character as f64),
                    (MULTIBAND, multiband),
                    (UNITY_GAIN, unity),
                    (BIT_DEPTH, bits),
                    (NOISE_SHAPING, 3.0),
                    (BAND_GAIN_1 + 2, 4.0),
                ];
                let mut normal = limiter(&controls);
                let mut with_delta = controls.clone();
                with_delta.push((DELTA, 1.0));
                let mut removed = limiter(&with_delta);
                let latency = normal.latency_samples() as usize;
                let (out_left, _) = render_stereo(normal.as_mut(), &left, &right, 480);
                let (delta_left, _) = render_stereo(removed.as_mut(), &left, &right, 480);
                // ⚠ The reference: the input at the output's level and delay — in the multiband
                // mode the five bands at unity (their sum is an all-pass of the input).
                let gain = if unity > 0.0 {
                    1.0
                } else {
                    level::from_db(9.0)
                };
                let mut tree = Tree::default();
                tree.design(&[120.0, 600.0, 2_500.0, 8_000.0], SLOPE, GATE_RATE);
                let reference: Vec<f64> = left
                    .iter()
                    .map(|x| {
                        let x = x * level::from_db(9.0);
                        let x = if multiband > 0.0 {
                            let mut bands = [0.0; MAX_BANDS];
                            tree.split(x, &mut bands);
                            bands[..BANDS].iter().sum()
                        } else {
                            x
                        };
                        x * gain / level::from_db(9.0)
                    })
                    .collect();
                let mut worst = 0.0_f64;
                for index in latency..left.len() {
                    let summed = out_left[index] + delta_left[index];
                    worst = worst.max((summed - reference[index - latency]).abs());
                }
                assert!(
                    worst < 1e-9,
                    "multiband {multiband}, algorithm {character}, unity {unity}: output and \
                     delta missed the input by {worst:e}"
                );
                // ⚠ The presence half: it did take something off.
                let taken = delta_left.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
                assert!(
                    taken > 0.05,
                    "nothing was removed, so the null proves nothing"
                );
            }
        }
    }
}

/// The RMS of `samples`, dB.
fn rms_db(samples: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let mean = samples.iter().map(|x| x * x).sum::<f64>() / samples.len().max(1) as f64;
    level::power_to_db(mean)
}

#[test]
fn the_eight_algorithms_are_eight() {
    // ⛔ D7: eight fixed laws, the producer's choice — and no two the same on programme.
    let (left, right) = programme(24_000, 2.0);
    let renders: Vec<Vec<f64>> = (0..VOICINGS.len())
        .map(|character| {
            #[allow(clippy::cast_precision_loss)]
            let mut device = limiter(&[(CEILING, -1.0), (CHARACTER, character as f64)]);
            render_stereo(device.as_mut(), &left, &right, 480).0
        })
        .collect();
    for a in 0..renders.len() {
        for b in a + 1..renders.len() {
            let apart = renders[a]
                .iter()
                .zip(&renders[b])
                .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
            assert!(apart > 1e-3, "algorithms {a} and {b} rendered the same");
        }
    }
    // ⚠ Dense is the loudest of them at the same drive; Hold, which gives loudness up for
    // cleanness, is quieter than Clear.
    let loudness: Vec<f64> = renders
        .iter()
        .map(|render| rms_db(&render[4_800..]))
        .collect();
    assert!(
        loudness[5] > loudness[0] + 0.3,
        "Dense {} against Clear {}",
        loudness[5],
        loudness[0]
    );
    assert!(
        loudness[2] < loudness[0],
        "Hold {} against Clear {}",
        loudness[2],
        loudness[0]
    );
}

/// The gain a limiter applies to a quiet DC bed `after_ms` after a burst of `burst_ms` ends,
/// read sample for sample through the bed, dB.
fn bed_after_a_burst(controls: &[(usize, f64)], burst_ms: f64, after_ms: f64) -> f64 {
    let mut device = limiter(controls);
    let latency = device.latency_samples() as usize;
    let onset = 24_000;
    let burst = ms_to_samples(burst_ms, GATE_RATE);
    let frames = onset + burst + 48_000;
    let bed = 0.02;
    // ⚠ A 1 kHz burst: its crests come closer together than the look-ahead hold, so the held
    // gain is steady for the length of it — a reduction sustained, not one per crest.
    let input: Vec<f64> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            if (onset..onset + burst).contains(&n) {
                1.5f64.mul_add((TAU * 1_000.0 * t).sin(), bed)
            } else {
                bed
            }
        })
        .collect();
    let output = render(device.as_mut(), &input, 480);
    let at = onset + burst + ms_to_samples(after_ms, GATE_RATE);
    level::to_db(output[at + latency] / bed)
}

#[test]
fn crisp_keeps_more_of_what_comes_just_before_a_transient() {
    // Crisp's ramp drops late: a DC bed a little before a transient is turned down less than by
    // Clear's straight ramp, and Glue's early one turns it down most.
    let pre = |character: f64| {
        let mut device = limiter(&[(CEILING, -1.0), (LOOKAHEAD, 5.0), (CHARACTER, character)]);
        let latency = device.latency_samples() as usize;
        let onset = 12_000;
        let mut input = vec![0.05_f64; 24_000];
        for sample in &mut input[onset..onset + 100] {
            *sample += 2.0;
        }
        let output = render(device.as_mut(), &input, 480);
        // 2 ms before the onset: inside the 5 ms look-ahead.
        let at = onset - ms_to_samples(2.0, GATE_RATE);
        output[at + latency] / input[at]
    };
    let (glue, clear, crisp) = (pre(7.0), pre(0.0), pre(3.0));
    assert!(
        crisp > clear && clear > glue,
        "Glue {glue:.3}, Clear {clear:.3}, Crisp {crisp:.3}"
    );
}

#[test]
fn snap_lets_go_sooner_than_hold() {
    let after =
        |character: f64| bed_after_a_burst(&[(CEILING, -1.0), (CHARACTER, character)], 50.0, 30.0);
    let (snap, clear, hold) = (after(1.0), after(0.0), after(2.0));
    assert!(
        snap > clear && clear > hold,
        "Snap {snap:.2}, Clear {clear:.2}, Hold {hold:.2} dB"
    );
}

#[test]
fn the_attack_engages_the_release_stage_only_for_what_is_sustained() {
    // ⛔ The reference's two stages inside one envelope (D6): 150 ms after a burst the transient
    // recovery is home, so what is left is the release stage — which a long Attack keeps out of
    // a short burst, and lets into a sustained one.
    let controls = |attack: f64| [(CEILING, -1.0), (CHARACTER, 6.0), (ATTACK, attack)];
    let short_quick = bed_after_a_burst(&controls(0.0), 50.0, 150.0);
    let short_slow = bed_after_a_burst(&controls(200.0), 50.0, 150.0);
    let long_slow = bed_after_a_burst(&controls(200.0), 1_000.0, 150.0);
    assert!(
        short_slow > short_quick + 0.4,
        "a 200 ms attack left {short_slow:.2} dB after a short burst, none {short_quick:.2}"
    );
    assert!(
        long_slow < short_slow - 0.4,
        "a sustained burst ({long_slow:.2} dB after) let go as soon as a short one \
         ({short_slow:.2})"
    );
}

#[test]
fn adaptive_holds_deep_reduction_longer_than_light() {
    // The transient recovery slows as the reduction deepens: 20 ms after a short burst, more of
    // a deep reduction is left, as a share of the gain it took, than of a light one.
    let left_of = |over_db: f64| -> f64 {
        let controls = [(CEILING, -20.0), (CHARACTER, 6.0), (RELEASE, 100.0)];
        let mut device = limiter(&controls);
        let latency = device.latency_samples() as usize;
        let onset = 24_000;
        let burst = ms_to_samples(5.0, GATE_RATE);
        let bed = 0.005;
        let input: Vec<f64> = (0..48_000)
            .map(|n| {
                if (onset..onset + burst).contains(&n) {
                    level::from_db(-20.0 + over_db)
                } else {
                    bed
                }
            })
            .collect();
        let output = render(device.as_mut(), &input, 480);
        let deepest = (onset..onset + burst)
            .map(|n| output[n + latency] / input[n])
            .fold(1.0_f64, f64::min);
        let at = onset + burst + ms_to_samples(20.0, GATE_RATE);
        let gain = output[at + latency] / bed;
        (1.0 - gain) / (1.0 - deepest)
    };
    let (light, deep) = (left_of(3.0), left_of(18.0));
    assert!(
        deep > light + 0.05,
        "deep {deep:.3} against light {light:.3} of the reduction left"
    );
}

#[test]
fn the_links_are_set_apart() {
    // ⛔ A peak on the left alone. Transient link off: the right is untouched by it. Full: the
    // right is ducked with it.
    let frames = 24_000;
    let left: Vec<f64> = (0..frames)
        .map(|n| {
            if (12_000..12_480).contains(&n) {
                3.0
            } else {
                0.0
            }
        })
        .collect();
    let right = sine(300.0, 0.2, frames, GATE_RATE);
    let right_moved = |transient: f64, release: f64| -> f64 {
        let mut device = limiter(&[
            (CEILING, -1.0),
            (TRANSIENT_LINK, transient),
            (RELEASE_LINK, release),
        ]);
        let latency = device.latency_samples() as usize;
        let (_, out) = render_stereo(device.as_mut(), &left, &right, 480);
        (0..frames - latency).fold(0.0_f64, |most, index| {
            most.max((out[index + latency] - right[index]).abs())
        })
    };
    assert!(right_moved(0.0, 0.0) < 1e-12, "unlinked, the right moved");
    assert!(right_moved(100.0, 100.0) > 0.1, "linked, the right stayed");
    // ⚠ The release link alone, with no attack: the release stage engages at once, so it
    // carries the duck across.
    assert!(right_moved(0.0, 100.0) > 0.1);
}

#[test]
fn unity_gain_hears_the_limiting_at_the_inputs_level() {
    // 12 dB of gain into it: with unity gain on, a quiet stretch comes out at its own level.
    let input = sine(440.0, 0.01, 24_000, GATE_RATE);
    for (unity, want) in [(0.0, 12.0), (1.0, 0.0)] {
        let mut device = limiter(&[(GAIN, 12.0), (UNITY_GAIN, unity)]);
        let latency = device.latency_samples() as usize;
        let output = render(device.as_mut(), &input, 480);
        let gain = rms_db(&output[4_800 + latency..]) - rms_db(&input[4_800..24_000 - latency]);
        assert!((gain - want).abs() < 0.01, "unity {unity}: {gain:.3} dB");
    }
}

#[test]
fn the_dc_filter_makes_the_limiting_symmetrical() {
    // A tone riding on an offset: limited as it stands, its two halves are cut unequally; with
    // the filter the offset is gone and the positive and negative peaks match.
    let input: Vec<f64> = sine(200.0, 0.8, 96_000, GATE_RATE)
        .iter()
        .map(|x| x + 0.5)
        .collect();
    let asymmetry = |filter: f64| -> (f64, f64) {
        let mut device = limiter(&[(CEILING, -1.0), (GAIN, 3.0), (DC_FILTER, filter)]);
        let output = render(device.as_mut(), &input, 480);
        let tail = &output[72_000..];
        let high = tail.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let low = tail.iter().copied().fold(f64::INFINITY, f64::min);
        #[allow(clippy::cast_precision_loss)]
        let mean = tail.iter().sum::<f64>() / tail.len() as f64;
        ((high + low).abs(), mean.abs())
    };
    let (skew_off, mean_off) = asymmetry(0.0);
    let (skew_on, mean_on) = asymmetry(1.0);
    assert!(
        mean_off > 0.2 && mean_on < 0.01,
        "the offset: off {mean_off:.3}, on {mean_on:.3}"
    );
    assert!(
        skew_on < 0.02 && skew_off > 0.2,
        "the peaks' imbalance: off {skew_off:.3}, on {skew_on:.3}"
    );
}

#[test]
fn the_bit_depth_requantises_and_silence_stays_silence() {
    for (choice, bits) in BIT_DEPTHS.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let mut device = limiter(&[(BIT_DEPTH, (choice + 1) as f64), (NOISE_SHAPING, 2.0)]);
        let steps = f64::from(2_u32.pow(bits - 1));
        let output = render(device.as_mut(), &sine(440.0, 0.3, 9_600, GATE_RATE), 480);
        assert!(
            output
                .iter()
                .all(|y| ((y * steps) - (y * steps).round()).abs() < 1e-6),
            "{bits} bits: off the grid"
        );
        assert!(output.iter().any(|y| *y != 0.0));
        let mut silent = limiter(&[(BIT_DEPTH, 5.0), (DITHER, 1.0)]);
        let quiet = render(silent.as_mut(), &vec![0.0; 9_600], 480);
        assert!(
            quiet.iter().all(|y| *y == 0.0),
            "the dither hissed over silence"
        );
    }
}

#[test]
fn two_limiters_draw_two_dithers_and_one_draws_the_same_every_time() {
    // ⛔ The integration follow-ups (2026-11-14): the dither's seed folds in the instance's
    // identity, so two limiters in one project (one seed) no longer add the same noise — and one
    // limiter adds the same noise on every render. ⚠ Identity zero is the project's seed alone:
    // the noise every limiter drew before, to the bit.
    let render_with = |identity: Option<u64>| -> Vec<f64> {
        let spec = registry::find("limiter").expect("on the roster");
        let mut device = Limiter::new(spec);
        device.set_param(BIT_DEPTH, 5.0);
        device.set_param(DITHER, 1.0);
        device.prepare(GATE_RATE, 512);
        device.settle();
        if let Some(identity) = identity {
            device.set_identity_seed(identity);
        }
        render(&mut device, &sine(440.0, 0.3, 9_600, GATE_RATE), 480)
    };
    let bits = |samples: &[f64]| samples.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    let (one, two) = (render_with(Some(1)), render_with(Some(2)));
    assert_ne!(bits(&one), bits(&two), "two limiters drew the same dither");
    assert_eq!(
        bits(&one),
        bits(&render_with(Some(1))),
        "one limiter's dither moved"
    );
    let before = render(
        limiter(&[(BIT_DEPTH, 5.0), (DITHER, 1.0)]).as_mut(),
        &sine(440.0, 0.3, 9_600, GATE_RATE),
        480,
    );
    assert_eq!(bits(&render_with(Some(0))), bits(&before));
    assert_eq!(bits(&render_with(None)), bits(&before));
    assert_eq!(dither_seed(42, 0), 42);
}

#[test]
fn an_outside_key_triggers_the_limiting() {
    // ⛔ Stem mastering: a quiet stem limited by the mix's peaks on the key. Without a key it
    // passes untouched.
    let frames = 24_000;
    let stem = sine(330.0, 0.1, frames, GATE_RATE);
    let mix: Vec<f64> = (0..frames)
        .map(|n| {
            if (12_000..14_400).contains(&n) {
                3.0
            } else {
                0.05
            }
        })
        .collect();
    for character in [0.0, 5.0] {
        let mut device = limiter(&[(CEILING, -1.0), (CHARACTER, character)]);
        assert!(device.takes_key());
        let latency = device.latency_samples() as usize;
        let mut scratch = vec![0.0_f64; 2 * 480];
        let mut out = Vec::new();
        for (chunk, key) in stem.chunks(480).zip(mix.chunks(480)) {
            scratch[..480].copy_from_slice(chunk);
            scratch[480..].copy_from_slice(chunk);
            let (head, rest) = scratch.split_at_mut(480);
            let mut block = Block {
                lanes: [head, rest],
                notes: &[],
                context: Context {
                    sample_rate: GATE_RATE,
                    rolling: true,
                    ..Context::default()
                },
            };
            device.process_keyed(&mut block, [key, key]);
            out.extend_from_slice(&scratch[..480]);
        }
        let during =
            rms_db(&out[13_000 + latency..14_000 + latency]) - rms_db(&stem[13_000..14_000]);
        let away = rms_db(&out[4_800 + latency..9_600 + latency]) - rms_db(&stem[4_800..9_600]);
        assert!(
            during < -8.0,
            "algorithm {character}: the key ducked the stem by {during:.2} dB"
        );
        assert!(
            away.abs() < 0.01,
            "algorithm {character}: away from the key it moved {away:.3}"
        );
    }
}

#[test]
fn a_band_at_unity_passes_and_a_band_gain_lifts_its_band() {
    // ⛔ Bands with no gain change and no limiting sum flat; Band 3 at +6 dB lifts a tone in the
    // middle of it by six and leaves one in band 1 alone. ⚠ Band 3 is opened to 300–5 000 Hz
    // so 1.2 kHz is well inside it: an LR4 band shares its edges with its neighbours.
    let measure = |gain: f64, hz: f64| -> f64 {
        let mut device = limiter(&[
            (MULTIBAND, 1.0),
            (CROSSOVER_1 + 1, 300.0),
            (CROSSOVER_1 + 2, 5_000.0),
            (BAND_GAIN_1 + 2, gain),
        ]);
        let latency = device.latency_samples() as usize;
        let input = sine(hz, 0.05, 48_000, GATE_RATE);
        let output = render(device.as_mut(), &input, 480);
        crate::testing::magnitude_at(&output[24_000 + latency..], hz, GATE_RATE)
            / crate::testing::magnitude_at(&input[24_000..48_000 - latency], hz, GATE_RATE)
    };
    for hz in [60.0, 300.0, 1_200.0, 4_500.0, 12_000.0] {
        let db = 20.0 * measure(0.0, hz).log10();
        assert!(
            db.abs() < 0.05,
            "at {hz} Hz the unity bands moved {db:.3} dB"
        );
    }
    let lifted = 20.0 * measure(6.0, 1_200.0).log10();
    let left = 20.0 * measure(6.0, 60.0).log10();
    assert!(
        (lifted - 6.0).abs() < 0.2,
        "band 3 at +6 lifted 1.2 kHz by {lifted:.2}"
    );
    assert!(left.abs() < 0.1, "band 3 at +6 moved 60 Hz by {left:.2}");
}

/// The multiband gain on a quiet high tone while a loud low one drives the limiter.
fn high_tone_under_a_loud_low_one(controls: &[(usize, f64)]) -> f64 {
    let mut base = vec![(CEILING, -1.0), (MULTIBAND, 1.0)];
    base.extend_from_slice(controls);
    let mut device = limiter(&base);
    let latency = device.latency_samples() as usize;
    let frames = 48_000;
    let low = sine(60.0, 3.0, frames, GATE_RATE);
    let high = sine(6_000.0, 0.05, frames, GATE_RATE);
    let input: Vec<f64> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
    let output = render(device.as_mut(), &input, 480);
    let at = &output[24_000 + latency..];
    20.0 * (crate::testing::magnitude_at(at, 6_000.0, GATE_RATE) / 0.05).log10()
}

/// Band 4 (2.5–8 kHz, the 6 kHz tone's).
const HIGH_BAND: usize = 3;

#[test]
fn separation_keeps_one_bands_peaks_from_ducking_another() {
    // At no separation every band reduces together (a wideband limiter with an EQ); apart, the
    // loud low band is limited alone and the quiet high one is spared its ducking. ⚠ Not all of
    // it: where the two sum over the ceiling the guard (D6b's only stage after the sum, placed
    // under the ceiling by the Separation) shaves the crests, and the high tone rides them.
    let together = high_tone_under_a_loud_low_one(&[(SEPARATION, 0.0)]);
    let half = high_tone_under_a_loud_low_one(&[(SEPARATION, 50.0)]);
    let apart = high_tone_under_a_loud_low_one(&[(SEPARATION, 100.0)]);
    println!(
        "a 6 kHz tone under 60 Hz +9 dB: separation 0 {together:.2} dB, 50 {half:.2} dB, \
         100 {apart:.2} dB"
    );
    assert!(
        together < -8.0,
        "with no separation the highs were ducked only {together:.2} dB"
    );
    assert!(
        apart > together + 3.0,
        "with full separation the highs moved {apart:.2} dB"
    );
    // ⚠ Half way, the high band's detector still hears half of a band 9.5 dB over the ceiling:
    // spared a little, and never ducked more than with none.
    assert!(
        half >= together,
        "with half separation the highs moved {half:.2} dB"
    );
}

#[test]
fn priority_spares_a_band_and_its_link_follows_the_gain() {
    // A band with priority is reduced less: the high band at +12 dB of priority, at half
    // separation, keeps more of itself under the low band's peaks.
    let plain = high_tone_under_a_loud_low_one(&[(SEPARATION, 50.0)]);
    let favoured =
        high_tone_under_a_loud_low_one(&[(SEPARATION, 50.0), (BAND_PRIORITY_1 + HIGH_BAND, 12.0)]);
    assert!(
        favoured > plain + 2.0,
        "priority: {favoured:.2} against {plain:.2} dB"
    );
    // ⚠ The link: the band's gain at +6 with the link on lifts its priority by six too.
    let linked = high_tone_under_a_loud_low_one(&[
        (SEPARATION, 50.0),
        (BAND_GAIN_1 + HIGH_BAND, 6.0),
        (PRIORITY_LINK, 1.0),
    ]);
    let unlinked =
        high_tone_under_a_loud_low_one(&[(SEPARATION, 50.0), (BAND_GAIN_1 + HIGH_BAND, 6.0)]);
    assert!(
        linked > unlinked + 1.0,
        "the link: {linked:.2} against {unlinked:.2} dB"
    );
}

#[test]
fn a_solo_plays_one_band_and_measures_as_before() {
    // Unlimited, the five solos sum to the whole; limited, a solo's reduction is the whole's —
    // a solo changes what is heard, never what is measured.
    let render_with = |solo: f64, level: f64| {
        let input = programme(24_000, level).0;
        let mut device = limiter(&[(MULTIBAND, 1.0), (BAND_SOLO, solo), (CEILING, 0.0)]);
        let mut reductions = Vec::new();
        let mut out = Vec::new();
        for chunk in input.chunks(480) {
            out.extend(render(device.as_mut(), chunk, 480));
            reductions.push(device.reduction_db().expect("a reading"));
        }
        (out, reductions)
    };
    let (all, all_reductions) = render_with(0.0, 0.1);
    let mut summed = vec![0.0_f64; all.len()];
    for band in 1..=BANDS {
        #[allow(clippy::cast_precision_loss)]
        let (solo, _) = render_with(band as f64, 0.1);
        assert!(
            solo.iter().any(|x| x.abs() > 1e-4),
            "band {band} soloed was silent"
        );
        for (total, x) in summed.iter_mut().zip(solo) {
            *total += x;
        }
    }
    let worst = summed
        .iter()
        .zip(&all)
        .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
    assert!(
        worst < 1e-9,
        "the solos summed {worst:e} away from the whole"
    );
    assert!(all_reductions.iter().all(|db| *db == 0.0));
    let (_, loud) = render_with(0.0, 1.5);
    let (_, soloed) = render_with(2.0, 1.5);
    assert_eq!(loud, soloed, "a solo changed what was measured");
    assert!(loud.iter().any(|db| *db < -1.0));
}

#[test]
fn the_crossovers_move_the_bands() {
    // A 300 Hz tone lifted by band 2's gain while crossover 1 sits under it, and by band 1's
    // once crossover 1 moves above it.
    let level_with = |crossover: f64, band: usize| -> f64 {
        let mut device = limiter(&[
            (MULTIBAND, 1.0),
            (CROSSOVER_1, crossover),
            (BAND_GAIN_1 + band, 6.0),
        ]);
        let latency = device.latency_samples() as usize;
        let input = sine(300.0, 0.05, 48_000, GATE_RATE);
        let output = render(device.as_mut(), &input, 480);
        20.0 * (crate::testing::magnitude_at(&output[24_000 + latency..], 300.0, GATE_RATE) / 0.05)
            .log10()
    };
    assert!(level_with(100.0, 1) > 5.0);
    assert!(level_with(350.0, 0) > 3.0);
    assert!(level_with(100.0, 0) < 1.0);
}

#[test]
fn the_reduction_trace_reads_each_blocks_deepest_gain() {
    let mut device = limiter(&[(CEILING, -1.0)]);
    let (left, right) = programme(4_800, 2.0);
    let _ = render_stereo(device.as_mut(), &left, &right, 4_800);
    let reduction = device.reduction_db().expect("a limiter reports one");
    assert!(
        reduction < -3.0,
        "a programme 6 dB over read {reduction:.2} dB"
    );
    let (left, right) = programme(4_800, 0.01);
    let _ = render_stereo(device.as_mut(), &left, &right, 4_800);
}

#[test]
fn its_output_does_not_depend_on_how_the_host_splits_the_stream() {
    // ⛔ Every new path at the host's periods: the algorithms, the multiband mode, the dither,
    // Dense's pre-clip and the guard.
    let (left, right) = crate::testing::host_signal(9_600);
    let left: Vec<f64> = left.iter().map(|x| x * 4.0).collect();
    let right: Vec<f64> = right.iter().map(|x| x * 4.0).collect();
    for controls in [
        vec![(CHARACTER, 5.0)],
        vec![(CHARACTER, 6.0), (ATTACK, 40.0), (TRANSIENT_LINK, 30.0)],
        vec![(MULTIBAND, 1.0), (SEPARATION, 80.0)],
        vec![(BIT_DEPTH, 5.0), (NOISE_SHAPING, 3.0), (DC_FILTER, 1.0)],
        vec![(UNITY_GAIN, 1.0), (GAIN, 12.0), (OVERSAMPLE, 5.0)],
    ] {
        let (block, apart) =
            crate::testing::block_size_deviation("limiter", &controls, &left, &right)
                .expect("built");
        assert!(
            apart < 1e-9,
            "{controls:?}: at {block} frames it moved {apart:e}"
        );
    }
}

#[test]
fn the_readings_are_handed_over() {
    let mut device = limiter(&[]);
    let _ = render(device.as_mut(), &sine(1_000.0, 0.1, 48_000, GATE_RATE), 480);
    let mut out = [0.0_f32; READINGS];
    assert!(device.readings(&mut out));
    assert!(out[reading::MOMENTARY] > -30.0 && out[reading::MOMENTARY] < -15.0);
    assert!((out[reading::TRUE_PEAK] + 20.0).abs() < 0.2);
}

// ── The multiband split on the crate's one crossover (the integration follow-ups) ───────────────

#[test]
fn crossovers_dragged_past_each_other_stop() {
    let corners = ordered([500.0, 100.0, 100.0, 30_000.0], GATE_RATE);
    assert!(corners
        .windows(2)
        .all(|pair| pair[1] >= pair[0] * MIN_SPREAD - 1e-9));
    assert!(corners[3] <= GATE_RATE * 0.45);
}

/// The multiband limiter's gain at `hz` with `controls`, no limiting: a quiet tone through it,
/// read over a second once it has settled. ⚠ No separation, so the guard is its plain delay
/// rather than its oversampler.
fn multiband_gain_db(controls: &[(usize, f64)], hz: f64) -> f64 {
    let mut settings = vec![(SEPARATION, 0.0)];
    settings.extend_from_slice(controls);
    let mut device = limiter(&settings);
    let latency = device.latency_samples() as usize;
    let input = sine(hz, 0.05, 96_000, GATE_RATE);
    let output = render(device.as_mut(), &input, 480);
    20.0 * (crate::testing::magnitude_at(&output[48_000 + latency..], hz, GATE_RATE)
        / crate::testing::magnitude_at(&input[48_000..96_000 - latency], hz, GATE_RATE))
    .log10()
}

#[test]
fn in_both_phases_the_five_bands_sum_flat_and_each_holds_its_own_range() {
    // ⛔ The split is `crate::crossover`'s, minimum phase or linear: across the crossover regions
    // and between them the five sum within 0.05 dB of the input, and a tone in the middle of a
    // band is loudest with that band soloed.
    for phase in [0.0, 1.0] {
        for hz in [
            30.0, 90.0, 120.0, 400.0, 600.0, 1_500.0, 2_500.0, 5_000.0, 8_000.0, 15_000.0,
        ] {
            let db = multiband_gain_db(&[(MULTIBAND, 1.0), (CROSSOVER_PHASE, phase)], hz);
            assert!(
                db.abs() < 0.05,
                "phase {phase}: at {hz} Hz the bands summed to {db:.3} dB"
            );
        }
        for (band, hz) in [50.0, 280.0, 1_200.0, 4_500.0, 14_000.0].iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let levels: Vec<f64> = (0..BANDS)
                .map(|solo| {
                    multiband_gain_db(
                        &[
                            (MULTIBAND, 1.0),
                            (CROSSOVER_PHASE, phase),
                            (BAND_SOLO, (solo + 1) as f64),
                        ],
                        *hz,
                    )
                })
                .collect();
            let (loudest, _) = levels
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .expect("five bands");
            assert_eq!(
                loudest,
                band,
                "phase {phase}: {hz} Hz was loudest in band {}",
                loudest + 1
            );
        }
    }
}

#[test]
fn the_linear_split_is_the_input_one_frame_late_and_declares_it() {
    // ⛔ Linear phase: the five bands sum to the input itself, a frame late — so a multiband
    // limiter that limits nothing (no separation: the guard's plain delay) is its input delayed
    // by exactly what it declares, to rounding, where minimum phase is an all-pass of it.
    let (left, right) = programme(48_000, 0.05);
    let frame = linear_frame(GATE_RATE);
    for lookahead in [1.5, 4.0] {
        let minimum = limiter(&[(LOOKAHEAD, lookahead), (MULTIBAND, 1.0), (SEPARATION, 0.0)])
            .latency_samples() as usize;
        let mut device = limiter(&[
            (LOOKAHEAD, lookahead),
            (MULTIBAND, 1.0),
            (SEPARATION, 0.0),
            (CROSSOVER_PHASE, 1.0),
        ]);
        let declared = device.latency_samples() as usize;
        assert_eq!(
            declared,
            minimum + frame,
            "the frame is the linear split's latency"
        );
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 441);
        let worst = (declared..left.len())
            .map(|n| {
                (out_left[n] - left[n - declared])
                    .abs()
                    .max((out_right[n] - right[n - declared]).abs())
            })
            .fold(0.0_f64, f64::max);
        assert!(
            worst < 1e-9,
            "lookahead {lookahead}: the linear split missed its input by {worst:e}"
        );
    }
    assert_eq!(
        limiter(&[(LOOKAHEAD, 1.5), (MULTIBAND, 1.0), (CROSSOVER_PHASE, 1.0)]).latency_samples(),
        72 + 48 + 4_096,
        "the look-ahead, the guard's round trip and the frame"
    );
    assert_eq!(
        limiter(&[(LOOKAHEAD, 1.5), (CROSSOVER_PHASE, 1.0)]).latency_samples(),
        72,
        "wideband, the split's phase changes nothing"
    );
}

#[test]
fn in_linear_phase_it_holds_the_ceiling_and_an_outside_key_stays_level_with_the_audio() {
    // ⛔ The ceiling, held in linear phase as in minimum.
    let (left, right) = programme(48_000, 1.0);
    let ceiling = level::from_db(-1.0);
    let mut device = limiter(&[(CEILING, -1.0), (MULTIBAND, 1.0), (CROSSOVER_PHASE, 1.0)]);
    let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);
    let peak = out_left
        .iter()
        .chain(&out_right)
        .fold(0.0_f64, |most, x| most.max(x.abs()));
    assert!(peak <= ceiling + 1e-12, "linear phase let {peak} through");
    assert!(peak > 0.5 * ceiling, "it limited to nothing: {peak}");
    // ⛔ The key, a frame late with the audio: a quiet stem ducked by a loud key exactly where
    // the key was, in both phases (a key a frame early would duck 85 ms too soon).
    let frames = 24_000;
    let stem = sine(330.0, 0.1, frames, GATE_RATE);
    let mix: Vec<f64> = (0..frames)
        .map(|n| {
            if (12_000..14_400).contains(&n) {
                3.0
            } else {
                0.05
            }
        })
        .collect();
    for phase in [0.0, 1.0] {
        let mut device = limiter(&[
            (CEILING, -1.0),
            (MULTIBAND, 1.0),
            (SEPARATION, 0.0),
            (CROSSOVER_PHASE, phase),
        ]);
        let latency = device.latency_samples() as usize;
        let mut scratch = vec![0.0_f64; 2 * 480];
        let mut out = Vec::new();
        for (chunk, key) in stem.chunks(480).zip(mix.chunks(480)) {
            scratch[..480].copy_from_slice(chunk);
            scratch[480..].copy_from_slice(chunk);
            let (head, rest) = scratch.split_at_mut(480);
            let mut block = Block {
                lanes: [head, rest],
                notes: &[],
                context: Context {
                    sample_rate: GATE_RATE,
                    rolling: true,
                    ..Context::default()
                },
            };
            device.process_keyed(&mut block, [key, key]);
            out.extend_from_slice(&scratch[..480]);
        }
        let during =
            rms_db(&out[13_000 + latency..14_000 + latency]) - rms_db(&stem[13_000..14_000]);
        let before = rms_db(&out[6_000 + latency..9_600 + latency]) - rms_db(&stem[6_000..9_600]);
        assert!(
            during < -8.0,
            "phase {phase}: the key ducked the stem by {during:.2} dB"
        );
        assert!(
            before.abs() < 0.05,
            "phase {phase}: before the key it moved {before:.3} dB"
        );
    }
}

/// ⛔ TASK-635: **each band's reduction reaches the face** — a loud 60 Hz tone under a quiet
/// 8 kHz one takes its reduction in band 1 and leaves band 5 near unity; with the multiband mode
/// off the device has no bands to report.
#[test]
fn the_face_reads_each_bands_reduction_and_none_while_the_bands_are_off() {
    let frames = 24_000;
    let low = sine(60.0, 2.0, frames, GATE_RATE);
    let high = sine(8_000.0, 0.05, frames, GATE_RATE);
    let input: Vec<f64> = low.iter().zip(&high).map(|(l, h)| l + h).collect();
    let mut device = limiter(&[(MULTIBAND, 1.0), (CEILING, -1.0)]);
    let _ = render(device.as_mut(), &input, 480);
    let mut bands = [0.0_f32; READINGS];
    assert!(
        device.band_readings(&mut bands),
        "the multiband mode reports its bands"
    );
    assert!(
        bands[0] < -3.0,
        "band 1 took {:.2} dB off a tone 6 dB over",
        bands[0]
    );
    assert!(
        bands[4] > bands[0] + 3.0,
        "band 5 ({:.2} dB) should be spared next to band 1 ({:.2} dB)",
        bands[4],
        bands[0]
    );
    let mut wide = limiter(&[(CEILING, -1.0)]);
    let _ = render(wide.as_mut(), &input, 480);
    assert!(
        !wide.band_readings(&mut bands),
        "a wideband limiter has no bands to show"
    );
}

#[test]
fn only_crossover_phase_is_kept_off_the_audio_thread_and_the_bank_follows_it() {
    // ⛔ TASK-679D: the one control that builds or lets go memory (the linear split's bank) answers
    // no to `param_is_realtime`, so the graph builds the limiter fresh when it moves; every other
    // control moves live.
    let device = limiter(&[]);
    let kept: Vec<&str> = device
        .spec()
        .params
        .iter()
        .enumerate()
        .filter(|(index, _)| !device.param_is_realtime(*index))
        .map(|(_, param)| param.id)
        .collect();
    assert_eq!(kept, ["crossover_phase"]);
    // ⛔ The bank follows the control, at the rate's frame, through a re-prepare at another rate,
    // and the latency declared is the frame the bank has.
    let mut device = limiter(&[(LOOKAHEAD, 1.5), (MULTIBAND, 1.0), (CROSSOVER_PHASE, 1.0)]);
    device.prepare(96_000.0, 512);
    assert_eq!(
        device.latency_samples() as usize,
        ms_to_samples(1.5, 96_000.0).max(TruePeak::SPAN + 1) + 48 + linear_frame(96_000.0),
        "re-prepared at 96 kHz, the frame is 96 kHz's"
    );
    device.set_param(CROSSOVER_PHASE, 0.0);
    assert_eq!(
        device.latency_samples() as usize,
        ms_to_samples(1.5, 96_000.0).max(TruePeak::SPAN + 1) + 48,
        "back in Minimum, no frame"
    );
}
