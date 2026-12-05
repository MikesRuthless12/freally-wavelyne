//! The door's parts, from outside the crate — the way a caller that puts its
//! own step between them reaches them (Unloop TASK-059, `shared-v2`).
//!
//! ⛔ **Why these are public at all.** Unloop's render dithers with its own
//! seeded TPDF between the resample and the integer conversion, and before this
//! it had to restate the full scales (32,767 and 8,388,607) and the
//! deinterleave-resample-interleave the door does, because they were private. A
//! restated full scale is how a dithered 24-bit file comes to disagree with an
//! undithered one by a rounding rule, so the rule is exported once instead.

#![cfg(feature = "resample")]

use freally_encode::{
    encode, pcm16, pcm24, resampled, wav, AudioFormat, Depth, PCM16_SCALE, PCM24_SCALE, RATES,
};

/// A second of something that is not silence, interleaved stereo at 44.1 k,
/// with the channels different so a swap would show.
fn stereo() -> Vec<f32> {
    (0..44_100)
        .flat_map(|i| {
            let t = i as f32 / 44_100.0;
            [
                (t * 440.0 * std::f32::consts::TAU).sin() * 0.7,
                (t * 660.0 * std::f32::consts::TAU).sin() * 0.4,
            ]
        })
        .collect()
}

#[test]
fn resampling_then_writing_is_exactly_the_door() {
    // ⛔ The parts, composed, are the door — byte for byte, at every rate and
    // depth — so a caller that dithers in between changes only what it meant to.
    let samples = stereo();
    for rate in RATES {
        for depth in [Depth::Pcm16, Depth::Pcm24, Depth::Float32] {
            let format = AudioFormat {
                rate,
                depth,
                ..AudioFormat::default()
            };
            let target = format.clamped().rate;
            assert_eq!(
                wav(&resampled(&samples, 44_100, target), format, &[]),
                encode(&samples, 44_100, format, &[]),
                "{rate} Hz, {depth:?}"
            );
        }
    }
}

#[test]
fn resampling_keeps_the_channels_apart_and_the_rate_is_the_length() {
    let samples = stereo();
    let doubled = resampled(&samples, 44_100, 88_200);
    assert_eq!(doubled.len(), samples.len() * 2);
    // Left was the louder tone; a resample that ran the pair as one stream
    // would have mixed them.
    let peak = |channel: usize| {
        doubled
            .iter()
            .skip(channel)
            .step_by(2)
            .fold(0.0_f32, |acc, s| acc.max(s.abs()))
    };
    assert!((peak(0) - 0.7).abs() < 0.02, "left {}", peak(0));
    assert!((peak(1) - 0.4).abs() < 0.02, "right {}", peak(1));
    // At the source rate nothing is copied or touched.
    assert_eq!(&*resampled(&samples, 44_100, 44_100), samples.as_slice());
}

#[test]
fn the_conversion_rule_is_the_one_the_writer_uses() {
    assert_eq!(PCM16_SCALE, 32_767.0);
    assert_eq!(PCM24_SCALE, 8_388_607.0);
    for x in [
        -1.5_f32,
        -1.0,
        -0.5,
        -1.0 / 32_767.0,
        0.0,
        0.3,
        0.499_99,
        0.999,
        1.0,
        2.0,
    ] {
        let sixteen = wav(
            &[x, x],
            AudioFormat {
                depth: Depth::Pcm16,
                ..AudioFormat::default()
            },
            &[],
        );
        assert_eq!(
            pcm16(x),
            i16::from_le_bytes([sixteen[44], sixteen[45]]),
            "{x}"
        );
        assert_eq!(
            pcm16(x),
            (x.clamp(-1.0, 1.0) * PCM16_SCALE).round() as i16,
            "{x}"
        );

        let twenty_four = wav(
            &[x, x],
            AudioFormat {
                depth: Depth::Pcm24,
                ..AudioFormat::default()
            },
            &[],
        );
        let held = i32::from_le_bytes([0, twenty_four[44], twenty_four[45], twenty_four[46]]) >> 8;
        assert_eq!(pcm24(x), held, "{x}");
        assert_eq!(
            pcm24(x),
            (f64::from(x.clamp(-1.0, 1.0)) * PCM24_SCALE).round() as i32,
            "{x}"
        );
    }
}

#[test]
fn a_dither_of_under_one_step_moves_a_sample_by_at_most_one_step() {
    // ⚠ The use the hook exists for: noise sized in steps of the target depth,
    // added in float before the writer quantises.
    for i in 0..1_000 {
        let x = (i as f32 / 1_000.0) * 1.8 - 0.9;
        for d in [-0.999_f32, -0.5, 0.5, 0.999] {
            let moved = pcm16(x + d / PCM16_SCALE);
            assert!(
                (i32::from(moved) - i32::from(pcm16(x))).abs() <= 1,
                "{x} {d}"
            );
            // ⚠ Two at 24-bit, not one: an `f32` holds 24 bits, so near full
            // scale its own step is half a 24-bit step and the sum rounds.
            let moved = pcm24(x + (f64::from(d) / PCM24_SCALE) as f32);
            assert!((moved - pcm24(x)).abs() <= 2, "{x} {d}");
        }
    }
}
