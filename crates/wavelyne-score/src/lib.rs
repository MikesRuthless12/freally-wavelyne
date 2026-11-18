//! The lessons and the planners — no plugin or GUI types, no network, no
//! AI/ML, and ⛔ **no generator**.
//!
//! ▶ **Freally Handscore's pure core, imported** (`handscore-core`, `v0.15.0`,
//! commit `7949472`) in Phase M1 (TASK-315), and wired to nothing yet: M2
//! brings its page, M3 its stage, M4 its sheets and M5 its lessons. The PRD
//! numbers (`FR-…`), roadmap tasks and owner instructions cited in its doc
//! comments are Handscore's, from before the merge.
//!
//! ⛔⛔ **What did not come with it, and why** (owner, 2026-10-28: *"keep the
//! generators out of Wavelyne"* — MIDI Master ships with Wavelyne as its
//! generator and its song tool, and Wavelyne syncs no dataset):
//!
//! - `generate` — the four-part loop, written through MIDI Master's
//!   `engine::compose` over its style dataset. The pieces of it that write
//!   nothing (the four parts' engine names and lanes, folding onto the
//!   keyboard, numbering, carrying a mix) are [`parts`].
//! - `roster` — MIDI Master's style dataset, compiled in, and its search. So a
//!   song's drums play on the 808 ([`drums::SONG_MACHINE`]), the grade takes a
//!   style's tempo only from its caller, and a lesson's style is not looked up.
//! - `dream` — Take, Dream 1–3 and Re-Dream of a part and of a classic
//!   (`engine::vary`). Its patterns-from-a-loop half is [`parts`] too.
//! - The Song view's song generation — `song::{generate, generate_section,
//!   reroll_section, forms}`. The song itself ([`song::SongDoc`]), its stage,
//!   its edits, fills, versions and charts all stayed.
//! - `chord_keys` — MIDI Master's chord builder, re-exported for Handscore's
//!   plugin's Chords toggle; nothing here used it.
//! - `model::{Edition, LicenceFile}` — Handscore's sales types (a trial, a
//!   licence key): every Freally product is free, with no payment code.
//!
//! ⚠ **The melody check stayed** ([`matching`]): an imported MIDI file is
//! checked as it comes in, so it is part of [`import`], not only of
//! generation. It reads the classics and the engine's novelty table of
//! public-domain melodies, never the style dataset.
//!
//! ⚠ **The persisted types stayed whole**, generation's included
//! ([`model::Generation`], [`model::Recipe`], `Origin::Generated`): Handscore's
//! stores are brought over on first run (owner, 2026-10-28), and a session
//! Handscore saved must still read.
//!
//! ▶ **The tests that left with the generator**, whole files: `generate_sweep`,
//! `golden_generations`, `roster`, `song_sweep`, `dream`, `drums_part` (what
//! they tested did not come), and `golden_chords` (`chord_keys`). Every other
//! test came; the ones that drew a generated song or loop as their material take
//! one built by hand from the classics (`tests/common/mod.rs`), and each file
//! changed says what changed and why at its top.

#![forbid(unsafe_code)]
// ⚠ **`missing_docs` is a workspace lint and the import does not satisfy it.**
// Handscore's crate had no such lint: its doc comments are thorough where they
// explain a *rule*, and absent on the wire types' plain fields (`pub bpm: f32`
// beside a struct that says what a bpm is), where a comment would repeat the
// name. Authoring the 1,097 of those (759 fields, 239 variants) would be churn
// across a crate imported to be wired in later phases; the crate-level docs
// above and the module docs below are what a reader needs. Scoped to this
// crate only.
#![allow(missing_docs)]

pub mod arrange;
pub mod classics;
pub mod drum_takes;
pub mod drummap;
pub mod drums;
pub mod edit;
pub mod envelope;
pub mod fixtures;
pub mod follow;
pub mod frets;
pub mod grade;
pub mod hands;
pub mod import;
pub mod instruments;
pub mod lessons;
pub mod listen;
// ⚠ **No `loudness` of its own any more** (425.1's `/simplify`, 2026-11-04): Handscore's
// BS.1770 reading of a print came with the core in M1 and nothing in the workspace ever called
// it — a mixing lesson's print is measured by the tree's one meter,
// `wavelyne_studio::loudness::PrintMeter` (TASK-406, `score::lessons::make`), the meter TASK-411
// kept when it removed Wavelyne's own two.
pub mod lyrics;
pub mod matching;
pub mod model;
pub mod padmap;
pub mod parts;
pub mod slides;
pub mod smf;
pub mod song;
pub mod steps;
pub mod sticking;
pub mod strokes;
pub mod touch;

// ⛔ `src/bindings/score.ts` — the page's types in one file, and why one file.
#[cfg(test)]
mod bindings;

// ⚠ The engine is a dev-dependency for the listening tests that play the fixtures through its
// tap (`tests/listen_through_the_tap.rs`, TASK-405); this crate's own unit tests link it too,
// and `unused_crate_dependencies` is a workspace lint.
#[cfg(test)]
use wavelyne_audio as _;

// ⚠ `sha2` is a dev-dependency for `tests/lesson_starts.rs` (TASK-401A: each baked start held to
// its recorded SHA-256); the unit tests link it too.
#[cfg(test)]
use sha2 as _;
