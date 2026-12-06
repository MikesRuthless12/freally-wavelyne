//! ⛔⛔ **THE PIANOS RING A RELEASED NOTE OUT, AND A PEDAL CHANGE DAMPS IT.**
//!
//! ▶ Freally MIDI Master, 2026-10-12 (`synth::piano::PianoParams::repedal`,
//! copied here byte for byte): a released key on the Grand, the Acoustic and
//! the Upright leaves its dampers up until the pedal is changed, so a lone
//! note plays its whole decay. The next strike changes the pedal; so do the
//! sustain pedal lifted, and the end of an offline render — and its review
//! found that without those two a ringing piano was neither stopped by the
//! pedal nor by the end of the file.
//!
//! ⚠ These hold Wavelyne's half of that: `NoteMessage::ChangePedal` reaches
//! the engine, nothing that is not such a piano hears it, and a render ends on
//! silence rather than on a ringing piano cut off.

use wavelyne_dsp::audition::{render_sequence, SequencedNote};
use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_library as _;
use synth as _;

use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

/// Build one of the factory instruments the way a track does.
fn build(type_id: &str) -> Box<dyn StockDevice> {
    wavelyne_dsp::registry::build(type_id, RATE, BLOCK)
        .unwrap_or_else(|| panic!("⛔ {type_id} could not be built"))
}

/// Render `blocks` blocks, each event delivered at the top of its block.
/// Answers the left channel.
fn play(device: &mut dyn StockDevice, events: &[(usize, NoteMessage)], blocks: usize) -> Vec<f64> {
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let mut left = Vec::with_capacity(blocks * BLOCK);
    for index in 0..blocks {
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            rolling: false,
            ..Context::default()
        };
        let notes: Vec<TimedNote> = events
            .iter()
            .filter(|(block, _)| *block == index)
            .map(|(_, message)| TimedNote {
                frame: 0,
                message: *message,
            })
            .collect();
        let mut block = Block::split_with_notes(&mut scratch, &notes, context);
        device.process(&mut block);
        left.extend_from_slice(&scratch[..BLOCK]);
    }
    left
}

/// The RMS of `samples`.
fn rms(samples: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let n = samples.len().max(1) as f64;
    (samples.iter().map(|s| s * s).sum::<f64>() / n).sqrt()
}

/// Blocks in `seconds`.
fn blocks(seconds: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * RATE) as usize;
    frames / BLOCK
}

/// A middle C, struck, let go at a half-second, and — when `pedal` — the pedal
/// changed at one second. Answers the left channel over two seconds.
fn released_c4(type_id: &str, pedal: bool) -> Vec<f64> {
    let mut device = build(type_id);
    let mut events = vec![
        (0, NoteMessage::on(60, 0.8)),
        (blocks(0.5), NoteMessage::off(60)),
    ];
    if pedal {
        events.push((blocks(1.0), NoteMessage::ChangePedal));
    }
    play(device.as_mut(), &events, blocks(2.0))
}

/// The window from 1.25 s to 2 s: after the pedal change, if there was one.
fn after_the_change(left: &[f64]) -> f64 {
    rms(&left[blocks(1.25) * BLOCK..])
}

#[test]
fn a_released_grand_rings_on_until_the_pedal_is_changed() {
    let rings = released_c4("factory.grandpiano", false);
    let damped = released_c4("factory.grandpiano", true);
    let held = rms(&rings[..blocks(0.5) * BLOCK]);
    // ⛔ Rings: three quarters of a second after it was let go, still loud.
    assert!(
        after_the_change(&rings) > held * 0.05,
        "⛔ the released Grand was damped by its note-off: {:.5} against {held:.5} held",
        after_the_change(&rings)
    );
    // ⛔ Damped by the pedal change.
    assert!(
        after_the_change(&damped) < after_the_change(&rings) * 0.25,
        "⛔ the pedal change did not damp the ringing Grand: {:.5} against {:.5}",
        after_the_change(&damped),
        after_the_change(&rings)
    );
}

#[test]
fn a_pedal_change_is_nothing_to_an_instrument_that_does_not_ring_out() {
    // ⚠ A pad and a violin: what they play is the same, sample for sample.
    for type_id in ["factory.warmpad", "factory.violin"] {
        let without = released_c4(type_id, false);
        let with = released_c4(type_id, true);
        assert_eq!(without, with, "⛔ {type_id} heard the pedal change");
    }
}

#[test]
fn a_render_of_a_ringing_piano_ends_on_silence() {
    // ⛔ The last quarter-second of an offline render changes the pedal: a
    // piano still ringing when the file stopped ended on a cut.
    let mut device = build("factory.grandpiano");
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let second = RATE as usize;
    let notes = [SequencedNote {
        frame: 0,
        frames: second / 2,
        note: 60,
        velocity: 100,
        pan: 0,
        fine: 0,
    }];
    let rendered = render_sequence(device.as_mut(), &notes, second, second, RATE);
    let samples = &rendered.samples;
    let frames = samples.len() / CHANNELS;
    let window = |from: usize, to: usize| -> f64 {
        let part: Vec<f64> = samples[from * CHANNELS..to * CHANNELS]
            .iter()
            .map(|s| f64::from(*s))
            .collect();
        rms(&part)
    };
    let before = window(frames - second / 2, frames - second / 4);
    let end = window(frames - second / 50, frames);
    assert!(
        end < before * 0.1,
        "⛔ the render ended on a ringing piano: the last 20 ms at {end:.5} against {before:.5} \
         a quarter-second earlier"
    );
}
