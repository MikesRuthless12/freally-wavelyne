//! The Sample, Multisample and Granular kinds (TASK-664, TASK-665): each driven on its own
//! through the engine's seam, as a voice drives it, and then through the device.

use std::sync::Arc;

use wavelyne_wavetable::osc::{OscFrame, OscKind, Ramp, Start, WarpSlot};
use wavelyne_wavetable::params::kinds::GRANULAR_AT;
use wavelyne_wavetable::params::{self as table, granular as g, sample as s};
use wavelyne_wavetable::state::sample::{Layout, Operations, OscSample, SampleZones};
use wavelyne_wavetable::state::PatchState;
use wavelyne_wavetable::unison::{Layout as Unison, Settings};
use wavelyne_wavetable::warp::Warp;
use wavelyne_wavetable::{MAX_UNISON, TICK};

use super::granular::{GranularKind, MAX_GRAINS};
use super::multisample::{Multisample, MultisampleKind};
use super::sample::SampleKind;
use super::source::Source;
use crate::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use crate::devices::grain_layers::grain::LayerData;
use crate::registry;
use crate::sample::SampleData;

const RATE: f64 = 48_000.0;

// ── Driving one kind as a voice does ──────────────────────────────────────────────────

/// Oscillator 1's controls for a kind, at their defaults but for `moved` (sample-block fields,
/// then — for granular — `GRANULAR_AT + field`).
fn controls(granular: bool, moved: &[(usize, f64)]) -> Vec<Ramp> {
    let mut fields: Vec<f64> = (0..s::FIELDS)
        .map(|field| table::PARAMS[s::index(0, field)].default)
        .collect();
    if granular {
        fields.extend((0..g::FIELDS).map(|field| table::PARAMS[g::index(0, field)].default));
    }
    for (at, value) in moved {
        fields[*at] = *value;
    }
    fields.into_iter().map(Ramp::hold).collect()
}

/// How one note is played through a kind.
struct Take<'a> {
    controls: &'a [Ramp],
    /// The note's frequency.
    hz: f64,
    /// The oscillator's position, 0–1.
    position: f64,
    /// Samples the key is held (then let go).
    held: usize,
    /// Samples rendered.
    frames: usize,
    /// The largest segment.
    block: usize,
    unison: Unison,
    warps: [WarpSlot; 2],
    seed: u64,
    note: u8,
    tempo: f64,
    /// The synth's quality (oversampling factor).
    factor: usize,
}

impl<'a> Take<'a> {
    fn new(controls: &'a [Ramp], hz: f64, frames: usize) -> Self {
        Self {
            controls,
            hz,
            position: 0.0,
            held: usize::MAX,
            frames,
            block: TICK,
            unison: Unison::default(),
            warps: [WarpSlot::default(); 2],
            seed: 7,
            note: 69,
            tempo: 120.0,
            factor: 1,
        }
    }
}

/// One note through `kind`, left and right.
fn play_kind(kind: &mut dyn OscKind, take: &Take<'_>) -> (Vec<f64>, Vec<f64>) {
    kind.prepare(RATE, 4);
    kind.start(
        0,
        &Start {
            restart: true,
            phase: 0.0,
            random_phase: 0.0,
            seed: take.seed,
            note: take.note,
            velocity: 1.0,
        },
    );
    let (mut left, mut right) = (vec![0.0; take.frames], vec![0.0; take.frames]);
    let mut at = 0;
    while at < take.frames {
        // ⚠ Never across a tick, and never across the release: the engine cuts there too.
        let in_tick = at % TICK;
        let mut length = (TICK - in_tick).min(take.block).min(take.frames - at);
        if at < take.held && at + length > take.held {
            length = take.held - at;
        }
        let frame = OscFrame {
            rate: RATE,
            offset: in_tick,
            increment: Ramp::hold(take.hz / RATE),
            position: Ramp::hold(take.position),
            warps: take.warps,
            sources: [&[], &[]],
            curves: [None, None],
            unison: &take.unison,
            factor: take.factor,
            table: None,
            controls: take.controls,
            held: at < take.held,
            tempo_bpm: take.tempo,
        };
        kind.render(
            0,
            &frame,
            &mut left[at..at + length],
            &mut right[at..at + length],
        );
        at += length;
    }
    (left, right)
}

/// A sample kind holding `lane` (both channels) at 48 kHz, its root `root`, sliced at `slices`.
fn sample_kind(lane: &[f32], root: f32, slices: &[f32]) -> SampleKind {
    let file = Arc::new(SampleData::from_lanes(lane.to_vec(), lane.to_vec(), RATE));
    let mut kind = SampleKind::default();
    kind.prepare(RATE, 4);
    let data = OscSample {
        root,
        slices: slices.to_vec(),
        ..OscSample::default()
    };
    drop(kind.set_source(Some(Arc::new(Source::build(&file, &data)))));
    kind
}

/// White noise, seeded, `frames` long.
fn noise(frames: usize, seed: u64) -> Vec<f32> {
    let mut x = seed | 1;
    (0..frames)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let value = ((x >> 11) as f64 / (1_u64 << 53) as f64 - 0.5) as f32;
            value
        })
        .collect()
}

/// A share of a whole sample as a control's percentage.
fn percent(frames: f64, of: f64) -> f64 {
    100.0 * frames / of
}

// ── Sample mode ──────────────────────────────────────────────────────────────────────

#[test]
fn a_sample_plays_at_the_notes_pitch_over_its_root() {
    // A 440 Hz sine recorded at A4: played at A5 it is 880 Hz.
    let sine: Vec<f32> = (0..48_000)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * 440.0 * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    let mut kind = sample_kind(&sine, 69.0, &[]);
    let controls = controls(false, &[]);
    let (left, _) = play_kind(&mut kind, &Take::new(&controls, 880.0, 16_384));
    let at = |hz: f64| crate::testing::magnitude_at(&left[2_000..14_000], hz, RATE);
    assert!(at(880.0) > 0.9, "{}", at(880.0));
    assert!(at(440.0) < 0.01, "{}", at(440.0));
    // ⚠ Past the sample's end — half a second at twice the speed — it is silent.
    let (late, _) = play_kind(&mut kind, &Take::new(&controls, 880.0, 30_000));
    assert!(late[24_100..].iter().all(|x| *x == 0.0));
}

/// ⛔⛔ **TASK-664's Verify: a loop crossfade nulls against a continuous source.**
///
/// ▶ The source is noise repeating every `L` frames — continuous across any loop exactly `L`
/// long — and the loop is one period of it with the crossfade at its widest. A crossfade that
/// is right reads `x[p]·(1 − t) + x[p − L]·t` across its seam, two equal reads, so what comes
/// out is the continuous source itself, sample for sample, lap after lap. A crossfade wrong by a
/// frame, or on equal-power gains, or a wrap off by one, leaves the seam in it.
#[test]
fn a_loop_crossfade_nulls_against_a_continuous_source() {
    const PERIOD: usize = 2_400;
    let cycle = noise(PERIOD, 11);
    // Eight periods of it in the file; the loop is the third.
    let file: Vec<f32> = (0..8 * PERIOD).map(|n| cycle[n % PERIOD]).collect();
    // The continuous source, far longer than the file: what a loop should be heard as.
    let continuous: Vec<f32> = (0..64 * PERIOD).map(|n| cycle[n % PERIOD]).collect();
    #[allow(clippy::cast_precision_loss)]
    let length = file.len() as f64;
    #[allow(clippy::cast_precision_loss)]
    let period = PERIOD as f64;
    let moved = [
        (s::LOOP_MODE, 1.0),
        (s::LOOP_START, percent(2.0 * period, length)),
        (s::LOOP_END, percent(3.0 * period, length)),
        (s::CROSSFADE, 100.0),
    ];
    let controls = controls(false, &moved);
    // At the root (whole frames) and a fifth up (every read fractional), at each quality,
    // against the same head reading the continuous source.
    let sinc = crate::devices::grain_layers::grain::Sinc::get();
    for factor in [1, 2, 4] {
        for (hz, ratio) in [(440.0, 1.0), (440.0 * 1.5, 1.5)] {
            let mut kind = sample_kind(&file, 69.0, &[]);
            let frames = 40 * PERIOD;
            let take = Take {
                factor,
                ..Take::new(&controls, hz, frames)
            };
            let (left, right) = play_kind(&mut kind, &take);
            let mut worst = 0.0_f64;
            let mut level = 0.0_f64;
            for n in 0..frames {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 * ratio;
                let want = match factor {
                    1 => f64::from(
                        crate::devices::grain_layers::grain::read_hermite(
                            &continuous,
                            &continuous,
                            at,
                        )
                        .0,
                    ),
                    2 => f64::from(
                        crate::devices::grain_layers::grain::read_sinc(
                            sinc,
                            &continuous,
                            &continuous,
                            at,
                        )
                        .0,
                    ),
                    _ => crate::sample::read_scaled(&continuous, at, ratio),
                };
                worst = worst
                    .max((left[n] - want).abs())
                    .max((right[n] - want).abs());
                level = level.max(want.abs());
            }
            let db = 20.0 * (worst / level).log10();
            assert!(
                db < -100.0,
                "×{ratio} at quality {factor}: the crossfaded loop strayed from the continuous source by {db:.1} dB"
            );
        }
    }
}

#[test]
fn a_loop_to_the_end_of_its_sample_reads_its_seam_whole_at_every_quality() {
    // ⛔ CRD20's loop dip, here: a constant looped to the very end of its file, read a fifth up
    // (every read fractional), must stay the constant across every seam — the reads' taps past
    // the end are the loop's start, not silence — at each quality.
    // ⚠ What is given up, said: an octave and more up, Draft and High read a mip level, and a
    // level's own last few frames were low-passed against the silence past the file's end — a
    // sag under −30 dB in the last frames before a seam at the very end of the file (measured:
    // 1.6 % at two and a half times). Ultra reads the file itself and keeps the strict line.
    let file = vec![0.5_f32; 4_800];
    let controls = controls(false, &[(s::LOOP_MODE, 1.0), (s::LOOP_START, 50.0)]);
    for factor in [1, 2, 4] {
        for (hz, line) in [
            (660.0, 0.01),
            (440.0 * 2.5, if factor == 4 { 0.01 } else { 0.03 }),
        ] {
            let mut kind = sample_kind(&file, 69.0, &[]);
            let take = Take {
                factor,
                ..Take::new(&controls, hz, 24_000)
            };
            let (left, _) = play_kind(&mut kind, &take);
            let worst = left[400..]
                .iter()
                .fold(0.0_f64, |top, x| top.max((x - 0.5).abs()));
            assert!(worst < line, "quality {factor} at {hz} Hz strayed {worst}");
        }
    }
}

#[test]
fn the_crossfade_takes_the_click_out_of_a_seam_that_is_not_a_period() {
    // ⛔ The presence half: on a loop that is NOT a period of its sine, a plain wrap jumps at
    // every lap; the crossfade carries the head across it smoothly. ⚠ The steepest a 100 Hz
    // sine moves in one sample is 2π·100/48 000 ≈ 0.013.
    let sine: Vec<f32> = (0..48_000)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * 100.0 * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    let steepest = |crossfade: f64| {
        let moved = [
            (s::LOOP_MODE, 1.0),
            (s::LOOP_START, percent(10_000.0, 48_000.0)),
            (s::LOOP_END, percent(11_210.0, 48_000.0)),
            (s::CROSSFADE, crossfade),
        ];
        let controls = controls(false, &moved);
        let mut kind = sample_kind(&sine, 69.0, &[]);
        let (left, _) = play_kind(&mut kind, &Take::new(&controls, 440.0, 30_000));
        left[12_000..]
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f64, f64::max)
    };
    let (plain, faded) = (steepest(0.0), steepest(100.0));
    assert!(plain > 0.2, "the plain seam should jump: {plain}");
    assert!(faded < 0.02, "the crossfaded seam jumped {faded}");
}

/// Four quarters, each its own level.
fn steps() -> Vec<f32> {
    (0..4_000)
        .map(|n| match n / 1_000 {
            0 => 0.1,
            1 => 0.2,
            2 => 0.3,
            _ => 0.4,
        })
        .collect()
}

#[test]
fn slices_play_by_key_by_choice_and_to_the_end() {
    let slices = [0.0, 0.25, 0.5, 0.75];
    // By Key: middle C plays the first slice, D above it the third; a key with no slice of its
    // own plays nothing.
    let by_key = controls(false, &[(s::SLICE_MODE, 3.0)]);
    for (note, level) in [(60_u8, 0.1), (62, 0.3), (63, 0.4)] {
        let mut kind = sample_kind(&steps(), 69.0, &slices);
        let take = Take {
            note,
            ..Take::new(&by_key, 440.0, 2_000)
        };
        let (left, _) = play_kind(&mut kind, &take);
        assert!((left[400] - level).abs() < 1e-6, "{note}: {}", left[400]);
        // One slice: silent once it is through.
        assert!(left[1_200..].iter().all(|x| *x == 0.0), "{note}");
    }
    let mut kind = sample_kind(&steps(), 69.0, &slices);
    let (left, _) = play_kind(
        &mut kind,
        &Take {
            note: 70,
            ..Take::new(&by_key, 440.0, 2_000)
        },
    );
    assert!(left.iter().all(|x| *x == 0.0));
    // ⛔ "A modulation source picks the slice": the Slice control at 60 % is the third; Play to
    // End carries on through the fourth.
    let picked = controls(false, &[(s::SLICE_MODE, 1.0), (s::SLICE, 60.0)]);
    let mut kind = sample_kind(&steps(), 69.0, &slices);
    let (left, _) = play_kind(&mut kind, &Take::new(&picked, 440.0, 2_500));
    assert!((left[400] - 0.3).abs() < 1e-6);
    assert!((left[1_400] - 0.4).abs() < 1e-6);
}

#[test]
fn speed_reverse_and_the_tempo_lock_move_the_head_as_they_say() {
    let ramp: Vec<f32> = (0..10_000)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let value = n as f32 / 10_000.0;
            value
        })
        .collect();
    // Half speed: a thousand samples in, the head has read five hundred frames.
    let controls_half = controls(false, &[(s::SPEED, 50.0)]);
    let mut kind = sample_kind(&ramp, 69.0, &[]);
    let (left, _) = play_kind(&mut kind, &Take::new(&controls_half, 440.0, 1_200));
    assert!((left[1_000] - 0.05).abs() < 1e-4, "{}", left[1_000]);
    // A range of four, at full: four frames a sample.
    let controls_fast = controls(false, &[(s::SPEED, 100.0), (s::SPEED_RANGE, 2.0)]);
    let mut kind = sample_kind(&ramp, 69.0, &[]);
    let (left, _) = play_kind(&mut kind, &Take::new(&controls_fast, 440.0, 1_200));
    assert!((left[1_000] - 0.4).abs() < 2e-3, "{}", left[1_000]);
    // Reverse: from the end, backwards.
    let controls_back = controls(false, &[(s::REVERSE, 1.0)]);
    let mut kind = sample_kind(&ramp, 69.0, &[]);
    let (left, _) = play_kind(&mut kind, &Take::new(&controls_back, 440.0, 1_200));
    assert!((left[1_000] - 0.8999).abs() < 2e-3, "{}", left[1_000]);
    // ⛔ Tempo-locked: the region in two beats at 120 BPM is one second, whatever the note.
    let controls_locked = controls(false, &[(s::TEMPO_LOCK, 1.0), (s::BEATS, 2.0)]);
    for hz in [220.0, 1_000.0] {
        let mut kind = sample_kind(&ramp, 69.0, &[]);
        let (left, _) = play_kind(&mut kind, &Take::new(&controls_locked, hz, 50_000));
        assert!((left[24_000] - 0.5).abs() < 2e-3, "{hz}: {}", left[24_000]);
        assert!(
            left[48_100..].iter().all(|x| *x == 0.0),
            "{hz}: still sounding"
        );
    }
    // A speed of nought stands the head still: a tape stop's end.
    let controls_still = controls(false, &[(s::SPEED, 0.0)]);
    let mut kind = sample_kind(&ramp, 69.0, &[]);
    let take = Take {
        position: 0.3,
        ..Take::new(&controls_still, 440.0, 4_000)
    };
    let (left, _) = play_kind(&mut kind, &take);
    assert!(left[100..].iter().all(|x| (x - left[100]).abs() < 1e-9));
}

#[test]
fn the_loop_modes_hold_turn_and_let_go_as_they_say() {
    let tone: Vec<f32> = (0..9_600)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * 300.0 * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    let looped = |mode: f64, held: usize| {
        let controls = controls(
            false,
            &[
                (s::LOOP_MODE, mode),
                (s::LOOP_START, 25.0),
                (s::LOOP_END, 50.0),
            ],
        );
        let mut kind = sample_kind(&tone, 69.0, &[]);
        let take = Take {
            held,
            ..Take::new(&controls, 440.0, 48_000)
        };
        play_kind(&mut kind, &take).0
    };
    let tail = |out: &[f64]| {
        out[40_000..]
            .iter()
            .fold(0.0_f64, |top, x| top.max(x.abs()))
    };
    // Off: through once. Forward, back and forth and reverse: for ever.
    assert_eq!(tail(&looped(0.0, usize::MAX)), 0.0);
    for mode in [1.0, 2.0, 3.0] {
        assert!(tail(&looped(mode, 10_000)) > 0.5, "mode {mode} let go");
    }
    // ⛔ Until Release: held it loops; let go it plays out to the end — and stops.
    assert!(tail(&looped(4.0, usize::MAX)) > 0.5);
    let released = looped(4.0, 10_000);
    assert!(released[10_000..12_000].iter().any(|x| x.abs() > 0.5));
    assert_eq!(
        tail(&released),
        0.0,
        "the loop kept the head after the release"
    );
    // ⛔ The back-and-forth tail: from the release on it never runs out — and, reaching the
    // region's end first while held, it does not either.
    assert!(tail(&looped(5.0, 2_000)) > 0.5);
    assert!(tail(&looped(5.0, usize::MAX)) > 0.5);
}

#[test]
fn every_setting_stays_a_number() {
    // ⛔ The far corners: tiny and inverted loops, every mode, the fastest range backwards, FM
    // from itself at full, a crossfade, random start, unison of sixteen.
    let file = noise(3_000, 5);
    let unison = Unison::new(
        &Settings {
            copies: MAX_UNISON,
            detune: 1.0,
            position_spread: 1.0,
            warp_spread: 1.0,
            ..Settings::default()
        },
        &[0.3; MAX_UNISON],
    );
    for mode in 0..6 {
        for (speed, range) in [(-100.0, 3.0), (100.0, 3.0), (3.0, 0.0)] {
            let controls = controls(
                false,
                &[
                    (s::LOOP_MODE, f64::from(mode)),
                    (s::LOOP_START, 99.9),
                    (s::LOOP_END, 0.01),
                    (s::CROSSFADE, 100.0),
                    (s::SPEED, speed),
                    (s::SPEED_RANGE, range),
                    (s::RANDOM_START, 100.0),
                    (s::START, 80.0),
                    (s::END, 20.0),
                ],
            );
            let mut kind = sample_kind(&file, 0.0, &[]);
            let take = Take {
                unison,
                warps: [
                    WarpSlot {
                        warp: Warp::FmThroughZero,
                        amount: Ramp::hold(1.0),
                    },
                    WarpSlot {
                        warp: Warp::HardClip,
                        amount: Ramp::hold(1.0),
                    },
                ],
                held: 3_000,
                ..Take::new(&controls, 12_000.0, 9_000)
            };
            let (left, right) = play_kind(&mut kind, &take);
            assert!(
                left.iter().chain(&right).all(|x| x.is_finite()),
                "mode {mode} at {speed}"
            );
        }
    }
}

#[test]
fn a_kind_sounds_the_same_whatever_the_host_cuts_its_stream_into() {
    let file = noise(24_000, 3);
    let controls = controls(
        false,
        &[
            (s::LOOP_MODE, 2.0),
            (s::LOOP_START, 10.0),
            (s::LOOP_END, 60.0),
        ],
    );
    let whole = {
        let mut kind = sample_kind(&file, 60.0, &[]);
        play_kind(&mut kind, &Take::new(&controls, 377.0, 30_000))
    };
    for block in [1, 7, 13] {
        let mut kind = sample_kind(&file, 60.0, &[]);
        let take = Take {
            block,
            ..Take::new(&controls, 377.0, 30_000)
        };
        let cut = play_kind(&mut kind, &take);
        assert!(
            whole
                .0
                .iter()
                .zip(&cut.0)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "a block of {block}"
        );
    }
}

// ── Multisample mode ─────────────────────────────────────────────────────────────────

/// A multisample of two roots (C4 and C5), each zone its root's own sine, two takes each.
fn sines() -> Arc<Multisample> {
    let zone = |hz: f64, level: f32| {
        let lane: Vec<f32> = (0..48_000)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation)]
                let value = (core::f64::consts::TAU * hz * f64::from(n) / RATE).sin() as f32;
                value * level
            })
            .collect();
        Arc::new(LayerData::build(Arc::new(SampleData::from_lanes(
            lane.clone(),
            lane,
            RATE,
        ))))
    };
    let c4 = 261.625_565_300_6;
    Arc::new(
        Multisample::new(
            vec![60.0, 72.0],
            1,
            2,
            vec![
                zone(c4, 0.5),
                zone(c4, 0.25),
                zone(2.0 * c4, 0.5),
                zone(2.0 * c4, 0.25),
            ],
        )
        .expect("sound"),
    )
}

#[test]
fn a_note_plays_its_nearest_zone_at_its_own_pitch_and_the_takes_alternate() {
    let mut kind = MultisampleKind::default();
    kind.prepare(RATE, 4);
    drop(kind.set_multisample(Some(sines())));
    let plain = controls(false, &[]);
    // D4 is nearest C4's zone, transposed up a tone; its takes alternate (0.5, then 0.25).
    let d4 = 293.664_767_917_4;
    let mut levels = Vec::new();
    for _ in 0..3 {
        let take = Take {
            note: 62,
            ..Take::new(&plain, d4, 8_192)
        };
        let (left, _) = play_kind(&mut kind, &take);
        levels.push(crate::testing::magnitude_at(&left[1_000..8_000], d4, RATE));
    }
    assert!((levels[0] - 0.5).abs() < 0.02, "{levels:?}");
    assert!((levels[1] - 0.25).abs() < 0.02, "{levels:?}");
    assert!((levels[2] - 0.5).abs() < 0.02, "{levels:?}");
    // ⛔ Timbre Shift: the same note from the zone an octave up, still at its own pitch.
    let shifted = controls(false, &[(s::TIMBRE_SHIFT, 12.0), (s::ROUND_ROBIN, 2.0)]);
    let take = Take {
        note: 62,
        ..Take::new(&shifted, d4, 8_192)
    };
    let (left, _) = play_kind(&mut kind, &take);
    assert!(crate::testing::magnitude_at(&left[1_000..8_000], d4, RATE) > 0.45);
}

#[test]
fn every_zone_reads_the_kinds_one_cycle() {
    // ⛔⛔ **One round-robin cycle for the oscillator, not one a zone group** (Fable Sounds US
    // 8,404,958 B2, to 2028-01-17; `devices::robin`, `docs/legal/decisions-2026-12-07.md` § 1).
    // D4, then D5 (the other root), then D4: D5 moved the one counter on, so the second D4 is
    // step 2, its group's first take (0.5) again, where a cycle of its own gave the second (0.25).
    let mut kind = MultisampleKind::default();
    kind.prepare(RATE, 4);
    drop(kind.set_multisample(Some(sines())));
    let plain = controls(false, &[]);
    let d4 = 293.664_767_917_4;
    let level = |kind: &mut MultisampleKind, note: u8, hz: f64| {
        let take = Take {
            note,
            ..Take::new(&plain, hz, 8_192)
        };
        let (left, _) = play_kind(kind, &take);
        crate::testing::magnitude_at(&left[1_000..8_000], hz, RATE)
    };
    let first = level(&mut kind, 62, d4);
    level(&mut kind, 74, 2.0 * d4);
    let again = level(&mut kind, 62, d4);
    assert!((first - 0.5).abs() < 0.02, "{first}");
    assert!(
        (again - 0.5).abs() < 0.02,
        "the second D4 played {again:.3}: its zone group kept a cycle of its own"
    );
}

#[test]
fn a_library_instrument_becomes_a_multisample_whose_takes_differ() {
    // ⛔ "Multisamples from MIDI Master's library": an instrument rendered into zones by the
    // library's own note renderer, a take past the first its voices seeded again.
    let instrument = crate::secretarium::catalogue()
        .iter()
        .find(|row| row.pitched && row.name.contains("Piano"))
        .expect("a piano in the library");
    let layout = Layout {
        step: 12,
        low: 48,
        high: 72,
        layers: 1,
        takes: 2,
        hold: 0.5,
    };
    let multisample = super::multisample::prepared(&instrument.id, &layout).expect("it renders");
    assert_eq!(multisample.zones(), 3 * 2);
    for zone in 0..multisample.zones() {
        let data = multisample.zone(zone).expect("a zone");
        assert!(data.source().peak() > 1e-3, "zone {zone} is silent");
        assert!(data.source().lane(0).iter().all(|x| x.is_finite()));
    }
    // ⛔ A round robin alternates between performances: some zone's two takes differ.
    let differs = (0..multisample.zones() / 2).any(|group| {
        let (a, b) = (
            multisample.zone(group * 2).expect("take 0").source(),
            multisample.zone(group * 2 + 1).expect("take 1").source(),
        );
        a.lane(0).len() != b.lane(0).len()
            || a.lane(0)
                .iter()
                .zip(b.lane(0))
                .any(|(x, y)| x.to_bits() != y.to_bits())
    });
    assert!(
        differs,
        "every take of {} rendered the same bytes",
        instrument.name
    );
    // ⚠ Rendered once: asked again, the same render.
    let again = super::multisample::prepared(&instrument.id, &layout).expect("kept");
    assert!(Arc::ptr_eq(&multisample, &again));
    // Anything that is no instrument renders nothing.
    assert!(super::multisample::prepared("factory.no-such-thing", &layout).is_none());
}

// ── Granular mode ────────────────────────────────────────────────────────────────────

/// A granular kind reading `lane` (both channels) at 48 kHz, its root `root`.
fn granular_kind(lane: &[f32], root: f32) -> GranularKind {
    let file = Arc::new(SampleData::from_lanes(lane.to_vec(), lane.to_vec(), RATE));
    let mut kind = GranularKind::default();
    kind.prepare(RATE, 4);
    let data = OscSample {
        root,
        ..OscSample::default()
    };
    drop(kind.set_source(Some(Arc::new(Source::build(&file, &data)))));
    kind
}

/// Every granular spray on, and the grains forwards and backwards.
fn sprayed() -> Vec<Ramp> {
    let at = |field: usize| GRANULAR_AT + field;
    controls(
        true,
        &[
            (at(g::SPRAY), 30.0),
            (at(g::TIMING_SPRAY), 50.0),
            (at(g::PITCH_SPRAY), 3.0),
            (at(g::PAN_SPRAY), 80.0),
            (at(g::LEVEL_SPRAY), 50.0),
            (at(g::SIZE_SPRAY), 40.0),
            (at(g::WINDOW_SPRAY), 60.0),
            (at(g::REVERSE), 50.0),
            (at(g::DENSITY), 8.0),
            (at(g::SIZE), 40.0),
        ],
    )
}

/// ⛔⛔ **TASK-665's Verify: a seed re-renders identically** — every spray on, grains both
/// ways, through the kind and then through the whole synth; and another seed is another cloud.
#[test]
fn a_seed_re_renders_a_cloud_identically_and_another_seed_does_not() {
    let file = noise(48_000, 9);
    let controls = sprayed();
    let render = |seed: u64, block: usize| {
        let mut kind = granular_kind(&file, 69.0);
        let take = Take {
            seed,
            block,
            ..Take::new(&controls, 523.25, 24_000)
        };
        play_kind(&mut kind, &take)
    };
    let once = render(41, TICK);
    let twice = render(41, TICK);
    assert!(once.0.iter().any(|x| x.abs() > 1e-3), "the cloud is silent");
    let same = |a: &(Vec<f64>, Vec<f64>), b: &(Vec<f64>, Vec<f64>)| {
        a.0.iter()
            .zip(&b.0)
            .chain(a.1.iter().zip(&b.1))
            .all(|(x, y)| x.to_bits() == y.to_bits())
    };
    assert!(same(&once, &twice), "one seed, two clouds");
    // ⚠ And the host's block size moves nothing.
    assert!(
        same(&once, &render(41, 5)),
        "the block size moved the cloud"
    );
    assert!(
        !same(&once, &render(42, TICK)),
        "another seed, the same cloud"
    );
}

#[test]
fn a_seed_re_renders_identically_through_the_synth() {
    let file = noise(48_000, 13);
    let render = |seed: u64| {
        let mut synth = device();
        synth.set_param(index("osc1_kind"), 3.0);
        for (id, value) in [
            ("osc1_grain_spray", 40.0),
            ("osc1_grain_pitch_spray", 2.0),
            ("osc1_grain_pan_spray", 70.0),
            ("osc1_grain_reverse", 30.0),
            ("osc1_grain_timing_spray", 50.0),
            ("osc1_unison", 3.0),
        ] {
            synth.set_param(index(id), value);
        }
        synth.load_sample(
            super::FIRST_SLOT,
            Some(Arc::new(SampleData::from_lanes(
                file.clone(),
                file.clone(),
                RATE,
            ))),
        );
        synth.settle();
        play(
            synth.as_mut(),
            &[
                (0, NoteMessage::on(64, 0.9)),
                (300, NoteMessage::on(71, 0.7)),
            ],
            24_000,
            seed,
        )
    };
    let (a, b, c) = (render(5), render(5), render(6));
    assert!(
        a.0.iter().any(|x| x.abs() > 1e-3),
        "the synth's cloud is silent"
    );
    assert!(a
        .0
        .iter()
        .zip(&b.0)
        .all(|(x, y)| x.to_bits() == y.to_bits()));
    assert!(a
        .0
        .iter()
        .zip(&c.0)
        .any(|(x, y)| x.to_bits() != y.to_bits()));
}

#[test]
fn a_cloud_keeps_its_level_as_it_thickens_and_never_passes_its_grain_bound() {
    let file = noise(96_000, 21);
    let at = |field: usize| GRANULAR_AT + field;
    let level = |density: f64| {
        let controls = controls(true, &[(at(g::DENSITY), density), (at(g::SIZE), 60.0)]);
        let mut kind = granular_kind(&file, 69.0);
        let (left, _) = play_kind(&mut kind, &Take::new(&controls, 440.0, 48_000));
        (left[4_800..].iter().map(|x| x * x).sum::<f64>() / 43_200.0).sqrt()
    };
    let (thin, thick) = (level(2.0), level(32.0));
    let db = 20.0 * (thick / thin).log10();
    assert!(
        db.abs() < 4.0,
        "two grains to thirty-two moved the level {db:.1} dB"
    );
    // The densest, longest cloud the controls allow stays inside its bound.
    let densest = controls(true, &[(at(g::DENSITY), 64.0), (at(g::SIZE), 2_000.0)]);
    let mut kind = granular_kind(&file, 69.0);
    let _ = play_kind(&mut kind, &Take::new(&densest, 440.0, 24_000));
    assert!(kind.live(0) <= MAX_GRAINS);
    assert!(kind.live(0) >= 40, "{}", kind.live(0));
}

#[test]
fn freeze_holds_the_read_point_and_scan_moves_it() {
    // A file that is a different pitch in each half: frozen at the start, the cloud stays the
    // first pitch; scanning at twice its pace, it reaches the second.
    let lane: Vec<f32> = (0..96_000)
        .map(|n| {
            let hz = if n < 48_000 { 300.0 } else { 700.0 };
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * hz * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    let at = |field: usize| GRANULAR_AT + field;
    let late = |moved: &[(usize, f64)]| {
        let controls = controls(true, moved);
        let mut kind = granular_kind(&lane, 69.0);
        let (left, _) = play_kind(&mut kind, &Take::new(&controls, 440.0, 48_000));
        let tail = &left[36_000..];
        (
            crate::testing::magnitude_at(tail, 300.0, RATE),
            crate::testing::magnitude_at(tail, 700.0, RATE),
        )
    };
    // ⚠ The grains' moments sprayed: a frozen cloud of a pure tone born on an exact grid is a
    // comb that can cancel itself (grains 7½ periods apart do, exactly), which is physics, not
    // the freeze.
    let timing = (at(g::TIMING_SPRAY), 60.0);
    let (low, high) = late(&[(at(g::FREEZE), 1.0), timing]);
    assert!(low > 10.0 * high, "frozen: {low} {high}");
    let (low, high) = late(&[(at(g::SCAN), 200.0), timing]);
    assert!(high > 10.0 * low, "scanned: {low} {high}");
}

#[test]
fn aligned_grains_read_the_notes_period_in_phase_and_do_not_cancel() {
    // ⛔ Phase alignment: a frozen cloud of a 300 Hz tone, its grains born every 1,200 samples
    // — seven and a half periods, so each is in antiphase with the last and four overlapping
    // Hann grains cancel to nothing. Aligned to the tone's period, every grain reads the same
    // phase at the same moment, and the cloud is the tone.
    let lane: Vec<f32> = (0..48_000)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * 300.0 * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    #[allow(clippy::cast_possible_truncation)]
    let root = (69.0 + 12.0 * (300.0_f64 / 440.0).log2()) as f32;
    let at = |field: usize| GRANULAR_AT + field;
    let level = |align: f64| {
        let controls = controls(true, &[(at(g::FREEZE), 1.0), (at(g::ALIGN), align)]);
        let mut kind = granular_kind(&lane, root);
        let (left, _) = play_kind(&mut kind, &Take::new(&controls, 300.0, 24_000));
        crate::testing::magnitude_at(&left[6_000..], 300.0, RATE)
    };
    let (loose, aligned) = (level(0.0), level(1.0));
    assert!(loose < 0.01, "the grid's antiphase should cancel: {loose}");
    assert!(aligned > 0.8, "aligned grains cancelled: {aligned}");
}

#[test]
fn a_fifths_chord_lays_its_grains_a_fifth_apart() {
    let lane: Vec<f32> = (0..96_000)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * 220.0 * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    let at = |field: usize| GRANULAR_AT + field;
    let controls = controls(
        true,
        &[
            (at(g::CHORD), 2.0),
            (at(g::FREEZE), 1.0),
            (at(g::ALIGN), 1.0),
        ],
    );
    let mut kind = granular_kind(&lane, 57.0);
    let (left, _) = play_kind(&mut kind, &Take::new(&controls, 220.0, 48_000));
    let tail = &left[12_000..];
    let root = crate::testing::magnitude_at(tail, 220.0, RATE);
    let fifth = crate::testing::magnitude_at(tail, 330.0, RATE);
    assert!(root > 0.05 && fifth > 0.05, "{root} {fifth}");
}

// ── Through the device ───────────────────────────────────────────────────────────────

fn device() -> Box<dyn StockDevice> {
    registry::build("wavetable", RATE, 512).expect("on the roster and built")
}

fn index(id: &str) -> usize {
    registry::find("wavetable")
        .and_then(|spec| spec.index_of(id))
        .expect("a control")
}

/// Render `frames` with `notes` (absolute frames) in blocks of 512, the project seeded `seed`.
fn play(
    device: &mut dyn StockDevice,
    notes: &[(usize, NoteMessage)],
    frames: usize,
    seed: u64,
) -> (Vec<f64>, Vec<f64>) {
    let block = 512;
    let context = Context {
        sample_rate: RATE,
        rolling: true,
        seed,
        ..Context::default()
    };
    let mut scratch = vec![0.0; block * CHANNELS];
    let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        let here: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| *frame >= at && *frame < at + take)
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("small"),
                message: *message,
            })
            .collect();
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut lanes = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &here,
                context,
            };
            device.process(&mut lanes);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (left, right)
}

#[test]
fn the_synth_plays_an_oscillators_own_sample_and_its_data() {
    // A sine recorded at A3, root said in the patch: A4 played is 440 Hz.
    let sine: Vec<f32> = (0..96_000)
        .map(|n| {
            #[allow(clippy::cast_possible_truncation)]
            let value = (core::f64::consts::TAU * 220.0 * f64::from(n) / RATE).sin() as f32;
            value
        })
        .collect();
    let mut synth = device();
    synth.set_param(index("osc1_kind"), 1.0);
    synth.load_sample(
        super::FIRST_SLOT,
        Some(Arc::new(SampleData::from_lanes(sine.clone(), sine, RATE))),
    );
    let mut zones = SampleZones::default();
    zones.oscillators[0].root = 57.0;
    let state = PatchState {
        samples: zones,
        ..PatchState::default()
    };
    assert!(synth.load_state(&state.encode()));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
    let (left, _) = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 24_000, 1);
    let at = |hz: f64| crate::testing::magnitude_at(&left[8_000..24_000], hz, RATE);
    assert!(at(440.0) > 10.0 * at(220.0), "{} {}", at(440.0), at(220.0));
    // ⚠ The slots are the roster's, after the three tables (the spectral samples and the racks'
    // impulse files follow).
    let spec = registry::find("wavetable").expect("on the roster");
    for (oscillator, id) in ["osc1_sample", "osc2_sample", "osc3_sample"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(spec.samples[super::FIRST_SLOT + oscillator].id, id);
    }
}

#[test]
fn the_edits_reach_what_plays_and_the_file_is_kept_as_it_came() {
    // Reversed in the patch, a rising ramp falls.
    let ramp: Vec<f32> = (0..48_000)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let value = n as f32 / 48_000.0;
            value
        })
        .collect();
    let mut synth = device();
    synth.set_param(index("osc1_kind"), 1.0);
    synth.set_param(index("osc1_level"), 100.0);
    synth.set_param(index("env1_attack"), 0.0);
    synth.set_param(index("env1_sustain"), 100.0);
    synth.load_sample(
        super::FIRST_SLOT,
        Some(Arc::new(SampleData::from_lanes(ramp.clone(), ramp, RATE))),
    );
    let mut zones = SampleZones::default();
    zones.oscillators[0].root = 69.0;
    zones.oscillators[0].operations = Operations {
        reverse: true,
        ..Operations::default()
    };
    let state = PatchState {
        samples: zones.clone(),
        ..PatchState::default()
    };
    assert!(synth.load_state(&state.encode()));
    let (reversed, _) = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 4_000, 1);
    assert!(reversed[3_000] > reversed[3_500], "the ramp did not fall");
    // The edit taken back: the file plays as it came.
    zones.oscillators[0].operations = Operations::default();
    assert!(synth.load_state(
        &PatchState {
            samples: zones,
            ..PatchState::default()
        }
        .encode()
    ));
    let (forwards, _) = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 4_000, 1);
    assert!(forwards[3_500] > forwards[3_000], "the ramp did not rise");
}

#[test]
#[ignore = "a clock-reading measurement, run alone and by hand: what the heaviest settings cost"]
fn what_the_heaviest_settings_cost() {
    // Eight voices of each kind at its heaviest: sixteen unison copies of a sample read a
    // fifth up (every read fractional, through the whole kernel), and a granular cloud of
    // sixteen copies at density 64 and 200 ms grains. Printed as a share of a 128-frame
    // block at 48 kHz (2,667 µs); TASK-675 owns the budget.
    let file: Vec<f32> = noise(96_000, 17);
    for (kind, moved) in [
        (
            1.0,
            vec![
                ("osc1_unison", 16.0),
                ("osc1_loop_mode", 1.0),
                ("osc1_coarse", 7.0),
            ],
        ),
        (
            3.0,
            vec![
                ("osc1_unison", 16.0),
                ("osc1_grain_density", 64.0),
                ("osc1_grain_size", 200.0),
                ("osc1_grain_spray", 30.0),
            ],
        ),
    ] {
        let mut synth = device();
        synth.set_param(index("osc1_kind"), kind);
        for (id, value) in &moved {
            synth.set_param(index(id), *value);
        }
        synth.load_sample(
            super::FIRST_SLOT,
            Some(Arc::new(SampleData::from_lanes(
                file.clone(),
                file.clone(),
                RATE,
            ))),
        );
        let notes: Vec<(usize, NoteMessage)> = (0..8_u8)
            .map(|n| (0, NoteMessage::on(48 + 3 * n, 0.9)))
            .collect();
        let _ = play(synth.as_mut(), &notes, 4_800, 1);
        let start = std::time::Instant::now();
        let _ = play(synth.as_mut(), &[], 48_000, 1);
        let per_block = start.elapsed().as_secs_f64() / (48_000.0 / 128.0);
        eprintln!(
            "kind {kind}: {:.0} µs a 128-frame block, {:.0} % of it",
            per_block * 1e6,
            per_block * 1e6 / 2_666.7 * 100.0
        );
    }
}
