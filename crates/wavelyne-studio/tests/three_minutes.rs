//! ⛔ **How long a three-minute stereo clip takes to move and to stretch** — Wavelyne's TASK-412
//! and TASK-413, for the M5/M6 closeout's note. Both run off the audio thread when a clip's
//! rendition is made (`wavelyne_app::rendition`), so this is the wait a producer sees on the bar
//! after pressing *Move pitch* or choosing *Stretch*, not a load on the audio thread.
//!
//! ⚠ `#[ignore]`d: a benchmark, not a gate. Run it alone, at the test profile's `opt-level = 3`:
//! `cargo test -p wavelyne-studio --test three_minutes -- --ignored --nocapture`.

use std::time::Instant;

use wavelyne_studio::pitch::{apply_moves_channels, PitchMove};
use wavelyne_studio::stretch::stretch;

const RATE: f32 = 48_000.0;
/// Three minutes at 48 kHz.
const FRAMES: usize = 180 * 48_000;

/// Three minutes of a sung line, two channels: a band-limited-enough sawtooth gliding between
/// 180 and 260 Hz with a little breath under it, the right a touch quieter than the left.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn take() -> (Vec<f32>, Vec<f32>) {
    let mut phase = 0.0_f64;
    let mut noise = 0x2545_f491_u32;
    let left: Vec<f32> = (0..FRAMES)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            let hz = 220.0 + 40.0 * (std::f64::consts::TAU * 0.2 * t).sin();
            phase = (phase + hz / f64::from(RATE)).fract();
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let breath = f64::from(noise) / f64::from(u32::MAX) - 0.5;
            (0.3 * (2.0 * phase - 1.0) + 0.01 * breath) as f32
        })
        .collect();
    let right = left.iter().map(|v| v * 0.8).collect();
    (left, right)
}

#[test]
#[ignore = "a benchmark: run alone with --ignored --nocapture"]
fn a_three_minute_stereo_clip_moved_and_stretched() {
    let (left, right) = take();
    let lanes: [&[f32]; 2] = [&left, &right];

    // The worst case of a pitch move: the whole three minutes moved up a minor third.
    let whole = PitchMove {
        start: 0,
        end: FRAMES,
        semitones: 3.0,
        cents: 0.0,
    };
    let began = Instant::now();
    let moved = apply_moves_channels(&lanes, RATE, &[whole], &mut |_| {});
    let move_secs = began.elapsed().as_secs_f64();
    assert_eq!(moved[0].len(), FRAMES);

    // A one-bar move (2 s at 120 BPM): what a producer usually does.
    let bar = PitchMove {
        start: 60 * 48_000,
        end: 62 * 48_000,
        semitones: -2.0,
        cents: 30.0,
    };
    let began = Instant::now();
    let _ = apply_moves_channels(&lanes, RATE, &[bar], &mut |_| {});
    let bar_secs = began.elapsed().as_secs_f64();

    // The stretch: half again as long (a song taken from 120 to 80 BPM), and squeezed to 0.8.
    let began = Instant::now();
    let long = stretch(&lanes, RATE, 1.5);
    let stretch_secs = began.elapsed().as_secs_f64();
    assert_eq!(long[0].len(), FRAMES * 3 / 2);
    let began = Instant::now();
    let short = stretch(&lanes, RATE, 0.8);
    let squeeze_secs = began.elapsed().as_secs_f64();
    assert_eq!(short[0].len(), FRAMES * 4 / 5);

    println!("three minutes, stereo, 48 kHz:");
    println!("  pitch move over all of it  : {move_secs:.2} s");
    println!("  pitch move over one bar    : {bar_secs:.2} s");
    println!("  stretch x1.5               : {stretch_secs:.2} s");
    println!("  stretch x0.8               : {squeeze_secs:.2} s");
}
