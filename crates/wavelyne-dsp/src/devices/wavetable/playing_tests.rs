//! `Wavelyne Wavetable` played as a device (TASK-670, TASK-672): its patch carries the
//! arpeggiator's patterns, the clips, a Scala tuning and the layers' names; the arpeggiator
//! keeps the song's beat through the host's playhead; a hostile tuning is refused whole.

use wavelyne_wavetable::params::{osc, sequencing as seq, tuning as t};
use wavelyne_wavetable::state::arpeggios::{Lane, Pattern, Steps, NOTE, REST};
use wavelyne_wavetable::state::clips::{Clip, ClipNote, TICKS_PER_BEAT};
use wavelyne_wavetable::state::{Arpeggios, Clips, Layers, PatchState, TuningData};
use wavelyne_wavetable::tuning::scala::{KeyboardMap, Scale};

use super::*;
use crate::device::{Context, TimedNote, CHANNELS};
use crate::registry;

const RATE: f64 = 48_000.0;

fn device() -> Box<dyn StockDevice> {
    let mut synth = registry::build("wavetable", RATE, 500).expect("on the roster and built");
    let table = registry::find("wavetable")
        .and_then(|spec| spec.index_of("osc1_table"))
        .expect("a control");
    synth.set_param(table, 2.0); // Basic Shapes: a sine first
    synth
}

/// Render `frames` with `notes` (absolute frames) in blocks of 500 at 120 BPM, the playhead
/// handed in the project's ticks as the host hands it; the left channel.
fn play(device: &mut dyn StockDevice, notes: &[(usize, NoteMessage)], frames: usize) -> Vec<f64> {
    let block = 500;
    let mut scratch = vec![0.0; block * CHANNELS];
    let mut left = Vec::with_capacity(frames);
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        let context = Context {
            sample_rate: RATE,
            tempo_bpm: 120.0,
            ppq: 960,
            rolling: true,
            playhead_ticks: u64::try_from(at / 25).expect("small"),
            seed: 3,
            ..Context::default()
        };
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
        at += take;
    }
    left
}

/// The amplitude of `hz` in `signal` (a Hann-windowed single-bin transform).
fn amplitude_at(signal: &[f64], hz: f64) -> f64 {
    let n = signal.len() as f64;
    let (mut re, mut im, mut weight) = (0.0, 0.0, 0.0);
    for (at, value) in signal.iter().enumerate() {
        let x = at as f64;
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * x / n).cos();
        let angle = std::f64::consts::TAU * hz * x / RATE;
        re += value * window * angle.cos();
        im += value * window * angle.sin();
        weight += window;
    }
    2.0 * re.hypot(im) / weight
}

/// A tone's frequency, from its upward zero crossings.
fn frequency(signal: &[f64]) -> f64 {
    let crossings: Vec<f64> = (1..signal.len())
        .filter(|at| signal[at - 1] < 0.0 && signal[*at] >= 0.0)
        .map(|at| (at - 1) as f64 + signal[at - 1] / (signal[at - 1] - signal[at]))
        .collect();
    (crossings.len() - 1) as f64 / (crossings[crossings.len() - 1] - crossings[0]) * RATE
}

fn index(id: &str) -> usize {
    registry::find("wavetable")
        .and_then(|spec| spec.index_of(id))
        .expect("a control")
}

/// Equal-tempered hertz of `note`.
fn hz(note: f64) -> f64 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// A patch with a pattern, a clip, a just tuning and two named layers.
fn patch() -> PatchState {
    let mut patterns = Arpeggios::default();
    patterns.patterns[0] = Pattern::default().with(
        Lane::Trigger,
        Steps::new(Lane::Trigger, &[NOTE, REST]).expect("a rhythm"),
    );
    let mut clips = Clips::default();
    clips.clips[0] = Clip::new(
        2 * TICKS_PER_BEAT,
        vec![ClipNote {
            start: 0,
            length: TICKS_PER_BEAT,
            pitch: 67,
            velocity: 127,
        }],
    )
    .expect("a clip");
    PatchState {
        arpeggios: patterns,
        clips,
        tuning: TuningData {
            scale: Some(
                Scale::parse("just\n7\n9/8\n5/4\n4/3\n3/2\n5/3\n15/8\n2/1\n").expect("a scale"),
            ),
            map: Some(
                KeyboardMap::parse(
                    "12\n0\n127\n60\n69\n440.0\n7\n0\nx\n1\nx\n2\n3\nx\n4\nx\n5\nx\n6\n",
                )
                .expect("a map"),
            ),
        },
        layers: Layers::new("Bass", "Lead").expect("names"),
        ..PatchState::default()
    }
}

#[test]
fn the_patch_carries_a_scala_tuning_a_clip_and_a_pattern() {
    let mut synth = device();
    assert!(synth.load_state(&patch().encode()));
    assert_eq!(synth.recipe_leaves_out(), Some("wavetablePatch"));
    // ⛔ The just third, within a tenth of a cent of five fourths of C (A at 440).
    let out = play(synth.as_mut(), &[(0, NoteMessage::on(64, 1.0))], 36_000);
    let third = 440.0 * 3.0 / 5.0 * 5.0 / 4.0;
    let cents = 1_200.0 * (frequency(&out[6_000..]) / third).log2();
    assert!(cents.abs() < 0.1, "{cents} cents out");
    // The clip: a key at the root plays its G (a just fifth) for its first beat, then nothing.
    let mut synth = device();
    assert!(synth.load_state(&patch().encode()));
    synth.set_param(index("clips"), 1.0);
    let out = play(synth.as_mut(), &[(0, NoteMessage::on(60, 1.0))], 48_000);
    let fifth = 440.0 * 3.0 / 5.0 * 1.5;
    assert!(amplitude_at(&out[4_000..20_000], fifth) > 0.3);
    assert!(
        amplitude_at(&out[4_000..20_000], 264.0) < 0.02,
        "the key itself is not played"
    );
    // The pattern: a note, a rest — the arpeggiator in equal temperament plays every other step.
    let mut synth = device();
    assert!(synth.load_state(&patch().encode()));
    synth.set_param(index("tuning"), 0.0);
    synth.set_param(index("arp"), 1.0);
    synth.set_param(index("arp_rate"), 4.0); // quarters
    synth.set_param(index("arp_gate"), 90.0);
    let out = play(synth.as_mut(), &[(0, NoteMessage::on(69, 1.0))], 72_000);
    assert!(amplitude_at(&out[4_000..20_000], 440.0) > 0.3);
    assert!(amplitude_at(&out[28_000..46_000], 440.0) < 0.02, "the rest");
    assert!(amplitude_at(&out[52_000..68_000], 440.0) > 0.3);
}

#[test]
fn a_hostile_tuning_is_refused_and_the_patch_kept() {
    let mut synth = device();
    assert!(synth.load_state(&patch().encode()));
    // The reference key moved onto an unmapped key: the section cannot be played.
    let mut lost = patch();
    if let Some(map) = &mut lost.tuning.map {
        map.reference = 61;
    }
    assert!(!synth.load_state(&lost.encode()));
    // What it had stays: still the just third.
    let out = play(synth.as_mut(), &[(0, NoteMessage::on(64, 1.0))], 36_000);
    let third = 440.0 * 3.0 / 5.0 * 5.0 / 4.0;
    assert!((1_200.0 * (frequency(&out[6_000..]) / third).log2()).abs() < 0.1);
    // An empty patch: equal temperament again (the just note still held is cleared first).
    assert!(synth.load_state(&[]));
    synth.reset();
    let out = play(synth.as_mut(), &[(0, NoteMessage::on(64, 1.0))], 36_000);
    assert!((1_200.0 * (frequency(&out[6_000..]) / hz(64.0)).log2()).abs() < 0.1);
}

#[test]
fn the_arpeggiator_keeps_the_songs_beat_through_the_hosts_playhead() {
    // ⛔ TASK-670's Verify through the device: the playhead in whole ticks, a chord struck off
    // the beat, steps waiting for the song's quarters.
    let mut synth = device();
    synth.set_param(index("arp"), 1.0);
    synth.set_param(index("arp_rate"), 4.0);
    synth.set_param(index("arp_restart"), 0.0);
    synth.set_param(index("arp_gate"), 50.0);
    let chord = [
        (3_000, NoteMessage::on(60, 1.0)),
        (3_000, NoteMessage::on(64, 1.0)),
        (3_000, NoteMessage::on(67, 1.0)),
    ];
    let out = play(synth.as_mut(), &chord, 96_000);
    // Nothing before the second beat; then C, E, G, a beat each.
    assert!(out[..24_000].iter().all(|x| *x == 0.0));
    assert_ne!(
        out[24_000], 0.0,
        "the first step on the beat, to the sample"
    );
    for (beat, note) in [(1, 60.0), (2, 64.0), (3, 67.0)] {
        let window = &out[beat * 24_000 + 1_000..beat * 24_000 + 11_000];
        assert!(amplitude_at(window, hz(note)) > 0.3, "beat {beat}");
    }
}

#[test]
fn the_sequencing_and_tuning_controls_sit_where_the_engine_reads_them() {
    assert_eq!(index("arp"), seq::index(seq::ARP));
    assert_eq!(index("key_switch"), seq::index(seq::KEY_SWITCH));
    assert_eq!(index("concert_pitch"), t::index(t::CONCERT));
    assert_eq!(index("noise_layer"), t::index(t::SOURCE_LAYER + 4));
    assert_eq!(index("osc2_pitch_mode"), osc::index(1, osc::PITCH_MODE));
}
