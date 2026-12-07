//! ⛔⛔ **THE DRUM MACHINE PLAYS WHAT IT SAYS** — TASK-380 (Freally Handscore's
//! drum machine, merged as an instrument in place of the Pad Grid, `bench`).
//!
//! Render tests, through the device's own door (`registry::build`, the state
//! block, the pads' files), against the kits' own renders sample for sample:
//!
//! - an untouched machine plays its kit — no file needed, as the Pad Grid did;
//! - **a layer chosen by velocity** — the kit's three, and a pad's own ranges;
//! - **round robin** — the kit's two takes in turn, and a pad's layers in turn;
//! - **a choke cuts**, inside its fade;
//! - a note off the grid plays its kit's own sound;
//! - a pad above 0 dB is louder (the Pad Grid held it to 0 dB at full force);
//! - a state block that cannot be one is refused whole;
//! - ⛔ TASK-387's review: a wheel a step off centre and a session at 44.1 kHz
//!   keep every untransposed hit on the native road (R2-1); a layered pad in a
//!   choke group sounds every layer (R2-2); a pad in turn walks each layer's
//!   takes, across its counter's wrap (R2-9, S2-2); and a hat off the grid
//!   chokes only hats off the grid (R2-10).
//! - ⛔ The M3 review's second round: a rebuild from the same files does not
//!   resample them again (F2-2), and a hit under a bent wheel reads its file
//!   once (F2-11).

use std::sync::Arc;
use std::time::Instant;

use wavelyne_dsp::device::{
    Block, Context, Expression, NoteMessage, Place, StockDevice, TimedNote,
};
use wavelyne_dsp::drumkits;
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 128;

/// The machine, at its defaults.
fn machine() -> Box<dyn StockDevice> {
    registry::build("drum_machine", RATE, BLOCK)
        .unwrap_or_else(|| panic!("the drum machine is not built"))
}

/// `frames` of the machine's left lane, with `hits` (frame, note, velocity 0–1;
/// a velocity of zero is the note's release).
fn play(device: &mut dyn StockDevice, hits: &[(usize, u8, f32)], frames: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(frames);
    let mut buffer = vec![0.0_f64; 2 * BLOCK];
    let mut at = 0;
    while at < frames {
        // ⚠ The last block only as long as what is left, so a second call
        // carries on from exactly where this one stopped.
        let len = BLOCK.min(frames - at);
        let notes: Vec<TimedNote> = hits
            .iter()
            .filter(|(frame, ..)| (at..at + len).contains(frame))
            .map(|&(frame, note, velocity)| TimedNote {
                #[allow(clippy::cast_possible_truncation)]
                frame: (frame - at) as u32,
                message: if velocity > 0.0 {
                    NoteMessage::on(note, velocity)
                } else {
                    NoteMessage::off(note)
                },
            })
            .collect();
        buffer.fill(0.0);
        let mut block = Block::split_with_notes(
            &mut buffer[..2 * len],
            &notes,
            Context {
                sample_rate: RATE,
                ..Context::default()
            },
        );
        device.process(&mut block);
        out.extend_from_slice(&buffer[..len]);
        at += len;
    }
    out
}

/// Kit `kit`'s render of the sound `note` plays: velocity layer `layer`, take
/// `robin`.
fn take(kit: usize, note: u8, layer: usize, robin: usize) -> Arc<SampleData> {
    let kit = drumkits::kit(kit).unwrap_or_else(|| panic!("kit {kit} did not render"));
    let sound = kit
        .sound_for(note)
        .unwrap_or_else(|| panic!("the kit has no sound for {note}"));
    Arc::clone(&sound.takes[layer][robin])
}

/// The worst gap between what the machine played from `from` and `expected`
/// scaled by `gain`, over `frames`.
fn gap(played: &[f64], from: usize, expected: &SampleData, gain: f64, frames: usize) -> f64 {
    (0..frames)
        .map(|i| {
            let want = expected
                .lane(0)
                .get(from + i)
                .map_or(0.0, |s| f64::from(*s) * gain);
            (played[from + i] - want).abs()
        })
        .fold(0.0, f64::max)
}

/// ⚠ After the default envelope's 0.5 ms attack.
const SETTLED: usize = 64;

#[test]
fn an_untouched_machine_plays_its_kit() {
    // ⛔ The Pad Grid was silent until a file was dropped on a pad — and no
    // file could reach it in the app. The machine opens on Sub.
    let mut device = machine();
    let played = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    let kick = take(0, 36, 2, 0);
    let worst = gap(&played, SETTLED, &kick, 1.0, 4_000);
    assert!(worst < 1e-6, "the kick is not Sub's kick: {worst}");
    assert!(played[SETTLED..].iter().any(|s| s.abs() > 0.1), "silent");
}

#[test]
fn a_layer_is_chosen_by_velocity() {
    // ⛔ The kit's three layers: soft, medium, hard — louder AND brighter.
    for (velocity, layer) in [(0.2_f32, 0), (0.55, 1), (0.95, 2)] {
        let mut device = machine();
        let played = play(device.as_mut(), &[(0, 38, velocity)], 4_800);
        let snare = take(0, 38, layer, 0);
        let worst = gap(&played, SETTLED, &snare, f64::from(velocity), 4_000);
        assert!(
            worst < 1e-6,
            "at velocity {velocity} the snare was not layer {layer}: {worst}"
        );
    }
    // ⛔ A pad's own ranges: a kick under 64, a snare from 64.
    let mut device = machine();
    let block = br#"{"version":1,"pads":[{"pad":0,"layers":[
        {"sample":{"kind":"own","kit":"floor","sound":"kick"},"velHi":63},
        {"sample":{"kind":"own","kit":"floor","sound":"snare"},"velLo":64}]}]}"#;
    assert!(device.load_state(block), "the block was refused");
    let floor = drumkits::kit(1).expect("Floor");
    let (_, kick) = floor.sound("kick").expect("a kick");
    let (_, snare) = floor.sound("snare").expect("a snare");
    let soft = play(device.as_mut(), &[(0, 36, 0.3)], 4_800);
    let worst = gap(&soft, SETTLED, &kick.takes[0][0], 0.3, 4_000);
    assert!(worst < 1e-6, "soft was not the kick: {worst}");
    device.reset();
    let hard = play(device.as_mut(), &[(0, 36, 0.9)], 4_800);
    let worst = gap(&hard, SETTLED, &snare.takes[2][0], 0.9, 4_000);
    assert!(worst < 1e-6, "hard was not the snare: {worst}");
}

#[test]
fn round_robin_plays_the_takes_in_turn() {
    // ⛔ The kit's two takes, one hit each, so a roll is never one sound.
    let mut device = machine();
    let first = play(device.as_mut(), &[(0, 38, 1.0)], 4_800);
    let second = play(device.as_mut(), &[(0, 38, 1.0)], 4_800);
    assert!(gap(&first, SETTLED, &take(0, 38, 2, 0), 1.0, 4_000) < 1e-6);
    // ⚠ The second hit sounds over the first's tail.
    let tail = play(&mut *machine(), &[(0, 38, 1.0)], 9_600);
    let both: Vec<f64> = second
        .iter()
        .zip(&tail[4_800..])
        .map(|(sum, ring)| sum - ring)
        .collect();
    assert!(
        gap(&both, SETTLED, &take(0, 38, 2, 1), 1.0, 4_000) < 1e-6,
        "the second hit was not the second take: {}",
        gap(&both, SETTLED, &take(0, 38, 2, 1), 1.0, 4_000)
    );
    // ⛔ A pad's own layers in turn.
    let mut device = machine();
    let block = br#"{"version":1,"pads":[{"pad":0,"roundRobin":true,"layers":[
        {"sample":{"kind":"own","kit":"wire","sound":"kick"}},
        {"sample":{"kind":"own","kit":"wire","sound":"clap"}}]}]}"#;
    assert!(device.load_state(block), "the block was refused");
    let wire = drumkits::kit(3).expect("Wire");
    let (_, kick) = wire.sound("kick").expect("a kick");
    let (_, clap) = wire.sound("clap").expect("a clap");
    let one = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    let two = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    assert!(gap(&one, SETTLED, &kick.takes[2][0], 1.0, 4_000) < 1e-6);
    // ⚠ The first hit's tail, rendered alone, taken off the second.
    let mut alone = machine();
    assert!(alone.load_state(block));
    let tail = play(alone.as_mut(), &[(0, 36, 1.0)], 9_600);
    let second: Vec<f64> = two
        .iter()
        .zip(&tail[4_800..])
        .map(|(sum, ring)| sum - ring)
        .collect();
    // ⚠ **The clap's FIRST take** — TASK-387's R2-9. This read `takes[2][1]`
    // and pinned the defect: the take was the turn modulo two, so with two
    // layers the clap fell on every odd turn and only ever played its second
    // take. Each layer walks its own takes now
    // (`a_pad_in_turn_walks_each_layers_takes_in_turn`): its first turn is
    // its first take.
    assert!(
        gap(&second, SETTLED, &clap.takes[2][0], 1.0, 4_000) < 1e-6,
        "the second hit was not the second layer"
    );
}

#[test]
fn every_pad_reads_the_machines_one_cycle() {
    // ⛔⛔ **One round-robin cycle for the machine, not one a note** (Fable Sounds US 8,404,958
    // B2, to 2028-01-17: a position kept for each note's cycle, moved only by its own note;
    // `devices::robin`, `docs/legal/decisions-2026-12-07.md` § 1). Snare, kick, snare, each rung
    // out: the kick moved the one counter on, so the second snare is step 2 — the snare's first
    // take again (two takes) — where a cycle of its own gave it the second.
    const GAP: usize = 5 * 48_000;
    let mut device = machine();
    let played = play(
        device.as_mut(),
        &[(0, 38, 1.0), (GAP, 36, 1.0), (2 * GAP, 38, 1.0)],
        2 * GAP + 4_800,
    );
    let third = &played[2 * GAP..];
    let first_take = gap(third, SETTLED, &take(0, 38, 2, 0), 1.0, 4_000);
    let second_take = gap(third, SETTLED, &take(0, 38, 2, 1), 1.0, 4_000);
    assert!(
        first_take < 1e-6,
        "the second snare was not step 2's take (off by {first_take:.2e}; the second take: {second_take:.2e})"
    );
}

#[test]
fn a_choke_cuts_inside_its_fade() {
    // ⛔ The open hat rings; the closed hat — here a silent file on its pad,
    // so all that is heard is the open one going — cuts it. The hats choke each
    // other by default, as the kit's do.
    let mut device = machine();
    device.load_sample(6, Some(Arc::new(SampleData::silent(48_000, RATE))));
    let at = 4_800;
    let played = play(device.as_mut(), &[(0, 46, 1.0), (at, 42, 1.0)], 9_600);
    let before = played[at - 480..at]
        .iter()
        .fold(0.0_f64, |top, s| top.max(s.abs()));
    assert!(before > 0.01, "the open hat did not ring: {before}");
    // ⚠ The Choke Fade is 5 ms by default: 240 frames, and a frame's grace.
    let after = played[at + 241..]
        .iter()
        .fold(0.0_f64, |top, s| top.max(s.abs()));
    assert!(after < 1e-9, "the open hat rang on past its choke: {after}");
    // ⚠ And with the choke off, it rings on.
    let mut device = machine();
    device.load_sample(6, Some(Arc::new(SampleData::silent(48_000, RATE))));
    device.set_param(3 + 16 + 10, 0.0);
    let played = play(device.as_mut(), &[(0, 46, 1.0), (at, 42, 1.0)], 9_600);
    let after = played[at + 241..at + 1_000]
        .iter()
        .fold(0.0_f64, |top, s| top.max(s.abs()));
    assert!(after > 1e-4, "with no choke the open hat stopped anyway");
}

#[test]
fn a_note_off_the_grid_plays_its_kit() {
    // ⛔ An imported General MIDI part sounds whole, wherever the grid sits.
    let mut device = machine();
    device.set_param(0, 60.0);
    let played = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    assert!(gap(&played, SETTLED, &take(0, 36, 2, 0), 1.0, 4_000) < 1e-6);
}

#[test]
fn a_pad_above_unity_is_louder() {
    // ⛔ The Pad Grid put a pad's level in the velocity, held to one: +6 dB was
    // 0 dB at full force.
    let mut device = machine();
    device.set_param(3, 6.0);
    let played = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    let gain = 10.0_f64.powf(6.0 / 20.0);
    assert!(gap(&played, SETTLED, &take(0, 36, 2, 0), gain, 4_000) < 1e-6);
}

#[test]
fn a_block_that_cannot_be_one_is_refused_whole() {
    let mut device = machine();
    let five = br#"{"version":1,"pads":[{"pad":0,"layers":[
        {"sample":{"kind":"slot"}},{"sample":{"kind":"slot"}},{"sample":{"kind":"slot"}},
        {"sample":{"kind":"slot"}},{"sample":{"kind":"slot"}}]}]}"#;
    let unknown = br#"{"version":1,"pads":[{"pad":0,"layers":[
        {"sample":{"kind":"own","kit":"floor","sound":"../etc"}}]}]}"#;
    let past = br#"{"version":1,"pads":[{"pad":16,"layers":[]}]}"#;
    let later = br#"{"version":2,"pads":[]}"#;
    let kit = br#"{"version":1,"kit":"studio"}"#;
    for (block, why) in [
        (&five[..], "five layers"),
        (&unknown[..], "an unknown sound"),
        (&past[..], "a seventeenth pad"),
        (&later[..], "a later version"),
        (&kit[..], "a kit the machine does not play"),
        (&b"not json"[..], "not a block"),
    ] {
        assert!(!device.load_state(block), "{why} was taken");
    }
    // ⚠ Refused, the machine keeps what it had: still Sub's kick.
    let played = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    assert!(gap(&played, SETTLED, &take(0, 36, 2, 0), 1.0, 4_000) < 1e-6);
    // ⚠ And a sound one is taken, its numbers brought into range.
    let wild = br#"{"version":1,"kit":"neon","pads":[{"pad":2,"tune":99,"pan":-7,
        "layers":[{"sample":{"kind":"own","kit":"neon","sound":"snare"},"velLo":0,"velHi":0}]}]}"#;
    assert!(device.load_state(wild));
    assert!(device.load_state(b""), "the empty block is the defaults");
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-387's review of the drum machine (R2-1, R2-2, R2-9, R2-10, S2-2)
// ─────────────────────────────────────────────────────────────────────────────

/// `frames` of `device`'s left lane at `rate`, with `events` at their frames.
fn render(
    device: &mut dyn StockDevice,
    events: &[(usize, NoteMessage)],
    frames: usize,
    rate: f64,
) -> Vec<f64> {
    let mut out = Vec::with_capacity(frames);
    let mut buffer = vec![0.0_f64; 2 * BLOCK];
    let mut at = 0;
    while at < frames {
        let len = BLOCK.min(frames - at);
        let notes: Vec<TimedNote> = events
            .iter()
            .filter(|(frame, _)| (at..at + len).contains(frame))
            .map(|&(frame, message)| TimedNote {
                #[allow(clippy::cast_possible_truncation)]
                frame: (frame - at) as u32,
                message,
            })
            .collect();
        buffer.fill(0.0);
        let mut block = Block::split_with_notes(
            &mut buffer[..2 * len],
            &notes,
            Context {
                sample_rate: rate,
                ..Context::default()
            },
        );
        device.process(&mut block);
        out.extend_from_slice(&buffer[..len]);
        at += len;
    }
    out
}

/// A hit.
fn on(note: u8, velocity: f32) -> NoteMessage {
    NoteMessage::on(note, velocity)
}

/// The wheel at `semitones`.
fn wheel(semitones: f32) -> NoteMessage {
    NoteMessage::Channel(Expression::Bend {
        semitones,
        position: 0.0,
    })
}

/// The worst gap between `played` from `start + skip` and `expected` (its
/// first lane, scaled by `gain`) from `skip`, over `frames`.
fn gap_at(
    played: &[f64],
    start: usize,
    expected: &[(&SampleData, f64)],
    skip: usize,
    frames: usize,
) -> f64 {
    (skip..skip + frames)
        .map(|i| {
            let want: f64 = expected
                .iter()
                .map(|(data, gain)| data.lane(0).get(i).map_or(0.0, |s| f64::from(*s) * gain))
                .sum();
            (played[start + i] - want).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_wheel_a_step_off_centre_plays_the_kit_to_the_bit() {
    // ⛔⛔ **R2-1: a wheel resting one step off centre took every voice off the
    // native road** — a rate of 1.000 014 is a stretched kernel, 37 taps a
    // frame where a whole frame at 1:1 is one. ⚠ The kit, bit for bit, with
    // the wheel a step either side of centre.
    let groove = |bend: Option<f32>| {
        let mut device = machine();
        let mut events: Vec<(usize, NoteMessage)> = bend
            .map(|semitones| (0, wheel(semitones)))
            .into_iter()
            .collect();
        for (at, note) in [36_u8, 38, 42, 46, 39, 37].iter().enumerate() {
            events.push((1 + at * 1_000, on(*note, 0.9)));
        }
        render(device.as_mut(), &events, 9_600, RATE)
    };
    let rest = groove(None);
    assert!(rest.iter().any(|s| s.abs() > 0.1), "silent");
    for semitones in [2.0 / 8_192.0, -2.0 / 8_192.0] {
        let bent = groove(Some(semitones));
        let moved = rest
            .iter()
            .zip(&bent)
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count();
        assert_eq!(
            moved, 0,
            "⛔ a wheel at {semitones} st moved {moved} of 9,600 samples"
        );
    }
}

/// A decaying noise burst, `seconds` long, at `rate` — a producer's own
/// one-shot.
fn burst(rate: f64, seconds: f64, seed: u32) -> Arc<SampleData> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (rate * seconds) as usize;
    let mut x = seed | 1;
    let lane: Vec<f32> = (0..frames)
        .map(|n| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let noise = f64::from(x) / f64::from(u32::MAX) - 0.5;
            #[allow(clippy::cast_precision_loss)]
            let decay = (-(n as f64) / (rate * seconds * 0.25)).exp();
            #[allow(clippy::cast_possible_truncation)]
            let sample = (noise * decay) as f32;
            sample
        })
        .collect();
    Arc::new(SampleData::from_lanes(lane.clone(), lane, rate))
}

/// ⛔ **The busy groove TASK-387's review measured**: four pads struck together
/// every 23 blocks of 128 frames (a sixteenth at 120 BPM), walking the
/// sixteen, the wheel at `bend` from the first block — and, with `files`, each
/// pad holding a producer's own one-shot recorded at that rate. Answers each
/// block's time in seconds, the device built, prepared and loaded before the
/// clock starts.
fn groove(rate: f64, bend: f32, files: Option<f64>, blocks: usize) -> Vec<f64> {
    const GROOVE_BLOCK: usize = 128;
    let mut device = registry::build("drum_machine", rate, GROOVE_BLOCK)
        .unwrap_or_else(|| panic!("the drum machine is not built"));
    if let Some(file_rate) = files {
        for pad in 0..16_u32 {
            device.load_sample(pad as usize, Some(burst(file_rate, 0.6, 0x1357 + pad)));
        }
    }
    device.settle();
    let (mut left, mut right) = (vec![0.0_f64; GROOVE_BLOCK], vec![0.0_f64; GROOVE_BLOCK]);
    let mut times = Vec::with_capacity(blocks);
    let mut cycle = 0_usize;
    for b in 0..blocks {
        let mut notes: Vec<TimedNote> = Vec::new();
        if b == 0 {
            notes.push(TimedNote {
                frame: 0,
                message: wheel(bend),
            });
        }
        if b % 23 == 0 {
            for i in 0..4 {
                #[allow(clippy::cast_possible_truncation)]
                let note = 36 + ((i + cycle) % 16) as u8;
                notes.push(TimedNote {
                    frame: 0,
                    message: on(note, 0.9),
                });
            }
            cycle += 1;
        }
        let context = Context {
            sample_rate: rate,
            rolling: true,
            ..Context::default()
        };
        let mut block = Block {
            lanes: [&mut left[..], &mut right[..]],
            notes: &notes,
            context,
        };
        let start = Instant::now();
        device.process(&mut block);
        times.push(start.elapsed().as_secs_f64());
    }
    times
}

#[test]
fn a_busy_kit_costs_the_same_at_44_1_khz_or_a_step_off_centre() {
    // ⛔⛔ **R2-1's cost, measured against itself.** Before TASK-387 the same
    // groove took 84 µs a block with the wheel at rest at 48 kHz, 3,087 a step
    // off centre, 3,521 at 44.1 kHz (the kits are rendered at 48) and 2,619
    // with every pad holding a 44.1 kHz file: thirty to forty times, every
    // voice reading through the kernel. ⚠ Each against the wheel at rest at
    // 48 kHz in the same run, interleaved and the fastest of three taken, so
    // a busy machine slows both sides; twice is room for its jitter and an
    // order of magnitude under what it was.
    let measured = |rate: f64, bend: f32, files: Option<f64>| -> f64 {
        groove(rate, bend, files, 600)[200..].iter().sum()
    };
    let mut best = [f64::INFINITY; 4];
    for _ in 0..3 {
        for (slot, (rate, bend, files)) in [
            (RATE, 0.0, None),
            (RATE, 2.0 / 8_192.0, None),
            (44_100.0, 0.0, None),
            (RATE, 0.0, Some(44_100.0)),
        ]
        .into_iter()
        .enumerate()
        {
            best[slot] = best[slot].min(measured(rate, bend, files));
        }
    }
    for (slot, what) in [
        (1, "the wheel a step off centre"),
        (2, "a 44.1 kHz session"),
        (3, "a 44.1 kHz file on every pad"),
    ] {
        assert!(
            best[slot] < 2.0 * best[0],
            "⛔ {what} costs {:.1}× the kit at rest at 48 kHz",
            best[slot] / best[0]
        );
    }
}

#[test]
#[ignore = "timing against the real-time budget: run it optimised, on a quiet machine"]
fn a_busy_kit_stays_inside_the_block_at_any_rate_and_a_resting_wheel() {
    // ⛔ **R2-1's ceiling, against the clock** — the review's own bench: 1,125
    // blocks of 128 frames after a second's warm-up, each against what 128
    // frames last at its rate (2,667 µs at 48 kHz, 2,902 at 44.1). ⚠ A tenth
    // of the block on average, and not one block in a hundred over it — a
    // machine's own hiccups are allowed, a road off the native one is not.
    for (rate, bend, files, what) in [
        (RATE, 0.0_f32, None, "the wheel at rest"),
        (RATE, 2.0 / 8_192.0, None, "the wheel a step off centre"),
        (44_100.0, 0.0, None, "a 44.1 kHz session"),
        (RATE, 0.0, Some(44_100.0), "a 44.1 kHz file on every pad"),
    ] {
        let times = groove(rate, bend, files, 1_500);
        let budget = 128.0 / rate;
        let measured = &times[375..];
        #[allow(clippy::cast_precision_loss)]
        let mean = measured.iter().sum::<f64>() / measured.len() as f64;
        let over = measured.iter().filter(|time| **time > budget).count();
        assert!(
            mean < 0.1 * budget && over * 100 <= measured.len(),
            "⛔ {what}: {:.0} µs a block on average against {:.0}, {over} of {} over",
            mean * 1e6,
            budget * 1e6,
            measured.len()
        );
    }
}

/// ⛔⛔ **TASK-384C, the owner's (a): a busy kit BENT stays inside the block** — the wheel 2
/// semitones up (full wheel at the default range) at 48 and 44.1 kHz. Before the ceiling it cost
/// 3,161 µs mean against 2,667, 769 of 1,125 blocks over: the audio dropped out while bending.
/// ⚠ The quietest voices past `BENT_VOICES` fade instead, so the block holds with room to
/// spare, and not one block in a hundred is over.
#[test]
#[ignore = "timing against the real-time budget: run it optimised, on a quiet machine"]
fn a_busy_kit_bent_two_semitones_stays_inside_the_block() {
    for (rate, what) in [(RATE, "48 kHz"), (44_100.0, "44.1 kHz")] {
        let times = groove(rate, 2.0, None, 1_500);
        let budget = 128.0 / rate;
        let measured = &times[375..];
        #[allow(clippy::cast_precision_loss)]
        let mean = measured.iter().sum::<f64>() / measured.len() as f64;
        let over = measured.iter().filter(|time| **time > budget).count();
        assert!(
            mean < 0.75 * budget && over * 100 <= measured.len(),
            "⛔⛔ bent 2 st at {what}: {:.0} µs a block on average against {:.0}, {over} of {} over",
            mean * 1e6,
            budget * 1e6,
            measured.len()
        );
    }
}

#[test]
fn a_layered_pad_in_a_choke_group_sounds_every_layer() {
    // ⛔ **R2-2: each layer choked the one before it.** A pad's layers are its
    // voices and its choke group is theirs, and every layer's note-on choked
    // the group — so a kick-and-snare pad in group 2 played the snare, the
    // kick faded out in 5 ms under it. ⚠ One choke per strike, before its
    // layers sound.
    let mut device = machine();
    let block = br#"{"version":1,"pads":[{"pad":0,"layers":[
        {"sample":{"kind":"own","kit":"floor","sound":"kick"}},
        {"sample":{"kind":"own","kit":"floor","sound":"snare"}}]}]}"#;
    assert!(device.load_state(block), "the block was refused");
    // ⚠ Pad 1's choke: group 2.
    device.set_param(3 + 16, 2.0);
    let played = play(device.as_mut(), &[(0, 36, 1.0)], 4_800);
    let floor = drumkits::kit(1).expect("Floor");
    let (_, kick) = floor.sound("kick").expect("a kick");
    let (_, snare) = floor.sound("snare").expect("a snare");
    let both = [(&*kick.takes[2][0], 1.0), (&*snare.takes[2][0], 1.0)];
    let worst = gap_at(&played, 0, &both, SETTLED, 4_000);
    assert!(
        worst < 1e-6,
        "⛔ the layered pad did not sound both layers: {worst}"
    );
    // ⚠ And the group still chokes: the pad struck again takes both of the
    // first hit's voices away, as a closed hat does an open one. What is left
    // once the fade is over is the second hit alone — its layers' second
    // takes, both.
    let mut fresh = machine();
    assert!(fresh.load_state(block), "the block was refused");
    fresh.set_param(3 + 16, 2.0);
    let again = play(fresh.as_mut(), &[(0, 36, 1.0), (2_400, 36, 1.0)], 7_200);
    let second = [(&*kick.takes[2][1], 1.0), (&*snare.takes[2][1], 1.0)];
    let worst = gap_at(&again, 2_400, &second, 300, 2_000);
    assert!(
        worst < 1e-6,
        "the first hit's layers outlived the choke, or the second's did not both sound: {worst}"
    );
}

/// A pad in turn over `sounds` of the Wire kit, its envelope cut short by its
/// note-off so hits never overlap.
fn in_turn(sounds: &[&str]) -> Box<dyn StockDevice> {
    let layers: Vec<String> = sounds
        .iter()
        .map(|sound| format!(r#"{{"sample":{{"kind":"own","kit":"wire","sound":"{sound}"}}}}"#))
        .collect();
    let block = format!(
        r#"{{"version":1,"pads":[{{"pad":0,"roundRobin":true,"amp":{{"attackMs":0,"releaseMs":1}},"layers":[{}]}}]}}"#,
        layers.join(",")
    );
    let mut device = machine();
    assert!(device.load_state(block.as_bytes()), "the block was refused");
    device
}

#[test]
fn a_pad_in_turn_walks_each_layers_takes_in_turn() {
    // ⛔ **R2-9: a pad in turn with two layers played one take of each, for
    // ever.** The layer was the turn modulo the layers and the take the turn
    // modulo the takes: with two layers, layer 0 fell on every even turn and
    // so always on take 0. ⚠ Each layer walks its own takes: kick 0, clap 0,
    // kick 1, clap 1.
    let mut device = in_turn(&["kick", "clap"]);
    let hits: Vec<(usize, u8, f32)> = (0..4)
        .flat_map(|hit| [(hit * 6_000, 36, 1.0), (hit * 6_000 + 4_800, 36, 0.0)])
        .collect();
    let played = play(device.as_mut(), &hits, 24_000);
    let wire = drumkits::kit(3).expect("Wire");
    let (_, kick) = wire.sound("kick").expect("a kick");
    let (_, clap) = wire.sound("clap").expect("a clap");
    for (hit, (sound, take)) in [(kick, 0), (clap, 0), (kick, 1), (clap, 1)]
        .into_iter()
        .enumerate()
    {
        let worst = gap_at(
            &played,
            hit * 6_000,
            &[(&*sound.takes[2][take], 1.0)],
            SETTLED,
            4_000,
        );
        assert!(
            worst < 1e-6,
            "⛔ hit {} was not {} take {take}: {worst}",
            hit + 1,
            sound.id
        );
    }
}

#[test]
fn a_pad_in_turn_keeps_its_order_across_its_counters_wrap() {
    // ⛔ **S2-2: the turn counter was a `u8` that wrapped at 256**, and 256 is
    // not a multiple of three: the 256th hit of a three-layer pad was layer 0
    // and so was the 257th. ⚠ The order carries straight across the wrap:
    // hit n is layer n mod 3, take (n div 3) mod 2.
    let sounds = ["kick", "clap", "snare"];
    let mut device = in_turn(&sounds);
    let hits: Vec<(usize, u8, f32)> = (0..258)
        .flat_map(|hit| [(hit * 400, 36, 1.0), (hit * 400 + 300, 36, 0.0)])
        .collect();
    let played = play(device.as_mut(), &hits, 258 * 400);
    let wire = drumkits::kit(3).expect("Wire");
    for hit in 252..258 {
        let (_, sound) = wire.sound(sounds[hit % 3]).expect("a sound");
        let take = (hit / 3) % 2;
        let worst = gap_at(
            &played,
            hit * 400,
            &[(&*sound.takes[2][take], 1.0)],
            SETTLED,
            200,
        );
        assert!(
            worst < 1e-6,
            "⛔ hit {} was not {} take {take}: {worst}",
            hit + 1,
            sound.id
        );
    }
}

#[test]
fn a_hat_off_the_grid_chokes_only_hats_off_the_grid() {
    // ⛔ **R2-10: the kit's own choke groups and the pads' shared one space.**
    // The hats are group 1 in every kit, and so are pads 7, 9 and 11 by
    // default — where the hats sit with the root on C1. Move the root to C3
    // and those pads play other sounds while the hats fall off the grid, and
    // an off-grid closed hat choked whatever pad 7 held. ⚠ Off the grid, the
    // kit's groups are their own.
    let rooted = || {
        let mut device = machine();
        device.set_param(0, 60.0);
        device.load_sample(
            6,
            Some(Arc::new(SampleData::from_lanes(
                vec![0.5; 48_000],
                vec![0.5; 48_000],
                RATE,
            ))),
        );
        device
    };
    let at = 2_400;
    let both = play(rooted().as_mut(), &[(0, 66, 1.0), (at, 42, 1.0)], 9_600);
    let pad = play(rooted().as_mut(), &[(0, 66, 1.0)], 9_600);
    // ⚠ The hat alone, after the same first hit on a silent pad: the machine has one
    // round-robin cycle (`devices::robin`, Fable Sounds US 8,404,958 B2), so a hat that is
    // the second start reads the second step, and the reference must be the second start too.
    let hat = {
        let mut device = machine();
        device.set_param(0, 60.0);
        device.load_sample(
            6,
            Some(Arc::new(SampleData::from_lanes(
                vec![0.0; 48_000],
                vec![0.0; 48_000],
                RATE,
            ))),
        );
        play(device.as_mut(), &[(0, 66, 1.0), (at, 42, 1.0)], 9_600)
    };
    let worst = (at + 300..9_600)
        .map(|i| (both[i] - pad[i] - hat[i]).abs())
        .fold(0.0, f64::max);
    assert!(
        worst < 1e-9,
        "⛔ an off-grid closed hat choked pad 7 (group 1 by default): {worst}"
    );
    // ⚠ And off the grid the hats still choke each other, as a pair does.
    let pair = play(rooted().as_mut(), &[(0, 46, 1.0), (at, 42, 1.0)], 9_600);
    let worst = (at + 300..9_600)
        .map(|i| (pair[i] - hat[i]).abs())
        .fold(0.0, f64::max);
    assert!(worst < 1e-9, "the open hat rang on past its choke: {worst}");
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ The M3 review's second round (F2-2, F2-11)
// ─────────────────────────────────────────────────────────────────────────────

/// A drum machine at `rate` with `files` on its pads, built and loaded the way
/// the graph builds one, and how long that took in seconds.
fn built_with(files: &[Arc<SampleData>], rate: f64) -> (Box<dyn StockDevice>, f64) {
    let start = Instant::now();
    let mut device = registry::build("drum_machine", rate, BLOCK)
        .unwrap_or_else(|| panic!("the drum machine is not built"));
    for (pad, file) in files.iter().enumerate() {
        device.load_sample(pad, Some(Arc::clone(file)));
    }
    (device, start.elapsed().as_secs_f64())
}

#[test]
fn a_rebuild_from_the_same_files_does_not_resample_them_again() {
    // ⛔⛔ **F2-2: every build resampled every pad's file.** R2-1 keeps each
    // file at the session's rate too, made in `load_sample` — and the machine
    // is built again on every knob turned and every pad edited (the rack
    // carries no instrument whose controls moved), under the mixer's and the
    // scheduler's locks: sixteen two-second 44.1 kHz pads were 608 ms a
    // rebuild, ten-second ones 4.4 s, and every build held its own copy of
    // every file. ⚠ A rebuild from the same files takes the copies the
    // playing machine already holds — the playing plan holds the old device
    // while `republish` builds the new one, so this keeps `first` alive as
    // that plan does. ⚠ Under 20 ms, the fastest of three: a busy machine
    // (a build beside it) slows it, it does not make it 600.
    let files: Vec<Arc<SampleData>> = (0..16_u32)
        .map(|pad| burst(44_100.0, 2.0, 0x2468 + pad))
        .collect();
    let (mut first, cold) = built_with(&files, RATE);
    let mut warm = f64::INFINITY;
    for _ in 0..3 {
        let (again, took) = built_with(&files, RATE);
        warm = warm.min(took);
        drop(again);
    }
    println!(
        "16 × 2 s 44.1 kHz pads at 48 kHz: the first build {:.1} ms, a rebuild {:.2} ms",
        cold * 1e3,
        warm * 1e3
    );
    assert!(
        warm < 0.020,
        "⛔ a rebuild from the same sixteen files took {:.1} ms (the first build {:.1} ms)",
        warm * 1e3,
        cold * 1e3
    );
    // ⚠ And it plays what the first one does, sample for sample.
    let (mut again, _) = built_with(&files, RATE);
    let hits = [(0, on(36, 1.0)), (2_000, on(41, 0.7))];
    let was = render(first.as_mut(), &hits, 4_800, RATE);
    let now = render(again.as_mut(), &hits, 4_800, RATE);
    assert!(was.iter().any(|s| s.abs() > 0.01), "silent");
    assert!(
        was.iter()
            .zip(&now)
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "⛔ the rebuilt machine plays its pads differently"
    );
}

#[test]
fn a_hit_under_a_bent_wheel_reads_its_file_once() {
    // ⛔⛔ **F2-11: a hit struck under a bent wheel read its file twice.** An
    // untransposed hit reads the copy at the session's rate (R2-1) — and the
    // wheel then bends the read, so a 44.1 kHz file in a 48 kHz session was
    // resampled once into the copy and again through the kernel: two
    // interpolations where this module's rule is one. ⚠ Bent, a hit reads the
    // file as recorded at its rate and the wheel together — exactly what a pad
    // tuned up by the same two semitones reads with the wheel at rest.
    let file = burst(44_100.0, 0.6, 0x5eed);
    let mut tuned = machine();
    tuned.load_sample(0, Some(Arc::clone(&file)));
    assert!(
        tuned.load_state(
            br#"{"version":1,"pads":[{"pad":0,"tune":2,"layers":[{"sample":{"kind":"slot"}}]}]}"#
        ),
        "the block was refused"
    );
    let want = render(tuned.as_mut(), &[(1, on(36, 0.9))], 9_600, RATE);
    let mut bent = machine();
    bent.load_sample(0, Some(Arc::clone(&file)));
    let got = render(
        bent.as_mut(),
        &[(0, wheel(2.0)), (1, on(36, 0.9))],
        9_600,
        RATE,
    );
    assert!(want.iter().any(|s| s.abs() > 0.01), "silent");
    let worst = want
        .iter()
        .zip(&got)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(
        worst < 1e-9,
        "⛔ a hit under a bent wheel did not read its file once at the combined ratio: {worst}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-398C: a step's own pan and fine pitch, heard
// ─────────────────────────────────────────────────────────────────────────────

/// `frames` of `device`'s two lanes at [`RATE`], with `events` at their frames.
fn render_stereo(
    device: &mut dyn StockDevice,
    events: &[(usize, NoteMessage)],
    frames: usize,
) -> (Vec<f64>, Vec<f64>) {
    let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let mut buffer = vec![0.0_f64; 2 * BLOCK];
    let mut at = 0;
    while at < frames {
        let len = BLOCK.min(frames - at);
        let notes: Vec<TimedNote> = events
            .iter()
            .filter(|(frame, _)| (at..at + len).contains(frame))
            .map(|&(frame, message)| TimedNote {
                #[allow(clippy::cast_possible_truncation)]
                frame: (frame - at) as u32,
                message,
            })
            .collect();
        buffer.fill(0.0);
        let mut block = Block::split_with_notes(
            &mut buffer[..2 * len],
            &notes,
            Context {
                sample_rate: RATE,
                ..Context::default()
            },
        );
        device.process(&mut block);
        left.extend_from_slice(&buffer[..len]);
        right.extend_from_slice(&buffer[len..2 * len]);
        at += len;
    }
    (left, right)
}

/// The loudest sample.
fn loudest(signal: &[f64]) -> f64 {
    signal.iter().fold(0.0_f64, |top, x| top.max(x.abs()))
}

/// A hit struck at its own place (TASK-398C): pan `-1.0 ..= 1.0`, fine pitch
/// in semitones.
const fn placed(note: u8, velocity: f32, pan: f32, fine: f32) -> NoteMessage {
    NoteMessage::On {
        note,
        velocity,
        place: Place { pan, fine },
    }
}

#[test]
fn a_steps_own_pan_places_its_hit_and_no_other() {
    // ⛔⛔ **TASK-398C: the Pattern Rack's graph draws each step's pan, and the
    // owner asked for it HEARD** (2026-11-02). It reaches the machine on the
    // note's own `On`. ⚠ A balance, like a pad's own pan: hard left takes the
    // right away and leaves the left as it was.
    let hit = |events: &[(usize, NoteMessage)]| {
        let mut device = machine();
        render_stereo(device.as_mut(), events, 4_800)
    };
    let (centre_left, centre_right) = hit(&[(1, on(38, 0.9))]);
    assert!(
        loudest(&centre_right) > 0.05,
        "a centred snare is silent on the right"
    );

    let (left, right) = hit(&[(1, placed(38, 0.9, -1.0, 0.0))]);
    assert!(
        loudest(&right) < 1e-9,
        "⛔ a step panned hard left still sounds on the right at {:.4}",
        loudest(&right)
    );
    assert!(
        left.iter()
            .zip(&centre_left)
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "⛔ hard left moved the left side too: a balance leaves it alone"
    );

    // ⚠ The negative control: a kick panned hard left beside it places
    // nothing of the snare's — the two together, less the kick alone, are
    // the snare as it always was.
    let kick = placed(36, 0.9, -1.0, 0.0);
    let (_, both) = hit(&[(1, kick), (1, on(38, 0.9))]);
    let (_, alone) = hit(&[(1, kick)]);
    let worst = both
        .iter()
        .zip(&alone)
        .zip(&centre_right)
        .map(|((both, alone), snare)| (both - alone - snare).abs())
        .fold(0.0, f64::max);
    assert!(worst < 1e-12, "⛔ the kick's pan moved the snare: {worst}");
}

#[test]
fn a_steps_own_fine_pitch_tunes_its_hit_reading_its_file_once() {
    // ⛔⛔ **TASK-398C: a step's fine pitch, heard.** +100 cents is a pad
    // tuned up a semitone, sample for sample — and so read from the file as
    // recorded, at the one combined ratio (F2-11's rule for the wheel, and
    // R2-1's native road is for a hit nothing tunes).
    let file = burst(44_100.0, 0.6, 0x5eed);
    let mut tuned = machine();
    tuned.load_sample(0, Some(Arc::clone(&file)));
    assert!(
        tuned.load_state(
            br#"{"version":1,"pads":[{"pad":0,"tune":1,"layers":[{"sample":{"kind":"slot"}}]}]}"#
        ),
        "the block was refused"
    );
    let want = render(tuned.as_mut(), &[(1, on(36, 0.9))], 9_600, RATE);
    let mut fined = machine();
    fined.load_sample(0, Some(Arc::clone(&file)));
    let got = render(
        fined.as_mut(),
        &[(1, placed(36, 0.9, 0.0, 1.0))],
        9_600,
        RATE,
    );
    assert!(want.iter().any(|s| s.abs() > 0.01), "silent");
    let worst = want
        .iter()
        .zip(&got)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(
        worst < 1e-9,
        "⛔ a step a semitone sharp did not play its pad a semitone up: {worst}"
    );

    // ⚠ The negative control: in tune is the pad as it is — the native road.
    let mut plain = machine();
    plain.load_sample(0, Some(Arc::clone(&file)));
    let plain = render(plain.as_mut(), &[(1, on(36, 0.9))], 9_600, RATE);
    let moved = plain
        .iter()
        .zip(&want)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(moved > 0.01, "the semitone made no difference: {moved}");
}

#[test]
fn a_steps_place_is_its_own_hits() {
    // ⛔⛔ **TASK-398C: a place belongs to the hit it was struck with.** A
    // snare panned hard left and the next one on the same pad with none: the
    // second is centred.
    let snare = |events: &[(usize, NoteMessage)]| {
        let mut device = machine();
        render_stereo(device.as_mut(), events, 9_600)
    };
    let (_, right) = snare(&[
        (1, placed(38, 0.9, -1.0, 0.0)),
        (100, NoteMessage::off(38)),
        (4_800, on(38, 0.9)),
    ]);
    assert!(
        loudest(&right[..4_800]) < 1e-9,
        "⛔ the first hit was not hard left: {:.4}",
        loudest(&right[..4_800])
    );
    assert!(
        loudest(&right[4_800..]) > 0.05,
        "⛔ the second hit kept the first's pan"
    );

    // ⛔ And a voice keeps the place it was struck at: a later hit panned the
    // other way does not drag the first one's tail across the field.
    let (alone, _) = snare(&[(1, placed(38, 0.9, -1.0, 0.0)), (100, NoteMessage::off(38))]);
    let (beside, _) = snare(&[
        (1, placed(38, 0.9, -1.0, 0.0)),
        (100, NoteMessage::off(38)),
        (2_400, placed(38, 0.9, 1.0, 0.0)),
    ]);
    assert!(loudest(&alone[2_400..]) > 0.01, "the snare's tail had gone");
    assert!(
        beside
            .iter()
            .zip(&alone)
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "⛔ a later hit panned hard right moved the first one's tail"
    );
}
