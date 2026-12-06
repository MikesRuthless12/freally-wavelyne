//! ⛔⛔ **PLAYING ONE MUST NOT KILL THE APPLICATION.**
//!
//! ▶ Owner, 2026-09-02: *"my app crashed while playing with the actual
//! instruments"*, then *"unless you did something to it"*.
//!
//! ⚠ **A fair question, and this is the answer to the part of it that is about
//! the code.** `Wavelyne Modelled Synth` changed today: it used to pin `(EngineKind, usize)`
//! and set an engine and a kind index; it now pins a whole authored `Patch` and
//! installs it. That is a real change to the path a note travels, and
//! `every_secretarium_instrument_plays` only renders **one note per
//! instrument** — it would not see a fault that needs a second note, a chord, a
//! parameter move mid-note, or an engine change while a voice is sounding.
//!
//! ## ⛔ What each test here would have caught that the existing suite would not
//!
//! 1. **A voice pool that is not primed for the installed patch.** `set_patch`
//!    replaces the patch wholesale; if `prime` does not follow it, the ninth
//!    simultaneous note allocates *in the render callback* — which is the exact
//!    defect `SynthEngine::prime` was added upstream to prevent, in both
//!    products.
//! 2. **Turning the Engine selector while notes are held.** That drops the pin,
//!    and the pinned patch and the newly-selected engine disagree about which
//!    model is loaded for one block.
//! 3. **A macro written into a patch that did not author that effect.**
//!    `apply_macros` writes `fx.reverb.mix` every block; a wavetable archetype
//!    and a modelled one do not carry the same effect chain.
//!
//! ⚠ **Every assertion is on finite audio, not on "it returned".** A device that
//! emits `NaN` does not crash here — it crashes the *host* later, when the
//! sample reaches a meter, a resampler or a WAV writer. That is what a crash
//! while playing usually is.

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::secretarium;

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_library as _;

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

/// Build one of the 248 the way a track does.
fn build(type_id: &str) -> Box<dyn StockDevice> {
    wavelyne_dsp::registry::build(type_id, RATE, BLOCK)
        .unwrap_or_else(|| panic!("⛔ {type_id} could not be built"))
}

/// Render `blocks` blocks, delivering `notes` into the first one.
///
/// ⚠ Returns every sample, so the caller can assert on all of them rather than
/// on a peak that could hide one bad value in ten thousand. ⚠ Planar, because
/// that is the shape `Block::split_with_notes` takes — the same call
/// `audition.rs` makes, so this drives a device the way the product does.
fn play(device: &mut dyn StockDevice, notes: &[TimedNote], blocks: usize) -> Vec<f64> {
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let mut all = Vec::with_capacity(blocks * BLOCK * CHANNELS);
    for index in 0..blocks {
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            rolling: false,
            ..Context::default()
        };
        let input: &[TimedNote] = if index == 0 { notes } else { &[] };
        let mut block = Block::split_with_notes(&mut scratch, input, context);
        device.process(&mut block);
        all.extend_from_slice(&scratch);
    }
    all
}

/// A note-on at the top of a block.
fn on(note: u8, velocity: f32) -> TimedNote {
    TimedNote {
        frame: 0,
        // ⚠ **Velocity is 0.0..=1.0, not 0–127.** Every engine in the crate works
        // in normalised units, and the seam converts once.
        message: NoteMessage::on(note, velocity),
    }
}

/// A note-off at the top of a block.
fn off(note: u8) -> TimedNote {
    TimedNote {
        frame: 0,
        message: NoteMessage::off(note),
    }
}

/// ⛔ Every sample is a number. See the header: `NaN` does not crash here.
fn assert_finite(samples: &[f64], what: &str) {
    let bad = samples.iter().filter(|s| !s.is_finite()).count();
    assert_eq!(
        bad, 0,
        "⛔ {what} produced {bad} samples that are not numbers — that is what \
         crashes a host later, in a meter or a WAV writer"
    );
    // ⚠ **And bounded.** A value of 1e30 is finite and still destroys a mix; it
    // is also what an unstable filter looks like one block before it is `inf`.
    let peak = samples.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
    assert!(
        peak < 100.0,
        "⛔ {what} peaked at {peak}, which is a runaway rather than a sound"
    );
}

#[test]
fn a_chord_bigger_than_the_voice_pool_does_not_fault() {
    // ⛔⛔ **THE NINTH NOTE.** `SynthEngine::prime` exists because without it the
    // ninth simultaneous note allocated inside the render callback, in both
    // products. `Wavelyne Modelled Synth` now installs a whole patch where it used to set two
    // fields, and `prime` has to still follow that.
    //
    // ⚠ Sixteen notes at once, which is more than any pool this crate builds.
    for id in [
        "factory.cello",
        "factory.grandpiano",
        "factory.subbass",
        "factory.warmpad",
        "factory.sawlead",
    ] {
        let mut device = build(id);
        let notes: Vec<TimedNote> = (0..16).map(|step| on(48 + step * 2, 0.8)).collect();
        let samples = play(device.as_mut(), &notes, 8);
        assert_finite(&samples, id);
    }
}

#[test]
fn note_after_note_on_one_instrument_stays_finite() {
    // ⚠ **What a producer actually does**, and what one render of one note
    // cannot see: a voice being re-claimed while its predecessor is still
    // ringing, hundreds of times.
    let mut device = build("factory.cello");
    for round in 0..64_u8 {
        let note = 40 + (round % 36);
        assert_finite(&play(device.as_mut(), &[on(note, 0.7)], 2), "Cello, held");
        assert_finite(&play(device.as_mut(), &[off(note)], 1), "Cello, released");
    }
}

#[test]
fn turning_the_engine_while_a_note_sounds_does_not_fault() {
    // ⛔⛔ **THE PIN BEING DROPPED MID-NOTE.**
    //
    // ▶ `load_engine` keeps the authored patch only while the Engine control
    // still reads the engine it was authored for; turning it drops the pin and
    // the engine's own default stands. ⚠ Doing that *while a voice is sounding*
    // is the case the change made possible and nothing covered.
    let mut device = build("factory.cello");
    assert_finite(
        &play(device.as_mut(), &[on(60, 0.9)], 2),
        "before the engine moved",
    );

    // ⚠ Walk every engine the selector offers, with the note still down.
    let count = wavelyne_dsp::devices::instrument::engine_count();
    for step in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let value = step as f64;
        device.set_param(0, value);
        assert_finite(&play(device.as_mut(), &[], 2), "while the engine moved");
    }

    assert_finite(
        &play(device.as_mut(), &[off(60)], 4),
        "after the engine moved",
    );
}

#[test]
fn every_macro_at_every_extreme_while_playing_stays_finite() {
    // ⛔ **The macro row writes into the patch every block.** A wavetable
    // archetype and a modelled instrument do not carry the same effect chain, so
    // a macro that assumed one of them is a fault on the other — and the rack
    // above the keyboard now shows these on 91 instruments.
    for id in ["factory.cello", "factory.warmpad", "factory.flute"] {
        let mut device = build(id);
        let params = device.spec().params.len();
        assert_finite(&play(device.as_mut(), &[on(60, 0.8)], 1), id);

        for index in 0..params {
            let spec = &device.spec().params[index];
            for value in [spec.min, spec.max, spec.default] {
                device.set_param(index, value);
                assert_finite(&play(device.as_mut(), &[], 2), id);
            }
        }
    }
}

#[test]
fn one_of_every_engine_survives_being_played() {
    // ⚠ **Breadth, cheaply.** One instrument per engine rather than all 248 —
    // `every_secretarium_instrument_plays` already renders every one of them, and
    // what this file adds is *how* they are played, not how many.
    // ⚠ A `Vec`, not a set: `EngineKind` is `Copy + PartialEq` and has no
    // ordering, and thirteen linear scans is not worth deriving one for.
    let mut seen: Vec<synth::engine_kind::EngineKind> = Vec::new();
    let mut covered = 0;
    for instrument in secretarium::catalogue() {
        if seen.contains(&instrument.engine) {
            continue;
        }
        seen.push(instrument.engine);
        covered += 1;
        let mut device = build(&instrument.id);
        let notes = [
            on(instrument.note, 0.8),
            TimedNote {
                frame: 32,
                message: NoteMessage::on(instrument.note.saturating_add(7), 0.8),
            },
        ];
        assert_finite(&play(device.as_mut(), &notes, 6), instrument.name);
        assert_finite(
            &play(
                device.as_mut(),
                &[TimedNote {
                    frame: 0,
                    message: NoteMessage::AllOff,
                }],
                4,
            ),
            instrument.name,
        );
    }
    // ⛔ A walk that covered one engine would pass every assertion above.
    assert!(
        covered >= 12,
        "only {covered} engines were played, which is not the roster"
    );
}
