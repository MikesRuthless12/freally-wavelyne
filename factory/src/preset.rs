//! ⛔⛔ **DERIVED, NOT WRITTEN — the body below is `Freally MIDI Master`'s
//! `library/src/presets/mod.rs`, from `VARIATIONS_PER_COMBO` to its test
//! module.**
//!
//! ⚠ **The path and the line numbers used to be `plugin/src/synth/presets/mod.rs`,
//! lines 73 to 246.** Both were stale: the upstream moved the file, and line
//! numbers in a comment go wrong the first time anybody inserts a paragraph above
//! them. `tests/the_factory_library_is_not_forked.rs` names the real path and
//! derives the real boundaries, so this sentence no longer carries either.
//!
//! ▶ `docs/product-roadmap.md` TASK-195 asks for *"all the instruments that
//! 'Freally MIDI Master' has inside of 'Freally Wavelyne'"*, and the reason that
//! is cheap is that `PresetId::build` is a **pure function over enums** — no
//! dataset read, no registry, no model lookup. So it lifts out wholesale, and
//! the only thing that had to change is where it lives.
//!
//! ⛔ **What was removed, and nothing else was.** The upstream file is a
//! `mod.rs`, so it opens with a module block that names `palette`,
//! `style_sound` and `user` — the three that read `engine::StyleModel` or
//! `crate::presets`, which is the artists/producers half the owner excluded
//! (*"i don't want the artists/producer's stuff, i just want the
//! instruments"*). Those declarations and the upstream's own `#[cfg(test)]`
//! block are the entire divergence; [`crate`]'s own tests carry the assertions.
//!
//! ⚠ **`tests/the_factory_library_is_not_forked.rs` re-derives exactly this
//! slice from the sibling checkout and fails on any difference**, so this file
//! cannot drift from the upstream without the build saying which line moved.
//! That is the same gate `synth/` already carries, pointed at a second import.

use crate::{articulation, expansion, generator, tone};
use crate::{Articulation, Collection, Family, Genre, Instrument, Tone};
use synth::patch::Patch;

/// Distinct variations generated per (instrument, genre) pair.
///
/// ⚠ **The only dial on library size**, and raising it costs nothing but the
/// range of one control.
pub const VARIATIONS_PER_COMBO: usize = 24;

/// Stable identity of one preset in the procedural library.
///
/// ⛔ **This is the whole address space.** Five small values name any of the
/// 410,688 sounds, which is why the browser can offer all of them and why a
/// session can remember one in a few bytes.
/// ⛔ **Which voice the hammered pianos play** — Grand, Acoustic, Upright and
/// Honky-Tonk (`synth::piano::PianoParams::acoustic`). The measured
/// [`PianoVoice::Acoustic`] voice is every new sound's from 2026-10-06; the
/// [`PianoVoice::Classic`] one is kept exactly so that a sound made with it —
/// a Freally Flipcopy copy, made again from its ticket — is made again byte for
/// byte (`tests/classic_pianos.rs`). So are the Ivory Hall keys, whose tone
/// darkens as the note dies only in the acoustic voice (2026-10-12,
/// `expansion::keys_darken_as_they_die`). Every other instrument is the same in
/// both.
#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum PianoVoice {
    /// The voice before the measurements (two tanh stages, the old decays).
    Classic,
    /// The measured concert grand and upright (2026-10-06).
    #[default]
    Acoustic,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct PresetId {
    pub instrument: Instrument,
    pub genre: Genre,
    pub variation: usize,
    /// How the instrument is played. **Orthogonal to the instrument itself**, so
    /// a violin can be legato, staccato, pizzicato or ensemble.
    pub articulation: Articulation,
    /// The mood colour applied on top, e.g. "Dark Strings".
    pub tone: Tone,
}

impl PresetId {
    pub fn new(instrument: Instrument, genre: Genre, variation: usize) -> Self {
        PresetId {
            instrument,
            genre,
            variation,
            articulation: Articulation::Sustain,
            tone: Tone::Natural,
        }
    }

    /// Same preset, played with a different technique.
    pub fn with_articulation(mut self, articulation: Articulation) -> Self {
        self.articulation = articulation;
        self
    }

    /// Same preset in a different tone colour, e.g. "Dark Strings".
    pub fn with_tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Deterministic seed for this preset.
    ///
    /// ⛔⛔ **THE CONSTANT BELOW MUST NEVER CHANGE, AND ITS VALUE IS NOT
    /// ARBITRARY.** Every preset in the library is a pure function of this
    /// seed. Changing a single bit of it changes **all 410,688 sounds at once**
    /// and moves any sound a producer has already saved to a different patch
    /// under the same name — silently, on their next reopen.
    ///
    /// ⚠ It is a fixed odd tag whose only jobs are to keep the seed off zero
    /// and to decorrelate neighbouring presets. It carries no meaning that a
    /// rename could improve, and the imported comment naming the other product
    /// is what was rewritten here — **the number was not touched.**
    pub fn seed(&self) -> u64 {
        let i = index_of_instrument(self.instrument) as u64;
        let g = index_of_genre(self.genre) as u64;
        let v = self.variation as u64;
        (i.wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ (g.wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
            ^ (v.wrapping_mul(0x1656_67B1_9E37_79F9))
            ^ 0x4841_564F_4300_0001
    }

    /// Human-facing preset name, e.g. "Techno Reese Bass 03".
    ///
    /// ⚠ **What the browser shows must be this and nothing else.** The name is
    /// assembled from the taxonomy's own proper nouns, which are deliberately
    /// left untranslated — the same treatment artist names already get.
    pub fn name(&self) -> String {
        // "<Genre> <Tone> <Instrument> <Articulation> <NN>", skipping whichever
        // parts sit at their neutral value: "Cinematic Dark Strings Ensemble
        // Legato 02", or just "Techno Reese Bass 03".
        let mut parts: Vec<&str> = vec![self.genre.name()];
        let tone = self.tone.prefix();
        if !tone.is_empty() {
            parts.push(tone);
        }
        parts.push(self.instrument.name());
        let art = self.articulation.suffix();
        if !art.is_empty() {
            parts.push(art);
        }
        format!("{} {:02}", parts.join(" "), self.variation + 1)
    }

    /// Filename-safe stem.
    ///
    /// ⚠ **Not a security boundary and must never be used as one.** It maps a
    /// name this code generated into something a filesystem accepts. A name
    /// arriving from the page goes through [`crate::presets::slug`] instead.
    pub fn file_stem(&self) -> String {
        self.name()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect()
    }

    /// Render this preset to a patch.
    pub fn build(&self) -> Patch {
        self.build_with(PianoVoice::Acoustic)
    }

    /// [`Self::build`], its hammered pianos in `voice` (the classic one is a
    /// sound made before the measured voice, kept exactly).
    pub fn build_with(&self, voice: PianoVoice) -> Patch {
        // ⚠ Variation 0 is the "signature" preset for the pair; later variations
        // explore further from the archetype.
        let mut patch = if self.variation == 0 {
            generator::generate_with(self.instrument, self.genre, self.seed(), voice)
        } else {
            generator::randomize_for_pack_with(
                self.instrument,
                self.genre,
                self.seed(),
                self.variation,
                voice,
            )
        };
        // ⛔ Order matters: the technique reshapes the performance, and then the
        // tone colour has the final say on mood.
        articulation::apply(&mut patch, self.instrument, self.articulation);
        tone::apply(&mut patch, self.instrument, self.tone);
        // ⛔ The classic voice is a copy made before these, made again byte for
        // byte (`tests/classic_pianos.rs`).
        if voice == PianoVoice::Acoustic {
            // Last, on the patch that plays — see the function.
            expansion::keys_darken_as_they_die(&mut patch, self.instrument);
            // ⛔ A short articulation is a damped note (review, 2026-10-12): a
            // Staccato or a Mute piano rang through the rest after it once the
            // pedal stayed down (`synth::piano::PianoParams::repedal`).
            if matches!(
                self.articulation,
                Articulation::Staccato
                    | Articulation::Spiccato
                    | Articulation::Mute
                    | Articulation::EnsembleStaccato
                    | Articulation::EnsembleMute
            ) {
                patch.model.piano.repedal = false;
            }
        }
        patch.name = self.name();
        patch
    }
}

pub fn index_of_instrument(instrument: Instrument) -> usize {
    Instrument::ALL
        .iter()
        .position(|&x| x == instrument)
        .unwrap_or(0)
}

pub fn index_of_genre(genre: Genre) -> usize {
    Genre::ALL.iter().position(|&x| x == genre).unwrap_or(0)
}

/// Total number of addressable presets.
///
/// ⛔ **The one place this number exists.** Anything that shows it to a producer
/// reads it from here rather than repeating a literal.
pub fn library_size() -> usize {
    Instrument::ALL.len() * Genre::ALL.len() * VARIATIONS_PER_COMBO
}

/// Presets for one (genre, family) slice — what the browser lists.
///
/// ⚠ **5,400 rows for one genre with no family filter**, which is why the
/// browser that calls this has to be virtualized.
pub fn presets_for(
    genre: Genre,
    family: Option<Family>,
    collection: Option<Collection>,
) -> Vec<PresetId> {
    let mut out = Vec::new();
    for &instrument in Instrument::ALL {
        if let Some(wanted) = family {
            if instrument.family() != wanted {
                continue;
            }
        }
        // ⛔⛔ **NARROWED HERE RATHER THAN RETAINED AFTERWARDS, AND THE BROWSER
        // REBUILD IS WHY.** The File Explorer used to enter the library at a
        // *family*, so this was nearly always called with `Some(family)` and built
        // a slice. It now enters at a **shelf**, with no family until the producer
        // opens a folder — so a `retain` after the fact meant building all 1,648
        // instruments × 24 variations (39,552 ids, ~633 KB) and throwing four
        // fifths away, on every page of every scroll, on the thread a DAW draws
        // its window from. Skipping the instrument here is 24 pushes that never
        // happen.
        if let Some(wanted) = collection {
            if instrument.collection() != wanted {
                continue;
            }
        }
        for variation in 0..VARIATIONS_PER_COMBO {
            out.push(PresetId::new(instrument, genre, variation));
        }
    }
    out
}
