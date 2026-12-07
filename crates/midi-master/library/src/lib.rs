//! The factory instrument library — every sound the product can make.
//!
//! ## Why this is its own crate
//!
//! ⛔⛔ **IT WAS INSIDE `plugin/`, AND `plugin/` CANNOT REACH A BROWSER.** The
//! plugin crate links nih-plug, `wry`, `symphonia`, `rubato`, `rfd` and three
//! operating systems' toolkits; none of that compiles to `wasm32`. So the
//! preset library, the taxonomy, the per-part voices and the style-to-sound
//! mapping were unreachable from the tab — and `docs/build-webapp-prompts.md`
//! § 1 is blunt about what that would have meant: *a trial may sound
//! approximate; a product must sound like the product.*
//!
//! ▶ **Moved rather than copied, for FMM-X01's rule.** A second preset
//! generator "just for the web" would put two answers behind one address, and
//! `plugin/tests/synth_library.rs` exists precisely because *"the exact same
//! REALISTIC instruments"* is a property this project asserts rather than
//! claims. There is one generator of sounds for the same reason there is one
//! generator of notes.
//!
//! ## What is here, and what deliberately is not
//!
//! | here | why |
//! |---|---|
//! | [`presets`] | 248 instruments × 69 genres × 24 variations, addressed rather than stored |
//! | [`library`] | the browsable face of that: genres, families, instruments, variations |
//! | [`browser`] | the File Explorer's home screen: one row per place, with its count |
//! | [`part_fx`] | what each of the five parts is playing, and its channel strip |
//! | [`pad_tweaks`] | the per-pad edits a producer makes to a drum kit |
//! | [`voice`] | the per-part voice a generated note is sounded through |
//! | [`audition`] | rendering one note or one clip offline, with no audio device |
//!
//! ⛔ **Nothing here touches the filesystem, the network or an audio device.**
//! That is what makes the crate reach all four surfaces, and it is a property
//! `cargo build -p freally-library --target wasm32-unknown-unknown` checks.

pub mod audition;
/// The File Explorer's home screen: the places, and how much is in each.
pub mod browser;
pub mod drumkit;
pub mod encoder;
/// The producer's own instrument library, one file every Freally product shares (`shared-v11`).
pub mod instruments;
pub mod library;
pub mod pad_tweaks;
pub mod part_fx;
pub mod presets;
pub mod reference_kit;
pub mod reference_sounds;
/// The producer's own samples as voices: a one-shot kit and a simple sampler (`shared-v11`).
pub mod sampled;
pub mod slot;
pub mod voice;
/// Reading a WAV file back — the encoder's own reader, so it moved with it to
/// `freally-encode` (Unloop TASK-059, `shared-v2`). Re-exported so
/// `freally_library::wav_probe::decode_wav` reads the same everywhere.
pub use freally_encode::wav_probe;
