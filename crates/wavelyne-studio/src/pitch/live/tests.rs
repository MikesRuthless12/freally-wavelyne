//! The live path's tests (TASK-650): TASK-412's vowel and formant check, run live.

use super::*;
use crate::pitch::tests::{formants, formants_in, vowel, vowel_with};
use crate::util::Rng;

const RATE: f32 = 48_000.0;
const BLOCK: usize = 256;

/// `input` through `live` in blocks of `block`, every channel the same, `steer` asked.
fn run(
    live: &mut Live,
    input: &[f32],
    block: usize,
    steer: &mut dyn FnMut(f32, u64) -> f32,
) -> Vec<f32> {
    let (mut left, mut right) = (input.to_vec(), input.to_vec());
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        live.process(l, r, steer);
    }
    assert!(
        left.iter()
            .zip(&right)
            .all(|(l, r)| l.to_bits() == r.to_bits()),
        "a mono voice came out two ways"
    );
    left
}

/// `live` in `mode` with `settings`.
fn built(mode: Latency, settings: LiveSettings) -> Live {
    let mut live = Live::new(RATE);
    live.set_latency(mode);
    live.set(&settings);
    live
}

/// The pitch of the 8192 samples from `at`, read finely: YIN over a long frame, looking only
/// between `lo` and `hi` Hz.
fn pitch_of(x: &[f32], at: usize, lo: f32, hi: f32) -> f32 {
    Yin::with_range(RATE, 8_192, lo, hi)
        .detect(&x[at..at + 8_192])
        .unwrap_or_else(|| panic!("no pitch at {at}"))
        .0
}

/// How far `got` is from `want`, in cents.
fn cents(got: f32, want: f32) -> f32 {
    1_200.0 * (got / want).log2()
}

fn shift_by(semitones: f32) -> impl FnMut(f32, u64) -> f32 {
    let ratio = (semitones / 12.0).exp2();
    move |hz, _| hz * ratio
}

#[test]
fn a_220_hz_vowel_moved_up_seven_semitones_lands_within_two_cents_in_both_modes() {
    // ⛔ TASK-650's Verify, on TASK-412's vowel: 220 Hz · 2^(7/12) = 329.63 Hz.
    let voice = vowel(220.0, 72_000);
    let want = 220.0 * (7.0f32 / 12.0).exp2();
    for mode in [Latency::Normal, Latency::Low] {
        let mut live = built(mode, LiveSettings::default());
        let moved = run(&mut live, &voice, BLOCK, &mut shift_by(7.0));
        for at in [24_000, 36_000, 52_000] {
            let got = pitch_of(&moved, at + live.latency(), 200.0, 600.0);
            assert!(
                cents(got, want).abs() <= 2.0,
                "{mode:?}: {got} Hz at {at}, {want} Hz wanted ({} cents)",
                cents(got, want)
            );
        }
        // And it reads what it does.
        let reading = live.reading();
        assert!(reading.voiced, "{mode:?}: {reading:?}");
        assert!(
            (reading.heard_hz - 220.0).abs() < 1.0,
            "{mode:?}: {reading:?}"
        );
        assert!(
            (reading.sung_hz - want).abs() < 1.0,
            "{mode:?}: {reading:?}"
        );
        assert!(
            (reading.formant - 1.0).abs() < 1e-6,
            "{mode:?}: {reading:?}"
        );
    }
}

#[test]
fn a_moved_voice_keeps_its_formants_and_a_linked_one_does_not() {
    // ⛔ TASK-412's formant check, live: a low "ah" (110 Hz, harmonics close enough to place the
    // formants to a few percent) moved +7 semitones keeps its formants within 5 % — in both
    // latency modes (110 Hz is above the low mode's 100 Hz floor).
    let voice = vowel(110.0, 72_000);
    let source = formants(&voice, 30_000);
    let want = 110.0 * (7.0f32 / 12.0).exp2();
    for mode in [Latency::Normal, Latency::Low] {
        let mut live = built(mode, LiveSettings::default());
        let moved = run(&mut live, &voice, BLOCK, &mut shift_by(7.0));
        let at = 30_000 + live.latency();
        let got = pitch_of(&moved, at, 100.0, 400.0);
        assert!(
            cents(got, want).abs() <= 2.0,
            "{mode:?}: {got} Hz, {want} wanted"
        );
        let kept = formants(&moved, at);
        for (s, k) in source.iter().zip(&kept) {
            assert!(
                (k - s).abs() <= s * 0.05,
                "{mode:?}: {kept:?} Hz against {source:?} Hz"
            );
        }
    }
    // ⛔ The check can fail: linked, the formants go with the pitch (a sample sped up), by 26 %
    // at +4 semitones — and the pitch is still where it was asked.
    let mut linked = built(
        Latency::Normal,
        LiveSettings {
            link: true,
            ..LiveSettings::default()
        },
    );
    let squeaked = run(&mut linked, &voice, BLOCK, &mut shift_by(4.0));
    let at = 30_000 + linked.latency();
    let up = (4.0f32 / 12.0).exp2();
    let got = pitch_of(&squeaked, at, 100.0, 400.0);
    assert!(cents(got, 110.0 * up).abs() <= 2.0, "{got} Hz linked");
    let bands = [(700.0, 1_150.0), (1_250.0, 1_900.0)];
    let moved_with = formants_in(&squeaked, at, bands);
    for (s, m) in source.iter().zip(&moved_with) {
        assert!(
            (m - s * up).abs() <= s * up * 0.05,
            "linked: {moved_with:?} Hz against {source:?} Hz × {up}"
        );
    }
}

#[test]
fn the_formants_move_apart_from_the_pitch() {
    // Formant ±4 semitones, the pitch left alone: the voice still 110 Hz, its formants where the
    // same voice from a throat 1.26 times smaller (or larger) has them — that voice sung at the
    // same pitch and read the same way, so the reading's own leaning (its harmonics 110 Hz apart
    // sample the envelope where they fall) is the same on both sides.
    //
    // ⚠ Within 7 %, where TASK-412's kept formants are held to 5 %: a grain is a period or two
    // under a Hann window, so what is laid is the envelope smoothed by about a harmonic's width
    // (the window's main lobe) — and moved, the harmonics sample that smoothed envelope at other
    // places than the throat's own voice has them. Measured: within 3 % moved up, 6.4 % on the
    // first formant moved down. The move itself is 26 % either way, and the control below holds
    // the unmoved voice to more than 15 % from it.
    let voice = vowel(110.0, 72_000);
    let up = (4.0f32 / 12.0).exp2();
    for (semitones, scale, bands) in [
        (4.0, up, [(700.0, 1_150.0), (1_250.0, 1_900.0)]),
        (-4.0, up.recip(), [(400.0, 720.0), (720.0, 1_150.0)]),
    ] {
        let mut live = built(
            Latency::Normal,
            LiveSettings {
                formant_semitones: semitones,
                ..LiveSettings::default()
            },
        );
        let out = run(&mut live, &voice, BLOCK, &mut |hz, _| hz);
        let at = 30_000 + live.latency();
        let got = pitch_of(&out, at, 80.0, 300.0);
        assert!(cents(got, 110.0).abs() <= 2.0, "{semitones}: {got} Hz");
        let throat = vowel_with(110.0, [700.0 * scale, 1_200.0 * scale], 72_000);
        let want = formants_in(&throat, 30_000, bands);
        let moved = formants_in(&out, at, bands);
        for (w, m) in want.iter().zip(&moved) {
            assert!(
                (m - w).abs() <= w * 0.07,
                "{semitones}: {moved:?} Hz against {want:?} Hz"
            );
        }
        assert!((live.reading().formant - scale).abs() < 1e-4);
        // The voice keeps its loudness, give or take a decibel and a half.
        let level = |x: &[f32]| {
            let sum: f64 = x.iter().map(|v| f64::from(*v).powi(2)).sum();
            #[allow(clippy::cast_precision_loss)]
            let mean = sum / x.len() as f64;
            10.0 * mean.log10()
        };
        let (was, now) = (
            level(&voice[20_000..60_000]),
            level(&out[20_000 + live.latency()..60_000 + live.latency()]),
        );
        assert!(
            (now - was).abs() <= 1.5,
            "{semitones}: {was:.2} dB → {now:.2} dB"
        );
        // ⛔ And the check can fail: unmoved, the formants are not there.
        let source = formants(&voice, 30_000);
        assert!(
            source
                .iter()
                .zip(&want)
                .all(|(s, w)| (s - w).abs() > w * 0.15),
            "{semitones}: the unmoved voice already reads {source:?} Hz"
        );
    }
}

#[test]
fn a_monotone_holds_its_note_whatever_is_sung() {
    // A voice gliding from 180 to 280 Hz over a second and a half, sung at middle C throughout:
    // the steer's pitch exactly, whatever the voice does.
    let len = 72_000;
    let mut phase = 0.0f64;
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let glide: Vec<f32> = (0..len)
        .map(|i| {
            let hz = 180.0 + 100.0 * i as f64 / len as f64;
            phase += hz / f64::from(RATE);
            let saw: f64 = (1..=12)
                .map(|k| (std::f64::consts::TAU * f64::from(k) * phase).sin() / f64::from(k))
                .sum();
            (0.2 * saw) as f32
        })
        .collect();
    let middle_c = 261.625_57;
    for mode in [Latency::Normal, Latency::Low] {
        let mut live = built(mode, LiveSettings::default());
        let sung = run(&mut live, &glide, BLOCK, &mut |_, _| middle_c);
        for at in [12_000, 30_000, 50_000] {
            let got = pitch_of(&sung, at + live.latency(), 150.0, 500.0);
            assert!(
                cents(got, middle_c).abs() <= 2.0,
                "{mode:?}: {got} Hz at {at}"
            );
        }
    }
}

#[test]
fn unvoiced_audio_and_a_still_voice_pass_delayed_bit_for_bit() {
    // White noise has no pitch: it leaves as it came, `latency` late, whatever the steer asks.
    let mut rng = Rng::new(0x5eed);
    let noise: Vec<f32> = (0..48_000).map(|_| 0.3 * rng.next_bipolar()).collect();
    for mode in [Latency::Normal, Latency::Low] {
        let mut live = built(mode, LiveSettings::default());
        let out = run(&mut live, &noise, BLOCK, &mut shift_by(7.0));
        let late = live.latency();
        assert!(out[..late].iter().all(|x| *x == 0.0), "{mode:?}");
        for (i, (o, x)) in out[late..].iter().zip(&noise).enumerate() {
            assert_eq!(o.to_bits(), x.to_bits(), "{mode:?}: sample {i}");
        }
        // A voice with nothing to move: the same, though every grain is laid.
        let voice = vowel(220.0, 24_000);
        let mut still = built(mode, LiveSettings::default());
        let out = run(&mut still, &voice, BLOCK, &mut shift_by(0.0));
        let late = still.latency();
        for (i, (o, x)) in out[late..].iter().zip(&voice).enumerate() {
            assert_eq!(o.to_bits(), x.to_bits(), "{mode:?}: still sample {i}");
        }
        let reading = still.reading();
        assert!(reading.voiced, "still reads the voice it hears");
        assert_eq!(reading.heard_hz, reading.sung_hz);
    }
}

#[test]
fn what_is_moved_is_decided_in_the_voices_own_time() {
    // ⛔ The steer is told where in the voice each mark lies: a voice moved +7 semitones only
    // from 0.5 s to 1 s of it is moved there and nowhere else — the dry back, bit for bit, a
    // fade past the stretch's end, not a latency before it.
    let voice = vowel(220.0, 72_000);
    let stretch = 24_000..48_000;
    let up = (7.0f32 / 12.0).exp2();
    for mode in [Latency::Normal, Latency::Low] {
        let mut live = built(mode, LiveSettings::default());
        let span = stretch.clone();
        let out = run(&mut live, &voice, BLOCK, &mut |hz, at| {
            #[allow(clippy::cast_possible_truncation)]
            let at = at as usize;
            if span.contains(&at) {
                hz * up
            } else {
                hz
            }
        });
        let late = live.latency();
        // A period and a fade's grace either side of the stretch.
        let grace = 240 + 2 * 218;
        let same = |range: std::ops::Range<usize>| {
            range
                .clone()
                .all(|i| out[i + late].to_bits() == voice[i].to_bits())
        };
        assert!(
            same(0..stretch.start - grace),
            "{mode:?}: moved before the stretch"
        );
        assert!(
            same(stretch.end + grace..voice.len() - late),
            "{mode:?}: moved after it"
        );
        let got = pitch_of(&out, stretch.start + 4_000 + late, 200.0, 600.0);
        assert!(
            cents(got, 220.0 * up).abs() <= 2.0,
            "{mode:?}: {got} Hz inside the stretch"
        );
    }
}

#[test]
fn the_latency_is_what_it_declares_for_the_voice_and_for_the_rest() {
    // ⛔ An impulse (unvoiced) leaves exactly `latency` late; and a voice rebuilt from its grains
    // at a ratio of 1 (its formants moved a third of a semitone, so the grains are laid and
    // heard) lines up with itself there too — the dry a Mix blends against is one delay for both.
    // Normal: half of YIN's 2048 frame, the 800-sample longest period (60 Hz) and its reach;
    // Low: the 480-sample longest (100 Hz) and its reach twice.
    let figures = [(Latency::Normal, 1_959), (Latency::Low, 642)];
    for (mode, expected) in figures {
        let mut live = built(mode, LiveSettings::default());
        assert_eq!(live.latency(), expected, "{mode:?} at 48 kHz");
        assert_eq!(Live::latency_of(RATE, mode), expected);
        let mut impulse = vec![0.0f32; 8_192];
        impulse[100] = 1.0;
        let out = run(&mut live, &impulse, 64, &mut shift_by(5.0));
        let loudest = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(i, _)| i);
        assert_eq!(loudest, Some(100 + expected), "{mode:?}");

        let voice = vowel(220.0, 48_000);
        let mut live = built(
            mode,
            LiveSettings {
                formant_semitones: 0.3,
                ..LiveSettings::default()
            },
        );
        let rebuilt = run(&mut live, &voice, BLOCK, &mut |hz, _| hz);
        assert_ne!(
            rebuilt[20_000 + expected],
            voice[20_000],
            "{mode:?}: nothing was rebuilt"
        );
        // The lag where the rebuilt voice best matches the voice, over its steady middle.
        let span = 12_000..36_000;
        let score = |lag: usize| -> f64 {
            let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
            for i in span.clone() {
                let (a, b) = (f64::from(voice[i]), f64::from(rebuilt[i + lag]));
                ab += a * b;
                aa += a * a;
                bb += b * b;
            }
            ab / (aa * bb).sqrt()
        };
        let best = (expected - 40..=expected + 40)
            .max_by(|a, b| score(*a).total_cmp(&score(*b)))
            .unwrap_or(0);
        assert!(
            best.abs_diff(expected) <= 1,
            "{mode:?}: the voice lines up at {best}, the rest at {expected}"
        );
        assert!(score(expected) > 0.95, "{mode:?}: {}", score(expected));
    }
}

#[test]
fn the_blocks_do_not_change_a_bit() {
    let voice = vowel(196.0, 30_000);
    let render = |block: usize| {
        let mut live = built(
            Latency::Normal,
            LiveSettings {
                formant_semitones: 2.5,
                ..LiveSettings::default()
            },
        );
        run(&mut live, &voice, block, &mut shift_by(-5.0))
    };
    let whole = render(30_000);
    for block in [1, 63, 512] {
        assert!(
            render(block)
                .iter()
                .zip(&whole)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "blocks of {block} rendered other bits"
        );
    }
    // And a reset starts it again from nothing.
    let mut live = built(Latency::Normal, LiveSettings::default());
    let first = run(&mut live, &voice, 300, &mut shift_by(3.0));
    live.reset();
    let again = run(&mut live, &voice, 300, &mut shift_by(3.0));
    assert!(first
        .iter()
        .zip(&again)
        .all(|(a, b)| a.to_bits() == b.to_bits()));
}

#[test]
fn a_sample_that_is_not_a_number_never_poisons_it() {
    let mut voice = vowel(220.0, 48_000);
    voice[10_000] = f32::NAN;
    voice[10_001] = f32::INFINITY;
    voice[20_000] = f32::NEG_INFINITY;
    let mut live = built(
        Latency::Normal,
        LiveSettings {
            formant_semitones: 3.0,
            ..LiveSettings::default()
        },
    );
    let out = run(&mut live, &voice, BLOCK, &mut shift_by(7.0));
    assert!(out.iter().all(|x| x.is_finite()));
    let want = 220.0 * (7.0f32 / 12.0).exp2();
    let got = pitch_of(&out, 34_000 + live.latency(), 200.0, 600.0);
    assert!(
        cents(got, want).abs() <= 2.0,
        "{got} Hz after the bad samples"
    );
}

#[test]
fn switching_modes_moves_the_latency_and_starts_afresh() {
    let mut live = Live::new(RATE);
    assert_eq!(live.mode(), Latency::Normal);
    let normal = live.latency();
    live.set_latency(Latency::Low);
    assert!(
        live.latency() < normal / 2,
        "{} against {normal}",
        live.latency()
    );
    live.set_latency(Latency::Normal);
    assert_eq!(live.latency(), normal);
    // At 96 kHz the same times are twice the samples (give or take a rounding).
    let doubled = Live::latency_of(96_000.0, Latency::Normal);
    assert!(
        doubled.abs_diff(2 * normal) <= 4,
        "{doubled} against {normal}"
    );
    // Held to its ranges.
    let wild = LiveSettings {
        formant_semitones: f32::NAN,
        ..LiveSettings::default()
    }
    .clamped();
    assert_eq!(wild.formant_semitones, 0.0);
    let far = LiveSettings {
        formant_semitones: 99.0,
        ..LiveSettings::default()
    }
    .clamped();
    assert_eq!(far.formant_semitones, MAX_FORMANT_SEMITONES);
}
