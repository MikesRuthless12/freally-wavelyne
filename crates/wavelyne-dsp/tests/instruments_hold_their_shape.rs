//! ⛔⛔ **THE INSTRUMENTS, AT THE BLOCK SIZES THE HOST ACTUALLY HANDS OUT.**
//!
//! ▶ `effects_hold_their_shape.rs` holds every audio EFFECT to one property:
//! the output does not depend on how the host splits the stream. It says so
//! itself — *"Instruments and note devices are held to their own gates
//! elsewhere"* — and for the instruments there was no elsewhere. This is it.
//!
//! ⚠ **An instrument is harder to hold to it than an effect**, because what
//! goes in is NOTES, and a note has to land on its own frame whichever block
//! it falls in. So the script here is written in absolute frames and cut into
//! blocks the way the engine cuts it: a note at frame 700 is frame 220 of the
//! second 480-frame block, frame 259 of the second 441-frame one, and its own
//! block at one frame a block.
//!
//! ⛔ **What it caught when it was written** (SD13, the Wavelyne Cymbals coupling clock):
//! six instruments — `Wavelyne Modelled Synth`, `Wavelyne Section Player`, `Wavelyne Instrument Rack`, `Wavelyne Drums`, `Wavelyne Cymbals`,
//! `Wavelyne FM Percussion` — stepped their output smoother once per BLOCK, so a saved Level
//! came back gliding from the default over four blocks, 40 ms at 480 frames and
//! 4 samples at one; and `Wavelyne Cymbals` rebuilt its coupled plate every 64 frames
//! counted from the top of each block and reset the coupling's detune at every
//! block start.
//!
//! ⚠ **What it could NOT catch, said so**: `Wavelyne Granular Player` re-seeded its generator
//! every block (SD17), and at its default density a block holds at most one
//! grain — so every grain drew the SAME scatter at every block size, and the
//! output agreed with itself while Spray did nothing. A property that is
//! consistently wrong is invisible to a consistency gate; the unit test
//! `filingss_spray_scatters_every_grain_and_not_the_whole_cloud` is the one
//! that sees it.

// ⚠ The crate's own dependencies are not this test binary's. Same stanza as
// `the_gate_suite.rs`.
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

use std::sync::Arc;

use wavelyne_dsp::device::{
    Block, Context, Domain, NoteMessage, Status, StockDevice, TimedNote, CHANNELS,
};
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;
use wavelyne_dsp::testing::{in_parallel, GATE_RATE, HOST_BLOCKS};

/// How long each render is: half a second, so a release and an all-off both
/// happen inside it.
const FRAMES: usize = 24_000;

/// ⛔ **Render `frames` of `device`, with `script` in ABSOLUTE frames**, in
/// blocks of `block` — each note handed to the block it falls in, at its offset
/// inside that block.
fn play(
    device: &mut dyn StockDevice,
    script: &[(usize, NoteMessage)],
    frames: usize,
    block: usize,
) -> (Vec<f64>, Vec<f64>) {
    let context = Context {
        sample_rate: GATE_RATE,
        rolling: true,
        ..Context::default()
    };
    let block = block.max(1);
    let mut scratch = vec![0.0_f64; block * CHANNELS];
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let mut notes: Vec<TimedNote> = Vec::with_capacity(script.len());
    let mut at = 0;
    while at < frames {
        let take = block.min(frames - at);
        notes.clear();
        for (frame, message) in script {
            if *frame >= at && *frame < at + take {
                #[allow(clippy::cast_possible_truncation)]
                notes.push(TimedNote {
                    frame: (*frame - at) as u32,
                    message: *message,
                });
            }
        }
        scratch.fill(0.0);
        {
            let (head, rest) = scratch.split_at_mut(block);
            let mut frame = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &notes,
                context,
            };
            device.process(&mut frame);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[block..block + take]);
        at += take;
    }
    (left, right)
}

/// ⛔ **A clip with something in it**, at 44.1 kHz so every sampler's rate
/// conversion is on the path — two seconds, longer than the render.
fn clip() -> SampleData {
    let rate = 44_100.0;
    let lane = |freq: f64, partial: f64| -> Vec<f32> {
        (0..88_200)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = f64::from(n) / rate;
                let tau = core::f64::consts::TAU;
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    (0.5 * (tau * freq * at).sin() + 0.2 * (tau * partial * at).sin()) as f32;
                value
            })
            .collect()
    };
    SampleData::from_lanes(lane(220.0, 1_650.0), lane(330.0, 2_475.0), rate)
}

/// ⛔ **A performance that crosses every boundary a block can have**: notes on
/// and off mid-block, a chord struck in one frame, an all-off while notes are
/// held, and a note after it. ⚠ `36`, `38` and `42` are on `Wavelyne Drum Machine`'s grid.
fn script() -> Vec<(usize, NoteMessage)> {
    let on = |note: u8, velocity: f32| NoteMessage::on(note, velocity);
    let off = |note: u8| NoteMessage::off(note);
    vec![
        (100, on(36, 0.9)),
        (700, on(60, 0.8)),
        (1_300, on(42, 0.7)),
        (5_000, off(60)),
        (5_000, off(36)),
        (9_000, on(38, 1.0)),
        (9_000, on(64, 0.6)),
        (12_345, off(64)),
        (15_000, NoteMessage::AllOff),
        (16_000, on(67, 0.9)),
        (20_000, off(67)),
    ]
}

/// ⛔ **The output control moved off its default**, so a smoother that glides
/// from the default after a build is on the path — which is where a per-block
/// smoother shows its block size.
fn level_moved(type_id: &str) -> Vec<(usize, f64)> {
    let Some(spec) = registry::find(type_id) else {
        return Vec::new();
    };
    spec.params
        .iter()
        .enumerate()
        .filter(|(_, param)| param.id == "level" || param.id == "output")
        .map(|(index, param)| (index, (param.default - 6.0).clamp(param.min, param.max)))
        .collect()
}

/// Every built instrument, from the registry.
fn instruments() -> Vec<&'static str> {
    registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain == Domain::Instrument)
        .map(|spec| spec.type_id)
        .collect()
}

#[test]
fn no_instrument_depends_on_how_the_host_splits_the_stream() {
    let roster = instruments();
    // ⛔ **The presence half**: a filter that matched nothing would pass.
    assert!(roster.len() >= 10, "only {} instruments", roster.len());
    let clip = Arc::new(clip());
    let script = script();

    let mut failures: Vec<String> = in_parallel(&roster, |type_id| {
        let params = level_moved(type_id);
        let slots = registry::find(type_id).map_or(0, |spec| spec.samples.len());
        let run = |block: usize| -> Option<(Vec<f64>, Vec<f64>)> {
            let mut device = registry::build_with(type_id, &params, GATE_RATE, 512)?;
            for slot in 0..slots {
                device.load_sample(slot, Some(Arc::clone(&clip)));
            }
            Some(play(device.as_mut(), &script, FRAMES, block))
        };
        let Some((reference_left, reference_right)) = run(1) else {
            return Some(format!("{type_id}: did not build"));
        };
        let peak = reference_left
            .iter()
            .chain(&reference_right)
            .fold(0.0_f64, |top, x| top.max(x.abs()));
        // ⚠ A NaN peak is no sound either.
        if peak.is_nan() || peak <= 1e-4 {
            return Some(format!("{type_id}: made no sound to compare ({peak:e})"));
        }
        for block in HOST_BLOCKS {
            if block == 1 {
                continue;
            }
            let Some((left, right)) = run(block) else {
                return Some(format!("{type_id}: did not build at {block}"));
            };
            let mut worst = (0_usize, 0.0_f64);
            for (index, (a, b)) in left
                .iter()
                .zip(&reference_left)
                .chain(right.iter().zip(&reference_right))
                .enumerate()
            {
                let gap = (a - b).abs();
                let gap = if gap.is_nan() { f64::INFINITY } else { gap };
                if gap > worst.1 {
                    worst = (index % FRAMES, gap);
                }
            }
            // ⚠ Relative to the instrument's own peak: the modelled drums are
            // decades apart in level (`every_audition_is_audible.rs`), and a
            // part in a billion of each is the same claim for all of them.
            if worst.1 > 1e-9 * peak.max(1.0) {
                return Some(format!(
                    "{type_id}: {block}-frame blocks differed from one frame at a time by \
                     {:.3e} (peak {peak:.3}) first at frame {}",
                    worst.1, worst.0
                ));
            }
        }
        None
    });
    failures.sort();
    assert!(
        failures.is_empty(),
        "instruments that depend on the host's block size:\n{}",
        failures.join("\n")
    );
}
