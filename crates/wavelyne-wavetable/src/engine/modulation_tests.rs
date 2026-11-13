//! ⛔⛔ **TASK-669 through the engine**: every source family sample-accurate at block edges, a
//! drawn LFO read back exactly through a voice, the envelopes, mono and poly time, the voice's own
//! variation, its followers, its gate and release velocity.

use std::sync::Arc;

use super::tests::{off, on, set, synth};
use super::*;
use crate::event::{NoteEvent, TimedEvent, Transport};
use crate::modulation::matrix::Shaping;
use crate::modulation::mseg::{Mseg, Node, SegmentKind};
use crate::modulation::shape::{Point, Shape};
use crate::modulation::{ModData, Slot, SourceId};
use crate::params::modulation::{self as mp, env, lfo, math, mseg, random, tracker};
use crate::params::{filter as filter_params, osc};
use crate::testing::rms;

const RATE: f64 = 48_000.0;

/// LFO `n` (1–10) as a source.
fn lfo_source(n: u16) -> SourceId {
    SourceId(SourceId::LFO1.0 + n - 1)
}

/// A control's index as a destination.
fn to(index: usize) -> u16 {
    u16::try_from(index).expect("a small index")
}

/// ⛔ Render `frames` with `script` in blocks of `block`, the song's beat moving with the
/// blocks as a host's does.
fn play_rolling(
    engine: &mut Engine,
    script: &[TimedEvent],
    frames: usize,
    block: usize,
    rate: f64,
) -> (Vec<f64>, Vec<f64>) {
    let mut transport = Transport {
        sample_rate: rate,
        tempo_bpm: 124.0,
        rolling: true,
        seed: 11,
        ..Transport::default()
    };
    let mut left_out = Vec::with_capacity(frames);
    let mut right_out = Vec::with_capacity(frames);
    let mut at = 0;
    let mut events = Vec::new();
    while at < frames {
        let take = block.min(frames - at);
        events.clear();
        for event in script {
            let frame = event.frame as usize;
            if frame >= at && frame < at + take {
                events.push(TimedEvent::at(
                    u32::try_from(frame - at).expect("small"),
                    event.event,
                ));
            }
        }
        transport.beat = 1.25 + at as f64 * transport.beats_per_sample();
        let mut left = vec![0.0; take];
        let mut right = vec![0.0; take];
        engine.render(&events, &transport, &mut left, &mut right);
        left_out.extend_from_slice(&left);
        right_out.extend_from_slice(&right);
        at += take;
    }
    (left_out, right_out)
}

/// A key let go at `frame`, its release `scale` times as long.
fn off_scaled(frame: u32, note: u8, scale: f32) -> TimedEvent {
    TimedEvent::at(
        frame,
        NoteEvent::Off {
            note,
            release_scale: scale,
        },
    )
}

/// ⛔ The patch's drawings for the whole-family test.
fn drawings() -> ModData {
    let mut data = ModData::default();
    data.drawn[1] = Shape::new(vec![
        Point::at(0.0, -0.6),
        Point {
            curve: 0.7,
            bus: 1,
            ..Point::at(0.2, 0.9)
        },
        Point {
            step: true,
            bus: 2,
            bus_time: true,
            ..Point::at(0.55, -0.2)
        },
        Point::at(0.8, 0.4),
    ])
    .expect("sound");
    data.paths[2] = Shape::new(vec![
        Point {
            x: -1.0,
            ..Point::at(0.0, -0.5)
        },
        Point {
            x: 0.8,
            curve: -0.5,
            ..Point::at(0.4, 0.7)
        },
        Point {
            x: 0.1,
            ..Point::at(0.7, -0.9)
        },
    ])
    .expect("sound");
    let node = |duration: f32, level: f32, kind: SegmentKind, setting: f32| Node {
        duration,
        level,
        kind,
        curve: 0.3,
        setting,
    };
    data.msegs[1] = Mseg::new(
        0.0,
        vec![
            node(0.05, 1.0, SegmentKind::Stairs, 0.3),
            node(0.08, -0.5, SegmentKind::Random, 0.6),
            node(0.06, 0.2, SegmentKind::Sine, 0.2),
        ],
        0,
        2,
    )
    .expect("sound");
    data.trackers[0] = Shape::new(vec![
        Point::at(0.0, 0.0),
        Point {
            curve: 0.5,
            ..Point::at(0.6, 0.2)
        },
        Point::at(1.0, 1.0),
    ])
    .expect("sound");
    data.voice_table = vec![[0.5, -0.25], [-1.0, 0.75], [0.25, 0.0]];
    data
}

#[test]
#[allow(clippy::too_many_lines)]
fn every_source_is_the_same_at_every_block_size() {
    // ⛔⛔ TASK-669's Verify: modulation sample-accurate at block edges, every source family at
    // once — the four envelopes (curves, delay, one-shot, looping, tempo), the ten LFOs (drawn,
    // path, both chaotic kinds, random steps; free, retriggered, one-shot, sustain-looped,
    // loop-pointed, song-locked; mono and mono-legato; reversed and ping-ponged; swung,
    // smoothed, delayed and risen; key-tracked), the four multi-segment envelopes, every random
    // kind and a sample-and-hold, four math units, two trackers, the voice's followers, the
    // keyboard, the gate and the release velocity, the voice table, the per-voice variation, a
    // macro modulated, and slots slewed, quantized, rectified and aux-shaped — rendered one frame
    // a block and at four other sizes, agreeing to a part in a billion.
    let build = || {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::TABLE), 5.0);
        for oscillator in 1..3 {
            set(&mut engine, osc::index(oscillator, osc::ON), 1.0);
            set(
                &mut engine,
                osc::index(oscillator, osc::TABLE),
                2.0 + oscillator as f64,
            );
            set(&mut engine, osc::index(oscillator, osc::LEVEL), 40.0);
        }
        set(&mut engine, filter_params::index(0, filter_params::ON), 1.0);
        set(&mut engine, core::VOICES, 4.0);
        // The envelopes.
        let e = |n: usize, field: usize| mp::envelope(n, field);
        for (index, value) in [
            (e(0, env::DECAY_CURVE), 70.0),
            (e(0, env::RELEASE), 80.0),
            (e(1, env::ATTACK), 30.0),
            (e(1, env::DECAY), 120.0),
            (e(1, env::SUSTAIN), 40.0),
            (e(1, env::ATTACK_CURVE), 30.0),
            (e(1, env::MODE), 2.0),
            (e(2, env::DELAY), 50.0),
            (e(2, env::MODE), 1.0),
            (e(2, env::VELOCITY), 50.0),
            (e(3, env::TEMPO), 1.0),
            (e(3, env::RELEASE_CURVE), -40.0),
            (e(3, env::SUSTAIN), 60.0),
        ] {
            set(&mut engine, index, value);
        }
        // The LFOs: (n, shape, mode, rate, sync, voices, direction, smooth, swing, loop start).
        for (n, shape, mode, rate, sync, voices, direction, smooth, swing, start) in [
            (1, 0.0, 0.0, 7.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            (2, 6.0, 1.0, 3.0, 0.0, 0.0, 0.0, 40.0, 0.0, 0.0),
            (3, 7.0, 0.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            (4, 8.0, 1.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0),
            (5, 9.0, 1.0, 0.7, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0),
            (6, 5.0, 3.0, 5.0, 0.0, 0.0, 0.0, 30.0, 60.0, 50.0),
            (7, 1.0, 4.0, 4.0, 0.0, 0.0, 2.0, 0.0, 0.0, 25.0),
            (8, 2.0, 5.0, 1.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            (9, 4.0, 2.0, 6.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0),
            (10, 0.0, 1.0, 1.0, 18.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        ] {
            let l = |field: usize| mp::lfo(n - 1, field);
            for (field, value) in [
                (lfo::SHAPE, shape),
                (lfo::MODE, mode),
                (lfo::RATE, rate),
                (lfo::SYNC, sync),
                (lfo::VOICES, voices),
                (lfo::DIRECTION, direction),
                (lfo::SMOOTH, smooth),
                (lfo::SWING, swing),
                (lfo::LOOP_START, start),
            ] {
                set(&mut engine, l(field), value);
            }
        }
        set(&mut engine, mp::lfo(8, lfo::DELAY), 20.0);
        set(&mut engine, mp::lfo(8, lfo::RISE), 50.0);
        // The multi-segment envelopes.
        set(&mut engine, mp::mseg(1, mseg::LOOP), 1.0);
        set(&mut engine, mp::mseg(1, mseg::SPEED), 300.0);
        set(&mut engine, mp::mseg(2, mseg::TEMPO), 1.0);
        // The random sources: Held Steps poly, Drift mono, a pattern mono-legato, a sample and
        // hold of LFO 3.
        for (n, kind, voices, sync, input) in [
            (0, 0.0, 0.0, 0.0, 0.0),
            (1, 3.0, 1.0, 0.0, 0.0),
            (2, 5.0, 2.0, 6.0, 0.0),
            (3, 7.0, 0.0, 0.0, 7.0),
        ] {
            set(&mut engine, mp::random(n, random::KIND), kind);
            set(&mut engine, mp::random(n, random::VOICES), voices);
            set(&mut engine, mp::random(n, random::SYNC), sync);
            set(&mut engine, mp::random(n, random::INPUT), input);
            set(&mut engine, mp::random(n, random::RATE), 6.0);
            set(&mut engine, mp::random(n, random::CHARACTER), 80.0);
        }
        // The math units: LFO 2 × envelope 2; a lag of random 1; a hold of the note's random
        // value on LFO 7; a crossfade of math 1 into tracker 1.
        for (n, operation, a, b) in [
            (0, 2.0, 6.0, 2.0),
            (1, 7.0, 43.0, 0.0),
            (2, 15.0, 31.0, 11.0),
            (3, 6.0, 47.0, 51.0),
        ] {
            set(&mut engine, mp::math(n, math::OPERATION), operation);
            set(&mut engine, mp::math(n, math::INPUT_A), a);
            set(&mut engine, mp::math(n, math::INPUT_B), b);
            set(&mut engine, mp::math(n, math::AMOUNT), 30.0);
        }
        set(&mut engine, mp::tracker(1, tracker::GLIDE), 50.0);
        // The scales, the variation, a macro.
        set(&mut engine, mp::index(mp::ENVELOPE_SCALE), 130.0);
        set(&mut engine, mp::index(mp::LFO_SCALE), 80.0);
        set(&mut engine, mp::index(mp::VOICE_PAN), 50.0);
        set(&mut engine, mp::index(mp::VOICE_DETUNE), 20.0);
        set(&mut engine, mp::index(mp::VOICE_CUTOFF), 30.0);
        set(&mut engine, mp::index(mp::VOICE_ENVELOPE), 40.0);
        set(&mut engine, mp::index(mp::MACRO1 + 1), 60.0);
        drop(engine.set_modulation(Arc::new(drawings())));

        // The routes: every source somewhere audible.
        let position = to(osc::index(0, osc::POSITION));
        let levels = [0, 1, 2].map(|n| to(osc::index(n, osc::LEVEL)));
        let pans = [0, 1, 2].map(|n| to(osc::index(n, osc::PAN)));
        let fine = to(osc::index(1, osc::FINE));
        let warp = to(osc::index(0, osc::WARP1_AMOUNT));
        let cutoff = to(filter_params::index(0, filter_params::CUTOFF));
        let resonance = to(filter_params::index(0, filter_params::RESONANCE));
        let macro2 = to(mp::index(mp::MACRO1 + 1));
        let lfo3_rate = to(mp::lfo(2, lfo::RATE));
        let math_amount = to(mp::math(3, math::AMOUNT));
        let destinations = [
            position, levels[0], levels[1], levels[2], pans[0], pans[1], pans[2], fine, warp,
            cutoff, resonance,
        ];
        let mut sources: Vec<SourceId> = (1..=4).map(SourceId).collect();
        sources.extend((1..=10).map(lfo_source));
        sources.extend((128..=137).map(SourceId));
        sources.extend((43..=74).map(SourceId));
        sources.push(SourceId(25));
        let mut slots = Vec::new();
        let mut shaping = Vec::new();
        for (at, source) in sources.iter().enumerate().take(61) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            let amount = 0.08 + 0.01 * (at % 7) as f32;
            slots.push(Slot {
                curve: if at % 5 == 0 { 0.3 } else { 0.0 },
                aux: if at % 11 == 3 {
                    SourceId::VELOCITY
                } else {
                    SourceId::NONE
                },
                ..Slot::new(*source, destinations[at % destinations.len()], amount)
            });
            shaping.push(Shaping {
                rise: if at % 6 == 1 { 0.02 } else { 0.0 },
                fall: if at % 6 == 1 { 0.05 } else { 0.0 },
                quantize: if at % 9 == 4 { 6 } else { 0 },
                rectify: at % 13 == 2,
                aux_invert: at % 11 == 3,
                aux_curve: if at % 11 == 3 { -0.4 } else { 0.0 },
                ..Shaping::default()
            });
        }
        // A macro, an LFO's rate and a unit's amount modulated too.
        let bus1 = to(mp::index(mp::SHAPE_BUS1));
        let bus2 = to(mp::index(mp::SHAPE_BUS1 + 1));
        for (source, destination) in [
            (lfo_source(3), macro2),
            (lfo_source(2), lfo3_rate),
            (SourceId::ENV1, math_amount),
            (lfo_source(7), bus1),
            (SourceId(3), bus2),
        ] {
            slots.push(Slot::new(source, destination, 0.2));
            shaping.push(Shaping::default());
        }
        assert!(slots.len() <= crate::modulation::MAX_SLOTS);
        engine.set_matrix(Matrix::with_shaping(slots, shaping).expect("sound"));
        engine
    };
    let script = [
        on(10, 60),
        on(700, 64),
        off_scaled(5_000, 60, 2.0),
        on(9_001, 67),
        off_scaled(12_345, 64, 0.5),
        off(14_000, 67),
        on(15_000, 72),
        TimedEvent::at(
            15_500,
            NoteEvent::Pressure {
                note: 72,
                amount: 0.6,
            },
        ),
        TimedEvent::at(16_000, NoteEvent::ModWheel(0.4)),
    ];
    let frames = 20_000;
    let reference = play_rolling(&mut build(), &script, frames, 1, RATE);
    let peak = reference.0.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    assert!(peak > 0.05, "{peak}");
    for block in [7, 64, 333, 512] {
        let (left, right) = play_rolling(&mut build(), &script, frames, block, RATE);
        for (index, (a, b)) in left
            .iter()
            .zip(&reference.0)
            .chain(right.iter().zip(&reference.1))
            .enumerate()
        {
            assert!(
                (a - b).abs() <= 1e-9 * peak.max(1.0),
                "{block}: frame {index}: {a} {b}"
            );
        }
    }
}

#[test]
fn a_drawn_lfo_is_read_back_exactly_through_a_voice() {
    // ⛔ TASK-669's Verify: a drawn LFO's shape read back exactly. At 32,768 Hz and one cycle a
    // second, a voice's tick k reads the shape at k/1,024 of its cycle with no rounding at all,
    // so at each point's place it must answer that point's value bit for bit — the step's, the
    // curve's, the last's.
    let rate = 32_768.0;
    let mut engine = synth();
    engine.prepare(rate, 512);
    let points = vec![
        Point::at(0.0, 0.25),
        Point {
            curve: 0.8,
            ..Point::at(0.125, -0.875)
        },
        Point {
            step: true,
            ..Point::at(0.25, 0.5)
        },
        Point {
            x: 0.75,
            curve: -0.6,
            ..Point::at(0.5, -0.125)
        },
        Point::at(0.875, 1.0),
    ];
    let mut data = ModData::default();
    data.drawn[1] = Shape::new(points.clone()).expect("sound");
    data.paths[2] = Shape::new(points.clone()).expect("sound");
    drop(engine.set_modulation(Arc::new(data)));
    for (n, shape) in [(1, 6.0), (2, 7.0)] {
        set(&mut engine, mp::lfo(n, lfo::SHAPE), shape);
        set(&mut engine, mp::lfo(n, lfo::MODE), 1.0);
        set(&mut engine, mp::lfo(n, lfo::RATE), 1.0);
    }
    let level = to(osc::index(0, osc::LEVEL));
    engine.set_matrix(
        Matrix::new(vec![
            Slot::new(lfo_source(2), level, 0.1),
            Slot::new(lfo_source(3), level, 0.1),
            Slot::new(SourceId(SourceId::LFO1_X.0 + 2), level, 0.1),
        ])
        .expect("sound"),
    );
    play_rolling(&mut engine, &[on(0, 60)], 32, 32, rate);
    let mut checked = 0;
    for tick in 1..=2_048 {
        // After this block, the voice's bank holds its reading at tick `tick − 1`.
        let at = (tick - 1) as f64 / 1_024.0;
        let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
        for point in &points {
            if (at - at.floor() - f64::from(point.t)).abs() < 1e-12 {
                let drawn = voice.bank().peek(lfo_source(2));
                let path_y = voice.bank().peek(lfo_source(3));
                let path_x = voice.bank().peek(SourceId(SourceId::LFO1_X.0 + 2));
                assert_eq!(drawn.to_bits(), f64::from(point.y).to_bits(), "{point:?}");
                assert_eq!(path_y.to_bits(), f64::from(point.y).to_bits(), "{point:?}");
                assert_eq!(path_x.to_bits(), f64::from(point.x).to_bits(), "{point:?}");
                checked += 1;
            }
        }
        play_rolling(&mut engine, &[], 32, 32, rate);
    }
    assert_eq!(checked, 2 * points.len());
}

#[test]
fn the_envelopes_after_the_first_shape_what_they_move() {
    let loudness = |amount: f32| {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::TABLE), 2.0);
        set(&mut engine, osc::index(0, osc::LEVEL), 20.0);
        set(&mut engine, mp::envelope(1, env::ATTACK), 100.0);
        set(&mut engine, mp::envelope(1, env::SUSTAIN), 100.0);
        engine.set_matrix(
            Matrix::new(vec![Slot::new(
                SourceId(2),
                to(osc::index(0, osc::LEVEL)),
                amount,
            )])
            .expect("sound"),
        );
        let (left, _) = play_rolling(&mut engine, &[on(0, 69)], 24_000, 256, RATE);
        (rms(&left[100..400]), rms(&left[12_000..]))
    };
    let (early, late) = loudness(0.5);
    let (flat_early, flat_late) = loudness(0.0);
    // Envelope 2 still rising early, at its top late: the level from 20 % toward 70 %.
    assert!(late > 3.0 * flat_late, "{late} {flat_late}");
    assert!(early < 1.5 * flat_early, "{early} {flat_early}");
}

#[test]
fn an_envelope_marked_never_runs_on_through_a_mono_retrigger() {
    let level_after = |retrigger: f64| {
        let mut engine = synth();
        set(&mut engine, core::VOICE_MODE, 1.0);
        set(&mut engine, mp::envelope(1, env::ATTACK), 1_000.0);
        set(&mut engine, mp::envelope(1, env::SUSTAIN), 100.0);
        set(&mut engine, mp::envelope(1, env::DELAY), 200.0);
        set(&mut engine, mp::envelope(1, env::RETRIGGER), retrigger);
        engine.set_matrix(
            Matrix::new(vec![Slot::new(
                SourceId(2),
                to(osc::index(0, osc::PAN)),
                0.1,
            )])
            .expect("sound"),
        );
        play_rolling(&mut engine, &[on(0, 60), on(28_800, 64)], 33_600, 64, RATE);
        let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
        voice.bank().peek(SourceId(2))
    };
    // 600 ms in: a 200 ms delay and 400 ms of a one-second attack — 0.4. A hundred
    // milliseconds after the second note: run on (0.5), or waiting in its delay again (0.4).
    let never = level_after(2.0);
    let always = level_after(1.0);
    assert!((never - 0.5).abs() < 0.01, "{never}");
    assert!((always - 0.4).abs() < 0.01, "{always}");
}

#[test]
fn mono_lfos_share_one_time_and_poly_ones_keep_their_own() {
    let mut engine = synth();
    for (n, voices) in [(1, 0.0), (2, 1.0)] {
        set(&mut engine, mp::lfo(n, lfo::SHAPE), 2.0);
        set(&mut engine, mp::lfo(n, lfo::MODE), 1.0);
        set(&mut engine, mp::lfo(n, lfo::VOICES), voices);
        set(&mut engine, mp::lfo(n, lfo::RATE), 0.5);
    }
    engine.set_matrix(
        Matrix::new(vec![
            Slot::new(lfo_source(2), to(osc::index(0, osc::PAN)), 0.1),
            Slot::new(lfo_source(3), to(osc::index(0, osc::PAN)), 0.1),
        ])
        .expect("sound"),
    );
    // Two notes 3,200 samples apart (a hundred ticks), so their ticks fall together.
    play_rolling(&mut engine, &[on(0, 60), on(3_200, 64)], 9_600, 32, RATE);
    let voice = |note: u8| {
        engine
            .voices
            .iter()
            .find(|v| v.counts() && v.note == note)
            .expect("a voice")
            .bank()
    };
    let (first, second) = (voice(60), voice(64));
    // Poly: each counts from its own note, a fifteenth of a cycle apart.
    let poly = first.peek(lfo_source(2)) - second.peek(lfo_source(2));
    assert!((poly - 2.0 * 3_200.0 / RATE * 0.5).abs() < 1e-9, "{poly}");
    // Mono: both count from the last note.
    assert_eq!(
        first.peek(lfo_source(3)).to_bits(),
        second.peek(lfo_source(3)).to_bits()
    );
}

/// A sine's frequency from its upward zero crossings, each placed between its two samples.
fn frequency(signal: &[f64]) -> f64 {
    let crossings: Vec<f64> = signal
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(at, pair)| at as f64 + pair[0] / (pair[0] - pair[1]))
        .collect();
    let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
    (crossings.len() - 1) as f64 * RATE / (last - first)
}

#[test]
fn each_voice_varies_its_own_way_and_none_without_variation() {
    // ⛔ Serum's per-voice variation: each voice its own seeded pan and tuning (and cutoff and
    // envelope times), by the amounts set — and nothing at all at zero.
    let render = |detune: f64, pan: f64| {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::TABLE), 2.0);
        set(&mut engine, mp::index(mp::VOICE_DETUNE), detune);
        set(&mut engine, mp::index(mp::VOICE_PAN), pan);
        let (left, right) = play_rolling(&mut engine, &[on(0, 69)], 48_000, 512, RATE);
        let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
        let drawn = voice.bank().variation();
        let balance = rms(&left[4_800..]) / rms(&right[4_800..]);
        (frequency(&left[4_800..]), balance, drawn)
    };
    let (plain, balance, _) = render(0.0, 0.0);
    assert!((plain - 440.0).abs() < 0.01, "{plain}");
    assert!((balance - 1.0).abs() < 1e-9, "{balance}");
    let (varied, moved, drawn) = render(100.0, 100.0);
    assert!(drawn[0].abs() > 1e-3 && drawn[1].abs() > 1e-3, "{drawn:?}");
    // Its tuning moved by its draw of a hundred cents, its pan by its draw of the full width.
    let cents = 1_200.0 * (varied / 440.0).log2();
    assert!((cents - 100.0 * drawn[1]).abs() < 0.1, "{cents} {drawn:?}");
    let (gl, gr) = crate::unison::pan_gains(drawn[0]);
    assert!((moved - gl / gr).abs() < 1e-6, "{moved} {}", gl / gr);
}

#[test]
fn the_voice_follows_its_own_signal_and_knows_its_gate_and_release() {
    let mut engine = synth();
    set(&mut engine, osc::index(0, osc::TABLE), 2.0);
    set(&mut engine, mp::index(mp::ENV1_RELEASE), 500.0);
    let cutoff = to(filter_params::index(0, filter_params::CUTOFF));
    engine.set_matrix(
        Matrix::new(vec![
            Slot::new(SourceId::FOLLOW_OSC1, cutoff, 0.1),
            Slot::new(SourceId(65), cutoff, 0.1),
            Slot::new(SourceId::GATE, cutoff, 0.1),
            Slot::new(SourceId::RELEASE_VELOCITY, cutoff, 0.1),
        ])
        .expect("sound"),
    );
    play_rolling(&mut engine, &[on(0, 69)], 9_600, 256, RATE);
    let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
    // A full-scale sine reads one (between its peaks it falls a little, over 50 ms); oscillator
    // 2 is off and reads nothing.
    let followed = voice.bank().peek(SourceId::FOLLOW_OSC1);
    assert!((followed - 1.0).abs() < 0.06, "{followed}");
    assert_eq!(voice.bank().peek(SourceId(65)), 0.0);
    assert_eq!(voice.bank().peek(SourceId::GATE), 1.0);
    assert_eq!(voice.bank().peek(SourceId::RELEASE_VELOCITY), 0.0);
    // Let go fast (its release half as long): the gate shuts and the velocity reads high.
    play_rolling(&mut engine, &[off_scaled(0, 69, 0.5)], 512, 256, RATE);
    let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
    assert_eq!(voice.bank().peek(SourceId::GATE), 0.0);
    let fast = voice.bank().peek(SourceId::RELEASE_VELOCITY);
    assert!((fast - 1.0).abs() < 0.01, "{fast}");
}

#[test]
fn a_one_shot_amp_rings_through_a_short_key_and_ends_on_its_own() {
    let mut engine = synth();
    set(&mut engine, mp::index(mp::ENV1_DECAY), 100.0);
    set(&mut engine, mp::index(mp::ENV1_SUSTAIN), 50.0);
    set(&mut engine, mp::index(mp::ENV1_RELEASE), 100.0);
    set(&mut engine, mp::envelope(0, env::MODE), 1.0);
    let (left, _) = play_rolling(&mut engine, &[on(0, 60), off(48, 60)], 9_600, 256, RATE);
    // Let go after a millisecond, it still sounds through its decay…
    assert!(rms(&left[2_400..4_800]) > 0.05);
    // …and, held for ever, it still ends: attack, decay, release, done (the classic decay and
    // release at their default curves: about 190 ms and 125 ms).
    let mut held = synth();
    set(&mut held, mp::index(mp::ENV1_DECAY), 100.0);
    set(&mut held, mp::index(mp::ENV1_SUSTAIN), 50.0);
    set(&mut held, mp::index(mp::ENV1_RELEASE), 100.0);
    set(&mut held, mp::envelope(0, env::MODE), 1.0);
    play_rolling(&mut held, &[on(0, 60)], 24_000, 256, RATE);
    assert_eq!(held.active_voices(), 0);
}

#[test]
fn an_undrawn_multi_segment_envelope_is_an_envelope_and_lets_go_on_the_key() {
    let mut engine = synth();
    set(&mut engine, osc::index(0, osc::TABLE), 2.0);
    set(&mut engine, mp::index(mp::ENV1_RELEASE), 1_000.0);
    engine.set_matrix(
        Matrix::new(vec![Slot::new(
            SourceId::MSEG1,
            to(osc::index(0, osc::PAN)),
            0.1,
        )])
        .expect("sound"),
    );
    let read = |engine: &Engine| {
        engine
            .voices
            .iter()
            .find(|v| v.counts())
            .expect("a voice")
            .bank()
            .peek(SourceId::MSEG1)
    };
    // Up in 20 ms (its last tick at 20 ms exactly), down to half in 300 ms, held there.
    play_rolling(&mut engine, &[on(0, 60)], 992, 32, RATE);
    assert!((read(&engine) - 1.0).abs() < 1e-6, "{}", read(&engine));
    play_rolling(&mut engine, &[], 48_000, 512, RATE);
    assert!((read(&engine) - 0.5).abs() < 1e-9, "{}", read(&engine));
    // Let go: down to nothing in 300 ms on its curve (fast, then easing): 150 ms in, about
    // 92 % of the way down.
    play_rolling(&mut engine, &[off(0, 60)], 7_200, 32, RATE);
    assert!(
        read(&engine) < 0.06 && read(&engine) > 0.03,
        "{}",
        read(&engine)
    );
    play_rolling(&mut engine, &[], 9_600, 32, RATE);
    assert!(read(&engine).abs() < 1e-9, "{}", read(&engine));
}
