//! ⛔⛔ **A KEY LET GO SLOWLY RINGS ON, AND ONE SNAPPED UP STOPS SHORT** — TASK-437T's release
//! velocity, the last hop: from a note-off's velocity (`NoteMessage::Off::velocity`) into the
//! factory instruments that have a release stage.
//!
//! ▶ **Which, and why.** The samplers on the shared voice pool — the Wavelyne Sampler
//! (`sampler`), the Multisampler (`multisampler`) and the Wavelyne Drum Machine (`drum_machine`), whose pads honour
//! their note-off — stretch their amplitude envelope's release; Grain Layers and Siren stretch
//! their amp ADSR's. ⚠ Not the shared synth's instruments (`modelled_synth`, `section_player`, `instrument_rack`):
//! `SynthEngine::note_off(note)` takes no velocity, and its voices are its own — MIDI Master's
//! API to widen, never a patch here. Not the modelled one-shots (`drum_sampler`, `drums`, `cymbals`,
//! `fm_percussion`, `groove_kit`): a struck sound ignores its note-off, so it has no release to
//! stretch. Not Storm: its note-off eases the weather out, which a key's speed does not mean.
//!
//! ⛔ **And a release nobody gave sounds exactly as before** — bit for bit against renders
//! recorded before a note-off carried a velocity, and the same whether the velocity is absent
//! or MIDI's 64 said aloud.

// ⚠ The policy is already "expect is fine in a test" (`clippy.toml`); the lint cannot see it in
// the helpers outside a `#[test]`, so this says so where it can read it.
#![allow(clippy::expect_used)]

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
use wavelyne_wavetable as _;
use wavelyne_tune as _;

use std::sync::Arc;

use wavelyne_dsp::device::{release_stretch, Block, Context, NoteMessage, StockDevice, TimedNote};
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;
use wavelyne_dsp::testing::{in_parallel, GATE_RATE};

/// How long each render is: a second and a half.
const FRAMES: usize = 72_000;
/// Where the key is struck, and where it is let go.
const STRUCK: usize = 100;
const LET_GO: usize = 9_600;
/// The host's block.
const BLOCK: usize = 128;

/// ⛔ The instruments that take a release velocity, each with the key it is played on (the
/// Wavelyne Drum Machine's on its grid).
const RELEASING: [(&str, u8); 5] = [
    ("sampler", 60),
    ("multisampler", 60),
    ("drum_machine", 36),
    ("grain_layers", 60),
    ("siren", 60),
];

/// ⛔ **Each one's render with a release nobody gave**, as an FNV-1a hash of every sample's
/// bits, both lanes — recorded on `x86_64-windows` BEFORE `NoteMessage::Off` carried a velocity
/// (2026-11-05). ⚠ Re-recorded only on purpose, when an instrument's own sound is changed.
const GOLDENS: [(&str, u64); 5] = [
    ("sampler", 9_472_194_557_142_707_334),
    ("multisampler", 12_254_132_355_631_977_560),
    ("drum_machine", 8_044_821_699_368_500_316),
    ("grain_layers", 945_472_247_662_743_160),
    // ⚠ Moved 2026-12-05: Siren's oscillators by differentiated polynomial waveforms, no longer
    // PolyBLEP (a live patent; `docs/legal-review.md`, Patents) — its aliasing, not its release.
    ("siren", 2_540_488_740_647_368_105),
];

/// ⛔ A clip with something in it, at 44.1 kHz — `instruments_hold_their_shape.rs`'s.
fn clip() -> SampleData {
    let rate = 44_100.0;
    let lane = |freq: f64, partial: f64| -> Vec<f32> {
        (0..88_200)
            .map(|n| {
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

/// ⛔ `type_id` struck on `note` and let go with `off`, both lanes, every sample.
fn render(type_id: &str, note: u8, off: NoteMessage, clip: &Arc<SampleData>) -> Vec<f64> {
    let mut device = registry::build_with(type_id, &[], GATE_RATE, BLOCK).expect("builds");
    let slots = registry::find(type_id).map_or(0, |spec| spec.samples.len());
    for slot in 0..slots {
        device.load_sample(slot, Some(Arc::clone(clip)));
    }
    let script = [(STRUCK, NoteMessage::on(note, 0.8)), (LET_GO, off)];
    play(device.as_mut(), &script)
}

/// Renders [`FRAMES`] in blocks of [`BLOCK`], the script in absolute frames; left then right.
fn play(device: &mut dyn StockDevice, script: &[(usize, NoteMessage)]) -> Vec<f64> {
    let context = Context {
        sample_rate: GATE_RATE,
        rolling: true,
        ..Context::default()
    };
    let mut scratch = vec![0.0_f64; BLOCK * 2];
    let (mut left, mut right) = (Vec::with_capacity(FRAMES), Vec::with_capacity(FRAMES));
    let mut notes: Vec<TimedNote> = Vec::with_capacity(script.len());
    let mut at = 0;
    while at < FRAMES {
        let take = BLOCK.min(FRAMES - at);
        notes.clear();
        for (frame, message) in script {
            if (at..at + take).contains(frame) {
                notes.push(TimedNote {
                    frame: u32::try_from(frame - at).expect("fits"),
                    message: *message,
                });
            }
        }
        scratch.fill(0.0);
        {
            let (head, rest) = scratch.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &notes,
                context,
            };
            device.process(&mut block);
        }
        left.extend_from_slice(&scratch[..take]);
        right.extend_from_slice(&scratch[BLOCK..BLOCK + take]);
        at += take;
    }
    left.extend_from_slice(&right);
    left
}

/// FNV-1a over every sample's bits.
fn hash(samples: &[f64]) -> u64 {
    samples
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, sample| {
            sample
                .to_bits()
                .to_le_bytes()
                .iter()
                .fold(hash, |hash, byte| {
                    (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
                })
        })
}

/// The energy after the key is let go, both lanes.
fn tail(samples: &[f64]) -> f64 {
    let lane = |offset: usize| -> f64 {
        samples[offset + LET_GO..offset + FRAMES]
            .iter()
            .map(|x| x * x)
            .sum()
    };
    lane(0) + lane(FRAMES)
}

#[test]
fn the_stretch_is_one_at_the_default_and_runs_from_double_to_half() {
    assert_eq!(release_stretch(NoteMessage::DEFAULT_RELEASE), 1.0);
    // ⚠ MIDI's 64 said aloud is the same number as the default left unsaid.
    assert_eq!(release_stretch(f32::from(64_u8) / 127.0), 1.0);
    assert_eq!(release_stretch(f32::NAN), 1.0);
    let slowest = release_stretch(0.0);
    let fastest = release_stretch(1.0);
    assert!((1.99..2.02).contains(&slowest), "{slowest}");
    assert!((0.49..0.51).contains(&fastest), "{fastest}");
    let steps: Vec<f32> = (0..=127_u8)
        .map(|v| release_stretch(f32::from(v) / 127.0))
        .collect();
    assert!(
        steps.windows(2).all(|pair| pair[0] > pair[1]),
        "a faster lift never rings longer"
    );
}

#[test]
fn a_slow_release_rings_longer_and_a_fast_one_stops_shorter() {
    let clip = Arc::new(clip());
    let roster: Vec<&str> = RELEASING.iter().map(|(id, _)| *id).collect();
    let mut failures: Vec<String> = in_parallel(&roster, |type_id: &&str| {
        let type_id = *type_id;
        let note = RELEASING.iter().find(|(id, _)| *id == type_id)?.1;
        let slow = render(
            type_id,
            note,
            NoteMessage::off_with(note, 1.0 / 127.0),
            &clip,
        );
        let plain = render(type_id, note, NoteMessage::off(note), &clip);
        let fast = render(type_id, note, NoteMessage::off_with(note, 1.0), &clip);
        // ⚠ Nothing moves before the key comes up.
        let before = |samples: &[f64]| hash(&samples[..LET_GO]);
        if before(&slow) != before(&plain) || before(&fast) != before(&plain) {
            return Some(format!(
                "{type_id}: the release velocity moved the note before its off"
            ));
        }
        let (slow, plain, fast) = (tail(&slow), tail(&plain), tail(&fast));
        if plain <= 1e-9 {
            return Some(format!(
                "{type_id}: nothing rang after the off to stretch ({plain:e})"
            ));
        }
        (slow <= plain || fast >= plain).then(|| {
            format!(
                "{type_id}: the tail did not follow the lift — slow {slow:.6}, at no particular \
                 speed {plain:.6}, fast {fast:.6}"
            )
        })
    });
    failures.sort();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_unsaid_release_and_midis_64_are_one_render() {
    let clip = Arc::new(clip());
    for (type_id, note) in RELEASING {
        let unsaid = render(type_id, note, NoteMessage::off(note), &clip);
        let said = render(
            type_id,
            note,
            NoteMessage::off_with(note, f32::from(64_u8) / 127.0),
            &clip,
        );
        assert!(
            unsaid == said,
            "{type_id}: MIDI's 64 is not the release nobody gave"
        );
    }
}

/// ⛔⛔ **The regression guard: a release nobody gave renders bit for bit as it did before.**
#[cfg_attr(
    not(all(target_os = "windows", target_arch = "x86_64")),
    ignore = "the goldens are x86_64-windows's: a platform's libm moves a render by an ulp \
              (`the_factory_sounds_the_same.rs`)"
)]
#[test]
fn a_default_release_renders_bit_for_bit_as_before() {
    let clip = Arc::new(clip());
    let mut heard = Vec::new();
    for (type_id, note) in RELEASING {
        heard.push((
            type_id,
            hash(&render(type_id, note, NoteMessage::off(note), &clip)),
        ));
    }
    assert_eq!(
        heard, GOLDENS,
        "⛔ a release nobody gave no longer sounds as it did"
    );
}
