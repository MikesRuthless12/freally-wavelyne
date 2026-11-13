//! ⛔ **How the synth is played** (TASK-670, TASK-672), heard through the whole engine: a Scala
//! scale within a tenth of a cent, the concert pitch, a scale applied after modulation, an
//! oscillator stepped by the scale, an unmapped key; two layers split and stacked; a note's own
//! bend, pressure and timbre on its own voice only, and its bend smoothed; the arpeggiator
//! playing the engine.

use std::sync::{Arc, OnceLock};

use crate::event::{NoteEvent, TimedEvent, Transport};
use crate::modulation::{Matrix, Slot, SourceId};
use crate::params::{osc, sequencing as seq, tuning as t};
use crate::table::{factory, Wavetable};
use crate::testing::{amplitude_at, TestFourier};
use crate::tuning::scala::{KeyboardMap, Scale};
use crate::tuning::Tuning;
use crate::Engine;

const RATE: f64 = 48_000.0;

/// The factory tables and the sub's, built once.
fn tables() -> &'static (Vec<Arc<Wavetable>>, Arc<Wavetable>) {
    static TABLES: OnceLock<(Vec<Arc<Wavetable>>, Arc<Wavetable>)> = OnceLock::new();
    TABLES.get_or_init(|| {
        let factory = (0..factory::NAMES.len())
            .map(|index| Arc::new(factory::make(index, &mut TestFourier).expect("a table")))
            .collect();
        (factory, Arc::new(factory::sub_shapes(&mut TestFourier)))
    })
}

/// A synth whose first oscillator plays a sine.
fn synth() -> Engine {
    let mut engine = Engine::new();
    let (factory, sub) = tables();
    engine.set_factory_tables(factory.clone(), Arc::clone(sub));
    engine.prepare(RATE, 512);
    engine.set_param(osc::index(0, osc::TABLE), 2.0); // Basic Shapes: frame 0 is a sine
    engine
}

fn on(frame: u32, note: u8, velocity: f32) -> TimedEvent {
    TimedEvent::at(
        frame,
        NoteEvent::On {
            note,
            velocity,
            pan: 0.0,
            fine: 0.0,
        },
    )
}

/// Render `frames` with `script` (absolute frames) in blocks of 256; the left channel.
fn play(engine: &mut Engine, script: &[TimedEvent], frames: usize) -> Vec<f64> {
    let transport = Transport {
        sample_rate: RATE,
        rolling: true,
        seed: 7,
        ..Transport::default()
    };
    let mut out = Vec::with_capacity(frames);
    let mut at = 0;
    while at < frames {
        let take = 256.min(frames - at);
        let events: Vec<TimedEvent> = script
            .iter()
            .filter(|event| (event.frame as usize) >= at && (event.frame as usize) < at + take)
            .map(|event| {
                TimedEvent::at(
                    u32::try_from(event.frame as usize - at).expect("small"),
                    event.event,
                )
            })
            .collect();
        let mut left = vec![0.0; take];
        let mut right = vec![0.0; take];
        engine.render(&events, &transport, &mut left, &mut right);
        out.extend_from_slice(&left);
        at += take;
    }
    out
}

/// ⛔ A periodic signal's frequency, from its upward zero crossings (interpolated).
fn frequency(signal: &[f64]) -> f64 {
    let mut crossings = Vec::new();
    for at in 1..signal.len() {
        let (a, b) = (signal[at - 1], signal[at]);
        if a < 0.0 && b >= 0.0 {
            crossings.push((at - 1) as f64 + a / (a - b));
        }
    }
    let count = crossings.len();
    assert!(count > 10, "no tone to measure");
    (count - 1) as f64 / (crossings[count - 1] - crossings[0]) * RATE
}

/// Cents from `b` to `a`.
fn cents(a: f64, b: f64) -> f64 {
    1_200.0 * (a / b).log2()
}

/// The note `note` held, its frequency measured after it settles.
fn sounded(engine: &mut Engine, note: u8) -> f64 {
    let out = play(engine, &[on(0, note, 1.0)], 36_000);
    frequency(&out[6_000..])
}

/// The just major scale on the white keys, A4 = 440 Hz.
fn just_tuning() -> Tuning {
    let scale = Scale::parse("just\n7\n9/8\n5/4\n4/3\n3/2\n5/3\n15/8\n2/1\n").expect("a scale");
    let map =
        KeyboardMap::parse("12\n0\n127\n60\n69\n440.0\n7\n0\nx\n1\nx\n2\n3\nx\n4\nx\n5\nx\n6\n")
            .expect("a map");
    Tuning::from_scale(&scale, &map).expect("a tuning")
}

#[test]
fn a_scala_scale_on_its_map_sounds_within_a_tenth_of_a_cent() {
    // ⛔ TASK-672's Verify, heard: every white key its just ratio from C (A held at 440).
    let c = 440.0 * 3.0 / 5.0;
    for (key, ratio) in [
        (48, 0.5),
        (60, 1.0),
        (62, 9.0 / 8.0),
        (64, 5.0 / 4.0),
        (65, 4.0 / 3.0),
        (67, 1.5),
        (69, 5.0 / 3.0),
        (71, 15.0 / 8.0),
        (79, 3.0),
    ] {
        let mut engine = synth();
        engine.set_tuning(just_tuning());
        let error = cents(sounded(&mut engine, key), c * ratio);
        assert!(error.abs() < 0.1, "key {key}: {error} cents out");
    }
}

#[test]
fn an_unmapped_key_sounds_nothing() {
    let mut engine = synth();
    engine.set_tuning(just_tuning());
    let out = play(&mut engine, &[on(0, 61, 1.0)], 4_800);
    assert!(out.iter().all(|x| *x == 0.0));
    assert_eq!(engine.active_voices(), 0);
}

#[test]
fn the_concert_pitch_moves_everything_and_equal_ignores_the_file() {
    let mut engine = synth();
    engine.set_param(t::index(t::CONCERT), 432.0);
    assert!(cents(sounded(&mut engine, 69), 432.0).abs() < 0.1);
    // A just scale at 432: its A at 432.
    let mut engine = synth();
    engine.set_tuning(just_tuning());
    engine.set_param(t::index(t::CONCERT), 432.0);
    assert!(cents(sounded(&mut engine, 69), 432.0).abs() < 0.1);
    assert!(
        cents(
            sounded(&mut synth_with(just_tuning(), 432.0), 64),
            432.0 * 0.75
        )
        .abs()
            < 0.1
    );
    // Equal: the file set aside.
    let mut engine = synth();
    engine.set_tuning(just_tuning());
    engine.set_param(t::index(t::TUNING), 0.0);
    let expected = 440.0 * (-5.0_f64 / 12.0).exp2();
    assert!(cents(sounded(&mut engine, 64), expected).abs() < 0.1);
}

/// A synth in `tuning` at `concert`.
fn synth_with(tuning: Tuning, concert: f64) -> Engine {
    let mut engine = synth();
    engine.set_tuning(tuning);
    engine.set_param(t::index(t::CONCERT), concert);
    engine
}

/// Five equal steps to the octave, middle C at its usual frequency.
fn five() -> Tuning {
    Tuning::from_scale(&Scale::equal(5, 1_200.0), &KeyboardMap::default()).expect("a tuning")
}

#[test]
fn after_modulation_a_bend_is_a_step_of_the_scale() {
    let middle_c = crate::tuning::scala::MIDDLE_C_HZ;
    for (mode, expected) in [(1.0, 100.0), (2.0, 240.0)] {
        let mut engine = synth();
        engine.set_tuning(five());
        engine.set_param(t::index(t::TUNING), mode);
        let bend = TimedEvent::at(
            0,
            NoteEvent::WheelBend {
                semitones: 1.0,
                position: 0.5,
            },
        );
        let out = play(&mut engine, &[bend, on(0, 60, 1.0)], 36_000);
        let got = cents(frequency(&out[6_000..]), middle_c);
        assert!((got - expected).abs() < 0.1, "mode {mode}: {got}");
    }
}

#[test]
fn an_oscillator_stepped_by_the_scale_climbs_its_steps() {
    let mut engine = synth_with(five(), 440.0);
    engine.set_param(osc::index(0, osc::PITCH_MODE), 2.0);
    engine.set_param(osc::index(0, osc::SEMI), 2.0);
    let got = cents(sounded(&mut engine, 60), crate::tuning::scala::MIDDLE_C_HZ);
    assert!((got - 480.0).abs() < 0.1, "{got}");
    // In equal temperament a step is a semitone.
    let mut engine = synth();
    engine.set_param(osc::index(0, osc::PITCH_MODE), 2.0);
    engine.set_param(osc::index(0, osc::SEMI), 2.0);
    let got = cents(sounded(&mut engine, 60), crate::tuning::scala::MIDDLE_C_HZ);
    assert!((got - 200.0).abs() < 0.1, "{got}");
}

/// Hz of `note` in equal temperament.
fn hz(note: f64) -> f64 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// A synth with oscillator 2 on (a sine) in layer 2, an octave up.
fn layered(mode: f64) -> Engine {
    let mut engine = synth();
    engine.set_param(osc::index(1, osc::ON), 1.0);
    engine.set_param(osc::index(1, osc::TABLE), 2.0);
    engine.set_param(t::index(t::LAYER_MODE), mode);
    engine.set_param(t::index(t::SOURCE_LAYER + 1), 1.0);
    engine.set_param(t::index(t::layer(1, t::LAYER_TRANSPOSE)), 12.0);
    engine
}

#[test]
fn a_split_plays_each_layers_sources_on_its_side() {
    // Below the split: oscillator 1 alone, at its note. From it up: oscillator 2 alone, an
    // octave up.
    let mut engine = layered(2.0);
    let low = play(&mut engine, &[on(0, 55, 1.0)], 24_000);
    assert!(amplitude_at(&low[4_800..], hz(55.0), RATE) > 0.3);
    assert!(amplitude_at(&low[4_800..], hz(67.0), RATE) < 0.01);
    let mut engine = layered(2.0);
    let high = play(&mut engine, &[on(0, 64, 1.0)], 24_000);
    assert!(amplitude_at(&high[4_800..], hz(76.0), RATE) > 0.3);
    assert!(amplitude_at(&high[4_800..], hz(64.0), RATE) < 0.01);
    // Off: both on every note, unmoved.
    let mut engine = layered(0.0);
    let both = play(&mut engine, &[on(0, 64, 1.0)], 24_000);
    assert!(amplitude_at(&both[4_800..], hz(64.0), RATE) > 0.3);
    assert!(amplitude_at(&both[4_800..], hz(76.0), RATE) < 0.01);
}

#[test]
fn stacked_layers_answer_velocity_and_a_layer_has_its_level() {
    // Layer 2 only for a hard key.
    let mut soft = layered(1.0);
    soft.set_param(t::index(t::layer(1, t::LAYER_VELOCITY_LOW)), 100.0);
    let mut hard = layered(1.0);
    hard.set_param(t::index(t::layer(1, t::LAYER_VELOCITY_LOW)), 100.0);
    let quiet = play(&mut soft, &[on(0, 60, 0.5)], 24_000);
    let loud = play(&mut hard, &[on(0, 60, 1.0)], 24_000);
    assert!(amplitude_at(&quiet[4_800..], hz(72.0), RATE) < 0.01);
    assert!(amplitude_at(&loud[4_800..], hz(72.0), RATE) > 0.3);
    // Layer 1 at half its level.
    let full = amplitude_at(&loud[4_800..], hz(60.0), RATE);
    let mut half = layered(1.0);
    half.set_param(t::index(t::layer(0, t::LAYER_LEVEL)), 50.0);
    let halved = play(&mut half, &[on(0, 60, 1.0)], 24_000);
    let ratio = amplitude_at(&halved[4_800..], hz(60.0), RATE) / full;
    assert!((ratio - 0.5).abs() < 0.02, "{ratio}");
    // A note no layer takes starts no voice.
    let mut none = layered(1.0);
    none.set_param(t::index(t::layer(0, t::LAYER_KEY_HIGH)), 50.0);
    none.set_param(t::index(t::layer(1, t::LAYER_KEY_HIGH)), 50.0);
    play(&mut none, &[on(0, 60, 1.0)], 512);
    assert_eq!(none.active_voices(), 0);
}

#[test]
fn a_notes_own_bend_lands_on_its_own_voice_only() {
    // ⛔ TASK-672: MPE's per-note bend on one of two held notes moves that one alone.
    let mut engine = synth();
    let bend = TimedEvent::at(
        0,
        NoteEvent::Bend {
            note: 60,
            semitones: 2.0,
        },
    );
    let out = play(&mut engine, &[on(0, 60, 1.0), on(0, 67, 1.0), bend], 24_000);
    let tail = &out[4_800..];
    assert!(amplitude_at(tail, hz(62.0), RATE) > 0.3, "the bent note");
    assert!(
        amplitude_at(tail, hz(67.0), RATE) > 0.3,
        "the other, unmoved"
    );
    assert!(amplitude_at(tail, hz(60.0), RATE) < 0.02);
}

#[test]
fn a_notes_pressure_and_timbre_reach_a_destination_on_its_own_voice_only() {
    for (source, event) in [
        (
            SourceId::MPE_TIMBRE,
            NoteEvent::Timbre {
                note: 60,
                amount: -1.0,
            },
        ),
        (
            SourceId::MPE_PRESSURE,
            NoteEvent::Pressure {
                note: 60,
                amount: 1.0,
            },
        ),
    ] {
        let mut engine = synth();
        let level = u16::try_from(osc::index(0, osc::LEVEL)).expect("small");
        let amount = if source == SourceId::MPE_PRESSURE {
            -0.5
        } else {
            0.5
        };
        engine.set_matrix(
            Matrix::new(vec![Slot {
                source,
                destination: level,
                amount,
                curve: 0.0,
                aux: SourceId::NONE,
                bipolar: false,
            }])
            .expect("a matrix"),
        );
        let out = play(
            &mut engine,
            &[on(0, 60, 1.0), on(0, 67, 1.0), TimedEvent::at(0, event)],
            24_000,
        );
        let tail = &out[4_800..];
        let (moved, still) = (
            amplitude_at(tail, hz(60.0), RATE),
            amplitude_at(tail, hz(67.0), RATE),
        );
        assert!(moved < 0.8 * still, "{source:?}: {moved} against {still}");
    }
}

#[test]
fn a_notes_bend_arrives_over_the_smoothing() {
    let mut engine = synth();
    engine.set_param(t::index(t::BEND_SMOOTHING), 100.0);
    let bend = TimedEvent::at(
        24_000,
        NoteEvent::Bend {
            note: 69,
            semitones: 12.0,
        },
    );
    let out = play(&mut engine, &[on(0, 69, 1.0), bend], 72_000);
    let early = frequency(&out[24_000..25_200]);
    let late = frequency(&out[60_000..]);
    assert!(early < 600.0, "{early}: not arrived at once");
    assert!(cents(late, 880.0).abs() < 1.0, "{late}");
    // Without it, at once.
    let mut engine = synth();
    let out = play(&mut engine, &[on(0, 69, 1.0), bend], 48_000);
    assert!(cents(frequency(&out[24_100..25_300]), 880.0).abs() < 5.0);
}

#[test]
fn the_arp_plays_the_engine_a_note_a_beat() {
    let mut engine = synth();
    engine.set_param(seq::index(seq::ARP), 1.0);
    engine.set_param(seq::index(seq::ARP_RATE), 4.0); // quarters
    engine.set_param(seq::index(seq::ARP_GATE), 90.0);
    let out = play(
        &mut engine,
        &[on(0, 60, 1.0), on(0, 64, 1.0), on(0, 67, 1.0)],
        72_000,
    );
    for (beat, note) in [(0, 60.0), (1, 64.0), (2, 67.0)] {
        let window = &out[beat * 24_000 + 4_000..beat * 24_000 + 20_000];
        let sounding = amplitude_at(window, hz(note), RATE);
        assert!(sounding > 0.3, "beat {beat}: {sounding}");
        for other in [60.0, 64.0, 67.0] {
            if other != note {
                assert!(amplitude_at(window, hz(other), RATE) < 0.05, "beat {beat}");
            }
        }
    }
}
