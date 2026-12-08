//! `Wavelyne Sub`'s tests — TASK-605, TASK-606 and TASK-607's Verify lines, each its own test.

use std::f64::consts::TAU;

use super::*;
use crate::complex::Complex;
use crate::fft;
use crate::registry;
use crate::testing;

const RATE: f64 = 48_000.0;

/// The device through the one door, its controls applied and settled.
fn sub(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("sub").expect("Wavelyne Sub is on the roster");
    let values: Vec<(usize, f64)> = controls
        .iter()
        .map(|(id, v)| {
            (
                spec.index_of(id)
                    .unwrap_or_else(|| panic!("no control {id}")),
                *v,
            )
        })
        .collect();
    registry::build_with("sub", &values, RATE, 512).expect("it builds")
}

#[allow(clippy::cast_precision_loss)]
fn seconds(n: usize) -> f64 {
    n as f64 / RATE
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn frames(s: f64) -> usize {
    (s * RATE).round() as usize
}

/// A sine at `hz`, `amplitude`, starting at `phase` radians.
fn sine(hz: f64, amplitude: f64, phase: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| amplitude * (TAU * hz * seconds(i) + phase).sin())
        .collect()
}

/// `signal` through the device, the same on both sides; the left out.
fn through(device: &mut dyn StockDevice, signal: &[f64]) -> Vec<f64> {
    testing::render_stereo(device, signal, signal, 512).0
}

/// ⛔ **The strongest frequency in `signal` between 15 and 600 Hz**, to a small part of a cent:
/// a Hann-windowed transform of 2^18 points, the peak bin and a parabola through its neighbours'
/// logs.
#[allow(clippy::cast_precision_loss)]
fn peak_hz(signal: &[f64]) -> f64 {
    let size = 1 << 18;
    let start = signal.len().saturating_sub(size);
    let used = &signal[start..];
    let mut data: Vec<Complex> = (0..size)
        .map(|i| {
            let x = used.get(i).copied().unwrap_or(0.0);
            let w = 0.5 - 0.5 * (TAU * i as f64 / used.len() as f64).cos();
            Complex::new(x * w, 0.0)
        })
        .collect();
    fft::transform(&mut data);
    let hz_per_bin = RATE / size as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (low, high) = ((15.0 / hz_per_bin) as usize, (600.0 / hz_per_bin) as usize);
    let peak = (low..high)
        .max_by(|a, b| data[*a].norm_sqr().total_cmp(&data[*b].norm_sqr()))
        .expect("a peak");
    let at = |k: usize| data[k].norm_sqr().max(1e-300).ln();
    let (a, b, c) = (at(peak - 1), at(peak), at(peak + 1));
    let offset = 0.5 * (a - c) / (a - 2.0 * b + c);
    (peak as f64 + offset) * hz_per_bin
}

fn cents(heard: f64, wanted: f64) -> f64 {
    1_200.0 * (heard / wanted).log2()
}

#[test]
fn the_control_indices_name_the_registrys_controls() {
    let spec = registry::find("sub").expect("on the roster");
    assert_eq!(spec.params.len(), controls::COUNT);
    for (index, id) in [
        (controls::SUB1_GAIN, "sub1_gain"),
        (controls::SUB2_GAIN, "sub2_gain"),
        (controls::TONE, "tone"),
        (controls::STEADY, "steady"),
        (controls::BLEND, "blend"),
        (controls::OUTPUT, "output"),
        (controls::SUB1_ON, "sub1_on"),
        (controls::SUB1_MODE, "sub1_mode"),
        (controls::SUB1_FREQ, "sub1_freq"),
        (controls::ATTACK, "attack"),
        (controls::DECAY, "decay"),
        (controls::ALIGN, "align"),
        (controls::LOW_MUTE, "low_mute"),
        (controls::SUB1_SOLO, "sub1_solo"),
        (controls::READOUT, "readout"),
        (controls::SUB2_ON, "sub2_on"),
        (controls::SUB2_FREQ, "sub2_freq"),
        (controls::SUB2_WIDTH, "sub2_width"),
        (controls::SMOOTH, "smooth"),
        (controls::SHIFT, "shift"),
        (controls::POLARITY, "polarity"),
        (controls::SUB2_SOLO, "sub2_solo"),
        (controls::STEREO, "stereo"),
        (controls::QUALITY, "quality"),
        (controls::CHARACTER, "character"),
        (controls::OVERSAMPLE, "oversample"),
        (controls::HIGH_PASS, "high_pass"),
        (controls::LOW_PASS, "low_pass"),
        (controls::CROSSOVER, "crossover"),
        (controls::INPUT, "input"),
        (controls::RESOLUTION, "resolution"),
        (controls::BYPASS, "bypass"),
    ] {
        assert_eq!(spec.params[index].id, id, "control {index}");
    }
}

/// ⛔⛔ **TASK-605's Verify: a gliding 808 tracked within ±1 cent at steady state.** The 808
/// falls from 49 Hz and glides up to 65.4 Hz; Sub 1, alone, ends on 65.4 Hz.
#[test]
fn sub1_tracks_a_gliding_808_to_the_cent() {
    let n = frames(7.5);
    let mut phase = 0.0;
    let eight: Vec<f64> = (0..n)
        .map(|i| {
            let t = seconds(i);
            let glide = ((t - 0.5) / 0.4).clamp(0.0, 1.0);
            let hz = 49.0 * (65.4f64 / 49.0).powf(glide);
            phase += hz / RATE;
            0.5 * (TAU * phase).sin()
        })
        .collect();
    let mut device = sub(&[("sub1_solo", 1.0), ("sub1_gain", 0.0)]);
    let out = through(device.as_mut(), &eight);
    let heard = peak_hz(&out);
    let off = cents(heard, 65.4);
    assert!(
        off.abs() <= 1.0,
        "Sub 1 settled at {heard:.4} Hz, {off:.3} ¢ from 65.4"
    );
}

/// ⛔⛔ **TASK-605's Verify: Align's sum is never below the source alone at the fundamental,
/// across every phase offset** — and without Align, it is, at some.
#[test]
fn aligned_the_sum_never_falls_below_the_source() {
    let n = frames(3.0);
    let tail = frames(2.0)..n;
    let mut worst_free = f64::INFINITY;
    for step in 0..8 {
        let offset = f64::from(step) * TAU / 8.0;
        let source = sine(55.0, 0.4, offset, n);
        let alone = testing::magnitude_at(&source[tail.clone()], 55.0, RATE);
        for (align, worst) in [(1.0, None), (0.0, Some(&mut worst_free))] {
            let mut device = sub(&[("sub1_gain", 0.0), ("align", align), ("quality", 2.0)]);
            let out = through(device.as_mut(), &source);
            let summed = testing::magnitude_at(&out[tail.clone()], 55.0, RATE);
            match worst {
                None => assert!(
                    summed >= alone,
                    "aligned at {offset:.2} rad: the sum {summed:.4} fell below the source {alone:.4}"
                ),
                Some(worst) => *worst = worst.min(summed / alone),
            }
        }
    }
    // ⚠ And the test means something: free-running, some phase does cancel.
    assert!(
        worst_free < 1.0,
        "without Align no phase fell below the source (worst {worst_free:.3})"
    );
}

/// ⛔⛔ **TASK-606's Verify: a 100 Hz band's sub lands one octave down within 1 cent** — by every
/// method.
#[test]
fn sub2_lands_a_100_hz_band_an_octave_down_by_every_method() {
    let source = sine(100.0, 0.4, 0.0, frames(7.0));
    for (quality, name) in [(0.0, "Best"), (1.0, "Balanced")] {
        let mut device = sub(&[
            ("sub1_on", 0.0),
            ("sub2_on", 1.0),
            ("sub2_solo", 1.0),
            ("sub2_gain", 0.0),
            ("sub2_freq", 50.0),
            ("smooth", 0.0),
            ("quality", quality),
        ]);
        let out = through(device.as_mut(), &source);
        let heard = peak_hz(&out);
        let off = cents(heard, 50.0);
        assert!(
            off.abs() <= 1.0,
            "{name}: {heard:.4} Hz, {off:.3} ¢ from 50"
        );
        assert!(
            testing::magnitude_at(&out[frames(5.0)..], 50.0, RATE) > 0.05,
            "{name}: the sub is too quiet to be one"
        );
    }
}

/// ⛔⛔ **TASK-606's Verify: Smooth at 0 keeps a kick's transient within 1 ms** — the output's
/// onset, its latency taken out, within a millisecond of the source's, by every method.
#[test]
fn smooth_at_nothing_keeps_a_kicks_transient() {
    let n = frames(3.0);
    let kick: Vec<f64> = (0..n)
        .map(|i| {
            let since = seconds(i) % 1.0 - 0.25;
            if (0.0..0.4).contains(&since) {
                let phase = 45.0f64.mul_add(since, 105.0 * 0.03 * (1.0 - (-since / 0.03).exp()));
                0.6 * (TAU * phase).sin() * (-since / 0.2).exp()
            } else {
                0.0
            }
        })
        .collect();
    // ⚠ The kicks start at 0.25, 1.25 and 2.25 s; each onset is looked for in a window 100 ms
    // either side, as the first sample over a tenth of that window's peak. ▶ The first draft
    // re-armed whenever a sample fell under a hundredth of the line — which a ringing sub's every
    // zero crossing does — and counted six kicks for three.
    let starts = [frames(0.25), frames(1.25), frames(2.25)];
    let onset = |x: &[f64]| -> Vec<usize> {
        starts
            .iter()
            .map(|start| {
                let window = &x[start - frames(0.1)..start + frames(0.1)];
                let line = 0.1 * window.iter().fold(0.0f64, |p, v| p.max(v.abs()));
                start - frames(0.1) + window.iter().position(|v| v.abs() > line).expect("a kick")
            })
            .collect()
    };
    let source_onsets = onset(&kick);
    for (quality, name) in [(0.0, "Best"), (1.0, "Balanced")] {
        let mut device = sub(&[
            ("sub2_on", 1.0),
            ("sub2_freq", 30.0),
            ("smooth", 0.0),
            ("quality", quality),
        ]);
        let latency = device.latency_samples() as usize;
        let out = through(device.as_mut(), &kick);
        let heard = onset(&out[latency..]);
        assert_eq!(
            heard.len(),
            source_onsets.len(),
            "{name}: {heard:?} against {source_onsets:?}"
        );
        for (a, b) in heard.iter().zip(&source_onsets) {
            let late_ms = (seconds(a.abs_diff(*b))) * 1_000.0;
            assert!(late_ms <= 1.0, "{name}: an onset moved {late_ms:.2} ms");
        }
    }
}

/// ⛔ **TASK-606's Verify: the tiers' CPU, measured** (written down here; the budget is
/// TASK-613's `wave_four_within_its_budget.rs`).
#[test]
#[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
fn each_quality_is_measured() {
    let source = sine(100.0, 0.4, 0.0, frames(2.0));
    let mut costs = Vec::new();
    for (quality, name) in [(0.0, "Best"), (1.0, "Balanced")] {
        let mut device = sub(&[("sub2_on", 1.0), ("stereo", 1.0), ("quality", quality)]);
        let started = std::time::Instant::now();
        let _ = through(device.as_mut(), &source);
        let real = started.elapsed().as_secs_f64() / 2.0;
        println!("Sub 2 {name}, stereo: {:.3} % of real time", real * 100.0);
        costs.push(real);
    }
    // ⚠ Best is the dearer, as its name promises (Light, the cheapest, is retired).
    assert!(
        costs[0] > costs[1],
        "Best {:.4} is not dearer than Balanced {:.4}",
        costs[0],
        costs[1]
    );
}

/// ⛔⛔ **TASK-607's Verify: Steady lowers the level variance under 150 Hz of an unsteady
/// bassline by at least 6 dB.** Notes at 55 Hz, every other one 12 dB down.
#[test]
fn steady_evens_an_unsteady_bassline() {
    let n = frames(8.0);
    let bass: Vec<f64> = (0..n)
        .map(|i| {
            let t = seconds(i);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let note = (t / 0.25) as usize;
            let level = if note.is_multiple_of(2) { 0.5 } else { 0.125 };
            level * (TAU * 55.0 * t).sin()
        })
        .collect();
    let variance_db = |x: &[f64]| {
        let window = frames(0.05);
        let levels: Vec<f64> = x[frames(2.0)..]
            .chunks(window)
            .filter(|c| c.len() == window)
            .map(|c| {
                10.0 * (c.iter().map(|v| v * v).sum::<f64>() / c.len() as f64)
                    .max(1e-12)
                    .log10()
            })
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let mean = levels.iter().sum::<f64>() / levels.len() as f64;
        #[allow(clippy::cast_precision_loss)]
        let variance = levels.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / levels.len() as f64;
        variance
    };
    let mut device = sub(&[("sub1_on", 0.0), ("steady", 100.0), ("quality", 2.0)]);
    let out = through(device.as_mut(), &bass);
    let (before, after) = (variance_db(&bass), variance_db(&out));
    let lowered = 10.0 * (before / after).log10();
    assert!(
        lowered >= 6.0,
        "Steady lowered the variance by {lowered:.2} dB ({before:.2} → {after:.2} dB²)"
    );
}

/// ⛔⛔ **TASK-607's Verify: the analyser's resolution leaves the output bit-identical.**
#[test]
fn the_analysers_resolution_never_changes_the_sound() {
    let (left, right) = crate::factory::phrase::low_end(RATE);
    let (left, right) = (&left[..frames(2.0)], &right[..frames(2.0)]);
    let render = |resolution: f64| {
        let mut device = sub(&[
            ("sub2_on", 1.0),
            ("tone", 40.0),
            ("steady", 50.0),
            ("resolution", resolution),
        ]);
        testing::render_stereo(device.as_mut(), left, right, 512)
    };
    let medium = render(1.0);
    assert_eq!(render(0.0), medium, "Low and Medium differ");
    assert_eq!(render(2.0), medium, "High and Medium differ");
}

#[test]
fn at_rest_it_is_the_input_to_the_last_bit_and_bypass_is_the_input_late_by_the_latency() {
    let (left, right) = crate::factory::phrase::low_end(RATE);
    let (left, right) = (&left[..frames(1.0)], &right[..frames(1.0)]);
    // Nothing on, at Balanced: the input itself, exactly its latency late (Light, which had
    // none, is retired; the latency never moves with a switch).
    let mut neutral = sub(&[("sub1_on", 0.0), ("quality", 1.0)]);
    let late = usize::try_from(neutral.latency_samples()).expect("a latency");
    assert!(late > 0);
    let (l, r) = testing::render_stereo(neutral.as_mut(), left, right, 512);
    assert_eq!(
        (&l[late..], &r[late..]),
        (&left[..left.len() - late], &right[..right.len() - late])
    );
    // Bypass at Best: the input, exactly the latency late.
    let mut bypassed = sub(&[
        ("bypass", 1.0),
        ("quality", 0.0),
        ("sub2_on", 1.0),
        ("tone", 80.0),
    ]);
    let latency = bypassed.latency_samples() as usize;
    assert!(latency > 0);
    let (l, _) = testing::render_stereo(bypassed.as_mut(), left, right, 512);
    assert_eq!(&l[latency..], &left[..left.len() - latency]);
}

/// ⛔ Sub 1 never guesses: a note, then silence — it falls by Decay and stays silent.
#[test]
fn with_no_pitch_sub1_falls_silent_and_stays_so() {
    let mut source = sine(55.0, 0.5, 0.0, frames(1.0));
    source.extend(std::iter::repeat_n(0.0, frames(3.0)));
    let mut device = sub(&[
        ("sub1_solo", 1.0),
        ("sub1_gain", 0.0),
        ("decay", 200.0),
        ("quality", 1.0),
    ]);
    let out = through(device.as_mut(), &source);
    let last = &out[frames(3.0)..];
    let loudest = last.iter().fold(0.0f64, |p, v| p.max(v.abs()));
    assert!(
        loudest < 1e-3,
        "two seconds after the note Sub 1 still plays at {loudest}"
    );
    assert!(
        out[frames(0.5)..frames(1.0)].iter().any(|v| v.abs() > 0.2),
        "Sub 1 never played"
    );
}

/// ⛔ Each character makes its own harmonics: the Rectifier a strong octave, the Transistor more
/// third than second, the Tube a second.
#[test]
fn each_tone_character_makes_its_harmonics() {
    let source = sine(50.0, 0.4, 0.0, frames(2.0));
    let harmonics = |character: f64| {
        let mut device = sub(&[
            ("sub1_on", 0.0),
            ("tone", 100.0),
            ("character", character),
            ("quality", 2.0),
        ]);
        let out = through(device.as_mut(), &source);
        let tail = &out[frames(1.0)..];
        let f = testing::magnitude_at(tail, 50.0, RATE);
        (
            testing::magnitude_at(tail, 100.0, RATE) / f,
            testing::magnitude_at(tail, 150.0, RATE) / f,
        )
    };
    let (tube_2, _) = harmonics(0.0);
    let (transistor_2, transistor_3) = harmonics(2.0);
    let (rectifier_2, _) = harmonics(3.0);
    assert!(tube_2 > 0.01, "Tube's second harmonic is {tube_2:.4}");
    assert!(
        transistor_3 > transistor_2 * 4.0,
        "Transistor: second {transistor_2:.4}, third {transistor_3:.4}"
    );
    assert!(
        rectifier_2 > 0.1,
        "the Rectifier's octave is {rectifier_2:.4}"
    );
}

#[test]
fn low_mute_takes_the_sources_band_under_the_crossover_away() {
    let low = sine(40.0, 0.4, 0.0, frames(2.0));
    let high = sine(1_000.0, 0.2, 0.0, frames(2.0));
    let source: Vec<f64> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
    let mut device = sub(&[
        ("sub1_on", 0.0),
        ("low_mute", 1.0),
        ("crossover", 120.0),
        ("quality", 2.0),
    ]);
    let out = through(device.as_mut(), &source);
    let tail = &out[frames(1.0)..];
    assert!(
        testing::magnitude_at(tail, 40.0, RATE) < 0.4 * 0.05,
        "40 Hz left at {}",
        testing::magnitude_at(tail, 40.0, RATE)
    );
    assert!(
        (testing::magnitude_at(tail, 1_000.0, RATE) / 0.2 - 1.0).abs() < 0.02,
        "1 kHz moved"
    );
}

/// `signal` through `device` on both sides, `control` set to each value of `switches` at its
/// frame (at a block's top, as a host's automation lands); the left and the right out.
fn switched(
    device: &mut dyn StockDevice,
    signal: &[f64],
    control: &str,
    switches: &[(usize, f64)],
) -> (Vec<f64>, Vec<f64>) {
    let index = device
        .spec()
        .index_of(control)
        .unwrap_or_else(|| panic!("no control {control}"));
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut from = 0;
    for &(at, value) in switches.iter().chain(&[(signal.len(), f64::NAN)]) {
        let piece = &signal[from..at];
        let (l, r) = testing::render_stereo(device, piece, piece, 512);
        left.extend(l);
        right.extend(r);
        if value.is_finite() {
            device.set_param(index, value);
        }
        from = at;
    }
    (left, right)
}

/// ⛔ **Tube is silent out of silence, from the first sample**, after a reset and after a change
/// of character. ▶ Tube runs its shapers at the bias, but a reset left their history at 0 (and a
/// character that never ran them, the Rectifier, left it wherever it was): the first
/// anti-aliased sample was the curve's average over 0 … 0.2 less its resting value — −0.0315 out
/// of nothing (the gate suite's `no_device_makes_a_sound_out_of_silence`, red first).
#[test]
fn tube_makes_no_sound_out_of_silence() {
    let silence = vec![0.0; 4_096];
    let silent = |out: &[f64]| out.iter().all(|v| *v == 0.0);
    for oversample in [0.0, 1.0] {
        let mut device = sub(&[
            ("sub1_on", 0.0),
            ("tone", 100.0),
            ("oversample", oversample),
        ]);
        device.reset();
        let (l, r) = testing::render_stereo(device.as_mut(), &silence, &silence, 512);
        assert!(
            silent(&l) && silent(&r),
            "oversample {oversample}: Tube out of silence began at {}",
            l[0]
        );
        for from in [1.0, 2.0, 3.0] {
            let mut device = sub(&[
                ("sub1_on", 0.0),
                ("tone", 100.0),
                ("character", from),
                ("oversample", oversample),
            ]);
            let (out, _) = switched(device.as_mut(), &silence, "character", &[(2_048, 0.0)]);
            assert!(
                silent(&out),
                "oversample {oversample}: to Tube from character {from}, out of silence: {:e}",
                out.iter().fold(0.0f64, |p, v| p.max(v.abs()))
            );
        }
    }
}

/// ⛔ **Sub 2 back on plays what is playing now, never what it heard when it went off** — by Best
/// and by Balanced, with Sub 2 switched and with Stereo. ▶ While Sub 2 rested at nothing its
/// band was not ticked, and with Stereo off the right lane was not, so Best's frames and
/// Balanced's ring kept the old passage and played its octave-down for up to a frame when it came
/// back. Measured against a device that never played the first tone: no more of its octave-down
/// in the first frame after the switch.
#[test]
fn sub2_back_on_never_replays_the_passage_before_it_went_off() {
    const A: f64 = 100.0;
    const B: f64 = 160.0;
    // ⚠ The first tone plays on past Sub 2's gain gliding out, so what stopped was holding it.
    let (off_at, b_at, on_at) = (frames(1.0), frames(1.3), frames(2.3));
    let mut signal = sine(A, 0.4, 0.0, b_at);
    signal.extend(sine(B, 0.4, 0.0, frames(2.55) - b_at));
    let frame = band::best_frame(RATE);
    for (quality, name) in [(0.0, "Best"), (1.0, "Balanced")] {
        for (control, side) in [("sub2_on", 0), ("stereo", 1)] {
            let render = |played_a: bool| {
                let mut device = sub(&[
                    ("sub1_on", 0.0),
                    ("sub2_on", 1.0),
                    ("sub2_solo", 1.0),
                    ("sub2_gain", 0.0),
                    ("sub2_freq", A / 2.0),
                    ("sub2_width", 3.0),
                    ("smooth", 0.0),
                    ("stereo", 1.0),
                    ("quality", quality),
                    (control, if played_a { 1.0 } else { 0.0 }),
                ]);
                let (l, r) = switched(
                    device.as_mut(),
                    &signal,
                    control,
                    &[(off_at, 0.0), (on_at, 1.0)],
                );
                let out = if side == 0 { l } else { r };
                testing::magnitude_at(&out[on_at..on_at + frame], A / 2.0, RATE)
            };
            let (stale, clean) = (render(true), render(false));
            assert!(
                stale <= clean + 1e-9,
                "{name}, {control} back on: {stale:.4} of the old tone's octave-down in the first \
                 frame, where a device that never played it has {clean:.4}"
            );
        }
    }
}

/// A sustained bass: 55 Hz and its next three harmonics, 0.75 at most.
fn bass(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            [(1.0, 0.4), (2.0, 0.2), (3.0, 0.1), (4.0, 0.05)]
                .iter()
                .map(|(harmonic, amplitude)| amplitude * (TAU * 55.0 * harmonic * seconds(i)).sin())
                .sum()
        })
        .collect()
}

/// The largest step from one sample to the next.
fn largest_step(x: &[f64]) -> f64 {
    x.windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f64::max)
}

/// ⛔ **`control` at `on` switched to 0 at 1 s and back at 1.5 s, on a sustained bass, without a
/// click.** ⚠ The measure: the largest sample-to-sample step from 10 ms before each switch to
/// 100 ms after it, against the largest step over the same stretch of the same bass through the
/// device held at `on` and held at 0 — within 1.5 times it. (A step's size is what a click is;
/// the bass's own steepest slope is the line, so a switch that only bends the wave passes.)
fn assert_switches_without_a_click(control: &str, on: f64) {
    let signal = bass(frames(2.0));
    let (off_at, on_at) = (frames(1.0), frames(1.5));
    let render = |start: f64, switches: &[(usize, f64)]| {
        let mut device = sub(&[("sub1_on", 0.0), ("quality", 0.0), (control, start)]);
        switched(device.as_mut(), &signal, control, switches).0
    };
    let out = render(on, &[(off_at, 0.0), (on_at, on)]);
    let (held_on, held_off) = (render(on, &[]), render(0.0, &[]));
    for (at, way) in [(off_at, "off"), (on_at, "on")] {
        let around = at - frames(0.01)..at + frames(0.1);
        let own =
            largest_step(&held_on[around.clone()]).max(largest_step(&held_off[around.clone()]));
        let heard = largest_step(&out[around]);
        assert!(
            heard <= 1.5 * own,
            "{control} switched {way}: a step of {heard:.5} where the bass's own is {own:.5}"
        );
    }
}

/// ⛔ **Steady switches in and out at Amount 0 without a click.** ▶ It ran only while its Amount
/// was above 0, so crossing 0 jumped between the plain sum and its all-pass-turned bands — and
/// coming back, from state it kept from when it stopped.
#[test]
fn steady_switches_at_nothing_without_a_click() {
    assert_switches_without_a_click("steady", 1.0);
}

/// ⛔ **Tone's DC blocker switches in and out at Amount 0 without a click**, and the output at
/// rest is still the input to the last bit (`at_rest_it_is_the_input_…`). ▶ The blocker ran only
/// while Tone's Amount was above 0: crossing 0 took a 5 Hz high-pass's phase out of the path in
/// one sample, and put it back from state it kept from when it stopped.
#[test]
fn tones_blocker_switches_at_nothing_without_a_click() {
    assert_switches_without_a_click("tone", 1.0);
}

/// ⛔⛔ **TONE'S AMOUNT GLIDES: NOTHING TO FULL AND BACK WITHOUT A CLICK** — M11's review.
/// ▶ Amount (its drive, its make-up and its mix) moved once a block, so a jump from 0 to 100 %
/// went into the curve in one sample — a step on the bass, and a zipper on every knob move.
#[test]
fn tones_amount_glides_from_nothing_to_full_without_a_click() {
    assert_switches_without_a_click("tone", 100.0);
}

#[test]
fn it_reports_the_latency_it_has() {
    for (quality, oversample) in [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0)] {
        let mut device = sub(&[
            ("quality", quality),
            ("oversample", oversample),
            ("bypass", 1.0),
        ]);
        let declared = device.latency_samples() as usize;
        assert_eq!(
            testing::measure_latency(device.as_mut(), 16_384),
            Some(declared),
            "quality {quality}, oversample {oversample}"
        );
    }
}

/// ⛔⛔ **Sub 2's Light quality is retired** (the owner, 2026-12-07: *"Retire Light
/// (Recommended)"*; Eventide's US 12,689,866 B2, to 2044-05-01, leaned toward reading on its
/// narrowband analytic-pair shift). Quality offers Best and Balanced, and a project or a recipe
/// saved on Light (its index 2) opens on Balanced, with Balanced's latency.
#[test]
fn light_is_retired_and_a_project_saved_on_it_opens_on_balanced() {
    let spec = registry::find("sub").expect("Wavelyne Sub is on the roster");
    let quality = spec
        .params
        .iter()
        .find(|param| param.id == "quality")
        .expect("Sub has a Quality");
    assert_eq!(quality.choices, ["Best", "Balanced"]);
    let saved_on_light = sub(&[("sub2_on", 1.0), ("quality", 2.0)]);
    let balanced = sub(&[("sub2_on", 1.0), ("quality", 1.0)]);
    assert_eq!(
        saved_on_light.latency_samples(),
        balanced.latency_samples(),
        "a project saved on Light opens on Balanced"
    );
    assert!(
        balanced.latency_samples() > 0,
        "Balanced has its latency; Light had none"
    );
}
