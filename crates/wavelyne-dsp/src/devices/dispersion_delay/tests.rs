//! ⛔ Wavelyne Dispersion Delay's tests — TASK-462's Verify, and FR-005–FR-008 of the plan.

use super::*;
use crate::registry;
use crate::testing::render_stereo;

const RATE: f64 = 48_000.0;

/// The device with `set` (by id) over its defaults, settled as a rebuild settles it.
fn delay(set: &[(&str, f64)]) -> DispersionDelay {
    let spec = registry::find("dispersion_delay").expect("on the roster");
    let mut device = DispersionDelay::new(spec);
    for (id, value) in set {
        let at = spec
            .index_of(id)
            .unwrap_or_else(|| panic!("no control {id}"));
        device.set_param(at, *value);
    }
    device.settle();
    device
}

/// Only the ladder, heard whole: no echo, no feedback, no dry.
const LADDER_ONLY: [(&str, f64); 4] = [
    ("mix", 100.0),
    ("echo_mix", 0.0),
    ("feedback", 0.0),
    ("stereo_offset", 0.0),
];

/// ⛔ **The group delay of a response, measured**, at `hz`: `Re{ DFT(n·h) / DFT(h) }`, in samples.
fn measured_delay(response: &[f64], hz: f64) -> f64 {
    let omega = core::f64::consts::TAU * hz / RATE;
    let (mut hr, mut hi, mut nr, mut ni) = (0.0, 0.0, 0.0, 0.0);
    for (n, x) in response.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let at = n as f64;
        let (sin, cos) = (omega * at).sin_cos();
        hr += x * cos;
        hi -= x * sin;
        nr += at * x * cos;
        ni -= at * x * sin;
    }
    (nr * hr + ni * hi) / (hr * hr + hi * hi)
}

#[test]
fn the_indices_name_the_controls_the_registry_has() {
    let spec = registry::find("dispersion_delay").expect("on the roster");
    assert_eq!(spec.params.len(), controls::COUNT);
    for (id, index) in [
        ("stages", controls::STAGES),
        ("curve", controls::CURVE),
        ("direction", controls::DIRECTION),
        ("low", controls::LOW),
        ("high", controls::HIGH),
        ("feedback", controls::FEEDBACK),
        ("damping", controls::DAMPING),
        ("stereo_offset", controls::STEREO_OFFSET),
        ("time", controls::TIME),
        ("sync", controls::SYNC),
        ("echo_feedback", controls::ECHO_FEEDBACK),
        ("wow", controls::WOW),
        ("flutter", controls::FLUTTER),
        ("hf_loss", controls::HF_LOSS),
        ("saturation", controls::SATURATION),
        ("head_bump", controls::HEAD_BUMP),
        ("spread", controls::SPREAD),
        ("echo_mix", controls::ECHO_MIX),
        ("mix", controls::MIX),
        ("output", controls::OUTPUT),
    ] {
        assert_eq!(spec.index_of(id), Some(index), "{id}");
    }
}

/// ⛔⛔ **TASK-462's Verify: the group delay follows the drawn curve** — the audio's own delay,
/// measured off an impulse at sixteen points across the band, against the curve the face draws
/// ([`dispersion_curve`]), within 1 % of its peak (the plan's FR-006): every curve, both
/// directions, 1, 64 and 512 stages.
#[test]
fn the_group_delay_follows_the_drawn_curve() {
    for (curve, direction, stages) in [
        (0.0, 0.0, 512.0),
        (1.0, 1.0, 512.0),
        (2.0, 0.0, 512.0),
        (0.0, 1.0, 64.0),
        (1.0, 0.0, 64.0),
        (2.0, 1.0, 1.0),
    ] {
        let mut set = LADDER_ONLY.to_vec();
        set.extend_from_slice(&[
            ("curve", curve),
            ("direction", direction),
            ("stages", stages),
            ("low", 80.0),
            ("high", 6_000.0),
        ]);
        let mut device = delay(&set);
        let values: Vec<f64> = (0..controls::COUNT).map(|at| device.param(at)).collect();
        let points: Vec<f64> = (0..16)
            .map(|p| 80.0 * (6_000.0_f64 / 80.0).powf(0.1 + 0.8 * f64::from(p) / 15.0))
            .collect();
        let [drawn, _] = dispersion_curve(&values, RATE, &points);
        let peak_ms = drawn.iter().fold(0.0_f64, |a, b| a.max(*b)).max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = ((peak_ms / 1_000.0 * RATE * 4.0) as usize + 8_192).next_power_of_two();
        let mut impulse = vec![0.0; length];
        impulse[0] = 0.5;
        let (response, _) = render_stereo(&mut device, &impulse, &impulse, 256);
        for (hz, want_ms) in points.iter().zip(&drawn) {
            let got_ms = measured_delay(&response, *hz) * 1_000.0 / RATE;
            assert!(
                (got_ms - want_ms).abs() < 0.01 * peak_ms,
                "curve {curve}, direction {direction}, {stages} stages, {hz:.0} Hz: measured \
                 {got_ms:.3} ms against the drawn {want_ms:.3} ms (peak {peak_ms:.2})"
            );
        }
    }
}

/// White noise at full scale, seeded.
fn noise(frames: usize, seed: u64) -> Vec<f64> {
    let mut draw = crate::rng::stream(seed, "test/dispersion");
    (0..frames).map(|_| draw.bipolar()).collect()
}

/// The loudest sample of a pair.
fn peak(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .chain(right)
        .fold(0.0_f64, |a, b| a.max(b.abs()))
}

/// ⛔⛔ **The plan's FR-007: feedback to 98 % never past +3 dBFS** — an impulse and full-scale noise,
/// at one stage, 64 and 512, the damping open.
#[test]
fn the_ladders_feedback_never_passes_three_decibels() {
    let ceiling = 10f64.powf(3.0 / 20.0);
    for stages in [1.0, 64.0, 512.0] {
        let mut set = LADDER_ONLY.to_vec();
        set.extend_from_slice(&[
            ("feedback", 98.0),
            ("damping", 20_000.0),
            ("stages", stages),
        ]);
        let mut impulse = vec![0.0; 96_000];
        impulse[10] = 1.0;
        let (l, r) = render_stereo(&mut delay(&set), &impulse, &impulse, 128);
        assert!(
            peak(&l, &r) <= ceiling,
            "{stages} stages, an impulse: {}",
            peak(&l, &r)
        );
        assert!(l.iter().all(|x| x.is_finite()));
        let loud = noise(96_000, 3);
        let (l, r) = render_stereo(&mut delay(&set), &loud, &loud, 128);
        assert!(
            peak(&l, &r) <= ceiling,
            "{stages} stages, noise: {}",
            peak(&l, &r)
        );
        // ⚠ The presence half: the loop is really feeding back.
        let (quiet, _) = render_stereo(&mut delay(&LADDER_ONLY), &impulse, &impulse, 128);
        let tail = |x: &[f64]| x[48_000..].iter().map(|v| v * v).sum::<f64>();
        assert!(
            tail(&l) > 10.0 * tail(&quiet).max(1e-12),
            "{stages} stages: no feedback heard"
        );
    }
}

/// ⛔⛔ **The plan's FR-005: the tape at 100 % repeats stays under +6 dBFS** — full-scale noise for
/// five seconds, the drive at both ends and the head bump at its top.
#[test]
fn the_tapes_repeats_stay_bounded() {
    let ceiling = 10f64.powf(6.0 / 20.0);
    for saturation in [0.0, 18.0] {
        let set = [
            ("mix", 100.0),
            ("echo_mix", 100.0),
            ("echo_feedback", 100.0),
            ("saturation", saturation),
            ("head_bump", 6.0),
            ("hf_loss", 20_000.0),
            ("time", 50.0),
            ("feedback", 98.0),
        ];
        let loud = noise(240_000, 5);
        let (l, r) = render_stereo(&mut delay(&set), &loud, &loud, 512);
        assert!(
            peak(&l, &r) < ceiling,
            "drive {saturation}: {}",
            peak(&l, &r)
        );
        assert!(l.iter().chain(&r).all(|x| x.is_finite()));
    }
}

/// ⛔ **The tape lands its echo on time** — 1 ms, a quarter-second, two seconds: the echo is the
/// ladder's own sound, that many samples later, exactly.
#[test]
fn the_echo_lands_on_its_time() {
    for (ms, samples) in [(1.0, 48), (250.0, 12_000), (2_000.0, 96_000)] {
        let base = [
            ("mix", 100.0),
            ("feedback", 0.0),
            ("echo_feedback", 0.0),
            ("wow", 0.0),
            ("flutter", 0.0),
            ("saturation", 0.0),
            ("stereo_offset", 0.0),
            ("stages", 8.0),
            ("time", ms),
        ];
        let mut with = base.to_vec();
        with.push(("echo_mix", 100.0));
        let mut without = base.to_vec();
        without.push(("echo_mix", 0.0));
        let mut impulse = vec![0.0; samples + 8_000];
        impulse[100] = 0.5;
        let (heard, _) = render_stereo(&mut delay(&without), &impulse, &impulse, 300);
        let (both, _) = render_stereo(&mut delay(&with), &impulse, &impulse, 300);
        let echo: Vec<f64> = both.iter().zip(&heard).map(|(a, b)| a - b).collect();
        let loudest = |x: &[f64]| {
            x.iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map_or(0, |(at, _)| at)
        };
        assert_eq!(loudest(&echo) - loudest(&heard), samples, "{ms} ms");
    }
}

/// ⛔ **Wow and flutter move the read**; with both at zero it holds still.
#[test]
fn wow_and_flutter_move_the_tape() {
    let swing = |wow: f64, flutter: f64| {
        let mut device = delay(&[("time", 500.0), ("wow", wow), ("flutter", flutter)]);
        let silence = vec![0.0; 4_800];
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for _ in 0..20 {
            let _ = render_stereo(&mut device, &silence, &silence, 480);
            low = low.min(device.tapes[0].reading);
            high = high.max(device.tapes[0].reading);
        }
        high - low
    };
    assert!(
        swing(0.0, 0.0) < 1e-9,
        "the tape moved with no wow or flutter"
    );
    assert!(swing(100.0, 0.0) > 10.0, "wow did not move the tape");
    assert!(swing(0.0, 100.0) > 1.0, "flutter did not move the tape");
}

/// ⛔ **What a click leaves**: the loudest sample above 8 kHz, by a fourth-order Butterworth
/// high-pass — where a 440 Hz tone, however far a glide bends it, puts nothing, and a step puts a
/// great deal.
fn click(x: &[f64]) -> f64 {
    let mut out = x.to_vec();
    for q in [0.541_196_1, 1.306_563] {
        let w = core::f64::consts::TAU * 8_000.0 / RATE;
        let alpha = w.sin() / (2.0 * q);
        let cos = w.cos();
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = (
            (1.0 + cos) / 2.0 / a0,
            -(1.0 + cos) / a0,
            (1.0 + cos) / 2.0 / a0,
        );
        let (a1, a2) = (-2.0 * cos / a0, (1.0 - alpha) / a0);
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for sample in &mut out {
            let x0 = *sample;
            let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x0, y1, y0);
            *sample = y0;
        }
    }
    out.iter().skip(256).fold(0.0, |a: f64, b| a.max(b.abs()))
}

/// A steady tone, a quarter of full scale.
fn tone(frames: usize) -> Vec<f64> {
    #[allow(clippy::cast_precision_loss)]
    (0..frames)
        .map(|n| 0.25 * (core::f64::consts::TAU * 440.0 * n as f64 / RATE).sin())
        .collect()
}

/// ⛔⛔ **The plan's FR-006: a stage count changed is glitch-free** — 64 to 512 and to 8 under a
/// steady tone: nothing above 8 kHz past −60 dBFS, while the same count JUMPED (its stages set
/// straight to the new design) clicks well past it.
#[test]
fn a_stage_count_changed_glides_rather_than_clicks() {
    let input = tone(72_000);
    let run = |glide: bool, to: f64| -> f64 {
        let mut set = LADDER_ONLY.to_vec();
        set.push(("stages", 64.0));
        let mut device = delay(&set);
        let _ = render_stereo(&mut device, &input[..24_000], &input[..24_000], 256);
        device.set_param(controls::STAGES, to);
        if !glide {
            device.settle();
        }
        let (moved, _) = render_stereo(&mut device, &input[24_000..], &input[24_000..], 256);
        click(&moved)
    };
    let quiet = 10f64.powf(-60.0 / 20.0);
    let mut loudest = 0.0_f64;
    for to in [512.0, 8.0] {
        let glided = run(true, to);
        assert!(
            glided < quiet,
            "64 → {to}: {:.1} dBFS above 8 kHz",
            20.0 * glided.log10()
        );
        loudest = loudest.max(glided);
    }
    // ⚠ The presence half: the same move made at once clicks, past the line and far past the glide.
    let jumped = run(false, 512.0);
    assert!(
        jumped > 2.0 * quiet && jumped > 5.0 * loudest,
        "a jumped count left only {jumped} against the glide's {loudest} — the test is blind"
    );
}

/// ⛔ **And the tape's time swept is a bend, not a zipper** (the plan's FR-005) — Time automated
/// from 300 ms to 200 ms over a second, a step a block: nothing above 8 kHz past −60 dBFS, where
/// the same steps landed at once zip.
#[test]
fn a_swept_time_bends_rather_than_zips() {
    let input = tone(72_000);
    let run = |slew: bool| -> f64 {
        let mut device = delay(&[
            ("time", 300.0),
            ("echo_mix", 100.0),
            ("mix", 100.0),
            ("wow", 0.0),
            ("flutter", 0.0),
            ("stages", 1.0),
        ]);
        let _ = render_stereo(&mut device, &input[..24_000], &input[..24_000], 128);
        let mut out = Vec::new();
        for (block, piece) in input[24_000..].chunks(128).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let time = (300.0 - block as f64 * 100.0 / 375.0).max(200.0);
            device.set_param(controls::TIME, time);
            if !slew {
                device.settle();
            }
            let (moved, _) = render_stereo(&mut device, piece, piece, 128);
            out.extend(moved);
        }
        click(&out)
    };
    let quiet = 10f64.powf(-60.0 / 20.0);
    let slewed = run(true);
    assert!(
        slewed < quiet,
        "the sweep left {:.1} dBFS above 8 kHz",
        20.0 * slewed.log10()
    );
    let zipped = run(false);
    assert!(
        zipped > 10.0 * quiet,
        "a stepped time left only {zipped} — the test is blind"
    );
}

/// ⛔⛔ **The plan's FR-008: the stereo offset decorrelates, and the meter says so.**
#[test]
fn the_stereo_offset_decorrelates_and_the_meter_reads_it() {
    let input = noise(48_000, 9);
    let correlation = |l: &[f64], r: &[f64]| {
        let cross: f64 = l.iter().zip(r).map(|(a, b)| a * b).sum();
        let power =
            (l.iter().map(|a| a * a).sum::<f64>() * r.iter().map(|b| b * b).sum::<f64>()).sqrt();
        cross / power
    };
    let mut same = LADDER_ONLY.to_vec();
    same.extend_from_slice(&[("stages", 128.0), ("stereo_offset", 0.0)]);
    let mut device = delay(&same);
    let (l, r) = render_stereo(&mut device, &input, &input, 256);
    assert_eq!(l, r, "no offset, and the sides differ");
    let mut apart = same.clone();
    apart.push(("stereo_offset", 60.0));
    let mut device = delay(&apart);
    let (l, r) = render_stereo(&mut device, &input, &input, 256);
    let heard = correlation(&l[24_000..], &r[24_000..]);
    assert!(
        heard < 0.9,
        "sixty percent of an octave apart and still {heard}"
    );
    let metered = device.correlation().expect("it meters one");
    assert!(
        (metered - heard).abs() < 0.15,
        "the meter read {metered}, the sound {heard}"
    );
}

/// ⛔ The face's curve is the shape it was asked for: Down delays the low end, Up the high.
#[test]
fn the_drawn_curve_is_late_where_the_direction_says() {
    let spec = registry::find("dispersion_delay").expect("on the roster");
    let mut values = spec.defaults();
    values[controls::STAGES] = 256.0;
    let points = [150.0, 5_500.0];
    let [down, _] = dispersion_curve(&values, RATE, &points);
    values[controls::DIRECTION] = 1.0;
    let [up, _] = dispersion_curve(&values, RATE, &points);
    assert!(down[0] > 4.0 * down[1], "Down: {down:?}");
    assert!(up[1] > 4.0 * up[0], "Up: {up:?}");
}
