//! The engine's behaviour: notes, voices, stealing, mono and legato, glide, routing, buses,
//! modulation, and a sound that does not depend on how the host splits the stream.

use std::sync::{Arc, OnceLock};

use super::*;
use crate::event::{NoteEvent, TimedEvent, Transport};
use crate::mixer::EffectChain;
use crate::modulation::{Slot, SourceId};
use crate::params::{filter as filter_params, modulation as mod_params, osc};
use crate::table::{factory, Wavetable};
use crate::testing::{amplitude_at, rms, TestFourier};

const RATE: f64 = 48_000.0;

/// The factory tables and the sub's, built once for every test.
pub(super) fn tables() -> &'static (Vec<Arc<Wavetable>>, Arc<Wavetable>) {
    static TABLES: OnceLock<(Vec<Arc<Wavetable>>, Arc<Wavetable>)> = OnceLock::new();
    TABLES.get_or_init(|| {
        let factory = (0..factory::NAMES.len())
            .map(|index| Arc::new(factory::make(index, &mut TestFourier).expect("a table")))
            .collect();
        (factory, Arc::new(factory::sub_shapes(&mut TestFourier)))
    })
}

pub(super) fn synth() -> Engine {
    let mut engine = Engine::new();
    let (factory, sub) = tables();
    engine.set_factory_tables(factory.clone(), Arc::clone(sub));
    engine.prepare(RATE, 512);
    engine
}

pub(super) fn on(frame: u32, note: u8) -> TimedEvent {
    TimedEvent::at(
        frame,
        NoteEvent::On {
            note,
            velocity: 1.0,
            pan: 0.0,
            fine: 0.0,
        },
    )
}

pub(super) fn off(frame: u32, note: u8) -> TimedEvent {
    TimedEvent::at(
        frame,
        NoteEvent::Off {
            note,
            release_scale: 1.0,
        },
    )
}

/// Render `frames` with `script` (absolute frames) in blocks of `block`; the left channel.
fn play(
    engine: &mut Engine,
    script: &[TimedEvent],
    frames: usize,
    block: usize,
) -> (Vec<f64>, Vec<f64>) {
    let transport = Transport {
        sample_rate: RATE,
        rolling: true,
        seed: 7,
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
        let mut left = vec![0.0; take];
        let mut right = vec![0.0; take];
        engine.render(&events, &transport, &mut left, &mut right);
        left_out.extend_from_slice(&left);
        right_out.extend_from_slice(&right);
        at += take;
    }
    (left_out, right_out)
}

pub(super) fn set(engine: &mut Engine, index: usize, value: f64) {
    engine.set_param(index, value);
}

#[test]
fn nothing_plays_with_no_notes_and_a_note_plays_its_pitch() {
    let mut quiet = synth();
    let (left, right) = play(&mut quiet, &[], 4_800, 128);
    assert!(left.iter().chain(&right).all(|x| *x == 0.0));

    let mut engine = synth();
    set(&mut engine, osc::index(0, osc::TABLE), 2.0); // Basic Shapes: frame 0 is a sine
    let (left, _) = play(&mut engine, &[on(0, 69)], 24_000, 128);
    let tail = &left[4_800..];
    assert!(
        amplitude_at(tail, 440.0, RATE) > 0.5,
        "{}",
        amplitude_at(tail, 440.0, RATE)
    );
    assert!(amplitude_at(tail, 880.0, RATE) < 0.01);
}

#[test]
fn a_released_voice_ends_and_the_engine_falls_silent() {
    let mut engine = synth();
    set(
        &mut engine,
        mod_params::index(mod_params::ENV1_RELEASE),
        50.0,
    );
    let (left, _) = play(&mut engine, &[on(0, 60), off(4_800, 60)], 24_000, 256);
    assert!(rms(&left[..4_800]) > 0.05);
    assert!(left[20_000..].iter().all(|x| *x == 0.0));
    assert_eq!(engine.active_voices(), 0);
}

#[test]
fn modulation_is_the_same_at_every_block_size() {
    // ⛔ TASK-669's Verify, as far as the core goes: a voice with an LFO on its table position
    // and its envelope on a filter's cutoff, unison, a warp, a glide and the filter on, rendered
    // one frame a block and at four other sizes, agrees to a part in a billion.
    let build = || {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::TABLE), 5.0); // Vowel Sweep
        set(&mut engine, osc::index(0, osc::UNISON), 5.0);
        set(&mut engine, osc::index(0, osc::WARP1), 3.0); // Bend In
        set(&mut engine, osc::index(0, osc::WARP1_AMOUNT), 40.0);
        set(&mut engine, filter_params::index(0, filter_params::ON), 1.0);
        set(&mut engine, core::GLIDE, 80.0);
        set(&mut engine, mod_params::index(mod_params::LFO1_RATE), 7.0);
        let position = u16::try_from(osc::index(0, osc::POSITION)).expect("small");
        let cutoff = u16::try_from(filter_params::index(0, filter_params::CUTOFF)).expect("small");
        let slot = |source, destination, amount| Slot {
            source,
            destination,
            amount,
            curve: 0.0,
            aux: SourceId::NONE,
            bipolar: false,
        };
        engine.set_matrix(
            Matrix::new(vec![
                slot(SourceId::LFO1, position, 0.4),
                slot(SourceId::ENV1, cutoff, 0.3),
            ])
            .expect("sound"),
        );
        engine
    };
    let script = [
        on(10, 60),
        on(700, 64),
        off(5_000, 60),
        on(9_001, 67),
        off(12_345, 64),
    ];
    let reference = play(&mut build(), &script, 16_000, 1);
    let peak = reference.0.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    assert!(peak > 0.05);
    for block in [7, 64, 333, 512] {
        let (left, right) = play(&mut build(), &script, 16_000, block);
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
fn the_quietest_released_voice_is_stolen_first_then_the_oldest_held() {
    let mut engine = synth();
    set(&mut engine, core::VOICES, 3.0);
    set(
        &mut engine,
        mod_params::index(mod_params::ENV1_RELEASE),
        2_000.0,
    );
    // Three notes; the first two let go at different times, so the first is quieter.
    let script = [
        on(0, 60),
        on(0, 64),
        on(0, 67),
        off(1_000, 60),
        off(20_000, 64),
        on(24_000, 72),
    ];
    play(&mut engine, &script, 24_001, 128);
    let sounding: Vec<u8> = engine
        .voices
        .iter()
        .filter(|voice| voice.counts())
        .map(|voice| voice.note)
        .collect();
    let mut sorted = sounding.clone();
    sorted.sort_unstable();
    // 60 (released first, quietest) went; 64 (released, louder) and 67 (held) stayed.
    assert_eq!(sorted, [64, 67, 72]);

    // With nothing released, the oldest held voice goes.
    let mut held = synth();
    set(&mut held, core::VOICES, 2.0);
    play(&mut held, &[on(0, 50), on(100, 52), on(200, 55)], 300, 64);
    let mut notes: Vec<u8> = held
        .voices
        .iter()
        .filter(|v| v.counts())
        .map(|v| v.note)
        .collect();
    notes.sort_unstable();
    assert_eq!(notes, [52, 55]);
}

#[test]
fn a_stolen_voice_fades_rather_than_clicks() {
    let mut engine = synth();
    set(&mut engine, core::VOICES, 1.0);
    set(&mut engine, osc::index(0, osc::TABLE), 2.0); // a sine
    let (left, _) = play(&mut engine, &[on(0, 45), on(4_800, 57)], 9_600, 64);
    // ⚠ Neither note's onset nor the steal jumps: the largest step is a sine's at that level.
    let biggest = left
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f64::max);
    assert!(biggest < 0.05, "{biggest}");
}

#[test]
fn the_voice_limit_holds_at_thirty_two() {
    let mut engine = synth();
    set(&mut engine, core::VOICES, 32.0);
    let script: Vec<TimedEvent> = (0..40)
        .map(|n| on(n * 10, 30 + u8::try_from(n).expect("small")))
        .collect();
    play(&mut engine, &script, 600, 128);
    assert_eq!(engine.active_voices(), 32);
}

#[test]
fn mono_returns_to_the_last_key_held_and_legato_does_not_retrigger() {
    let mut mono = synth();
    set(&mut mono, core::VOICE_MODE, 1.0);
    play(
        &mut mono,
        &[on(0, 60), on(1_000, 64), off(2_000, 64)],
        2_100,
        64,
    );
    let sounding: Vec<_> = mono.voices.iter().filter(|v| v.counts()).collect();
    assert_eq!(sounding.len(), 1);
    assert_eq!(sounding[0].note, 60);

    // Legato: a note over a held one keeps the envelope where it was (a slow attack shows it).
    let mut legato = synth();
    set(&mut legato, core::VOICE_MODE, 2.0);
    set(
        &mut legato,
        mod_params::index(mod_params::ENV1_ATTACK),
        1_000.0,
    );
    play(&mut legato, &[on(0, 60)], 24_000, 64);
    let before = legato
        .voices
        .iter()
        .find(|v| v.counts())
        .map(|v| v.envelope.level())
        .expect("a voice");
    play(&mut legato, &[on(0, 62)], 64, 64);
    let after = legato
        .voices
        .iter()
        .find(|v| v.counts())
        .map(|v| v.envelope.level())
        .expect("a voice");
    assert!(after >= before, "legato retriggered: {before} → {after}");
    // Mono does retrigger: the attack starts again from where it is, and rises.
    let mut retrig = synth();
    set(&mut retrig, core::VOICE_MODE, 1.0);
    set(
        &mut retrig,
        mod_params::index(mod_params::ENV1_ATTACK),
        1_000.0,
    );
    set(&mut retrig, mod_params::index(mod_params::ENV1_DECAY), 1.0);
    set(
        &mut retrig,
        mod_params::index(mod_params::ENV1_SUSTAIN),
        20.0,
    );
    play(&mut retrig, &[on(0, 60)], 96_000, 64);
    play(&mut retrig, &[on(0, 62)], 4_800, 64);
    let voice = retrig.voices.iter().find(|v| v.counts()).expect("a voice");
    assert!(
        voice.envelope.level() > 0.2 + 0.05,
        "{}",
        voice.envelope.level()
    );
}

#[test]
fn a_glide_takes_its_time_on_its_curve_and_legato_glide_needs_a_held_key() {
    // ⛔ TASK-661: portamento timing. 100 ms from C4 to C5, linear: half way at 50 ms.
    let mut engine = synth();
    set(&mut engine, core::GLIDE, 100.0);
    set(&mut engine, core::VOICE_MODE, 1.0);
    play(&mut engine, &[on(0, 60)], 4_800, 64);
    play(&mut engine, &[on(0, 72)], 2_400, 64);
    let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
    // The pitch is read once a tick: within a tick of the half-way point.
    let tick = 12.0 * crate::TICK as f64 / 4_800.0;
    assert!((voice.pitch - 66.0).abs() <= tick, "{}", voice.pitch);
    play(&mut engine, &[], 2_432, 64);
    let voice = engine.voices.iter().find(|v| v.counts()).expect("a voice");
    assert!((voice.pitch - 72.0).abs() < 1e-9, "{}", voice.pitch);

    // Scaled: 100 ms an octave, so two octaves take 200 ms.
    let mut scaled = synth();
    set(&mut scaled, core::GLIDE, 100.0);
    set(&mut scaled, core::GLIDE_SCALED, 1.0);
    set(&mut scaled, core::VOICE_MODE, 1.0);
    play(&mut scaled, &[on(0, 48)], 64, 64);
    play(&mut scaled, &[on(0, 72)], 4_800, 64);
    let voice = scaled.voices.iter().find(|v| v.counts()).expect("a voice");
    assert!((voice.pitch - 60.0).abs() <= 2.0 * tick, "{}", voice.pitch);

    // Legato Glide: a note struck after the last was let go jumps.
    let mut legato = synth();
    set(&mut legato, core::GLIDE, 100.0);
    set(&mut legato, core::GLIDE_LEGATO, 1.0);
    play(
        &mut legato,
        &[on(0, 60), off(100, 60), on(200, 72)],
        264,
        64,
    );
    let voice = legato
        .voices
        .iter()
        .filter(|v| v.counts())
        .max_by_key(|v| v.order)
        .expect("a voice");
    assert!((voice.pitch - 72.0).abs() < 1e-9, "{}", voice.pitch);
}

#[test]
fn routing_reaches_the_filters_the_main_path_and_the_direct_path() {
    // A saw at A2 through a low pass at 300 Hz: its tenth harmonic nearly gone.
    let tenth = |route: f64, filter_on: bool| {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::ROUTE), route);
        set(
            &mut engine,
            filter_params::index(0, filter_params::ON),
            if filter_on { 1.0 } else { 0.0 },
        );
        set(
            &mut engine,
            filter_params::index(0, filter_params::CUTOFF),
            300.0,
        );
        set(
            &mut engine,
            filter_params::index(0, filter_params::RESONANCE),
            0.0,
        );
        let (left, _) = play(&mut engine, &[on(0, 45)], 24_000, 256);
        amplitude_at(&left[4_800..], 1_100.0, RATE)
    };
    let open = tenth(0.0, false);
    let filtered = tenth(0.0, true);
    let direct = tenth(4.0, true);
    let main = tenth(3.0, true);
    // 12 dB an octave, 1.9 octaves above the cutoff: about −22 dB.
    assert!(filtered < open * 0.1, "{filtered} {open}");
    assert!((direct - open).abs() < open * 0.01);
    assert!((main - open).abs() < open * 0.01);
    // Routed to filter 2 while filter 1 filters: untouched (filter 2 is off).
    assert!((tenth(1.0, true) - open).abs() < open * 0.01);
}

#[test]
fn series_runs_filter_one_into_filter_two() {
    let level = |series: bool| {
        let mut engine = synth();
        set(
            &mut engine,
            mixer::index(mixer::FILTER_ROUTING),
            if series { 0.0 } else { 1.0 },
        );
        for unit in 0..2 {
            set(
                &mut engine,
                filter_params::index(unit, filter_params::ON),
                1.0,
            );
            set(
                &mut engine,
                filter_params::index(unit, filter_params::CUTOFF),
                300.0,
            );
            set(
                &mut engine,
                filter_params::index(unit, filter_params::RESONANCE),
                0.0,
            );
        }
        let (left, _) = play(&mut engine, &[on(0, 45)], 24_000, 256);
        amplitude_at(&left[4_800..], 1_100.0, RATE)
    };
    // In series the source meets two low passes (24 dB); in parallel, only filter 1 (filter 2
    // gets nothing).
    assert!(
        level(true) < level(false) * 0.2,
        "{} {}",
        level(true),
        level(false)
    );
}

/// A chain that doubles its bus and counts its calls.
#[derive(Default)]
struct Doubler {
    calls: usize,
}

impl EffectChain for Doubler {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {}

    fn reset(&mut self) {}

    fn process(&mut self, left: &mut [f64], right: &mut [f64], _transport: &Transport) {
        self.calls += 1;
        for x in left.iter_mut().chain(right.iter_mut()) {
            *x *= 2.0;
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[test]
fn the_buses_send_through_their_chains_and_return_to_the_master() {
    let render = |send: f64, chain: bool| {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::BUS1), send);
        if chain {
            engine.set_chain(Bus::Bus1, Box::new(Doubler::default()));
        }
        let (left, _) = play(&mut engine, &[on(0, 57)], 9_600, 128);
        rms(&left[4_800..])
    };
    let dry = render(0.0, false);
    let sent = render(100.0, false);
    let doubled = render(100.0, true);
    // The send adds the source again; through the doubling chain, twice again.
    assert!((sent / dry - 2.0).abs() < 0.01, "{}", sent / dry);
    assert!((doubled / dry - 3.0).abs() < 0.01, "{}", doubled / dry);
    let mut engine = synth();
    engine.set_chain(Bus::Master, Box::new(Doubler::default()));
    play(&mut engine, &[], 1_024, 256);
    let calls = engine
        .chain_mut(Bus::Master)
        .as_any_mut()
        .downcast_mut::<Doubler>()
        .map_or(0, |chain| chain.calls);
    assert_eq!(calls, 4);
}

#[test]
fn the_sub_and_the_noise_sound_where_they_are_sent() {
    let mut engine = synth();
    set(&mut engine, osc::index(0, osc::ON), 0.0);
    set(&mut engine, osc::sub(osc::SUB_ON), 1.0);
    set(&mut engine, osc::sub(osc::SUB_OCTAVE), 0.0);
    let (left, _) = play(&mut engine, &[on(0, 57)], 24_000, 128);
    assert!(amplitude_at(&left[4_800..], 220.0, RATE) > 0.3);

    let mut noisy = synth();
    set(&mut noisy, osc::index(0, osc::ON), 0.0);
    set(&mut noisy, osc::noise(osc::NOISE_ON), 1.0);
    let (left, right) = play(&mut noisy, &[on(0, 57)], 9_600, 128);
    assert!(rms(&left[1_000..]) > 0.05);
    assert!(left.iter().zip(&right).any(|(a, b)| (a - b).abs() > 1e-3));
}

#[test]
fn velocity_and_mpe_pressure_reach_the_level() {
    let louder = |velocity: f32| {
        let mut engine = synth();
        let (left, _) = play(
            &mut engine,
            &[TimedEvent::at(
                0,
                NoteEvent::On {
                    note: 60,
                    velocity,
                    pan: 0.0,
                    fine: 0.0,
                },
            )],
            9_600,
            128,
        );
        rms(&left[4_800..])
    };
    assert!((louder(0.5) / louder(1.0) - 0.5).abs() < 0.01);

    // MPE pressure routed to the oscillator's level.
    let level = u16::try_from(osc::index(0, osc::LEVEL)).expect("small");
    let pressed = |amount: f32| {
        let mut engine = synth();
        set(&mut engine, osc::index(0, osc::LEVEL), 25.0);
        engine.set_matrix(
            Matrix::new(vec![Slot {
                source: SourceId::MPE_PRESSURE,
                destination: level,
                amount: 0.5,
                curve: 0.0,
                aux: SourceId::NONE,
                bipolar: false,
            }])
            .expect("sound"),
        );
        let script = [
            on(0, 60),
            TimedEvent::at(1, NoteEvent::Pressure { note: 60, amount }),
        ];
        let (left, _) = play(&mut engine, &script, 9_600, 128);
        rms(&left[4_800..])
    };
    assert!(
        (pressed(1.0) / pressed(0.0) - 3.0).abs() < 0.02,
        "{}",
        pressed(1.0) / pressed(0.0)
    );
}

#[test]
fn a_state_carries_the_matrix_into_the_synth() {
    let cutoff = u16::try_from(filter_params::index(0, filter_params::CUTOFF)).expect("small");
    let state = crate::state::PatchState {
        matrix: Matrix::new(vec![Slot {
            source: SourceId::MACRO1,
            destination: cutoff,
            amount: 1.0,
            curve: 0.0,
            aux: SourceId::NONE,
            bipolar: false,
        }])
        .expect("sound"),
        ..crate::state::PatchState::default()
    };
    let read = crate::state::PatchState::decode(&state.encode()).expect("whole");
    let mut engine = synth();
    engine.set_matrix(read.matrix);
    assert_eq!(engine.matrix().destinations(), &[cutoff]);
}

#[test]
fn a_hostile_value_never_reaches_the_sound() {
    let mut engine = synth();
    for index in 0..params::COUNT {
        engine.set_param(index, f64::NAN);
        assert!(engine.param(index).is_finite());
    }
    let (left, right) = play(
        &mut engine,
        &[
            on(0, 200),
            TimedEvent::at(
                3,
                NoteEvent::WheelBend {
                    semitones: f32::NAN,
                    position: f32::INFINITY,
                },
            ),
            TimedEvent::at(
                4,
                NoteEvent::Bend {
                    note: 127,
                    semitones: 1e9,
                },
            ),
        ],
        2_000,
        100,
    );
    assert!(left.iter().chain(&right).all(|x| x.is_finite()));
}

/// ⛔ TASK-674: the face's glance is what the newest voice plays — its note, its oscillators'
/// positions (modulation included), its envelope and the LFOs the matrix reads — and nothing of
/// what does not run: an LFO nothing reads, an oscillator or a filter that is off, or any voice
/// once all have ended.
#[test]
fn the_glance_reads_the_newest_voice_and_nothing_that_does_not_run() {
    let mut engine = synth();
    let position = u16::try_from(osc::index(0, osc::POSITION)).expect("small");
    set(&mut engine, osc::index(0, osc::POSITION), 25.0);
    set(&mut engine, filter_params::index(1, filter_params::ON), 1.0);
    set(
        &mut engine,
        mod_params::index(mod_params::ENV1_RELEASE),
        20.0,
    );
    let idle = engine.glance();
    assert_eq!(idle, Glance::default());

    play(&mut engine, &[on(0, 60), on(64, 67)], 4_800, 128);
    let glance = engine.glance();
    assert_eq!(glance.voices, 2);
    assert_eq!(glance.note, Some(67), "the newest voice");
    let at = glance.positions[0].expect("oscillator 1 is on");
    assert!((at - 0.25).abs() < 1e-9, "{at}");
    assert_eq!(glance.positions[1], None, "oscillator 2 is off");
    assert!(glance.envelopes[0].is_some_and(|level| level > 0.5));
    assert_eq!(glance.envelopes[1], None, "envelope 2 runs for nothing");
    assert!(
        glance.lfos.iter().all(Option::is_none),
        "nothing reads an LFO"
    );
    assert_eq!(glance.cutoffs[0], None, "filter 1 is off");
    assert!(glance.cutoffs[1].is_some_and(|hz| hz > 20.0));

    // LFO 1 on oscillator 1's position: the LFO now runs and the position moves with it.
    engine.set_matrix(Matrix::new(vec![Slot::new(SourceId::LFO1, position, 0.5)]).expect("sound"));
    play(&mut engine, &[], 2_400, 128);
    let routed = engine.glance();
    let lfo = routed.lfos[0].expect("LFO 1 is read");
    assert!(lfo.abs() <= 1.0);
    assert!(routed.lfos[1..].iter().all(Option::is_none));

    play(&mut engine, &[off(0, 60), off(0, 67)], 24_000, 128);
    assert_eq!(engine.glance(), Glance::default());
}
