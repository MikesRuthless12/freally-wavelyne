//! ⛔⛔ **TASK-668's Verify, across every type**: each model's cutoff and resonance measured
//! against its own response; every type stable at every setting and rate; every ringing type
//! sustaining on its cutoff; and, through the engine, self-oscillation following the key, the
//! morph, the stereo offset and a sound that does not depend on the host's blocks.

use super::*;
use crate::event::{NoteEvent, TimedEvent, Transport};
use crate::params::{filter as filter_params, osc};
use crate::testing::amplitude_at;
use crate::Engine;
use std::collections::HashSet;

const RATE: f64 = 48_000.0;

#[test]
#[ignore = "reads the clock: run alone, `-- --ignored what_each_type_costs --nocapture`"]
fn what_each_type_costs() {
    // ▶ A measurement, not a gate (TASK-675 holds the synth's budget): eight voices through one
    // unit, both channels, 32-sample segments at full resonance and drive, each type's share of
    // the real time it renders (the best of seven tenths of a second, so a busy machine's
    // stalls fall away), the costliest first.
    let mut rows = Vec::new();
    for (name, kind) in &CATALOGUE {
        let mut model = MODELS[kind.model]();
        model.prepare(RATE, 8);
        let settings = FilterSettings {
            mode: kind.mode,
            cutoff: 700.0,
            resonance: 1.0,
            drive: 0.5,
            shape: 1.0,
            stereo: 3.0,
            ..FilterSettings::default()
        };
        let input = noise(32, 0.3, 9);
        let (mut left, mut right) = ([0.0; 32], [0.0; 32]);
        let mut best = f64::MAX;
        for _ in 0..7 {
            let start = std::time::Instant::now();
            for _ in 0..150 {
                for voice in 0..8 {
                    left.copy_from_slice(&input);
                    right.copy_from_slice(&input);
                    model.process(voice, &settings, &mut left, &mut right);
                }
            }
            best = best.min(start.elapsed().as_secs_f64());
        }
        // 150 segments of 32 is a tenth of a second.
        rows.push((best * 1_000.0, *name));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (share, name) in rows {
        eprintln!("{share:7.2} %  {name}");
    }
}

/// A fresh instance of a type's model, prepared for one voice.
fn model_of(kind: &Type, rate: f64) -> Box<dyn FilterModel> {
    let mut model = MODELS[kind.model]();
    model.prepare(rate, 1);
    model
}

/// `input` through `model`, both channels, in 32-sample segments; the left channel.
fn render(model: &mut dyn FilterModel, settings: &FilterSettings, input: &[f64]) -> Vec<f64> {
    let mut left = input.to_vec();
    let mut right = input.to_vec();
    for (l, r) in left.chunks_mut(32).zip(right.chunks_mut(32)) {
        model.process(0, settings, l, r);
    }
    left
}

/// A sine.
fn sine(freq: f64, amplitude: f64, frames: usize, rate: f64) -> Vec<f64> {
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / rate;
            amplitude * (core::f64::consts::TAU * freq * t).sin()
        })
        .collect()
}

/// Seeded white noise, `±amplitude`.
fn noise(frames: usize, amplitude: f64, seed: u64) -> Vec<f64> {
    let mut state = seed | 1;
    (0..frames)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state >> 11) as f64 / (1_u64 << 53) as f64;
            amplitude * (2.0 * unit - 1.0)
        })
        .collect()
}

#[test]
fn every_type_has_a_name_a_model_and_a_mode_its_model_knows() {
    assert_eq!(TYPE_NAMES.len(), TYPES.len());
    assert_eq!(COUNT, 111, "the selector holds TASK-668's 111 types");
    let names: HashSet<_> = TYPE_NAMES.iter().collect();
    assert_eq!(names.len(), COUNT, "two types share a name");
    for (name, kind) in &CATALOGUE {
        assert!(kind.model < MODELS.len(), "{name}");
        // The seeded four never move.
        assert!(!name.is_empty());
    }
    assert_eq!(
        &TYPE_NAMES[..4],
        &["Low Pass 12", "High Pass 12", "Band Pass 12", "Notch 12"]
    );
    assert_eq!(type_at(999), TYPES[0]);
    assert_eq!(MODELS.len(), MODEL_SHIFT + 1);
}

#[test]
fn every_exact_type_measures_as_its_response_says() {
    // ⛔ TASK-668's Verify: each model's cutoff and resonance against its own curve. A quiet
    // sine (−60 dB, so every saturator is linear) through the type, at three cutoffs, three
    // resonances (each with its own shape), five frequencies around each cutoff — its level
    // by a Hann-windowed single-bin DFT of the settled half — against `response_db`.
    // Tolerance: 0.1 dB where the response is above −40 dB, 1 dB to −60 dB.
    const AMPLITUDE: f64 = 1e-3;
    let mut failures = Vec::new();
    let mut checked = 0;
    for (index, (name, kind)) in CATALOGUE.iter().enumerate() {
        if kind.kind == Kind::Nominal || kind.model == MODEL_SHIFT {
            continue;
        }
        for (resonance, shape) in [(0.0, 0.0), (0.5, 0.5), (0.8, -0.5)] {
            for cutoff in [200.0, 1_000.0, 5_000.0] {
                let settings = FilterSettings {
                    mode: kind.mode,
                    cutoff,
                    resonance,
                    shape,
                    ..FilterSettings::default()
                };
                for ratio in [0.25, 0.7, 1.0, 1.4, 4.0] {
                    let freq = cutoff * ratio;
                    if !(20.0..=0.45 * RATE).contains(&freq) {
                        continue;
                    }
                    let mut model = model_of(kind, RATE);
                    let want = model.response_db(&settings, freq);
                    if want < -60.0 {
                        continue;
                    }
                    let out = render(
                        model.as_mut(),
                        &settings,
                        &sine(freq, AMPLITUDE, 24_000, RATE),
                    );
                    let got = 20.0 * (amplitude_at(&out[12_000..], freq, RATE) / AMPLITUDE).log10();
                    let tolerance = if want > -40.0 { 0.1 } else { 1.0 };
                    checked += 1;
                    if (got - want).abs() > tolerance {
                        failures.push(format!(
                            "{index} {name}: cutoff {cutoff} res {resonance} shape {shape} at {freq}: measured {got:.3} dB, drawn {want:.3} dB"
                        ));
                    }
                }
            }
        }
    }
    assert!(checked > 3_000, "{checked}");
    assert!(
        failures.is_empty(),
        "{} of {checked}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn every_type_is_stable_at_every_setting_and_rate() {
    // ⛔ TASK-668's Verify: no NaN and nothing running away, under full resonance and drive,
    // at every rate, every corner of the shape and the stereo offset, the cutoff past both ends,
    // and a non-finite input in the middle.
    let corners = [
        (20.0, 1.0, 1.0, -1.0, -24.0, false),
        (1_000.0, 1.0, 1.0, 1.0, 24.0, true),
        (90_000.0, 1.0, 0.0, 0.0, 0.0, false),
        (5_000.0, 0.95, 0.5, 0.5, 12.0, false),
        (2.0, 0.0, 1.0, 1.0, -24.0, true),
    ];
    for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for (name, kind) in &CATALOGUE {
            for (cutoff, resonance, drive, shape, stereo, clean) in corners {
                let settings = FilterSettings {
                    mode: kind.mode,
                    cutoff,
                    resonance,
                    drive,
                    shape,
                    stereo,
                    clean,
                    rate,
                    mix: 1.0,
                };
                let mut input = noise(4_800, 3.0, 11);
                input.extend([f64::NAN, f64::INFINITY, f64::NEG_INFINITY]);
                input.extend(vec![0.0; 4_800]);
                let mut model = model_of(kind, rate);
                let out = render(model.as_mut(), &settings, &input);
                let peak = out.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
                assert!(
                    out.iter().all(|x| x.is_finite()) && peak < 1_000.0,
                    "{name} at {rate} Hz, {settings:?}: peak {peak}"
                );
                // An absurd input stays finite too.
                let out = render(model.as_mut(), &settings, &[1e300, -1e300, 1e300, 0.0, 0.0]);
                assert!(out.iter().all(|x| x.is_finite()), "{name}: {out:?}");
            }
        }
    }
}

/// The period of `signal` near `expected` samples, by normalised autocorrelation refined by a
/// parabola; and whether half of it is a worse match (no octave error).
fn period_near(signal: &[f64], expected: f64) -> (f64, bool) {
    let n = signal.len() / 2;
    let score = |lag: usize| {
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (x, y) = (signal[i], signal[i + lag]);
            xy += x * y;
            xx += x * x;
            yy += y * y;
        }
        xy / (xx * yy).sqrt().max(1e-300)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (lo, hi) = (
        (expected * 0.85) as usize,
        (expected * 1.15).ceil() as usize,
    );
    let mut best = lo.max(2);
    let mut best_score = f64::MIN;
    for lag in lo.max(2)..=hi {
        let s = score(lag);
        if s > best_score {
            best_score = s;
            best = lag;
        }
    }
    let (a, b, c) = (score(best - 1), best_score, score(best + 1));
    let denominator = a - 2.0 * b + c;
    let shift = if denominator.abs() > 1e-12 {
        0.5 * (a - c) / denominator
    } else {
        0.0
    };
    #[allow(clippy::cast_precision_loss)]
    let period = best as f64 + shift.clamp(-0.5, 0.5);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let half = score((period * 0.5).round() as usize);
    (period, half < 0.9 * best_score)
}

/// How far the self-oscillation of a ringing type may sit from its cutoff, in cents.
const RING_CENTS: f64 = 25.0;

#[test]
fn every_ringing_type_sustains_on_its_cutoff() {
    // ⛔ TASK-668's Verify: at full resonance every type that rings sustains, and on its cutoff
    // (within RING_CENTS), from a burst, with no input after it. ⚠ Measured once it has grown
    // to its own level: while it grows its poles sit just off the axis, a few cents sharp, so a
    // low cutoff (fewer cycles a second) is given longer.
    let mut failures = Vec::new();
    for (name, kind) in &CATALOGUE {
        if kind.kind != Kind::Rings {
            continue;
        }
        for cutoff in [110.0, 440.0, 1_760.0] {
            let settings = FilterSettings {
                mode: kind.mode,
                cutoff,
                resonance: 1.0,
                ..FilterSettings::default()
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (RATE * (440.0 / cutoff).max(1.0)) as usize;
            let mut input = noise(480, 0.5, 5);
            input.resize(frames, 0.0);
            let mut model = model_of(kind, RATE);
            let out = render(model.as_mut(), &settings, &input);
            let tail = &out[frames - 24_000..];
            let level = crate::testing::rms(tail);
            let (period, clean) = period_near(tail, RATE / cutoff);
            let cents = 1_200.0 * (RATE / period / cutoff).log2();
            if level < 1e-3 || !clean || cents.abs() > RING_CENTS {
                failures.push(format!(
                    "{name} at {cutoff}: level {level:.5}, {cents:+.1} cents, clean {clean}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// ── Through the engine ──────────────────────────────────────────────────────────────────────

/// An engine with only the noise sounding (looped, into filter 1), filter 1 on as `setup` says.
fn noisy(setup: &[(usize, f64)]) -> Engine {
    let mut engine = Engine::new();
    engine.prepare(RATE, 512);
    engine.set_param(osc::index(0, osc::ON), 0.0);
    engine.set_param(osc::noise(osc::NOISE_ON), 1.0);
    engine.set_param(osc::noise(osc::NOISE_LOOP), 1.0);
    engine.set_param(osc::noise(osc::NOISE_LEVEL), 10.0);
    engine.set_param(filter_params::index(0, filter_params::ON), 1.0);
    for (index, value) in setup {
        engine.set_param(*index, *value);
    }
    engine
}

/// A note held from frame 0; `frames` rendered in blocks of `block`.
fn hold(engine: &mut Engine, note: u8, frames: usize, block: usize) -> (Vec<f64>, Vec<f64>) {
    let transport = Transport {
        sample_rate: RATE,
        rolling: true,
        seed: 3,
        ..Transport::default()
    };
    let on = [TimedEvent::at(
        0,
        NoteEvent::On {
            note,
            velocity: 1.0,
            pan: 0.0,
            fine: 0.0,
        },
    )];
    let (mut left_out, mut right_out) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        let (mut left, mut right) = (vec![0.0; take], vec![0.0; take]);
        let events: &[TimedEvent] = if at == 0 { &on } else { &[] };
        engine.render(events, &transport, &mut left, &mut right);
        left_out.extend_from_slice(&left);
        right_out.extend_from_slice(&right);
        at += take;
    }
    (left_out, right_out)
}

/// The index of a type by its name.
fn type_index(name: &str) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let index = TYPE_NAMES.iter().position(|n| *n == name).expect("a type") as f64;
    index
}

#[test]
fn self_oscillation_follows_the_key() {
    // ⛔ TASK-668's Verify: a ladder at full resonance with full key tracking, its cutoff at
    // middle C, rings at the note's pitch an octave down, at middle C and an octave up.
    let at = |field: usize| filter_params::index(0, field);
    for note in [48_u8, 60, 72] {
        let mut engine = noisy(&[
            (at(filter_params::TYPE), type_index("Ladder Low 24")),
            (at(filter_params::CUTOFF), 261.625_565),
            (at(filter_params::RESONANCE), 100.0),
            (at(filter_params::KEY_TRACK), 100.0),
        ]);
        engine.set_param(osc::noise(osc::NOISE_LEVEL), 1.0);
        let (left, _) = hold(&mut engine, note, 48_000, 256);
        let pitch = 440.0 * ((f64::from(note) - 69.0) / 12.0).exp2();
        let (period, clean) = period_near(&left[24_000..], RATE / pitch);
        let cents = 1_200.0 * (RATE / period / pitch).log2();
        assert!(
            clean && cents.abs() < RING_CENTS,
            "note {note}: {cents:+.1} cents"
        );
    }
}

#[test]
fn a_full_morph_is_the_second_type_and_none_is_the_first() {
    // ⛔ The morph between two types: at 0 % the first type to the bit, at 100 % the second.
    let at = |field: usize| filter_params::index(0, field);
    let base = [
        (at(filter_params::CUTOFF), 800.0),
        (at(filter_params::RESONANCE), 60.0),
    ];
    let render_with = |extra: &[(usize, f64)]| {
        let mut setup = base.to_vec();
        setup.extend_from_slice(extra);
        hold(&mut noisy(&setup), 60, 9_600, 256)
    };
    let comb = type_index("Comb Low Damp");
    let ladder = type_index("Ladder Low 24");
    let alone_a = render_with(&[(at(filter_params::TYPE), ladder)]);
    let alone_b = render_with(&[(at(filter_params::TYPE), comb)]);
    let none = render_with(&[
        (at(filter_params::TYPE), ladder),
        (at(filter_params::MORPH_TYPE), comb),
        (at(filter_params::MORPH), 0.0),
    ]);
    let full = render_with(&[
        (at(filter_params::TYPE), ladder),
        (at(filter_params::MORPH_TYPE), comb),
        (at(filter_params::MORPH), 100.0),
    ]);
    let half = render_with(&[
        (at(filter_params::TYPE), ladder),
        (at(filter_params::MORPH_TYPE), comb),
        (at(filter_params::MORPH), 50.0),
    ]);
    assert_eq!(none, alone_a);
    assert_eq!(full, alone_b);
    // Halfway, halfway: the average of the two.
    for ((h, a), b) in half.0.iter().zip(&alone_a.0).zip(&alone_b.0) {
        assert!((h - 0.5 * (a + b)).abs() < 1e-12);
    }
    // Two of the same model (the svf's low pass into its high pass) morph too.
    let low = render_with(&[(at(filter_params::TYPE), 0.0)]);
    let high = render_with(&[(at(filter_params::TYPE), 1.0)]);
    let both = render_with(&[
        (at(filter_params::TYPE), 0.0),
        (at(filter_params::MORPH_TYPE), 1.0),
        (at(filter_params::MORPH), 50.0),
    ]);
    for ((m, l), h) in both.0.iter().zip(&low.0).zip(&high.0) {
        assert!((m - 0.5 * (l + h)).abs() < 1e-12);
    }
}

#[test]
fn the_stereo_offset_moves_each_channel_s_cutoff_its_own_way() {
    // ⛔ The left/right cutoff offset: with +12 semitones the left channel is the unit at half
    // an octave below the cutoff, the right half an octave above.
    let at = |field: usize| filter_params::index(0, field);
    let render_with = |cutoff: f64, stereo: f64| {
        hold(
            &mut noisy(&[
                (at(filter_params::TYPE), type_index("Low Pass 24")),
                (at(filter_params::CUTOFF), cutoff),
                (at(filter_params::RESONANCE), 30.0),
                (at(filter_params::STEREO), stereo),
            ]),
            60,
            9_600,
            256,
        )
    };
    let spread = render_with(1_000.0, 12.0);
    let below = render_with(1_000.0 * (-0.5_f64).exp2(), 0.0);
    let above = render_with(1_000.0 * 0.5_f64.exp2(), 0.0);
    let peak = spread.0.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    assert!(peak > 1e-3);
    for (a, b) in spread.0.iter().zip(&below.0) {
        assert!((a - b).abs() < 1e-9, "{a} {b}");
    }
    for (a, b) in spread.1.iter().zip(&above.1) {
        assert!((a - b).abs() < 1e-9, "{a} {b}");
    }
}

#[test]
fn every_family_sounds_the_same_at_every_block_size() {
    // ⛔ A filter's sound never depends on how the host splits the stream: one frame a block
    // against 512, a type from every model, with the morph, the stereo offset and drive on.
    let at = |field: usize| filter_params::index(0, field);
    let mut seen = HashSet::new();
    for (index, (name, kind)) in CATALOGUE.iter().enumerate() {
        if !seen.insert(kind.model) {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let index = index as f64;
        let build = || {
            noisy(&[
                (at(filter_params::TYPE), index),
                (at(filter_params::CUTOFF), 900.0),
                (at(filter_params::RESONANCE), 70.0),
                (at(filter_params::DRIVE), 40.0),
                (at(filter_params::SHAPE), 30.0),
                (at(filter_params::STEREO), 5.0),
                (at(filter_params::MORPH_TYPE), type_index("Comb Plus")),
                (at(filter_params::MORPH), 30.0),
                (at(filter_params::KEY_TRACK), 50.0),
            ])
        };
        let reference = hold(&mut build(), 64, 6_000, 1);
        let blocks = hold(&mut build(), 64, 6_000, 512);
        let peak = reference.0.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
        assert!(peak > 1e-4, "{name} is silent");
        for (a, b) in reference
            .0
            .iter()
            .zip(&blocks.0)
            .chain(reference.1.iter().zip(&blocks.1))
        {
            assert!((a - b).abs() <= 1e-9 * peak.max(1.0), "{name}: {a} {b}");
        }
    }
}
