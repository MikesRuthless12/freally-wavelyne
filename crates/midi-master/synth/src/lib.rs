//! # synth
//!
//! Host-agnostic DSP core for the wavetable synthesizer. Contains no
//! plugin-framework or GUI dependencies so it can be unit-tested, driven by the
//! sample-pack exporter for offline rendering, and wrapped by any plugin format.
//!
//! Signal flow (per voice): `OscA + OscB + Sub + Noise -> Filter -> Amp`, with a
//! modulation matrix feeding pitch, wavetable position, filter, etc. The engine
//! sums voices and applies a master delay/reverb/waveshaper chain.

// ⛔⛔ **STYLE LINTS ARE OFF FOR THIS CRATE, AND THAT IS THE POINT OF THE
// CRATE.** This began as ~32k lines imported from `Freally Secretarium`
// (`4eb5c83b`), and the bulk of it is still that import byte for byte — because
// every one of the 372,600 factory sounds is a pure function of this code, and
// "the exact same REALISTIC instruments" is a property
// `plugin/tests/synth_library.rs` asserts rather than a claim. Rewriting
// `for i in 0..FDN` into an enumerate, or deriving a `Default` that was written
// out, would be editing DSP to satisfy a style rule — thousands of
// opportunities to change a sound by accident, for no behavioural gain.
//
// ⛔ **IT IS NOT "IDENTICAL APART FROM RUSTFMT" ANY MORE, AND THIS FILE SAID SO
// FOR FOUR COMMITS AFTER IT STOPPED BEING TRUE** (corrected 2026-09-17). What
// has deliberately moved:
//
//   `b6149993`  Phase 4.7 — four engines
//   `a688ec06`  `SynthEngine::reset` calls `Voice::forget`; `seed_voices`
//   `b8ca750c`  the pitch wheel reaches every engine; panic uses `silence()`
//   `85fff2cf`  the post-drive EQ, bypassed outright when flat
//   RC mark     (2026-11-12) the master delay and reverb hold their loops below
//               unity and a zero delay is no delay; nothing non-finite leaves
//               the engine; a nonsense host rate is 48 kHz; a voice reads the
//               matrix `MAX_ROUTES` deep; a new unison count reaches a held
//               note; bit-identical speed-ups in `envelope`,
//               `filter` and Pitch Mod's room (`tests/hostile_patch.rs`)
//
// ⚠ **The allows below are unaffected.** Their justification is the imported
// bulk, which is unchanged. What was wrong was the sentence around them: it gave
// a reader no way to tell our own changes from the import, which is exactly the
// distinction somebody re-importing this crate has to make.
//
// ▶ **THIS DIRECTORY IS THE UPSTREAM NOW.** There is no `Freally Secretarium`
// checkout on this machine — Secretarium is where the code came from, not
// somewhere it can be compared against. `Freally Wavelyne` re-imports from
// **here**: its `the_synth_is_not_forked` test resolves
// `../Freally MIDI Master/synth/src` and reads this **working tree**, so an edit
// in this crate reddens a sibling product's CI, naming that product as the one
// at fault.
//
// ⚠ **Re-importing? Two things.** Take a *pushed revision* rather than this
// working tree, so the thing being copied cannot change underneath the copy. And
// re-run the sound bake and compare: `a688ec06` deliberately changes rendered
// output from *depends on what you rendered before* to *doesn't*, so a bake that
// comes back bit-identical is the surprising result, not the reassuring one.
//
// ⚠ **Scoped to this crate only.** `engine/`, `plugin/` and `tools/` still
// build under `-D warnings` with every one of these on, so our own code gets no
// slack from this block. The eleven below are exactly what
// `cargo clippy --workspace --all-targets -- -D warnings` reported on the
// import, listed rather than blanket-allowed so a *new* kind of warning here
// still fails the build and gets a decision.
//
// ▶ **The lints that matter are still on.** `unsafe_code` is `forbid` in this
// crate's manifest, and correctness lints — not style ones — are untouched.
#![allow(clippy::derivable_impls)]
#![allow(clippy::field_reassign_with_default)]
#![allow(clippy::large_enum_variant)]
#![allow(clippy::len_without_is_empty)]
#![allow(clippy::manual_is_multiple_of)]
#![allow(clippy::manual_memcpy)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::neg_cmp_op_on_partial_ord)]
#![allow(clippy::type_complexity)]
#![allow(clippy::unnecessary_map_or)]
#![allow(clippy::vec_init_then_push)]

pub mod bowed;

pub mod antialias;
pub mod character_fx;
pub mod drummachine;
pub mod engine;
pub mod engine_kind;
pub mod envelope;
pub mod fft;
pub mod filter;
pub mod fx;
pub mod impact;
pub mod lfo;
pub mod modal;
pub mod model_voice;
pub mod modulation;
pub mod noise;
pub mod note;
pub mod oscillator;
pub mod patch;
pub mod percussion;
pub mod piano;
pub mod pitch_fx;
pub mod reed;
pub mod resonator;
pub mod rng;
pub mod signature;
pub mod string_voice;
pub mod vocal;
pub mod voice;
pub mod wavetable;
pub mod wind;
pub mod worldperc;

pub use engine::SynthEngine;
pub use patch::Patch;
pub use rng::Rng;

/// Convenience: peak absolute sample in a buffer.
pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()))
}

/// Convenience: RMS of a buffer.
pub fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let sum: f32 = buf.iter().map(|&x| x * x).sum();
    (sum / buf.len() as f32).sqrt()
}

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn engine_makes_sound() {
        let mut eng = SynthEngine::new(48000.0);
        let (l, _r) = eng.render_note(60, 1.0, 0.3, 0.3);
        assert!(
            peak(&l) > 0.05,
            "engine produced near-silence: {}",
            peak(&l)
        );
    }

    #[test]
    fn patch_roundtrips_json() {
        let p = Patch::init_sound();
        let json = p.to_json();
        let back = Patch::from_json(&json).expect("deserialize");
        assert_eq!(back.name, p.name);
        assert_eq!(back.osc_a.wavetable, p.osc_a.wavetable);
    }
}
