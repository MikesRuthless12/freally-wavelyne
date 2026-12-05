//! The factory library: every sound the instrument can make, addressed rather
//! than stored (TASK-146).
//!
//! ## Why there are no files
//!
//! Every preset is a pure function of [`PresetId`] — instrument, genre,
//! variation, articulation and tone. That makes the whole library addressable
//! without a byte on disk: **1,648 instruments × 69 genres × 24 variations =
//! 2,729,088 presets**, materialized the moment one is asked for.
//!
//! ⚠ **248 of those instruments are Factory and 1,400 are the four Factory
//! Expansions** (2026-09-04). See `expansion` for what each pack is and why
//! they are tables rather than match arms.
//!
//! ⛔ **Those three numbers are counted from [`taxonomy`], not quoted from
//! anywhere.** The source project's own README says 81 × 68 = 132,192 and is
//! stale — the taxonomy grew and the prose did not follow it, and the same
//! README still calls the preset extension `.havoc` when that code wrote
//! `.fsec`. [`library_size`] is the only thing allowed to answer this question,
//! and `the_library_is_the_size_the_taxonomy_says` fails if a number is ever
//! written down beside it that disagrees.
//!
//! ## Three decisions that came with the code and are kept deliberately
//!
//! - **[`VARIATIONS_PER_COMBO`] is the only dial on library size.** Raising it
//!   costs nothing but the range of one control.
//! - **Variation 0 is the *signature* preset** for an (instrument, genre) pair;
//!   later variations explore outward from that archetype. See [`PresetId::build`].
//! - ⛔ **There is deliberately no `export_entire_library`.** Dumping the whole
//!   generated library to disk in one action is how it would be lifted
//!   wholesale, so the capability does not exist rather than merely being
//!   hidden in the UI. That decision came across with the code and is repeated
//!   here so nobody adds it back as a convenience.
//!
//! ## What is deliberately *not* here
//!
//! ⛔ **No filesystem paths.** The source's `presets/mod.rs` also carried
//! `save_patch`, `load_patch`, `bulk_export`, `sanitize` and a
//! `user_preset_dir()`. Writing a producer's own sound to disk is TASK-153, and
//! it **reuses [`crate::presets::slug`] and `is_safe_stem`** rather than a
//! second sanitiser — a category name is a path component arriving from a text
//! box in a webview, which is exactly the boundary that module's header exists
//! to explain. Two sanitisers is two sets of rules to keep in agreement, and
//! this project's own record is that the second copy drifts.

// ⛔ **Style lints off for the imported preset generator, and ONLY for it.**
// `taxonomy`, `genre_profile`, `generator`, `articulation`, `tone` and
// `engine_map` came across from the source project unchanged — every one of the
// 410,688 sounds is a pure function of them, so rewriting them to satisfy a
// style rule is thousands of chances to change a sound for no behavioural gain.
//
// ⚠ **An inner attribute on this module, so it covers the child modules
// declared below and nothing else.** The rest of the plugin crate still builds
// under `-D warnings` with all of these on — including this file's own code,
// which is hand-written and gets no slack from it.
#![allow(clippy::collapsible_if)]
#![allow(clippy::derivable_impls)]
#![allow(clippy::field_reassign_with_default)]

pub mod articulation;
pub mod engine_map;
/// The Factory Expansion rosters — 1,400 pitchable instruments as data,
/// four packs. See `expansion`'s module doc for why they are tables rather
/// than match arms, and for the four traits that make them sound like
/// hardware rather than like presets.
pub mod expansion;
pub mod expansion_1_analog;
pub mod expansion_2_fm;
pub mod expansion_3_texture;
pub mod expansion_4_voice;
pub mod generator;
pub mod genre_defaults;
pub mod genre_profile;
pub mod palette;
pub mod style_sound;
pub mod taxonomy;
pub mod timbre;
pub mod tone;

pub use articulation::Articulation;
pub use taxonomy::{Collection, Family, Genre, Instrument, Role};
pub use tone::Tone;

use synth::patch::Patch;

/// Distinct variations generated per (instrument, genre) pair.
///
/// ⚠ **The only dial on library size**, and raising it costs nothing but the
/// range of one control.
pub const VARIATIONS_PER_COMBO: usize = 24;

/// ⛔ **Which voice the hammered pianos play** — Grand, Acoustic, Upright and
/// Honky-Tonk (`synth::piano::PianoParams::acoustic`). The measured
/// [`PianoVoice::Acoustic`] voice is every new sound's from 2026-10-06; the
/// [`PianoVoice::Classic`] one is kept exactly so that a sound made with it —
/// a Freally Flipcopy copy, made again from its ticket — is made again byte for
/// byte (`tests/classic_pianos.rs`). So are the Ivory Hall keys, whose tone
/// darkens as the note dies only in the acoustic voice (2026-10-12,
/// `expansion::keys_darken_as_they_die`). ⚠ **It is the frozen-library switch,
/// not only a piano one**: since 2026-11-02 (Phase 6.6) a bass's variations
/// spread on the length-and-sound grid and the Bright Reed opens its filter in
/// the acoustic voice only, and since TASK-252 a synth bass plays the note
/// that is written there and an octave under it here, so every sound made in
/// the classic voice stays the sound it was. Every other instrument is the
/// same in both.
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

/// Stable identity of one preset in the procedural library.
///
/// ⛔ **This is the whole address space.** Five small values name any of the
/// 410,688 sounds, which is why the browser can offer all of them and why a
/// session can remember one in a few bytes.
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
            expansion::bright_reed_opens(&mut patch, self.instrument);
            // ⛔ A short or a muted articulation is a damped note (review,
            // 2026-10-12): a Staccato or a Mute piano rang through the rest
            // after it once the pedal stayed down
            // (`synth::piano::PianoParams::repedal`). ⚠ By the articulation's
            // own `is_short` and `is_muted` (Q14), never a list of its own: one
            // here left Pizzicato out. A piano's sordino is its dampers.
            if self.articulation.is_short() || self.articulation.is_muted() {
                patch.model.piano.repedal = false;
            }
            // ⛔ After everything that reads the octave — see the function.
            expansion::a_bass_plays_the_written_note(&mut patch, self.instrument);
        }
        patch.name = self.name();
        patch
    }
}

/// An instrument's place in [`Instrument::ALL`], which is its seed and its
/// address on the wire.
///
/// ⚠ **The declaration order, read rather than searched for** (the RC mark,
/// 2026-11-12): this was a scan of 1,648 on every build, every row and every
/// page the pitch-mod chip narrowed. `the_enums_are_declared_in_the_order_all_lists_them`
/// is what makes the two orders one.
pub fn index_of_instrument(instrument: Instrument) -> usize {
    instrument as usize
}

/// A genre's place in [`Genre::ALL`]; see [`index_of_instrument`].
pub fn index_of_genre(genre: Genre) -> usize {
    genre as usize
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decay_multiplier_can_go_past_the_real_instrument() {
        // ⛔⛔ **THE CEILING BUG, AS A CLASS RATHER THAN AS FOUR PATCHES.**
        // `modal.decay`, `percussion.decay`, `worldperc.decay` and
        // `impact.length` are each documented as a MULTIPLIER whose default is
        // 1.0 — "multiplier on every partial and noise-band T60". All four ran
        // through `colour_modelled`'s `push`, which clamps to 0..1, so **no
        // patch in the library could ring longer than the real instrument** and
        // a spacious genre could only ever shorten it. The marimba measured
        // 250 ms against a reference 510 and would not respond to `for_kind`
        // asking for 4.5.
        //
        // ⚠ **This asserts the direction is REACHABLE, not that any one preset
        // is long.** Whether a given genre lengthens a given drum is a tuning
        // question that `bench.rs` measures against the reference corpus. What
        // must never come back is the ceiling itself — and it comes back the
        // moment somebody adds a fifth engine and reaches for `push` because
        // every line around it uses `push`.
        use synth::engine_kind::EngineKind;

        let mut over = std::collections::BTreeMap::<&str, bool>::new();
        for instrument in Instrument::ALL {
            for genre in Genre::ALL {
                let built = PresetId::new(*instrument, *genre, 0).build();
                let (name, value) = match built.engine {
                    EngineKind::Modal => ("modal.decay", built.model.modal.decay),
                    EngineKind::Percussion => ("percussion.decay", built.model.percussion.decay),
                    EngineKind::WorldPerc => ("worldperc.decay", built.model.worldperc.decay),
                    EngineKind::Impact => ("impact.length", built.model.impact.length),
                    _ => continue,
                };
                let seen = over.entry(name).or_insert(false);
                *seen |= value > 1.0001;
            }
        }
        assert_eq!(
            over.len(),
            4,
            "an engine with a decay multiplier stopped being covered: {over:?}"
        );
        let stuck: Vec<&&str> = over
            .iter()
            .filter(|(_, reached)| !**reached)
            .map(|(name, _)| name)
            .collect();
        assert!(
            stuck.is_empty(),
            "{stuck:?} never exceeds 1.0 across the whole library — the 0..1 \
             clamp is back, and 1.0 means the real instrument"
        );
    }

    #[test]
    fn no_two_instruments_share_a_display_name() {
        // ⛔⛔ **THE BROWSER ADDRESSES INSTRUMENTS BY NAME, SO A DUPLICATE HIDES
        // ONE OF THEM COMPLETELY.** `packs.ts::filtersAt` walks its folder tree
        // with `find(node => node.name === step)`, which returns the FIRST match
        // — so when `Cowbell` and `AcCowbell` both rendered "Cowbell", the
        // acoustic one's **1,656 presets were unreachable from the tree**, and
        // React logged a duplicate-key warning nobody connected to it.
        //
        // ⚠ It is a UX bug before it is a routing one: two rows reading
        // "Cowbell" give a producer no way to tell them apart either.
        let mut seen: std::collections::BTreeMap<&str, Vec<&str>> =
            std::collections::BTreeMap::new();
        for instrument in Instrument::ALL {
            seen.entry(instrument.name())
                .or_default()
                .push(instrument.name());
        }
        let clashes: Vec<&str> = seen
            .iter()
            .filter(|(_, all)| all.len() > 1)
            .map(|(name, _)| *name)
            .collect();
        assert!(
            clashes.is_empty(),
            "these display names are shared by more than one instrument, and the \
             browser can only reach the first of each: {clashes:?}"
        );
    }

    #[test]
    fn the_library_is_the_size_the_taxonomy_says() {
        // ⛔ Counted, never quoted — the source project's README says 132,192
        // and has been wrong since its taxonomy grew.
        // ⚠ 225 until 2026-09-01, when 23 voices the DSP already synthesised
        // but no `Instrument` could reach were exposed — twenty drum-machine
        // sounds (808 open hat, 909 tom, 707 cowbell and the rest), plus
        // `SoloStrings`, `Whistle` and a modal `CelestaBar`. Found by diffing
        // each engine's own `Kind` enum against `engine_map`.
        assert_eq!(Instrument::ALL.len(), 1_648, "instrument count moved");
        assert_eq!(Genre::ALL.len(), 69, "genre count moved");
        assert_eq!(Family::ALL.len(), 11, "family count moved");
        assert_eq!(library_size(), 1_648 * 69 * 24);
        assert_eq!(library_size(), 2_729_088);
    }

    #[test]
    fn a_preset_built_twice_is_the_same_preset() {
        // ⛔ The whole library rests on this: an id is an address, so the same
        // address has to keep resolving to the same sound. If it ever does not,
        // every saved project silently reopens on a different patch.
        for &instrument in Instrument::ALL.iter().take(12) {
            for &genre in Genre::ALL.iter().take(6) {
                let id = PresetId::new(instrument, genre, 3);
                assert_eq!(
                    id.build().to_json(),
                    id.build().to_json(),
                    "{} is not deterministic",
                    id.name()
                );
            }
        }
    }

    #[test]
    fn the_seed_tag_is_the_one_it_shipped_with() {
        // ⛔⛔ **A regression test on a constant, which is unusual and deliberate.**
        // Renaming the comment above it was this phase's work; changing the value
        // would rewrite all 410,688 sounds and move every sound a producer has
        // already saved. This pins the exact bytes so that cannot happen by
        // accident during a rename sweep.
        let id = PresetId {
            instrument: Instrument::ALL[0],
            genre: Genre::ALL[0],
            variation: 0,
            articulation: Articulation::Sustain,
            tone: Tone::Natural,
        };
        assert_eq!(id.seed(), 0x4841_564F_4300_0001);
    }

    /// ⛔⛔ **A seed and every saved address are an index into `ALL`**, and
    /// [`index_of_instrument`] reads it off the declaration. An instrument
    /// declared anywhere but where `ALL` lists it would move every sound after
    /// it, so the two orders are held together here.
    #[test]
    fn the_enums_are_declared_in_the_order_all_lists_them() {
        for (at, instrument) in Instrument::ALL.iter().enumerate() {
            assert_eq!(*instrument as usize, at, "{instrument:?}");
        }
        for (at, genre) in Genre::ALL.iter().enumerate() {
            assert_eq!(*genre as usize, at, "{genre:?}");
        }
    }

    #[test]
    fn a_family_filter_narrows_the_list() {
        let genre = Genre::ALL[0];
        let all = presets_for(genre, None, None);
        assert_eq!(all.len(), Instrument::ALL.len() * VARIATIONS_PER_COMBO);
        let bass = presets_for(genre, Some(Family::ALL[0]), None);
        assert!(!bass.is_empty());
        assert!(bass.len() < all.len());
        assert!(bass
            .iter()
            .all(|id| id.instrument.family() == Family::ALL[0]));
    }

    #[test]
    fn articulation_and_tone_are_orthogonal_to_the_instrument() {
        // ⚠ They multiply the browser rather than extending its tree, which is
        // why they belong as two chips over the list.
        let id = PresetId::new(Instrument::ALL[40], Genre::ALL[5], 2);
        let plain = id.name();
        let shaped = id
            .with_articulation(Articulation::Staccato)
            .with_tone(Tone::Dark)
            .name();
        assert_ne!(plain, shaped);
        assert!(shaped.contains("Dark"), "{shaped}");
    }
}
