//! ⛔ `Wavelyne Grain Layers`, held to what TASK-464–466 say it does.

use std::sync::Arc;

use super::*;
use crate::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use crate::registry;

const RATE: f64 = 48_000.0;

/// A sine in a sample, `seconds` long at `rate`.
fn sine(freq: f64, seconds: f64, rate: f64) -> Arc<SampleData> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * rate) as usize;
    let lane: Vec<f32> = (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let value = (0.7 * (core::f64::consts::TAU * freq * n as f64 / rate).sin()) as f32;
            value
        })
        .collect();
    Arc::new(SampleData::from_lanes(lane.clone(), lane, rate))
}

/// The device with `set` over its defaults, prepared at [`RATE`].
fn device(set: &[(usize, f64)]) -> GrainLayers {
    let spec = registry::find("grain_layers").expect("on the roster");
    let mut device = GrainLayers::new(spec);
    for (index, value) in set {
        device.set_param(*index, *value);
    }
    device.prepare(RATE, 512);
    device
}

/// Renders `frames` in blocks of `block`, the notes at their absolute frames; both lanes.
fn play(
    device: &mut GrainLayers,
    notes: &[(usize, NoteMessage)],
    frames: usize,
    block: usize,
    seed: u64,
) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        let these: Vec<TimedNote> = notes
            .iter()
            .filter(|(frame, _)| (at..at + take).contains(frame))
            .map(|(frame, message)| TimedNote {
                frame: u32::try_from(frame - at).expect("fits"),
                message: *message,
            })
            .collect();
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &these,
                context: Context {
                    sample_rate: RATE,
                    rolling: true,
                    seed,
                    ..Context::default()
                },
            };
            device.process(&mut frame);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (left, right)
}

fn rms(lane: &[f64]) -> f64 {
    if lane.is_empty() {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = lane.len() as f64;
    (lane.iter().map(|x| x * x).sum::<f64>() / count).sqrt()
}

/// A rich bed of three layers, for the tests that only need sound.
fn bed() -> GrainLayers {
    let mut device = device(&[(layer(0, c::L_JITTER), 40.0), (layer(1, c::L_SPRAY), 60.0)]);
    device.load_sample(0, Some(sine(220.0, 2.0, RATE)));
    device.load_sample(1, Some(sine(330.0, 2.0, 44_100.0)));
    device.load_sample(2, Some(sine(495.0, 2.0, RATE)));
    device
}

#[test]
fn a_seeded_render_is_the_same_twice_and_another_seed_is_not() {
    // ⛔ TASK-464's Verify: determinism with a seed.
    let notes = [
        (0, NoteMessage::on(60, 0.8)),
        (2_000, NoteMessage::on(67, 0.6)),
        (40_000, NoteMessage::off(60)),
        (60_000, NoteMessage::off(67)),
    ];
    let first = play(&mut bed(), &notes, 72_000, 256, 7);
    let again = play(&mut bed(), &notes, 72_000, 256, 7);
    assert!(
        rms(&first.0) > 1e-3,
        "it made no sound to compare: {}",
        rms(&first.0)
    );
    assert_eq!(first, again, "one seed rendered two different takes");
    let other = play(&mut bed(), &notes, 72_000, 256, 8);
    assert_ne!(first, other, "another seed rendered the same take");
    // ⚠ And its own Seed moves it as the project's does.
    let mut own = bed();
    own.set_param(c::SEED, 3.0);
    assert_ne!(first, play(&mut own, &notes, 72_000, 256, 7));
}

/// The frequency of `lane` over `range`, from its rising zero crossings, interpolated.
fn frequency(lane: &[f64], range: core::ops::Range<usize>) -> f64 {
    let mut crossings = Vec::new();
    for n in range.start + 1..range.end {
        let (a, b) = (lane[n - 1], lane[n]);
        if a < 0.0 && b >= 0.0 {
            #[allow(clippy::cast_precision_loss)]
            let at = (n - 1) as f64 + a / (a - b);
            crossings.push(at);
        }
    }
    assert!(crossings.len() > 20, "only {} crossings", crossings.len());
    #[allow(clippy::cast_precision_loss)]
    let cycles = (crossings.len() - 1) as f64;
    let span = crossings[crossings.len() - 1] - crossings[0];
    RATE * cycles / span
}

#[test]
fn a_grains_pitch_is_its_note_to_the_cent_at_any_scan_speed() {
    // ⛔ TASK-464's Verify: pitch and time apart. One long grain at a time, flat in its middle
    // (Tukey), read at the note's ratio whatever the scan pointer is doing — in all three tiers,
    // up and down, and from a file at another rate.
    let cent = 2.0f64.powf(1.0 / 1_200.0) - 1.0;
    for (tier, source_rate) in [
        (0.0, RATE),
        (1.0, RATE),
        (2.0, RATE),
        (1.0, 44_100.0),
        (2.0, 44_100.0),
    ] {
        for semitones in [-12.0_f64, 0.0, 7.0, 24.0] {
            for speed in [-4.0, -1.0, 0.0, 0.25, 1.0, 2.0, 4.0] {
                let mut grains = device(&[
                    (c::QUALITY, tier),
                    (c::WINDOW, 1.0),
                    (c::SCAN_SPEED, speed),
                    (layer(0, c::L_SIZE), 400.0),
                    (layer(0, c::L_DENSITY), 1.0),
                    (layer(0, c::L_JITTER), 0.0),
                    (layer(0, c::L_SPRAY), 0.0),
                ]);
                grains.load_sample(0, Some(sine(440.0, 3.0, source_rate)));
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let note = (60.0 + semitones) as u8;
                let (left, _) = play(
                    &mut grains,
                    &[(0, NoteMessage::on(note, 0.8))],
                    19_200,
                    128,
                    1,
                );
                let heard = frequency(&left, 6_000..13_000);
                let wanted = 440.0 * (semitones / 12.0).exp2();
                let off = (heard / wanted - 1.0).abs();
                assert!(
                    off < cent,
                    "tier {tier}, {source_rate} Hz file, {semitones:+} st at scan {speed}: \
                     {heard:.4} Hz for {wanted:.4} ({:.3} cents off)",
                    off / cent
                );
            }
        }
    }
}

#[test]
fn the_grain_cap_holds_and_sheds_rather_than_growing() {
    // ⛔ FR-022: a full pool sheds new grains — never a grain past the cap, never a reallocation.
    let mut set = vec![(c::GRAIN_CAP, 32.0), (c::KERNEL_WIDTH, 100.0)];
    for index in 0..LAYERS {
        set.push((layer(index, c::L_DENSITY), 400.0));
        set.push((layer(index, c::L_SIZE), 500.0));
    }
    let mut busy = device(&set);
    for index in 0..LAYERS {
        busy.load_sample(index, Some(sine(110.0 * (index + 1) as f64, 1.0, RATE)));
    }
    let capacity = busy.grains.capacity();
    let notes: Vec<(usize, NoteMessage)> = (0..16)
        .map(|n| (n * 10, NoteMessage::on(48 + n as u8, 0.9)))
        .collect();
    let mut at = 0;
    while at < 24_000 {
        let these: Vec<(usize, NoteMessage)> = notes
            .iter()
            .filter(|(f, _)| *f >= at && *f < at + 512)
            .map(|(f, m)| (f - at, *m))
            .collect();
        play(&mut busy, &these, 512, 512, 0);
        assert!(
            busy.grains.len() <= 32,
            "{} grains sounding under a cap of 32",
            busy.grains.len()
        );
        at += 512;
    }
    assert_eq!(busy.grains.capacity(), capacity, "the pool grew");
    assert!(
        busy.counts.shed > 0,
        "sixteen notes on eight dense layers shed nothing"
    );
}

#[test]
fn a_layer_far_from_the_drill_emits_almost_no_grains() {
    // ⛔ FR-007's acceptance: the drill centred on layer 3, its kernel narrow, the weight shaping
    // the density — the other layers emit under 1 % of the grains.
    let mut set = vec![
        (c::KERNEL_WIDTH, 2.0),
        (c::WEIGHT_TO, 1.0),
        (c::DRILL, 2.5 / 6.0 * 100.0),
    ];
    for index in 0..6 {
        set.push((layer(index, c::L_DENSITY), 100.0));
    }
    let mut column = device(&set);
    for index in 0..6 {
        column.load_sample(index, Some(sine(110.0, 1.0, RATE)));
    }
    play(
        &mut column,
        &[(0, NoteMessage::on(60, 0.8))],
        96_000,
        256,
        0,
    );
    let total: u64 = column.counts.sown.iter().sum();
    let others: u64 = column
        .counts
        .sown
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 2)
        .map(|(_, n)| n)
        .sum();
    assert!(total > 100, "only {total} grains");
    #[allow(clippy::cast_precision_loss)]
    let share = others as f64 / total as f64;
    assert!(
        share < 0.01,
        "the other layers emitted {:.2} % of {total} grains ({:?})",
        share * 100.0,
        column.counts.sown
    );
}

#[test]
fn the_drill_jumping_across_six_layers_never_clicks() {
    // ⛔ FR-012's acceptance: at the defaults, a drill thrown from the top layer to the bottom
    // of six moves no sample more than 0.05 of full scale from the one before it.
    let mut column = device(&[]);
    for index in 0..6 {
        column.load_sample(index, Some(sine(110.0 + 22.0 * index as f64, 2.0, RATE)));
    }
    column.set_param(c::DRILL, 0.0);
    let (before, _) = play(
        &mut column,
        &[(0, NoteMessage::on(60, 1.0))],
        24_000,
        128,
        0,
    );
    column.set_param(c::DRILL, 100.0);
    let (after, _) = play(&mut column, &[], 24_000, 128, 0);
    let all: Vec<f64> = before.iter().chain(&after).copied().collect();
    assert!(rms(&all) > 1e-3);
    let worst = all
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f64::max);
    assert!(worst <= 0.05, "the jump stepped {worst:.4} of full scale");
}

#[test]
fn each_note_keeps_its_own_slide_and_a_lone_wheel_moves_every_held_note() {
    // ⛔ TASK-465's expression: the lanes' Mod X before each strike is that strike's own.
    let mut voices = bed();
    let notes = [
        (
            100,
            NoteMessage::Channel(Expression::Modulation { amount: 0.2 }),
        ),
        (100, NoteMessage::on(60, 0.8)),
        (
            100,
            NoteMessage::Channel(Expression::Modulation { amount: 0.9 }),
        ),
        (100, NoteMessage::on(64, 0.8)),
        (
            100,
            NoteMessage::Channel(Expression::Pressure { amount: 0.4 }),
        ),
        (100, NoteMessage::on(67, 0.8)),
    ];
    play(&mut voices, &notes, 1_024, 256, 0);
    let slide = |device: &GrainLayers, note: u8| {
        device
            .voices
            .iter()
            .find(|voice| voice.live && voice.note == note)
            .map(|voice| voice.slide)
    };
    let pressure = |device: &GrainLayers, note: u8| {
        device
            .voices
            .iter()
            .find(|voice| voice.live && voice.note == note)
            .map(|voice| voice.pressure)
    };
    assert_eq!(slide(&voices, 60), Some(0.2));
    assert_eq!(slide(&voices, 64), Some(0.9));
    assert_eq!(pressure(&voices, 64), Some(0.0));
    assert_eq!(pressure(&voices, 67), Some(0.4));
    // ⚠ Per note: MPE's three reach their own note alone.
    play(
        &mut voices,
        &[
            (
                10,
                NoteMessage::Timbre {
                    note: 60,
                    amount: -0.5,
                },
            ),
            (
                10,
                NoteMessage::Pressure {
                    note: 64,
                    amount: 0.7,
                },
            ),
            (
                10,
                NoteMessage::Bend {
                    note: 67,
                    semitones: 2.0,
                },
            ),
        ],
        256,
        256,
        0,
    );
    assert_eq!(slide(&voices, 60), Some(-0.5));
    assert_eq!(slide(&voices, 64), Some(0.9));
    assert_eq!(pressure(&voices, 64), Some(0.7));
    let bent = voices
        .voices
        .iter()
        .find(|voice| voice.live && voice.note == 67)
        .map(|voice| voice.bend);
    assert_eq!(bent, Some(2.0));
    // ⚠ A wheel moved on its own moves every held note.
    play(
        &mut voices,
        &[(
            5,
            NoteMessage::Channel(Expression::Modulation { amount: 0.5 }),
        )],
        256,
        256,
        0,
    );
    for note in [60, 64, 67] {
        assert_eq!(slide(&voices, note), Some(0.5), "note {note}");
    }
}

#[test]
fn a_notes_own_mod_x_is_its_strike_and_never_its_neighbours() {
    // ⛔ TASK-437T: the roll's Mod X and Mod Y as a note's own timbre and pressure, sent just
    // after its strike at its frame (`wavelyne_app::playback`) — solved INTO the strike (the
    // drill already where its first grains come from, before the next tick), and reaching no
    // other note struck on the same frame.
    let mut set = vec![
        (c::KERNEL_WIDTH, 2.0),
        (c::WEIGHT_TO, 1.0),
        (c::DRILL, 0.0),
        (c::SLIDE_TO_DRILL, 100.0),
    ];
    for index in 0..4 {
        set.push((layer(index, c::L_DENSITY), 60.0));
    }
    let mut column = device(&set);
    for index in 0..4 {
        column.load_sample(index, Some(sine(110.0, 1.0, RATE)));
    }
    // ⚠ Frame 100 is frame 4 of the tick from 96: the next tick, at 128, is not reached.
    play(
        &mut column,
        &[
            (100, NoteMessage::on(60, 0.8)),
            (
                100,
                NoteMessage::Timbre {
                    note: 60,
                    amount: 0.9,
                },
            ),
            (100, NoteMessage::on(64, 0.8)),
            (
                100,
                NoteMessage::Pressure {
                    note: 64,
                    amount: 0.4,
                },
            ),
        ],
        104,
        104,
        0,
    );
    let voice = |note: u8| {
        column
            .voices
            .iter()
            .find(|voice| voice.live && voice.note == note)
            .copied()
            .expect("sounding")
    };
    assert_eq!((voice(60).slide, voice(64).slide), (0.9, 0.0));
    assert_eq!((voice(60).pressure, voice(64).pressure), (0.0, 0.4));
    assert_eq!(
        (voice(60).dominant, voice(64).dominant),
        (Some(3), Some(0)),
        "⛔ a note's own slide was not solved into its strike, or reached its neighbour"
    );
}

#[test]
fn a_notes_slide_moves_where_its_grains_come_from() {
    // ⛔ Slide to drill: one note's slide lands its drill on another layer, and that layer's
    // grains are the ones heard.
    let mut set = vec![
        (c::KERNEL_WIDTH, 2.0),
        (c::WEIGHT_TO, 1.0),
        (c::DRILL, 0.0),
        (c::SLIDE_TO_DRILL, 100.0),
    ];
    for index in 0..4 {
        set.push((layer(index, c::L_DENSITY), 60.0));
    }
    let mut column = device(&set);
    for index in 0..4 {
        column.load_sample(index, Some(sine(110.0, 1.0, RATE)));
    }
    play(
        &mut column,
        &[
            (
                0,
                NoteMessage::Channel(Expression::Modulation { amount: 0.9 }),
            ),
            (0, NoteMessage::on(60, 0.8)),
        ],
        48_000,
        256,
        0,
    );
    let total: u64 = column.counts.sown.iter().sum();
    assert!(
        column.counts.sown[3] * 10 > total * 9,
        "the slide did not reach the bottom layer: {:?}",
        column.counts.sown
    );
}

#[test]
fn erosion_wears_the_column_away_and_a_reset_deposits_it_again() {
    // ⛔ FR-008: a pure function of its clock — the whole column worn in Erosion Time at 100 %
    // and hardness one, then silence; a reset (the transport's start) lays it down again.
    let mut worn = bed();
    worn.set_param(c::EROSION, 100.0);
    worn.set_param(c::EROSION_TIME, 1.0);
    worn.set_param(c::RELEASE, 10.0);
    let (left, _) = play(&mut worn, &[(0, NoteMessage::on(60, 0.9))], 120_000, 256, 0);
    let early = rms(&left[4_800..19_200]);
    let late = rms(&left[72_000..120_000]);
    assert!(early > 1e-3, "{early}");
    assert!(late < 1e-6, "a column worn through still sounds: {late}");
    worn.reset();
    let (again, _) = play(&mut worn, &[(0, NoteMessage::on(60, 0.9))], 19_200, 256, 0);
    assert!(rms(&again[4_800..]) > 1e-3);
}

#[test]
fn a_full_pool_sheds_the_same_grains_whatever_the_host_block() {
    // ⛔ `instruments_hold_their_shape` found it (2026-11-04): with the pool full, which new grain
    // is shed must not depend on how the host splits the stream. ▶ The pool counted grains that had
    // ended but were only cleared at the end of a piece (a piece ends at the host's block edges),
    // and dropped a released voice's grains there too — so a 480-frame block shed grains a
    // one-frame block began.
    let notes = [
        (0, NoteMessage::on(60, 0.9)),
        (700, NoteMessage::on(64, 0.8)),
        (1_500, NoteMessage::on(67, 0.7)),
        (9_000, NoteMessage::off(60)),
        (14_000, NoteMessage::off(64)),
        (20_000, NoteMessage::on(72, 0.9)),
    ];
    let full = || {
        let mut set = vec![
            (c::GRAIN_CAP, 16.0),
            (c::KERNEL_WIDTH, 100.0),
            (c::RELEASE, 40.0),
        ];
        for index in 0..LAYERS {
            set.push((layer(index, c::L_DENSITY), 120.0));
            set.push((layer(index, c::L_SIZE), 90.0));
        }
        let mut busy = device(&set);
        for index in 0..LAYERS {
            busy.load_sample(index, Some(sine(110.0 * (index + 1) as f64, 1.0, RATE)));
        }
        busy
    };
    let (reference, _) = play(&mut full(), &notes, 30_000, 1, 3);
    let peak = reference.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    assert!(peak > 1e-3, "it made no sound: {peak}");
    for block in [7, 37, 128, 480] {
        let mut busy = full();
        let (left, _) = play(&mut busy, &notes, 30_000, block, 3);
        assert!(
            busy.counts.shed > 0,
            "the pool never filled at {block}-frame blocks"
        );
        let worst = left
            .iter()
            .zip(&reference)
            .enumerate()
            .map(|(at, (a, b))| (at, (a - b).abs()))
            .fold(
                (0, 0.0_f64),
                |best, now| if now.1 > best.1 { now } else { best },
            );
        assert!(
            worst.1 <= 1e-9 * peak,
            "{block}-frame blocks differed by {:.3e} (peak {peak:.3}) first worst at frame {}",
            worst.1,
            worst.0
        );
    }
}

#[test]
fn a_stolen_voice_fades_out_rather_than_being_cut() {
    let mut one = bed();
    one.set_param(c::VOICES, 1.0);
    play(
        &mut one,
        &[
            (0, NoteMessage::on(60, 0.8)),
            (2_000, NoteMessage::on(64, 0.8)),
        ],
        2_001,
        64,
        0,
    );
    let first = one
        .voices
        .iter()
        .find(|voice| voice.note == 60)
        .copied()
        .expect("the first voice");
    assert!(
        first.live && first.dying > 0,
        "the first note was cut, not faded"
    );
    play(&mut one, &[], 512, 64, 0);
    assert!(!one
        .voices
        .iter()
        .any(|voice| voice.live && voice.note == 60));
    assert!(one
        .voices
        .iter()
        .any(|voice| voice.live && voice.note == 64));
}

#[test]
fn every_factory_preset_loads_through_its_state_and_sounds() {
    // ⛔ TASK-466: twelve presets, each built from synthesized layers, each heard.
    for preset in &presets::PRESETS {
        let set: Vec<(usize, f64)> = preset.values().into_iter().enumerate().collect();
        let mut factory = device(&set);
        assert!(factory.load_state(&preset.state()), "{}", preset.id);
        assert_eq!(factory.recipe_leaves_out(), Some("factoryLayers"));
        let (left, right) = play(
            &mut factory,
            &[(0, NoteMessage::on(60, 0.8))],
            48_000,
            512,
            0,
        );
        let level = rms(&left).max(rms(&right));
        assert!(
            left.iter().chain(&right).all(|x| x.is_finite()),
            "{}",
            preset.id
        );
        assert!(level > 1e-3, "{} made {level:e}", preset.id);
    }
    // ⚠ A state it cannot read is refused whole, and what it had stays.
    let mut kept = device(&[]);
    assert!(kept.load_state(br#"{"factory":"slate-plucks"}"#));
    assert!(!kept.load_state(br#"{"factory":"no-such-preset"}"#));
    assert!(!kept.load_state(b"not json"));
    assert_eq!(
        kept.factory.as_ref().map(|set| set.preset.id),
        Some("slate-plucks")
    );
    assert!(kept.load_state(b"{}"));
    assert!(kept.factory.is_none());
    assert_eq!(kept.recipe_leaves_out(), None);
}

#[test]
fn a_sample_of_its_own_is_heard_over_the_presets_layer() {
    let preset = presets::find("deep-time").expect("a preset");
    let mut both = device(&[]);
    assert!(both.load_state(&preset.state()));
    both.load_sample(1, Some(sine(1_000.0, 1.0, RATE)));
    let own = both.own[1].as_ref().map(|data| Arc::as_ptr(data.source()));
    let heard = GrainLayers::data(&both.own, both.factory.as_ref(), 1)
        .map(|data| data.source().as_ref() as *const SampleData);
    assert_eq!(own, heard);
    assert!(GrainLayers::data(&both.own, both.factory.as_ref(), 0).is_some());
    assert!(GrainLayers::data(&both.own, None, 0).is_none());
}

#[test]
fn the_budget_counts_what_a_layer_holds() {
    // ⛔ FR-021: the bytes the face shows are the bytes the levels take.
    for frames in [2_usize, 1_001, 48_000, 96_003] {
        #[allow(clippy::cast_precision_loss)]
        let data = grain::LayerData::build(sine(220.0, frames as f64 / RATE, RATE));
        assert_eq!(data.bytes(), bytes_for(data.frames() as u64), "{frames}");
    }
    // ⚠ One second at 48 kHz: 48,000 frames and four levels of 24,000, 12,000, 6,000 and 3,000,
    // two lanes of four bytes each.
    assert_eq!(bytes_for(48_000), 93_000 * 8);
    // ⚠ A two-minute stereo file at 48 kHz is under a ninth of the budget.
    assert!(bytes_for(120 * 48_000) * 9 < MAX_BYTES);
}

/// Where the face's port of the column reads its answers from.
fn fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/components/devices/grainlayers/section.fixture.json")
}

/// One case of the fixture: the settings changed, the layers present, the seconds and the beats.
type FixtureCase = (Vec<(usize, f64)>, [bool; LAYERS], f64, f64);

/// The settings the fixture holds the column at.
fn fixture_cases() -> Vec<FixtureCase> {
    let some = [true, true, false, true, true, true, false, false];
    vec![
        (vec![], [true; LAYERS], 0.0, 0.0),
        (
            vec![(c::DRILL, 70.0), (c::KERNEL, 1.0), (c::KERNEL_WIDTH, 40.0)],
            some,
            0.0,
            0.0,
        ),
        (
            vec![
                (c::EROSION, 80.0),
                (c::EROSION_TIME, 10.0),
                (layer(0, c::L_HARDNESS), 3.0),
            ],
            [true; LAYERS],
            4.5,
            0.0,
        ),
        (
            vec![
                (c::EROSION, 100.0),
                (c::EROSION_CLOCK, 1.0),
                (c::EROSION_BARS, 4.0),
            ],
            some,
            0.0,
            9.0,
        ),
        (
            vec![
                (c::FOLD, 100.0),
                (c::FOLD_COUNT, 3.0),
                (c::DRILL, 40.0),
                (c::KERNEL, 2.0),
            ],
            [true; LAYERS],
            0.0,
            0.0,
        ),
        (
            vec![
                (c::FAULT, 30.0),
                (c::THROW, -45.0),
                (c::DRILL, 60.0),
                (c::NORMALISE, 1.0),
            ],
            some,
            0.0,
            0.0,
        ),
        (
            vec![
                (c::UPLIFT, 35.0),
                (c::UPLIFT_RATE, 5.0),
                (c::SHARPNESS, 70.0),
                (c::KERNEL, 3.0),
            ],
            [true; LAYERS],
            2.0,
            0.0,
        ),
        (
            vec![
                (c::NORMALISE, 2.0),
                (layer(2, c::L_THICKNESS), 3.0),
                (layer(4, c::L_THICKNESS), 0.2),
            ],
            [true; LAYERS],
            0.0,
            0.0,
        ),
        (vec![], [false; LAYERS], 0.0, 0.0),
    ]
}

#[test]
fn the_faces_column_is_the_one_a_voice_is_solved_with() {
    // ⛔ "When two pieces of code can answer the same question, add a test that they agree": the
    // face draws the column in TypeScript (`grainlayers/section.ts`); this writes what Rust
    // answers for each case, and `section.test.ts` holds the port to it. ⚠ The file is checked
    // here too, so a change to the maths that nobody re-ran the face against is red.
    let cases: Vec<serde_json::Value> = fixture_cases()
        .into_iter()
        .map(|(set, present, seconds, beats)| {
            let mut values: Vec<f64> = c::PARAMS.iter().map(|param| param.default).collect();
            for (index, value) in &set {
                values[*index] = *value;
            }
            let section = section(&values, present, seconds, beats);
            serde_json::json!({
                "values": values,
                "present": present,
                "seconds": seconds,
                "beats": beats,
                "section": section,
            })
        })
        .collect();
    let ids: Vec<&str> = c::PARAMS.iter().map(|param| param.id).collect();
    let written = serde_json::to_string_pretty(&serde_json::json!({ "ids": ids, "cases": cases }))
        .expect("json")
        + "\n";
    let path = fixture_path();
    if std::env::var_os("GRAIN_LAYERS_FIXTURE").is_some() {
        std::fs::write(&path, &written).expect("the fixture is written");
    }
    let held = std::fs::read_to_string(&path).expect("the fixture is in the tree");
    assert_eq!(
        held.replace("\r\n", "\n"),
        written,
        "the column's maths moved: write the fixture again"
    );
}
