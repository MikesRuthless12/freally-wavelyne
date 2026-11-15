//! The note stage's behaviour: a wire at its defaults; the arpeggiator and the clip sequencer
//! sample-accurate against the transport (TASK-670's Verify) at every block size and through
//! tempo changes; their orders, patterns, ranges, latch, chance and velocity; the keyboard's
//! transpose, scale and key switch; and every note let up.

use super::*;
use crate::state::arpeggios::{Lane, Pattern, Steps, NOTE, REST, TIE};
use crate::state::clips::{Clip, ClipNote, TICKS_PER_BEAT};

const RATE: f64 = 48_000.0;

/// A script event at an absolute frame.
type At = (u64, NoteEvent);

fn on(frame: u64, note: u8, velocity: f32) -> At {
    (
        frame,
        NoteEvent::On {
            note,
            velocity,
            pan: 0.0,
            fine: 0.0,
        },
    )
}

fn off(frame: u64, note: u8) -> At {
    (
        frame,
        NoteEvent::Off {
            note,
            release_scale: 1.0,
        },
    )
}

/// The controls at their defaults, with `changes` (block field, value) made.
fn controls(changes: &[(usize, f64)]) -> Vec<f64> {
    let mut params = params::defaults();
    for (index, value) in changes {
        params[*index] = *value;
    }
    params
}

/// A sequencing control.
const fn s(field: usize) -> usize {
    seq::index(field)
}

/// A tuning-block control.
const fn t(field: usize) -> usize {
    tuning::index(field)
}

/// 120 BPM, rolling, the playhead truncated to the project's ticks as the host hands it.
fn steady(frame: u64) -> Transport {
    let beats = frame as f64 / 24_000.0;
    Transport {
        sample_rate: RATE,
        tempo_bpm: 120.0,
        beat: (beats * 960.0).floor() / 960.0,
        rolling: true,
        seed: 7,
    }
}

/// ⛔ Run the stage over `script` (sorted, absolute frames) for `frames`, in blocks of `block`;
/// every event out, at its absolute frame.
fn run(
    stage: &mut NoteSequencer,
    params: &[f64],
    script: &[At],
    frames: u64,
    block: usize,
    transport: &dyn Fn(u64) -> Transport,
) -> Vec<At> {
    let mut out = Vec::new();
    let mut buffer = EventBuffer::default();
    let mut input = Vec::new();
    let mut at = 0_u64;
    while at < frames {
        let take = (block as u64).min(frames - at);
        input.clear();
        for (frame, event) in script {
            if *frame >= at && *frame < at + take {
                input.push(TimedEvent::at(
                    u32::try_from(frame - at).expect("small"),
                    *event,
                ));
            }
        }
        buffer.clear();
        stage.process(
            &input,
            &mut buffer,
            usize::try_from(take).expect("small"),
            &transport(at),
            params,
        );
        assert!(!buffer.overflowed(), "the stage ran out of room");
        out.extend(
            buffer
                .as_slice()
                .iter()
                .map(|event| (at + u64::from(event.frame), event.event)),
        );
        at += take;
    }
    out
}

/// The Ons, as (frame, note).
fn ons(events: &[At]) -> Vec<(u64, u8)> {
    events
        .iter()
        .filter_map(|(frame, event)| match event {
            NoteEvent::On { note, .. } => Some((*frame, *note)),
            _ => None,
        })
        .collect()
}

/// The Ons' notes.
fn notes(events: &[At]) -> Vec<u8> {
    ons(events).into_iter().map(|(_, note)| note).collect()
}

/// ⛔ Every On let up by the end, as the engine hears it: an Off lets every voice of its pitch
/// up, so a pitch sounds from an On until the next Off of it.
fn assert_balanced(events: &[At]) {
    let mut sounding = [false; 128];
    for (_, event) in events {
        match event {
            NoteEvent::On { note, .. } => sounding[usize::from(*note)] = true,
            NoteEvent::Off { note, .. } => sounding[usize::from(*note)] = false,
            NoteEvent::AllOff => sounding = [false; 128],
            _ => {}
        }
    }
    let stuck: Vec<usize> = (0..128).filter(|n| sounding[*n]).collect();
    assert!(stuck.is_empty(), "notes left sounding: {stuck:?}");
}

/// An arpeggiator on, with `changes`.
fn arp(changes: &[(usize, f64)]) -> Vec<f64> {
    let mut all = vec![(s(seq::ARP), 1.0)];
    all.extend_from_slice(changes);
    controls(&all)
}

/// A chord held from `frame` to `until`.
fn chord(frame: u64, until: u64, keys: &[u8]) -> Vec<At> {
    let mut script: Vec<At> = keys.iter().map(|key| on(frame, *key, 0.8)).collect();
    script.extend(keys.iter().map(|key| off(until, *key)));
    script
}

#[test]
fn at_its_defaults_the_stage_is_a_wire() {
    // ⛔ Old projects sound as they did: every event as it came, the same Off for a key struck
    // twice, expression and wheels untouched.
    let script = vec![
        on(0, 60, 0.5),
        on(3, 60, 0.9),
        (
            5,
            NoteEvent::Bend {
                note: 60,
                semitones: 1.5,
            },
        ),
        off(10, 60),
        (11, NoteEvent::ModWheel(0.3)),
        on(12, 127, 0.1),
        (40, NoteEvent::AllOff),
    ];
    for block in [1, 7, 64] {
        let mut stage = NoteSequencer::default();
        let out = run(&mut stage, &controls(&[]), &script, 64, block, &steady);
        assert_eq!(out, script, "block {block}");
    }
}

#[test]
fn the_arp_lands_on_the_song_grid_at_every_block_size_and_through_tempo_changes() {
    // ⛔ TASK-670's Verify. 120 BPM for a second, 90 for the next, then 150; the host hands the
    // playhead truncated to its ticks. Sixteenths on the song's grid fall where the tempo map
    // puts them, to the sample, and the same at every block size.
    let tempo = |frame: u64| match frame {
        0..48_000 => 120.0,
        48_000..96_000 => 90.0,
        _ => 150.0,
    };
    let beat_of = |frame: u64| -> f64 {
        let frame = frame as f64;
        if frame <= 48_000.0 {
            frame / 24_000.0
        } else if frame <= 96_000.0 {
            2.0 + (frame - 48_000.0) / 32_000.0
        } else {
            3.5 + (frame - 96_000.0) / 19_200.0
        }
    };
    let host = move |frame: u64| Transport {
        sample_rate: RATE,
        tempo_bpm: tempo(frame),
        beat: (beat_of(frame) * 960.0).floor() / 960.0,
        rolling: true,
        seed: 7,
    };
    let frame_of = |beat: f64| -> u64 {
        let frames = if beat <= 2.0 {
            beat * 24_000.0
        } else if beat <= 3.5 {
            48_000.0 + (beat - 2.0) * 32_000.0
        } else {
            96_000.0 + (beat - 3.5) * 19_200.0
        };
        frames.round() as u64
    };
    let params = arp(&[(s(seq::ARP_RESTART), 0.0)]);
    let script = chord(0, 150_000, &[60, 64, 67]);
    let expected: Vec<(u64, u8)> = (0..24)
        .map(|k| {
            (
                frame_of(f64::from(k) * 0.25),
                [60, 64, 67][(k % 3) as usize],
            )
        })
        .collect();
    let mut first = None;
    for block in [32, 64, 100, 480, 500, 1] {
        let mut stage = NoteSequencer::default();
        let out = run(&mut stage, &params, &script, 144_000, block, &host);
        assert_eq!(ons(&out), expected, "block {block}");
        // Each Off half a step after its On, on the tempo of its moment.
        let offs: Vec<u64> = out
            .iter()
            .filter(|(_, e)| matches!(e, NoteEvent::Off { .. }))
            .map(|(frame, _)| *frame)
            .collect();
        assert_eq!(offs[0], 3_000);
        assert_eq!(offs[8], frame_of(2.125));
        if let Some(previous) = &first {
            assert_eq!(&out, previous, "block {block} differs");
        } else {
            first = Some(out);
        }
    }
}

#[test]
fn a_locate_moves_the_pattern_with_the_song_and_back_onto_its_grid() {
    // At frame 48,000 the host locates from beat 2 to beat 10.125: the next sixteenth is 10.25,
    // an eighth of a beat later.
    let host = |frame: u64| {
        let beat = if frame < 48_000 {
            frame as f64 / 24_000.0
        } else {
            10.125 + (frame - 48_000) as f64 / 24_000.0
        };
        Transport {
            beat: (beat * 960.0).floor() / 960.0,
            ..steady(frame)
        }
    };
    let mut stage = NoteSequencer::default();
    let out = run(
        &mut stage,
        &arp(&[(s(seq::ARP_RESTART), 0.0)]),
        &chord(0, 200_000, &[60]),
        72_000,
        500,
        &host,
    );
    let after: Vec<u64> = ons(&out)
        .into_iter()
        .map(|(frame, _)| frame)
        .filter(|frame| *frame >= 48_000)
        .collect();
    assert_eq!(&after[..2], [51_000, 57_000]);
}

#[test]
fn a_new_chord_starts_the_pattern_at_the_key_and_never_waits_for_the_grid() {
    let script = chord(10_000, 60_000, &[60, 64]);
    let mut stage = NoteSequencer::default();
    let out = run(&mut stage, &arp(&[]), &script, 60_000, 256, &steady);
    let got = ons(&out);
    assert_eq!(got[0], (10_000, 60));
    assert_eq!(got[1], (16_000, 64));
    assert_eq!(got[2], (22_000, 60));
    // Never: the first step waits for the next sixteenth.
    let mut stage = NoteSequencer::default();
    let out = run(
        &mut stage,
        &arp(&[(s(seq::ARP_RESTART), 0.0)]),
        &script,
        60_000,
        256,
        &steady,
    );
    assert_eq!(ons(&out)[0], (12_000, 60));
    assert_balanced(&out);
}

#[test]
fn every_order_plays_the_chord_its_own_way() {
    let keys = [64, 60, 67, 72];
    let script = chord(0, 400_000, &keys);
    let order = |mode: usize, changes: &[(usize, f64)]| -> Vec<u8> {
        let mut all = vec![(s(seq::ARP_MODE), mode as f64)];
        all.extend_from_slice(changes);
        let mut stage = NoteSequencer::default();
        let out = run(&mut stage, &arp(&all), &script, 6_000 * 12, 512, &steady);
        assert_balanced(&out);
        notes(&out)
    };
    assert_eq!(&order(0, &[])[..5], [60, 64, 67, 72, 60], "up");
    assert_eq!(&order(1, &[])[..5], [72, 67, 64, 60, 72], "down");
    assert_eq!(
        &order(2, &[])[..7],
        [60, 64, 67, 72, 67, 64, 60],
        "up and down"
    );
    assert_eq!(
        &order(3, &[])[..7],
        [72, 67, 64, 60, 64, 67, 72],
        "down and up"
    );
    assert_eq!(
        &order(4, &[])[..9],
        [60, 64, 67, 72, 72, 67, 64, 60, 60],
        "ends twice"
    );
    assert_eq!(
        &order(5, &[])[..9],
        [72, 67, 64, 60, 60, 64, 67, 72, 72],
        "ends twice down"
    );
    assert_eq!(&order(6, &[])[..5], [64, 60, 67, 72, 64], "as played");
    assert_eq!(&order(7, &[])[..5], [72, 67, 60, 64, 72], "reverse played");
    assert_eq!(&order(11, &[])[..5], [60, 72, 64, 67, 60], "converge");
    assert_eq!(&order(12, &[])[..5], [64, 67, 60, 72, 64], "diverge");
    assert_eq!(
        &order(13, &[])[..7],
        [60, 64, 60, 67, 60, 72, 60],
        "pedal low"
    );
    assert_eq!(
        &order(14, &[])[..7],
        [72, 67, 72, 64, 72, 60, 72],
        "pedal high"
    );
    // The chord: every note at once, a pass at a time.
    let chorded = order(10, &[(s(seq::ARP_OCTAVES), 2.0)]);
    assert_eq!(&chorded[..8], [60, 64, 67, 72, 72, 76, 79, 84]);
    // Random and the walk: every note one of the chord's.
    for mode in [8, 9] {
        let played = order(mode, &[]);
        assert_eq!(played.len(), 12);
        assert!(played.iter().all(|note| keys.contains(note)));
    }
    // Two passes up and down a fifth apart; repeats; the offset rotating the order.
    let passes = order(
        0,
        &[
            (s(seq::ARP_OCTAVES), 3.0),
            (s(seq::ARP_INTERVAL), 7.0),
            (s(seq::ARP_OCTAVE_ORDER), 2.0),
        ],
    );
    assert_eq!(
        &passes[..12],
        [60, 64, 67, 72, 67, 71, 74, 79, 74, 78, 81, 86]
    );
    let repeated = order(0, &[(s(seq::ARP_REPEATS), 2.0), (s(seq::ARP_OFFSET), 1.0)]);
    assert_eq!(&repeated[..6], [64, 64, 67, 67, 72, 72]);
    // The arpeggiator's transpose.
    assert_eq!(order(0, &[(s(seq::ARP_TRANSPOSE), -12.0)])[0], 48);
}

#[test]
fn a_pattern_rests_ties_accents_and_runs_its_lanes_against_each_other() {
    // Rhythm: note, rest, note, tie (four steps); velocity over three steps; octave over two.
    let mut stage = NoteSequencer::default();
    let mut bank = Arpeggios::default();
    bank.patterns[3] = Pattern::default()
        .with(
            Lane::Trigger,
            Steps::new(Lane::Trigger, &[NOTE, REST, NOTE, TIE]).expect("a rhythm"),
        )
        .with(
            Lane::Velocity,
            Steps::new(Lane::Velocity, &[127, 64, 32]).expect("accents"),
        )
        .with(
            Lane::Octave,
            Steps::new(Lane::Octave, &[0, 0, 1]).expect("octaves"),
        );
    stage.set_patterns(bank);
    let params = arp(&[
        (s(seq::ARP_PATTERN), 4.0),
        (s(seq::ARP_VELOCITY_MODE), 2.0),
        (s(seq::ARP_GATE), 50.0),
    ]);
    let out = run(
        &mut stage,
        &params,
        &chord(0, 200_000, &[60]),
        48_000,
        128,
        &steady,
    );
    let played: Vec<(u64, u8, f32)> = out
        .iter()
        .filter_map(|(frame, event)| match event {
            NoteEvent::On { note, velocity, .. } => Some((*frame, *note, *velocity)),
            _ => None,
        })
        .collect();
    // Steps 0, 2, 4, 6 sound: the three-step velocity lane and the three-step octave lane run
    // against the four-step rhythm — step 2 an octave up at 32, step 4 at 64.
    assert_eq!(played[0].0, 0);
    assert_eq!(played[1].0, 12_000);
    assert_eq!(played[2].0, 24_000);
    assert_eq!(
        played.iter().map(|p| p.1).take(4).collect::<Vec<_>>(),
        [60, 72, 60, 60]
    );
    assert!((played[0].2 - 1.0).abs() < 1e-6);
    assert!((played[1].2 - 32.0 / 127.0).abs() < 1e-6);
    assert!((played[2].2 - 64.0 / 127.0).abs() < 1e-6);
    // Step 2 is tied through step 3: it sounds a step and a half (6,000 + 3,000 frames).
    let off_of = |from: u64| {
        out.iter()
            .find(|(frame, e)| *frame > from && matches!(e, NoteEvent::Off { .. }))
            .map(|(frame, _)| *frame)
    };
    assert_eq!(off_of(0), Some(3_000));
    assert_eq!(off_of(12_000), Some(21_000));
}

#[test]
fn latch_keeps_the_chord_until_a_new_one_and_all_off_lets_everything_go() {
    let script = vec![
        on(0, 60, 0.8),
        on(0, 67, 0.8),
        off(1_000, 60),
        off(1_000, 67),
        on(30_000, 62, 0.8),
        off(31_000, 62),
        (60_000, NoteEvent::AllOff),
    ];
    let mut stage = NoteSequencer::default();
    let out = run(
        &mut stage,
        &arp(&[(s(seq::ARP_LATCH), 1.0)]),
        &script,
        72_000,
        333,
        &steady,
    );
    let played = ons(&out);
    // The latched chord plays on after its keys went up…
    assert!(played
        .iter()
        .any(|(frame, note)| *frame > 10_000 && *note == 67));
    // …until a new chord replaces it.
    assert!(played
        .iter()
        .filter(|(frame, _)| *frame >= 30_000)
        .all(|(_, note)| *note == 62));
    // After the all-off, nothing.
    assert!(played.iter().all(|(frame, _)| *frame < 60_000));
    assert_balanced(&out);
}

#[test]
fn chance_and_the_random_orders_come_from_the_seed() {
    let script = chord(0, 500_000, &[60, 62, 64, 65, 67]);
    let play = |seed: u64| {
        let mut stage = NoteSequencer::default();
        let transport = move |frame: u64| Transport {
            seed,
            ..steady(frame)
        };
        let params = arp(&[(s(seq::ARP_MODE), 8.0), (s(seq::ARP_CHANCE), 60.0)]);
        notes(&run(&mut stage, &params, &script, 240_000, 256, &transport))
    };
    let (a, b, c) = (play(1), play(1), play(2));
    assert_eq!(a, b, "a seed replays");
    assert_ne!(a, c, "another seed plays another line");
    // About six in ten of forty steps sound.
    assert!((15..=33).contains(&a.len()), "{}", a.len());
}

#[test]
fn velocity_moves_toward_its_target_and_a_fixed_one_holds() {
    let script = chord(0, 500_000, &[60]);
    let velocities = |mode: f64| -> Vec<f32> {
        let mut stage = NoteSequencer::default();
        let params = arp(&[
            (s(seq::ARP_VELOCITY_MODE), mode),
            (s(seq::ARP_VELOCITY), 20.0),
            (s(seq::ARP_VELOCITY_GLIDE), 50.0),
        ]);
        run(&mut stage, &params, &script, 30_000, 256, &steady)
            .iter()
            .filter_map(|(_, e)| match e {
                NoteEvent::On { velocity, .. } => Some(*velocity),
                _ => None,
            })
            .collect()
    };
    let toward = velocities(4.0);
    assert!((toward[0] - 0.8).abs() < 1e-6);
    assert!((toward[1] - 0.5).abs() < 1e-6);
    assert!((toward[2] - 0.35).abs() < 1e-6);
    assert!(velocities(1.0).iter().all(|v| (v - 0.2).abs() < 1e-6));
    assert!(velocities(0.0).iter().all(|v| (v - 0.8).abs() < 1e-6));
}

#[test]
fn swing_pushes_every_second_sixteenth_late() {
    let mut stage = NoteSequencer::default();
    let params = arp(&[
        (s(seq::ARP_RESTART), 0.0),
        (t(tuning::SWING), 50.0),
        (t(tuning::SWING_GRID), 1.0),
    ]);
    let out = run(
        &mut stage,
        &params,
        &chord(0, 100_000, &[60]),
        30_000,
        256,
        &steady,
    );
    let frames: Vec<u64> = ons(&out).into_iter().map(|(frame, _)| frame).collect();
    assert_eq!(&frames[..4], [0, 9_000, 12_000, 21_000]);
}

#[test]
fn the_arp_takes_only_its_keys_and_velocities_and_the_rest_play_as_they_are() {
    let params = arp(&[
        (s(seq::ARP_KEY_LOW), 60.0),
        (s(seq::ARP_VELOCITY_LOW), 50.0),
    ]);
    let script = vec![
        on(0, 48, 0.8), // below the range: plays as it is
        on(0, 64, 0.2), // too soft: plays as it is
        on(0, 67, 0.8), // the arpeggiator's
        off(20_000, 48),
        off(20_000, 64),
        off(20_000, 67),
    ];
    let mut stage = NoteSequencer::default();
    let out = run(&mut stage, &params, &script, 24_000, 512, &steady);
    let played = ons(&out);
    assert!(played.contains(&(0, 48)));
    assert!(played.contains(&(0, 64)));
    assert_eq!(played.iter().filter(|(_, note)| *note == 48).count(), 1);
    assert!(played.iter().filter(|(_, note)| *note == 67).count() >= 3);
    assert_balanced(&out);
}

#[test]
fn the_keyboard_transposes_snaps_and_lets_go_of_what_it_started() {
    let params = controls(&[
        (t(tuning::TRANSPOSE), 2.0),
        (t(tuning::SCALE), 0.0), // C major
        (t(tuning::ROOT), 0.0),
    ]);
    let script = vec![
        on(0, 60, 0.8), // +2 → D
        on(1, 64, 0.8), // +2 → F#, snapped up to G
        (
            2,
            NoteEvent::Pressure {
                note: 64,
                amount: 0.5,
            },
        ),
        off(5, 60),
        off(6, 64),
    ];
    let mut stage = NoteSequencer::default();
    let out = run(&mut stage, &params, &script, 16, 16, &steady);
    assert_eq!(notes(&out), [62, 67]);
    assert!(out.contains(&(
        2,
        NoteEvent::Pressure {
            note: 67,
            amount: 0.5
        }
    )));
    // The transpose moved while a key was down: it still lets go of the note it started.
    let mut moved = params.clone();
    let mut stage = NoteSequencer::default();
    let first = run(&mut stage, &params, &[on(0, 60, 0.8)], 8, 8, &steady);
    assert_eq!(notes(&first), [62]);
    moved[t(tuning::TRANSPOSE)] = 7.0;
    let later = run(&mut stage, &moved, &[off(0, 60)], 8, 8, &steady);
    assert!(later.contains(&(
        0,
        NoteEvent::Off {
            note: 62,
            release_scale: 1.0
        }
    )));
    // Snapping only the pattern notes leaves the played ones alone.
    let pattern_only = controls(&[(t(tuning::SCALE), 0.0), (t(tuning::SCALE_SNAP), 2.0)]);
    let mut stage = NoteSequencer::default();
    assert_eq!(
        notes(&run(
            &mut stage,
            &pattern_only,
            &[on(0, 61, 0.8)],
            8,
            8,
            &steady
        )),
        [61]
    );
}

/// A one-bar clip: C at the start, E on beat two, G on beat three, each an eighth long.
fn bar_clip() -> Clips {
    let note = |beat: u16, pitch| ClipNote {
        start: beat * TICKS_PER_BEAT,
        length: TICKS_PER_BEAT / 2,
        pitch,
        velocity: 100,
    };
    let mut bank = Clips::default();
    bank.clips[0] = Clip::new(
        4 * TICKS_PER_BEAT,
        vec![note(0, 60), note(1, 64), note(2, 67)],
    )
    .expect("a clip");
    bank.clips[5] = Clip::new(TICKS_PER_BEAT, vec![note(0, 72)]).expect("a clip");
    bank
}

/// The clip sequencer on, with `changes`.
fn clip_controls(changes: &[(usize, f64)]) -> Vec<f64> {
    let mut all = vec![(s(seq::CLIPS), 1.0)];
    all.extend_from_slice(changes);
    controls(&all)
}

#[test]
fn a_clip_plays_moved_by_its_key_on_the_song_grid_and_loops() {
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    // Key D4 (62): two above the root, at frame 1,000.
    let script = vec![on(1_000, 62, 1.0), off(200_000, 62)];
    for block in [64, 333] {
        let mut stage = stage.clone();
        let out = run(
            &mut stage,
            &clip_controls(&[]),
            &script,
            210_000,
            block,
            &steady,
        );
        let played = ons(&out);
        assert_eq!(
            &played[..4],
            [(1_000, 62), (25_000, 66), (49_000, 69), (97_000, 62)],
            "block {block}"
        );
        // Each note an eighth (12,000 frames).
        assert!(out.contains(&(
            13_000,
            NoteEvent::Off {
                note: 62,
                release_scale: 1.0
            }
        )));
        assert_balanced(&out);
    }
    // A launch on the next beat; played once (no loop); a half-speed rate.
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    let params = clip_controls(&[
        (s(seq::CLIP_LAUNCH), 3.0),
        (s(seq::CLIP_LOOP), 0.0),
        (s(seq::CLIP_RATE), 1.0),
    ]);
    let out = run(&mut stage, &params, &script, 400_000, 256, &steady);
    assert_eq!(ons(&out), [(24_000, 62), (72_000, 66), (120_000, 69)]);
    assert_balanced(&out);
}

#[test]
fn a_clip_swings_with_the_keyboard_and_starts_on_its_key() {
    let note = |start, pitch| ClipNote {
        start,
        length: 6,
        pitch,
        velocity: 100,
    };
    let mut bank = Clips::default();
    bank.clips[0] = Clip::new(
        TICKS_PER_BEAT,
        vec![note(0, 60), note(24, 62), note(48, 64), note(72, 65)],
    )
    .expect("a clip");
    let params = clip_controls(&[(t(tuning::SWING), 50.0)]);
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bank.clone()));
    let out = run(
        &mut stage,
        &params,
        &[on(0, 60, 1.0), off(30_000, 60)],
        30_512,
        128,
        &steady,
    );
    assert_eq!(
        &ons(&out)[..5],
        [
            (0, 60),
            (9_000, 62),
            (12_000, 64),
            (21_000, 65),
            (24_000, 60)
        ]
    );
    assert_balanced(&out);
    // A key struck between the lines: the clip's first note on the key, to the sample.
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bank));
    let out = run(
        &mut stage,
        &params,
        &[on(7_000, 60, 1.0)],
        8_000,
        128,
        &steady,
    );
    assert_eq!(ons(&out)[0], (7_000, 60));
}

#[test]
fn a_released_key_stops_its_clip_unless_asked_not_to_and_poly_plays_one_per_key() {
    let script = vec![on(0, 60, 1.0), off(30_000, 60)];
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    let stopped = run(
        &mut stage,
        &clip_controls(&[]),
        &script,
        100_000,
        512,
        &steady,
    );
    assert_eq!(notes(&stopped), [60, 64]);
    assert_balanced(&stopped);
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    let carried = run(
        &mut stage,
        &clip_controls(&[(s(seq::CLIP_STOPS), 0.0)]),
        &script,
        100_000,
        512,
        &steady,
    );
    assert_eq!(notes(&carried), [60, 64, 67, 60]);
    // Poly: two keys, two clips.
    let both = vec![
        on(0, 60, 1.0),
        on(0, 67, 1.0),
        off(30_000, 60),
        off(30_000, 67),
    ];
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    let poly = run(
        &mut stage,
        &clip_controls(&[(s(seq::CLIP_POLYPHONY), 1.0)]),
        &both,
        30_512,
        512,
        &steady,
    );
    let mut played = notes(&poly);
    played.sort_unstable();
    assert_eq!(played, [60, 64, 67, 71]);
    assert_balanced(&poly);
}

#[test]
fn the_key_switch_picks_the_clip_and_sounds_nothing() {
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    // The switch octave C0 (notes 12 to 23): F0 (17) picks clip six.
    let params = clip_controls(&[(s(seq::KEY_SWITCH), 2.0)]);
    let script = vec![
        on(0, 17, 1.0),
        off(10, 17),
        on(100, 60, 1.0),
        off(30_000, 60),
    ];
    let out = run(&mut stage, &params, &script, 30_000, 128, &steady);
    assert_eq!(ons(&out)[0], (100, 72));
    assert!(!notes(&out).contains(&17));
    assert!(!out
        .iter()
        .any(|(_, e)| matches!(e, NoteEvent::Off { note: 17, .. })));
}

#[test]
fn a_random_slice_replays_from_the_same_seed() {
    let mut long = Clips::default();
    let notes_in = (0..16)
        .map(|n| ClipNote {
            start: n * TICKS_PER_BEAT / 2,
            length: 10,
            pitch: 48 + u8::try_from(n).expect("small"),
            velocity: 90,
        })
        .collect();
    long.clips[0] = Clip::new(8 * TICKS_PER_BEAT, notes_in).expect("a clip");
    let play = |seed: u64, playback: f64| {
        let mut stage = NoteSequencer::default();
        drop(stage.set_clips(long.clone()));
        let transport = move |frame: u64| Transport {
            seed,
            ..steady(frame)
        };
        notes(&run(
            &mut stage,
            &clip_controls(&[(s(seq::CLIP_PLAYBACK), playback)]),
            &[on(0, 60, 1.0), off(400_000, 60)],
            400_000,
            256,
            &transport,
        ))
    };
    assert_eq!(play(3, 1.0), play(3, 1.0));
    assert_ne!(play(3, 1.0), play(4, 1.0));
    assert_ne!(play(3, 1.0), play(3, 0.0));
    assert_eq!(play(3, 2.0), play(3, 2.0));
}

#[test]
fn a_clip_can_be_arpeggiated_and_everything_is_let_up() {
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    let params = controls(&[
        (s(seq::CLIPS), 1.0),
        (s(seq::ARP), 1.0),
        (s(seq::ARP_RATE), 13.0), // thirty-seconds
        (s(seq::ARP_OCTAVES), 2.0),
    ]);
    let out = run(
        &mut stage,
        &params,
        &[on(0, 60, 1.0), off(90_000, 60)],
        120_000,
        200,
        &steady,
    );
    let played = notes(&out);
    assert!(played.contains(&60) && played.contains(&72) && played.contains(&76));
    assert_balanced(&out);
    // Switched off mid-note, both let everything up.
    let mut stage = NoteSequencer::default();
    drop(stage.set_clips(bar_clip()));
    let mut out = run(&mut stage, &params, &[on(0, 60, 1.0)], 7_000, 200, &steady);
    let quiet = controls(&[]);
    out.extend(run(&mut stage, &quiet, &[off(0, 60)], 10, 10, &steady));
    assert_balanced(&out);
}

#[test]
fn a_long_busy_run_never_strands_a_note() {
    // Every order, latch on and off, chance, ties: a hundred keys over a minute.
    let mut bank = Arpeggios::default();
    bank.patterns[0] = Pattern::default().with(
        Lane::Trigger,
        Steps::new(Lane::Trigger, &[NOTE, TIE, REST, NOTE, NOTE]).expect("a rhythm"),
    );
    let mut script = Vec::new();
    let mut seed = 0x5EED_u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        seed >> 33
    };
    for key in 0..100_u64 {
        let note = 40 + u8::try_from(next() % 40).expect("small");
        let start = key * 28_000 + next() % 10_000;
        script.push(on(start, note, 0.7));
        script.push(off(start + 5_000 + next() % 40_000, note));
    }
    script.sort_by_key(|(frame, _)| *frame);
    for mode in 0..16 {
        let mut stage = NoteSequencer::default();
        stage.set_patterns(bank);
        drop(stage.set_clips(bar_clip()));
        let params = controls(&[
            (s(seq::ARP), 1.0),
            (s(seq::CLIPS), f64::from(u8::from(mode % 3 == 0))),
            (s(seq::CLIP_KEY_HIGH), 59.0),
            (s(seq::ARP_MODE), f64::from(mode)),
            (s(seq::ARP_CHANCE), 80.0),
            (s(seq::ARP_GATE), 150.0),
            (s(seq::ARP_RATE), 12.0),
        ]);
        let out = run(&mut stage, &params, &script, 3_000_000, 480, &steady);
        assert_balanced(&out);
    }
}
