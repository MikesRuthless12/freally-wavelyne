//! ⛔ **The classic piano voice, kept exactly** (Freally Flipcopy, `shared-v15`).
//!
//! The hammered pianos play the measured acoustic voice from 2026-10-06
//! (`PianoParams::acoustic`). A copy Freally Flipcopy made before then is made
//! again byte for byte from its ticket, so the voice it was played with is
//! still built on request: [`PresetId::build_with`] with [`PianoVoice::Classic`]
//! is every preset exactly as `shared-v14` built it. The fingerprints below
//! were taken from `shared-v14`'s `build()` before the acoustic voice landed;
//! a change that moves them changes a producer's old copies.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use freally_library::audition::{preset_seed, NoteEvent, NoteRenderer, Toner};
use freally_library::presets::{Genre, Instrument, PianoVoice, PresetId};

/// How many variations of each pair are fingerprinted (0 is the signature).
const VARIATIONS: usize = 3;

/// Every preset's patch, as JSON, hashed in order.
fn patches_fingerprint(build: impl Fn(PresetId) -> synth::patch::Patch) -> u64 {
    let mut hasher = DefaultHasher::new();
    for &instrument in Instrument::ALL {
        for &genre in Genre::ALL {
            for variation in 0..VARIATIONS {
                let patch = build(PresetId::new(instrument, genre, variation));
                let mut json = serde_json::to_value(&patch).unwrap();
                // the one field `shared-v14` did not have: compared as it was
                // (absent) while it is off
                if let Some(piano) = json
                    .pointer_mut("/model/piano")
                    .and_then(|p| p.as_object_mut())
                {
                    if piano.get("acoustic") == Some(&serde_json::Value::Bool(false)) {
                        piano.remove("acoustic");
                    }
                }
                // MIDI Master's own later changes to the patch's shape (e36d59a4),
                // compared as `shared-v14` wrote them: the Pitch Mod knob absent
                // while it is off, and the EQ's keys in snake_case, as they were
                // before `EqParams` took `rename_all = "camelCase"`.
                if let Some(fx) = json.pointer_mut("/fx").and_then(|f| f.as_object_mut()) {
                    if fx.get("pitch_fx").and_then(|v| v.as_f64()) == Some(0.0) {
                        fx.remove("pitch_fx");
                    }
                    if let Some(eq) = fx.get_mut("eq").and_then(|e| e.as_object_mut()) {
                        *eq = std::mem::take(eq)
                            .into_iter()
                            .map(|(key, value)| (snake_case(&key), value))
                            .collect();
                    }
                }
                json.to_string().hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

/// `lowDb` → `low_db`.
fn snake_case(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 2);
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn note(at: f64, hold: f64, pitch: u8, velocity: u8) -> NoteEvent {
    NoteEvent {
        at,
        hold,
        pitch,
        velocity,
    }
}

/// A chord and a run on each hammered piano, rendered and hashed.
fn renders_fingerprint(render: impl Fn(PresetId, &[NoteEvent]) -> Vec<f32>) -> u64 {
    let notes = [
        note(0.0, 0.8, 48, 50),
        note(0.0, 0.8, 55, 90),
        note(0.0, 0.8, 64, 115),
        note(0.5, 0.3, 72, 127),
        note(0.8, 0.3, 84, 76),
    ];
    let mut hasher = DefaultHasher::new();
    for instrument in [
        Instrument::GrandPiano,
        Instrument::AcousticPiano,
        Instrument::UprightPiano,
        Instrument::HonkyTonkPiano,
    ] {
        for genre in [Genre::Jazz, Genre::Techno, Genre::Ambient] {
            let samples = render(PresetId::new(instrument, genre, 0), &notes);
            for sample in samples {
                sample.to_bits().hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

/// `shared-v14`'s fingerprints — the classic voice, before the measured one.
///
/// ⚠ **The patches' moved once, on purpose (2026-12-05):** they cover every preset, and the
/// marimba's and glockenspiel's mallets were measured again on VCSL (`synth::modal`'s
/// `for_kind`, the legal register's tuning-constants flag). The renders below are the hammered
/// pianos' classic voice alone, which nothing that night touched. It was `0x9c56_27ee_ce5d_2ea5`.
/// ⚠ **And once more the same night, for names only:** a patch's JSON carries its `name` and
/// `instrument`, and the instruments named after other makers' models and brands became plain
/// words (808/909/707/606, Rhodes, Wurlitzer, Clavinet; `docs/legal/decisions-2026-12-05.md`
/// § 8). No sound moved: [`CLASSIC_RENDERS`] below is unchanged. It was `0xc95f_7666_69b2_a1c0`.
const CLASSIC_PATCHES: u64 = 0x981b_fc05_41d6_2db9;
const CLASSIC_RENDERS: u64 = 0xe8cc_7a45_fcb6_ae24;

fn rendered(
    build: impl Fn(PresetId) -> synth::patch::Patch,
) -> impl Fn(PresetId, &[NoteEvent]) -> Vec<f32> {
    move |id, notes| {
        let out =
            NoteRenderer::new(48_000.0).render_patch(&build(id), preset_seed(id), notes, &[], 1.0);
        out.left.into_iter().chain(out.right).collect()
    }
}

/// ⛔ Every preset in the classic voice is exactly `shared-v14`'s: its patch,
/// and what its hammered pianos render.
#[test]
fn the_classic_voice_is_exactly_what_it_was() {
    assert_eq!(
        patches_fingerprint(|id| id.build_with(PianoVoice::Classic)),
        CLASSIC_PATCHES
    );
    // ⚠ The render fingerprint was recorded on Windows. The synth's sin/exp/tanh
    // come from the platform's libm, which rounds differently elsewhere (glibc
    // gave 17112804036056937626 in the ci:linux image), so the samples match bit
    // for bit only where they were taken — the reason `plugin/tests/synth_library.rs`
    // pins no render checksum at all. Elsewhere the patch fingerprint above still
    // holds the classic voice exactly, and the render is held to itself.
    let renders = renders_fingerprint(rendered(|id| id.build_with(PianoVoice::Classic)));
    if cfg!(windows) {
        assert_eq!(renders, CLASSIC_RENDERS);
    } else {
        assert_eq!(
            renders,
            renders_fingerprint(rendered(|id| id.build_with(PianoVoice::Classic)))
        );
    }
}

/// The measured voice is the default, and it is not the classic one.
#[test]
fn the_acoustic_voice_is_new_and_the_default() {
    let grand = PresetId::new(Instrument::GrandPiano, Genre::Jazz, 0);
    assert!(grand.build().model.piano.acoustic);
    assert!(!grand.build_with(PianoVoice::Classic).model.piano.acoustic);
    assert_ne!(
        renders_fingerprint(rendered(|id| id.build())),
        CLASSIC_RENDERS
    );
    // and a render of the preset is a render of its patch, as before
    let notes = [note(0.0, 0.5, 60, 100)];
    let preset = NoteRenderer::new(48_000.0).render(Toner::Preset(grand), &notes, &[], 0.5);
    let patch = NoteRenderer::new(48_000.0).render_patch(
        &grand.build(),
        preset_seed(grand),
        &notes,
        &[],
        0.5,
    );
    assert_eq!(preset, patch);
}
