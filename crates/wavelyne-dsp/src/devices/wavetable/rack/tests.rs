//! TASK-671's Verify: a hosted device bit-identical inside the synth and on a track; the splitters
//! null when summed; the buses lined up; and each unit doing what its controls say.

use std::sync::Arc;

use wavelyne_wavetable::event::Transport;
use wavelyne_wavetable::mixer::{Bus, EffectChain};
use wavelyne_wavetable::state::rack::{Chain, Module, Rack, Route, SOURCE_MACRO1};
use wavelyne_wavetable::state::PatchState;

use super::units::{self, split, CONVOLVER, FILTER, SHIFTER, SPLIT};
use super::{Files, RackChain};
use crate::device::{Block, Context, NoteMessage, StockDevice, Taper, TimedNote, CHANNELS};
use crate::devices::wavetable::Wavetable;
use crate::registry;
use crate::sample::SampleData;
use crate::testing::{host_signal, in_parallel, magnitude_at, GATE_RATE};

const RATE: f64 = 48_000.0;
const BLOCK: usize = 480;

/// The context the synth is handed for block `index`: rolling, a tempo, a seed, the playhead
/// moving — what a track hands every device on it.
fn context(index: usize) -> Context<'static> {
    Context {
        sample_rate: RATE,
        tempo_bpm: 128.0,
        ppq: 960,
        rolling: true,
        seed: 0x5EED,
        playhead_ticks: u64::try_from(index * BLOCK * 2).unwrap_or(0),
        position_seconds: (index * BLOCK) as f64 / RATE,
        ..Context::default()
    }
}

/// A synth at its defaults (one oscillator, a saw), its racks from `rack`.
fn synth_with(rack: &Rack) -> Box<dyn StockDevice> {
    let mut synth = registry::build("wavetable", RATE, BLOCK).expect("on the roster");
    let state = PatchState {
        rack: rack.clone(),
        ..PatchState::default()
    };
    assert!(synth.load_state(&state.encode()), "the rack was refused");
    synth
}

/// Render the synth, a chord held, `blocks` blocks; both sides.
fn play(synth: &mut dyn StockDevice, blocks: usize) -> (Vec<f64>, Vec<f64>) {
    let chord = [
        TimedNote {
            frame: 0,
            message: NoteMessage::on(48, 0.9),
        },
        TimedNote {
            frame: 37,
            message: NoteMessage::on(55, 0.7),
        },
        TimedNote {
            frame: 211,
            message: NoteMessage::on(64, 0.8),
        },
    ];
    let mut scratch = vec![0.0; BLOCK * CHANNELS];
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for index in 0..blocks {
        let notes: &[TimedNote] = if index == 0 { &chord } else { &[] };
        {
            let (head, rest) = scratch.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [head, &mut rest[..BLOCK]],
                notes,
                context: context(index),
            };
            synth.process(&mut block);
        }
        left.extend_from_slice(&scratch[..BLOCK]);
        right.extend_from_slice(&scratch[BLOCK..]);
    }
    (left, right)
}

/// `device` fed `signal` as a track would feed it: the same blocks, the same contexts.
fn on_a_track(device: &mut dyn StockDevice, left: &[f64], right: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let mut scratch = vec![0.0; BLOCK * CHANNELS];
    let (mut out_left, mut out_right) = (Vec::new(), Vec::new());
    for (index, at) in (0..left.len()).step_by(BLOCK).enumerate() {
        scratch[..BLOCK].copy_from_slice(&left[at..at + BLOCK]);
        scratch[BLOCK..].copy_from_slice(&right[at..at + BLOCK]);
        {
            let (head, rest) = scratch.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [head, rest],
                notes: &[],
                context: context(index),
            };
            device.process(&mut block);
        }
        out_left.extend_from_slice(&scratch[..BLOCK]);
        out_right.extend_from_slice(&scratch[BLOCK..]);
    }
    (out_left, out_right)
}

/// A rack of one module on `bus`.
fn one(bus: Bus, module: Module) -> Rack {
    let mut rack = Rack::default();
    rack.chains[bus as usize] = Chain {
        modules: vec![module],
    };
    rack
}

/// Every control of `type_id` a little way round from its start, so a gate does not pass on the
/// defaults alone: each continuous control at 30 % of its travel, each selector at its last.
fn travelled(type_id: &str) -> Vec<f64> {
    let spec = registry::find(type_id).expect("on the roster");
    spec.params
        .iter()
        .map(|param| {
            if matches!(param.taper, Taper::Stepped) {
                param.max
            } else {
                param.from_travel(0.3)
            }
        })
        .collect()
}

#[test]
fn a_hosted_device_is_bit_identical_to_the_same_device_on_a_track() {
    // ⛔⛔ TASK-671's Verify, over EVERY device the rack can host (an upgrade on the roster is
    // checked here with no change): the synth renders a chord with the device on its master rack;
    // the same device, built through the same door with the same controls, is fed the synth's
    // dry render a block at a time with the same contexts — as the device after the synth on its
    // track would be. Every sample, every bit; and the latency the synth declares is the
    // device's. Twice: at the defaults, and with every control moved.
    const BLOCKS: usize = 24;
    let (dry_left, dry_right) = play(synth_with(&Rack::default()).as_mut(), BLOCKS);
    assert!(
        dry_left.iter().any(|x| x.abs() > 1e-3),
        "the synth is silent"
    );
    let hosted: Vec<&'static str> = units::hostable_devices().map(|spec| spec.type_id).collect();
    assert!(
        hosted.len() > 30,
        "only {} devices are hostable",
        hosted.len()
    );
    let checked = in_parallel(&hosted, |type_id| {
        for controls in [Vec::new(), travelled(type_id)] {
            let mut module = Module::new(type_id);
            module.controls.clone_from(&controls);
            let mut synth = synth_with(&one(Bus::Master, module));
            let (inside_left, inside_right) = play(synth.as_mut(), BLOCKS);
            let spec = registry::find(type_id).expect("on the roster");
            let pairs: Vec<(usize, f64)> =
                spec.completed(&controls).into_iter().enumerate().collect();
            let mut device = registry::build_with(type_id, &pairs, RATE, BLOCK).expect("it builds");
            assert_eq!(
                synth.latency_samples(),
                device.latency_samples(),
                "{type_id}: the synth declares another latency"
            );
            let (track_left, track_right) = on_a_track(device.as_mut(), &dry_left, &dry_right);
            for (at, (inside, track)) in inside_left
                .iter()
                .zip(&track_left)
                .chain(inside_right.iter().zip(&track_right))
                .enumerate()
            {
                assert_eq!(
                    inside.to_bits(),
                    track.to_bits(),
                    "{type_id} ({} controls moved): sample {at} is {inside} inside and {track} \
                     on a track",
                    controls.len()
                );
            }
        }
        Some(*type_id)
    });
    assert_eq!(checked.len(), hosted.len());
}

#[test]
fn a_hosted_device_on_a_bus_hears_the_bus_and_an_old_id_still_hosts() {
    // The voices send to bus 1 only; bus 1 returns to the master. Its rack's device hears the bus
    // and nothing else: the output is the device on the bus's dry sum.
    let spec = registry::find("wavetable").expect("on the roster");
    let send = spec.index_of("osc1_bus1").expect("a send");
    let main = spec.index_of("direct_level").expect("a level");
    let route = spec.index_of("osc1_route").expect("a route");
    let set = |synth: &mut Box<dyn StockDevice>| {
        synth.set_param(send, 100.0);
        // ⚠ The oscillator straight to the main path, its level there taken down to nothing.
        synth.set_param(route, 4.0);
        synth.set_param(main, 0.0);
        synth.settle();
    };
    let mut dry = synth_with(&Rack::default());
    set(&mut dry);
    let (dry_left, dry_right) = play(dry.as_mut(), 12);
    assert!(
        dry_left.iter().any(|x| x.abs() > 1e-3),
        "nothing reached bus 1"
    );
    // ⚠ Saved under its old id, hosted as today's.
    let mut synth = synth_with(&one(Bus::Bus1, Module::new("vise")));
    set(&mut synth);
    let (left, right) = play(synth.as_mut(), 12);
    let mut device = registry::build_with("compressor", &[], RATE, BLOCK).expect("it builds");
    let (want_left, want_right) = on_a_track(device.as_mut(), &dry_left, &dry_right);
    let latency = device.latency_samples() as usize;
    // ⚠ A bus with latency is lined up by the engine; with none, sample for sample.
    assert_eq!(
        latency, 0,
        "the compressor became late; this test reads it at zero"
    );
    assert_eq!(left, want_left);
    assert_eq!(right, want_right);
}

/// A chain that only delays, by `0`.
struct Delay(usize, Vec<f64>, Vec<f64>, usize);

impl Delay {
    fn new(samples: usize) -> Self {
        Self(samples, vec![0.0; samples + 1], vec![0.0; samples + 1], 0)
    }
}

impl EffectChain for Delay {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {}
    fn reset(&mut self) {}
    fn process(&mut self, left: &mut [f64], right: &mut [f64], _transport: &Transport) {
        let size = self.1.len();
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            self.1[self.3] = *l;
            self.2[self.3] = *r;
            let read = (self.3 + size - self.0) % size;
            *l = self.1[read];
            *r = self.2[read];
            self.3 = (self.3 + 1) % size;
        }
    }
    fn latency(&self) -> u32 {
        u32::try_from(self.0).unwrap_or(0)
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[test]
fn a_late_bus_is_lined_up_against_the_dry_path() {
    // ⛔ SEAMS: "a bus chain with latency must be aligned against the dry path inside the synth,
    // or it combs". Bus 1 late by 37, bus 2 by 101; the voices sent to the master, both buses,
    // bus 1 routed into bus 2 and then to the master. Every path arrives together: the synth's
    // output is the same synth with wires for chains, 138 samples later, to the bit — and it
    // declares the 138.
    let spec = registry::find("wavetable").expect("on the roster");
    for bus1_into_bus2 in [false, true] {
        let make = || {
            let mut synth = Wavetable::new(spec);
            synth.prepare(RATE, BLOCK);
            for (id, value) in [
                ("osc1_bus1", 60.0),
                ("osc1_bus2", 40.0),
                ("bus1_route", f64::from(u8::from(bus1_into_bus2))),
            ] {
                synth.set_param(spec.index_of(id).expect("a control"), value);
            }
            synth.settle();
            synth
        };
        let mut wired = make();
        let (want_left, _) = play(&mut wired, 12);
        let mut late = make();
        drop(late.engine.set_chain(Bus::Bus1, Box::new(Delay::new(37))));
        drop(late.engine.set_chain(Bus::Bus2, Box::new(Delay::new(101))));
        assert_eq!(late.latency_samples(), 138);
        let (left, _) = play(&mut late, 12);
        for at in 0..want_left.len() - 138 {
            assert_eq!(
                left[at + 138].to_bits(),
                want_left[at].to_bits(),
                "into bus 2 {bus1_into_bus2}: sample {at}"
            );
        }
    }
}

/// A rack chain of one module, run over `left`/`right` in blocks of `block`.
fn through(
    module: Module,
    files: &Files,
    left: &[f64],
    right: &[f64],
    block: usize,
) -> (Vec<f64>, Vec<f64>, u32) {
    let chain = Chain {
        modules: vec![module],
    };
    let mut rack = RackChain::new(&chain, files, GATE_RATE, block);
    let (mut out_left, mut out_right) = (left.to_vec(), right.to_vec());
    let transport = Transport::default();
    let sources = [0.0; wavelyne_wavetable::state::rack::SOURCES.len()];
    let mut at = 0;
    while at < left.len() {
        let to = (at + block).min(left.len());
        rack.take(&Context::default(), &sources, &[]);
        rack.process(&mut out_left[at..to], &mut out_right[at..to], &transport);
        at = to;
    }
    (out_left, out_right, rack.latency())
}

fn splitter(mode: usize, linear: bool) -> Module {
    let mut module = Module::new(SPLIT);
    module.controls = vec![mode as f64, 250.0, 2_500.0, f64::from(u8::from(linear))];
    module
}

#[test]
fn the_splitters_null_when_summed() {
    // ⛔⛔ TASK-671's Verify: low/high, low/mid/high, left/right and mid/side, each crossover
    // transparent and linear phase, nothing in the bands: the output is the input — at once for
    // the transparent crossovers and the side splits, half the FIR late (declared) for linear
    // phase — under −240 dB.
    let (left, right) = host_signal(24_000);
    for mode in 0..units::SPLIT_MODES.len() {
        for linear in [false, true] {
            let (out_left, out_right, latency) = through(
                splitter(mode, linear),
                &Files::default(),
                &left,
                &right,
                480,
            );
            let late = latency as usize;
            if linear && mode < 2 {
                assert!(late > 500, "{mode}: a linear-phase split declared {late}");
            } else {
                assert_eq!(late, 0, "{mode}: a zero-latency split declared {late}");
            }
            let mut worst = 0.0_f64;
            for at in 0..left.len() - late {
                worst = worst
                    .max((out_left[at + late] - left[at]).abs())
                    .max((out_right[at + late] - right[at]).abs());
            }
            assert!(
                worst < 1e-12,
                "mode {mode}, linear {linear}: the sum is off by {worst}"
            );
        }
    }
}

#[test]
fn a_splitters_bands_are_lined_up_to_the_slowest() {
    // Band 2 holds a linear-phase splitter with nothing in it — a pure delay of half its FIR;
    // band 1 holds nothing. The outer split lines band 1 up behind it, so the sum is the input,
    // that much late, declared — not a comb.
    let (left, right) = host_signal(12_000);
    let mut outer = splitter(0, false);
    outer.bands = vec![
        Chain::default(),
        Chain {
            modules: vec![splitter(0, true)],
        },
    ];
    let (out_left, out_right, latency) = through(outer, &Files::default(), &left, &right, 256);
    let late = latency as usize;
    assert!(late > 500);
    for at in 0..left.len() - late {
        assert!((out_left[at + late] - left[at]).abs() < 1e-12, "left {at}");
        assert!(
            (out_right[at + late] - right[at]).abs() < 1e-12,
            "right {at}"
        );
    }
}

#[test]
fn a_splitters_band_hears_only_its_own_part() {
    // Low/high at 1 kHz, the high band's level all the way down: a 200 Hz tone passes, a 6 kHz
    // tone is gone. Left/right with band 2 down: the right side is silent, the left untouched.
    let low = crate::testing::sine(200.0, 0.5, 24_000, GATE_RATE);
    let high = crate::testing::sine(12_000.0, 0.5, 24_000, GATE_RATE);
    let mut module = splitter(0, false);
    module.controls[split::CROSSOVER_1] = 1_000.0;
    module.controls.extend([0.0, -48.0]);
    let (out, _, _) = through(module.clone(), &Files::default(), &low, &low, 480);
    let kept = magnitude_at(&out[12_000..], 200.0, GATE_RATE);
    assert!(
        (kept - 0.5).abs() < 0.05,
        "the low band lost its tone: {kept}"
    );
    let (out, _, _) = through(module, &Files::default(), &high, &high, 480);
    let gone = magnitude_at(&out[12_000..], 12_000.0, GATE_RATE);
    assert!(
        gone < 0.5 * 10f64.powf(-30.0 / 20.0),
        "the high band kept {gone}"
    );
    let mut sides = splitter(2, false);
    sides.controls.extend([0.0, -48.0]);
    let (left, right) = host_signal(4_800);
    let (out_left, out_right, _) = through(sides, &Files::default(), &left, &right, 480);
    assert_eq!(out_left, left, "the left side was touched");
    let level: f64 = out_right.iter().map(|x| x.abs()).fold(0.0, f64::max);
    let source: f64 = right.iter().map(|x| x.abs()).fold(0.0, f64::max);
    assert!(level < source * 0.004 + 1e-9, "the right side kept {level}");
}

#[test]
fn the_convolver_plays_an_impulse_late_by_its_pre_delay_and_a_file_of_one_tap_is_a_wire() {
    // A producer's own file of one tap: normalised to one, at full mix the output is the input.
    let tap = vec![0.5_f32];
    let mut files = Files::default();
    files.impulses[1] = Some(Arc::new(SampleData::from_lanes(
        tap.clone(),
        tap,
        GATE_RATE,
    )));
    let mut module = Module::new(CONVOLVER);
    module.controls = vec![1.0, 100.0];
    let (left, right) = host_signal(6_000);
    let (out_left, out_right, latency) = through(module.clone(), &files, &left, &right, 480);
    assert_eq!(latency, 0);
    assert_eq!(out_left, left);
    assert_eq!(out_right, right);
    // Its slot empty: the wet is silence, so at full mix the output is.
    let (out_left, _, _) = through(module.clone(), &Files::default(), &left, &right, 480);
    assert!(out_left.iter().all(|x| *x == 0.0));
    // A pre-delay of a sixteenth at 120 BPM (the default context's tempo): an impulse comes out
    // 6,000 samples late, and not before.
    module.controls = vec![1.0, 100.0, 0.0, 1.0];
    let mut click = vec![0.0; 8_000];
    click[100] = 1.0;
    let (out, _, _) = through(module, &files, &click, &click, 480);
    let first = out.iter().position(|x| x.abs() > 1e-9);
    assert_eq!(first, Some(6_100));
}

#[test]
fn every_generated_impulse_rings_through_the_convolver() {
    // Each impulse made in code, every shaping control moved, at full mix: a click in, a tail
    // out, finite, and silent before the click.
    let mut click = vec![0.0; 9_600];
    click[64] = 1.0;
    for index in 0..crate::convolve::GENERATED.len() {
        let mut module = Module::new(CONVOLVER);
        module.controls = vec![(units::IMPULSE_SLOTS + index) as f64, 100.0];
        let mut shaped = module.clone();
        shaped.controls = vec![
            (units::IMPULSE_SLOTS + index) as f64,
            100.0,
            5.0,
            0.0,
            70.0,
            20.0,
            50.0,
            60.0,
            120.0,
            9_000.0,
            1.0,
        ];
        for module in [module, shaped] {
            let (out, _, _) = through(module, &Files::default(), &click, &click, 480);
            assert!(out[..64].iter().all(|x| *x == 0.0), "{index} rang early");
            assert!(out.iter().all(|x| x.is_finite()), "{index}");
            let energy: f64 = out.iter().map(|x| x * x).sum();
            assert!(energy > 1e-6, "{index} is silent");
        }
    }
}

#[test]
fn the_frequency_shifter_moves_every_partial_by_hertz_and_spreads_the_sides() {
    let tone = crate::testing::sine(1_000.0, 0.5, 48_000, GATE_RATE);
    let mut module = Module::new(SHIFTER);
    // 100 Hz up, the right side the other way (spread 100 %), no feedback, all wet.
    module.controls = vec![100.0, 0.0, 100.0, 0.0, 120.0, 0.0, 0.0, 100.0];
    let (left, right, latency) = through(module, &Files::default(), &tone, &tone, 480);
    assert_eq!(latency, 0);
    let (left, right) = (&left[24_000..], &right[24_000..]);
    assert!((magnitude_at(left, 1_100.0, GATE_RATE) - 0.5).abs() < 0.01);
    assert!(magnitude_at(left, 900.0, GATE_RATE) < 0.005);
    assert!((magnitude_at(right, 900.0, GATE_RATE) - 0.5).abs() < 0.01);
    assert!(magnitude_at(right, 1_100.0, GATE_RATE) < 0.005);
    // With feedback through a 10 ms delay, the echoes climb: 1,200 Hz is there too.
    let mut fed = Module::new(SHIFTER);
    fed.controls = vec![100.0, 0.0, 0.0, 60.0, 10.0, 0.0, 0.0, 100.0];
    let (left, _, _) = through(fed, &Files::default(), &tone, &tone, 480);
    assert!(magnitude_at(&left[24_000..], 1_200.0, GATE_RATE) > 0.05);
    assert!(left.iter().all(|x| x.is_finite()));
}

#[test]
fn the_synth_filter_takes_the_voice_filters_shape_stereo_and_clean_drive() {
    // ⛔ Every field of `FilterSettings` reaches the rack's synth filter from a control of its
    // own, as it does in a voice — never a default the producer cannot move. On a frequency-
    // shifting type (its shift is the cutoff less 20 Hz) each lands where it is heard: a 1 kHz
    // tone, the cutoff at 320 Hz, a 300 Hz shift.
    let tone = crate::testing::sine(1_000.0, 0.5, 48_000, GATE_RATE);
    let type_of = |name: &str| {
        wavelyne_wavetable::filter::TYPE_NAMES
            .iter()
            .position(|n| *n == name)
            .expect("a type") as f64
    };
    let (up, both) = (type_of("Shift Up"), type_of("Shift Both"));
    let run = |controls: &[f64]| {
        let mut module = Module::new(FILTER);
        module.controls = controls.to_vec();
        let (left, right, _) = through(module, &Files::default(), &tone, &tone, 480);
        (left[24_000..].to_vec(), right[24_000..].to_vec())
    };
    // Type, Cutoff, Resonance, Drive, Mix, then Shape, Stereo and Clean Drive.
    // Shape: Shift Both's balance at +100 % is all up — 1,300 Hz at full level, 700 Hz gone.
    let (left, _) = run(&[both, 320.0, 0.0, 0.0, 100.0, 100.0, 0.0, 0.0]);
    assert!((magnitude_at(&left, 1_300.0, GATE_RATE) - 0.5).abs() < 0.01);
    assert!(magnitude_at(&left, 700.0, GATE_RATE) < 0.005);
    // Stereo: +24 semitones puts the left cutoff an octave down (160 Hz, a 140 Hz shift) and
    // the right an octave up (640 Hz, a 620 Hz shift).
    let (left, right) = run(&[up, 320.0, 0.0, 0.0, 100.0, 0.0, 24.0, 0.0]);
    assert!((magnitude_at(&left, 1_140.0, GATE_RATE) - 0.5).abs() < 0.01);
    assert!((magnitude_at(&right, 1_620.0, GATE_RATE) - 0.5).abs() < 0.01);
    // Clean Drive: the input pushed ten times and never clipped, so a linear type at full drive
    // is the type at none; without it the push soft-clips.
    let (plain, _) = run(&[up, 320.0, 0.0, 0.0, 100.0]);
    let (clean, _) = run(&[up, 320.0, 0.0, 100.0, 100.0, 0.0, 0.0, 1.0]);
    let (clipped, _) = run(&[up, 320.0, 0.0, 100.0, 100.0, 0.0, 0.0, 0.0]);
    let apart = |a: &[f64], b: &[f64]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max)
    };
    assert!(apart(&clean, &plain) < 1e-9, "{}", apart(&clean, &plain));
    assert!(apart(&clipped, &plain) > 0.1, "{}", apart(&clipped, &plain));
    // ⚠ A module saved before the three controls existed sounds as one at their defaults.
    assert_eq!(plain, run(&[up, 320.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0]).0);
}

#[test]
fn a_retriggered_shift_starts_the_same_at_every_note() {
    // Silence, then a tone from a note's frame on. With Retrigger the output after the note is
    // the same however long the silence before it was; without, the oscillator ran on and it is
    // not.
    let render = |retrigger: bool, lead: usize| -> Vec<f64> {
        let mut module = Module::new(SHIFTER);
        module.controls = vec![
            3.0,
            0.0,
            0.0,
            0.0,
            120.0,
            0.0,
            f64::from(u8::from(retrigger)),
            100.0,
        ];
        let chain = Chain {
            modules: vec![module],
        };
        let mut rack = RackChain::new(&chain, &Files::default(), GATE_RATE, 512);
        let sources = [0.0; wavelyne_wavetable::state::rack::SOURCES.len()];
        let mut signal = vec![0.0; lead + 4_096];
        for (at, sample) in signal[lead..].iter_mut().enumerate() {
            *sample = (core::f64::consts::TAU * 440.0 * at as f64 / GATE_RATE).sin();
        }
        let mut copy = signal.clone();
        let mut at = 0;
        while at < signal.len() {
            let to = (at + 512).min(signal.len());
            let note = if lead >= at && lead < to {
                vec![u32::try_from(lead - at).expect("small")]
            } else {
                Vec::new()
            };
            rack.take(&Context::default(), &sources, &note);
            rack.process(
                &mut signal[at..to],
                &mut copy[at..to],
                &Transport::default(),
            );
            at = to;
        }
        signal[lead..].to_vec()
    };
    assert_eq!(render(true, 700), render(true, 1_900));
    assert_ne!(render(false, 700), render(false, 1_900));
}

#[test]
fn a_macro_moves_a_hosted_control_and_at_rest_changes_nothing() {
    // Macro 1 routed to the utility's gain, all the way: at rest the synth is the synth with the
    // utility alone, to the bit; with the macro up it is louder.
    let spec = registry::find("wavetable").expect("on the roster");
    let macro1 = spec.index_of("macro1").expect("a macro");
    let mut routed = Module::new("utility");
    routed.routes = vec![Route {
        control: 0,
        source: SOURCE_MACRO1,
        amount: 0.25,
    }];
    let (plain_left, _) = play(
        synth_with(&one(Bus::Master, Module::new("utility"))).as_mut(),
        8,
    );
    let mut synth = synth_with(&one(Bus::Master, routed.clone()));
    let (rest_left, _) = play(synth.as_mut(), 8);
    assert_eq!(rest_left, plain_left, "a route at rest moved the sound");
    let mut moved = synth_with(&one(Bus::Master, routed));
    moved.set_param(macro1, 100.0);
    let (loud_left, _) = play(moved.as_mut(), 8);
    let level = |signal: &[f64]| signal[1_920..].iter().map(|x| x * x).sum::<f64>();
    let gained = 10.0 * (level(&loud_left) / level(&plain_left)).log10();
    // A quarter of the gain's travel up from 0 dB is +12 dB (the utility's −24 to +24).
    assert!((gained - 12.0).abs() < 0.5, "{gained} dB");
}

#[test]
fn a_kind_this_build_lacks_is_kept_and_passes_the_sound() {
    let (left, right) = host_signal(4_800);
    let (out_left, out_right, latency) = through(
        Module::new("no_such_device"),
        &Files::default(),
        &left,
        &right,
        480,
    );
    assert_eq!((out_left, out_right, latency), (left, right, 0));
    // And a module switched off is not built.
    let mut off = Module::new("delay");
    off.on = false;
    let (left, right) = host_signal(4_800);
    let (out_left, _, _) = through(off, &Files::default(), &left, &right, 480);
    assert_eq!(out_left, left);
}

#[test]
fn an_impulse_file_reaches_the_racks_and_the_patch_says_what_a_recipe_leaves_out() {
    let mut module = Module::new(CONVOLVER);
    module.controls = vec![0.0, 100.0];
    let mut synth = synth_with(&one(Bus::Master, module));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
    // Before the file: the wet is silence and the synth at full mix is silent.
    let (before, _) = play(synth.as_mut(), 6);
    assert!(before.iter().all(|x| *x == 0.0));
    let slot = super::super::SAMPLE_SLOTS
        .iter()
        .position(|slot| slot.id == "fx_impulse1")
        .expect("a slot");
    let tap = vec![1.0_f32];
    synth.load_sample(
        slot,
        Some(Arc::new(SampleData::from_lanes(tap.clone(), tap, RATE))),
    );
    synth.reset();
    let (after, _) = play(synth.as_mut(), 6);
    assert!(
        after.iter().any(|x| x.abs() > 1e-3),
        "the file never reached the convolver"
    );
}
