//! # `wavelyne-factory`
//!
//! ⛔⛔ **THE FACTORY LIBRARY, IMPORTED — NOT A SECOND CATALOGUE.**
//!
//! ▶ Owner instruction, 2026-09-01: *"i don't care what it takes, i want all
//! the instruments that 'Freally MIDI Master' has inside of 'Freally Wavelyne' and
//! we will get them to work eventually the same exact way that they work now"*,
//! so that *"you can use just the DAW instead of the VST"*. And on 2026-09-02:
//! *"i need you to update all 225 instruments that you should have right now
//! with the instruments that i fixed today ... so there will be 248 total"*.
//!
//! `docs/product-roadmap.md` TASK-195 is the checkbox. This crate is the
//! import.
//!
//! ## ⛔ Why this is an import and not a rewrite
//!
//! `PresetId::build` is `generator::generate` → `articulation::apply` →
//! `tone::apply`: **pure functions over enums**. There is no dataset read
//! anywhere in the build path, and every `use` in the seven modules below
//! resolves to `synth::*` and nothing else. So the catalogue was already
//! independent of the style models — the only thing wrong was where it lived,
//! inside `Freally MIDI Master`'s plugin crate for historical reasons.
//!
//! ⛔ **The two alternatives are forbidden by the roadmap, and both were
//! considered.** Re-deriving the 248 instruments here is *"writing a violin
//! twice"* — and this repository has the receipts: [`crate::taxonomy`] is
//! 1,326 lines of authored per-kind tuning, and a second copy of it is a second
//! set of sounds under the same names. Depending on the plugin crate pulls
//! `nih-plug`, `wry`, `symphonia` and a compiled-in dataset.
//!
//! ## ⚠ What is deliberately NOT here
//!
//! Owner, same day: *"i don't want the artists/producer's stuff, i just want
//! the instruments."* Three of the upstream's ten modules read a style model or
//! the plugin's own filesystem helpers, and none of them crossed:
//!
//! | Left behind | What it does | Why |
//! |---|---|---|
//! | `style_sound.rs` | style → sound mapping | reads `engine::StyleModel` — the artists/producers half |
//! | `palette.rs` | which instrument a genre reaches for | exists *"for the parts a model does not describe"* — same half |
//! | `user.rs` | a producer's own saved patches on disk | reads `crate::presets` — the plugin's paths, not ours |
//!
//! ## ⛔ The fork gate
//!
//! `tests/the_factory_library_is_not_forked.rs` compares every file in
//! [`src`](self) against the sibling checkout byte for byte, and re-derives
//! [`preset`]'s slice from the upstream's `mod.rs`. ⚠ **A fork would not fail
//! anything on its own** — it compiles, its tests pass, and the only symptom is
//! that the same `PresetId` sounds different in the DAW than in the plugin,
//! which nobody notices until somebody compares. Same reasoning, and the same
//! shape, as `synth/tests/the_synth_is_not_forked.rs`.
//!
//! ## ⚠ 410,688 presets and not one byte on disk
//!
//! 248 instruments × 69 genres × 24 variations, materialised the moment one is
//! asked for. [`preset::library_size`] is the only thing allowed to answer that
//! question; nothing here writes the number down beside it.

// ⛔⛔ **STYLE LINTS ARE OFF FOR THE IMPORTED MODULES, AND THAT IS THE POINT OF
// THE CRATE.** The seven below came across unchanged, and every one of the
// 410,688 sounds is a pure function of them — so rewriting a `for i in 0..n`
// into an enumerate to satisfy a style rule is thousands of chances to change a
// sound for no behavioural gain. These are the upstream's own three, plus the
// four `cargo clippy -D warnings` reported here that its plugin crate did not
// see, listed rather than blanket-allowed so a *new* kind of warning still
// fails the build and gets a decision.
//
// ⚠ **Scoped to this crate only.** Every other crate in the workspace still
// builds under `-D warnings` with all of them on.
#![allow(clippy::collapsible_if)]
#![allow(clippy::derivable_impls)]
#![allow(clippy::field_reassign_with_default)]
#![allow(clippy::excessive_precision)]
#![allow(clippy::manual_clamp)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_lines)]
// ⚠ **`missing_docs` is a workspace lint and the import does not satisfy it.**
// Its own doc comments are thorough where they explain a *sound*; they are
// absent on enum variants named after real instruments, where a doc comment
// would say "Violin." above `Violin`. Turning it off for the import rather than
// authoring 248 of those is the honest trade — and the gate above is what keeps
// the file identical, which a doc-comment sweep would break on its first line.
#![allow(missing_docs)]
// ⚠ Two of the imported files carry intra-doc links to modules that stayed in
// the plugin (`super::super::library`). The prose is worth keeping — it records
// *why* the timbre table exists — and a broken link in a private crate's docs
// costs nothing, but a warning that fails CI does.
#![allow(rustdoc::broken_intra_doc_links)]

pub mod articulation;
pub mod engine_map;
/// ⛔⛔ **THE FACTORY EXPANSIONS — 1,400 pitchable instruments as data.**
///
/// ▶ Owner instruction, 2026-09-05: *"you need to get the factory expansions
/// from 'Freally MIDI Master' so i can test them in my DAW (Freally Wavelyne)"*,
/// of *"those are Factory Expansions that I made last night"*.
///
/// ⚠ **The SECOND arrival of the same import**, and it landed the same way the
/// first did: five files byte for byte out of the upstream, plus the two the
/// packs changed (`taxonomy` for the variants and the `Collection` shelf, and
/// `generator` for the four lines that check the expansion table first). See
/// `expansion`'s own header for why they are tables rather than match arms.
pub mod expansion;
pub mod expansion_1_analog;
pub mod expansion_2_fm;
pub mod expansion_3_texture;
pub mod expansion_4_voice;
pub mod generator;
pub mod genre_profile;
pub mod preset;
pub mod taxonomy;
pub mod timbre;
pub mod tone;

pub use articulation::Articulation;
// ⚠ `combo_count` and `presets_for_instrument` left with the 2026-09-25 re-import
// (upstream `c93c9d15` removed them as dead code); nothing in this product
// called either.
// ⚠ `PianoVoice` too: the imported `generator.rs` names it `super::PianoVoice`, as
// it is in Freally MIDI Master's `presets` module, where it lives in `mod.rs` —
// here that is `preset.rs`, so the crate root re-exports it (re-import of
// `4af8c49b`, 2026-10-09).
pub use preset::{
    index_of_genre, index_of_instrument, library_size, presets_for, PianoVoice, PresetId,
    VARIATIONS_PER_COMBO,
};
pub use taxonomy::{Collection, Family, Genre, Instrument, Role};
pub use tone::Tone;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-factory";
