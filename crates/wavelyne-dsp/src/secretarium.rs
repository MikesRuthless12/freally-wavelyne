//! ⛔⛔ **THE FACTORY LIBRARY'S 248, NOT A ROSTER THIS REPOSITORY WALKED.**
//!
//! ▶ Owner instruction, said four times and then narrowed: *"i was supposed to
//! have all the same instruments as Freally MIDI Master"*, *"and Freally
//! Secretarium"*, *"those instruments, not made up ones"*, and on 2026-09-02
//! *"i need you to update all 225 instruments that you should have right now
//! with the instruments that i fixed today ... so there will be 248 total
//! instruments"*.
//!
//! ## ⛔ What this file used to do, and why that was wrong
//!
//! It **walked each engine's own `Kind::ALL`** and asked each kind its
//! `name()`. That was a real improvement on the eleven invented names before it
//! — it reached 197 instruments that were compiled in and unreachable — but it
//! is not the catalogue. It has two defects that only a comparison shows:
//!
//! 1. ⛔ **It could only see instruments a modelled engine names.** `SubBass`,
//!    `SawLead`, `WarmPad`, `Riser`, `VoxChop` and forty-six more are
//!    *wavetable* instruments: they are defined by a **patch**, not by a kind
//!    index, so no walk over `Kind::ALL` could ever produce one. That is the
//!    whole of the gap between 197 and 248.
//! 2. ⛔ **A kind index is not a sound.** Pinning `(Bowed, 2)` gives the bowed
//!    engine's default patch with its kind set to `Cello` — not the *Cello* a
//!    producer hears in `Freally MIDI Master`, which is
//!    `generator::generate` → `articulation::apply` → `tone::apply` over that
//!    kind. Two products, same name, different sound, and nothing failing.
//!
//! ## ▶ So the roster is the import's, and so is the patch
//!
//! [`freally_library::presets`] is `Freally MIDI Master`'s own preset module,
//! pinned at the workspace's shared tag (TASK-312; it was a vendored copy, gated
//! byte for byte, until then). Every row below is one of its `Instrument::ALL`, and
//! [`patch_for`] is `PresetId::build()` — **the same pure function, so the same
//! address renders the same audio in both products.** ⚠ Nothing here authors an
//! instrument, a name, a note or a decay, and TASK-195 says it never may.
//!
//! ⚠ **`natural_note` and the baker's per-family `shape` are gone.** The import
//! already carries `audition_note()` and `render_time()`, authored per
//! instrument from the same owner instruction those two were written for — a
//! tuba at C2 and a piccolo at C6 rather than a family average. Keeping local
//! copies would be a second opinion about what a violin sounds like.

use freally_library::presets::{engine_map::EngineChoice, Genre, PresetId};
use synth::engine_kind::EngineKind;
use synth::patch::Patch;

pub use freally_library::presets::Family;
// ⛔ **Re-exported so `wavelyne-app` need not depend on `freally-library`.**
//
// ⚠ **The dependency list is an argument, not a convenience.**
// `the_app_cannot_load_a_plugin` reasons about what the application crate can
// reach, and widening that list for one enum is how such an argument quietly
// stops being true. ▶ `wavelyne_app::tags` maps this into Wavelyne's own role
// vocabulary — see that module on why `Percussion` exists here and not there.
pub use freally_library::presets::{Instrument as FactoryInstrument, Role};
// ⛔ **The shelf enum, re-exported for the same reason `Family` is.** The
// browser has to name a shelf to draw one, and `wavelyne-app` deliberately does not
// depend on `freally-library` — the catalogue reaches it through this crate or not
// at all. ⚠ Adding that dependency to draw one row would pull the whole
// 1,648-instrument taxonomy into a crate that only ever wanted a name.
pub use freally_library::presets::Collection;

/// One playable instrument out of the factory library.
#[derive(Clone, Debug)]
pub struct Instrument {
    /// ⛔ **Stable id**, `factory.<variant>` — e.g. `factory.cello`.
    ///
    /// ⚠ **It goes in a project file**, so it is the taxonomy's own variant
    /// name rather than a position in a list: inserting an instrument must not
    /// renumber the ones after it. [`find`] also answers the previous
    /// `engine.index` ids so a project saved against the 197-roster still
    /// opens — see its own note.
    pub id: String,
    /// What the factory library calls it. ⚠ Taken from the taxonomy, never
    /// written here.
    pub name: &'static str,
    /// Which family a producer would look under. ⚠ The import's eleven, which
    /// are the ones `Freally MIDI Master`'s browser groups by.
    pub family: Family,
    /// The taxonomy entry itself, so a caller can reach `audition_note` and the
    /// rest without a second table.
    pub instrument: freally_library::presets::Instrument,
    /// Which engine renders it. ⚠ `Wavetable` for the instruments the import
    /// maps to no modelled engine, which is what they are.
    pub engine: EngineKind,
    /// ⛔ **The note it is auditioned at**, from the taxonomy's own
    /// `audition_note`.
    pub note: u8,
    /// Whether pitch means anything for it. ⚠ A cabasa has no key.
    pub pitched: bool,
    /// ⛔⛔ **WHETHER ITS PITCH CAN BE MODULATED**, from [`has_pitch_mod`].
    ///
    /// ▶ 91 of the 248 have it and 157 do not, and the split cuts straight
    /// through the families — which is why the browser filters on it rather
    /// than foldering by it.
    pub pitch_mod: bool,
    /// ⛔⛔ **WHICH SHELF IT SITS ON** — `Factory`, or one of the four Factory
    /// Expansions.
    ///
    /// ▶ Owner, 2026-09-05: *"you need to get the factory expansions from
    /// 'Freally MIDI Master' so i can test them in my DAW"*. The upstream's own
    /// reasoning for making them shelves rather than folders came across with
    /// them: they are *"their own shelves in the browser rather than being
    /// poured into folders a producer already knows, so Instruments still holds
    /// exactly what it held yesterday"*.
    ///
    /// ⚠ **Read off the taxonomy, never decided here.** `Instrument::collection`
    /// asks the expansion tables; a second opinion in this file is how a pack
    /// ends up with 349 instruments on one screen and 350 on another.
    pub collection: freally_library::presets::Collection,
}

/// ⛔⛔ **WHICH ENGINES CAN HAVE THEIR PITCH MODULATED.**
///
/// ▶ TASK-195 § 1, and it is `Freally MIDI Master`'s `part_fx::has_pitch_mod`
/// answering the same question: **Bowed, Wind, Vocal, Reed and Wavetable
/// only.**
///
/// ⚠ **The engine decides, not the family.** A struck or plucked instrument has
/// no sustained tone to bend — a marimba's pitch is set the instant the bar is
/// hit, and a modelled one behaves the same way. Offering the control there
/// would either do nothing or, worse, be implemented as a global detune that
/// un-models the instrument.
#[must_use]
pub const fn has_pitch_mod(engine: EngineKind) -> bool {
    matches!(
        engine,
        EngineKind::Bowed
            | EngineKind::Wind
            | EngineKind::Vocal
            | EngineKind::Reed
            | EngineKind::Wavetable
    )
}

/// ⛔ **The genre every browser row is built at.**
///
/// ⚠ A `PresetId` needs one, and the DAW's browser lists *instruments* rather
/// than the 410,688 presets. `Genre::ALL[0]` is the neutral archetype —
/// variation 0 of the first genre is the **signature** preset for the pair, per
/// `PresetId::build`. A producer who wants the other 409,000 reaches the genre
/// and variation on the device panel, not in a list this long.
fn browser_genre() -> Genre {
    Genre::ALL[0]
}

/// The short token used in an id, so `factory.cello` is readable in a project
/// file. ⚠ The taxonomy's own variant name, lowercased — a `Debug` that is load
/// bearing, which is why `the_ids_are_stable` pins a sample of them.
fn slug(instrument: freally_library::presets::Instrument) -> String {
    format!("{instrument:?}").to_lowercase()
}

/// The engine an instrument renders on. ⚠ `None` from the import means "keep
/// the wavetable archetype", which is an answer rather than a gap.
fn engine_of(instrument: freally_library::presets::Instrument) -> EngineKind {
    match freally_library::presets::engine_map::engine_for(instrument) {
        Some(EngineChoice::Modal(_)) => EngineKind::Modal,
        Some(EngineChoice::String(_)) => EngineKind::String,
        Some(EngineChoice::Bowed(_)) => EngineKind::Bowed,
        Some(EngineChoice::Wind(_)) => EngineKind::Wind,
        Some(EngineChoice::Piano(_)) => EngineKind::Piano,
        Some(EngineChoice::Reed(_)) => EngineKind::Reed,
        Some(EngineChoice::Vocal(_)) => EngineKind::Vocal,
        Some(EngineChoice::DrumMachine(_)) => EngineKind::DrumMachine,
        Some(EngineChoice::Percussion(_)) => EngineKind::Percussion,
        Some(EngineChoice::WorldPerc(_)) => EngineKind::WorldPerc,
        Some(EngineChoice::Impact(_)) => EngineKind::Impact,
        Some(EngineChoice::Signature(_)) => EngineKind::Signature,
        None => EngineKind::Wavetable,
    }
}

/// ⛔ **Whether a key means anything for this instrument.**
///
/// ⚠ **Read off the taxonomy's own role**, not off a family: `Role::None` is
/// how the import already says *"no pitched generator wants this"* — percussion,
/// risers and textures. A second table here would be a second opinion about
/// whether a cabasa has a key.
fn pitched(instrument: freally_library::presets::Instrument) -> bool {
    instrument.role() != freally_library::presets::Role::None
}

/// ⛔⛔ **BUILT ONCE.**
///
/// ⚠ Building the list allocates a `String` id for each of the **1,648**
/// instruments — the 248 on the Factory shelf and the expansions' 1,400. `find`
/// used to call a fresh walk, and `registry::build` calls `find` for **every
/// device it constructs** — so a gate that built every instrument once rebuilt
/// the whole list once per instrument (197 × 197 allocations when this was
/// written; 1,648 × 1,648 at today's count), and spent most of its time doing
/// that rather than making sound. It is a property of the binary; it cannot
/// change while the process runs.
static CATALOGUE: std::sync::LazyLock<Vec<Instrument>> = std::sync::LazyLock::new(build_catalogue);

/// ⛔ **Every instrument the factory library has**, in its own order.
#[must_use]
pub fn catalogue() -> &'static [Instrument] {
    &CATALOGUE
}

/// Every instrument the factory library has, owned.
///
/// ⚠ **A clone of all 1,648.** Callers that want *some* of them want
/// [`on_shelf`]; callers that only read want [`catalogue`].
#[must_use]
pub fn all() -> Vec<Instrument> {
    CATALOGUE.clone()
}

/// ⛔⛔ **ONE SHELF'S INSTRUMENTS, BORROWED — NOT THE WHOLE LIBRARY, CLONED.**
///
/// ▶ **This exists because the upstream hit the same thing and said why.** When
/// `Freally MIDI Master`'s File Explorer moved from entering the library at a
/// *family* to entering it at a **shelf**, its `presets_for` grew a `collection`
/// parameter with this note: *"a `retain` after the fact meant building all 1,648
/// instruments × 24 variations (39,552 ids, ~633 KB) and throwing four fifths
/// away, on every page of every scroll, on the thread a DAW draws its window
/// from."*
///
/// ⛔ **Wavelyne's browser entered at a shelf too, and was doing exactly that.**
/// `preview::devices_in` called `all()` — a clone of every one of the 1,648 rows,
/// each allocating a `String` for its id — and then dropped four fifths of them.
/// The Factory shelf holds **248** and the four expansions **1,400** between
/// them, so **at least 1,298 of those allocations were wasted on every listing**,
/// and a listing happens whenever a producer opens or re-filters the browser.
///
/// ⚠ It borrows from the built-once `CATALOGUE`, so nothing is copied until a
/// caller asks for it — and the caller then clones only the id it was going to
/// need anyway.
///
/// ⛔ **The shelf is read off the taxonomy**, never decided here. See
/// [`Instrument::collection`].
pub fn on_shelf(shelf: Collection) -> impl Iterator<Item = &'static Instrument> {
    CATALOGUE.iter().filter(move |row| row.collection == shelf)
}

fn build_catalogue() -> Vec<Instrument> {
    freally_library::presets::Instrument::ALL
        .iter()
        .map(|&instrument| {
            let engine = engine_of(instrument);
            Instrument {
                id: format!("factory.{}", slug(instrument)),
                name: instrument.name(),
                family: instrument.family(),
                instrument,
                engine,
                note: instrument.audition_note(),
                pitched: pitched(instrument),
                pitch_mod: has_pitch_mod(engine),
                collection: instrument.collection(),
            }
        })
        .collect()
}

/// Look one up by id. ⚠ Over the built-once [`catalogue`], not a fresh walk.
///
/// ⛔ **It also answers the previous roster's `engine.index` ids.** A project
/// saved before 2026-09-02 refers to a `Cello` as `bowed.2`, and a device that
/// stops resolving takes its automation's meaning with it — FR-042's whole
/// point. ⚠ The alias is a *read* path only: nothing writes an `engine.index` id
/// any more, so it drains as projects are re-saved rather than living for ever.
#[must_use]
pub fn find(id: &str) -> Option<&'static Instrument> {
    if let Some(hit) = CATALOGUE.iter().find(|i| i.id == id) {
        return Some(hit);
    }
    legacy(id)
}

/// The previous roster's `engine.index` ids, resolved through the engine's own
/// `Kind::ALL` to a name, and that name matched against the catalogue.
///
/// ⚠ **By name rather than by a stored table**, because the walk that produced
/// those ids took its names from the same `Kind::ALL` the import's
/// `engine_map` routes to — so the name is the one thing the two rosters
/// provably share.
fn legacy(id: &str) -> Option<&'static Instrument> {
    let (engine, index) = id.split_once('.')?;
    let index: usize = index.parse().ok()?;
    let name = legacy_name(engine, index)?;
    CATALOGUE.iter().find(|i| i.name == name)
}

/// What the previous roster called `<engine>.<index>`.
fn legacy_name(engine: &str, index: usize) -> Option<&'static str> {
    use synth::bowed::BowedKind;
    use synth::drummachine::DrumMachineKind;
    use synth::impact::ImpactKind;
    use synth::modal::ModalKind;
    use synth::percussion::PercKind;
    use synth::piano::PianoKind;
    use synth::reed::ReedKind;
    use synth::signature::SignatureKind;
    use synth::string_voice::StringKind;
    use synth::vocal::VocalKind;
    use synth::wind::WindKind;
    use synth::worldperc::WorldPercKind;

    match engine {
        "bowed" => BowedKind::ALL.get(index).map(|k| k.name()),
        "string" => StringKind::ALL.get(index).map(|k| k.name()),
        "wind" => WindKind::ALL.get(index).map(|k| k.name()),
        "piano" => PianoKind::ALL.get(index).map(|k| k.name()),
        "reed" => ReedKind::ALL.get(index).map(|k| k.name()),
        "vocal" => VocalKind::ALL.get(index).map(|k| k.name()),
        "modal" => ModalKind::ALL.get(index).map(|k| k.name()),
        "percussion" => PercKind::ALL.get(index).map(|k| k.name()),
        "worldperc" => WorldPercKind::ALL.get(index).map(|k| k.name()),
        "impact" => ImpactKind::ALL.get(index).map(|k| k.name()),
        "drummachine" => DrumMachineKind::ALL.get(index).map(|k| k.name()),
        "signature" => SignatureKind::ALL.get(index).map(|k| k.name()),
        _ => None,
    }
}

/// ⛔⛔ **THE PATCH THAT PLAYS THIS INSTRUMENT — THE IMPORT'S, NOT ONE BUILT
/// HERE.**
///
/// ▶ `PresetId::build()` is `generator::generate` → `articulation::apply` →
/// `tone::apply`, and it is the *whole* sound: the engine, the kind inside it,
/// the filter, the envelopes, the modulation matrix and the effect chain. ⚠ The
/// version of this that set `patch.engine` and a kind index produced the bowed
/// engine's **default** patch with `Cello` selected, which is a different sound
/// from the Cello the plugin plays under the same name.
///
/// ⛔ **This is the guarantee TASK-195 asks to verify**: *"the same `PresetId`
/// renders the same audio in both products"*. It holds because this is the same
/// function in the same crate, MIDI Master's own at the shared tag (TASK-312),
/// and `tests/the_factory_sounds_the_same.rs` holds every preset's render to
/// what it was.
#[must_use]
pub fn patch_for(instrument: &Instrument) -> Patch {
    PresetId::new(instrument.instrument, browser_genre(), 0).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_shelf_is_the_same_answer_the_filter_gave() {
        // ⛔ **The replacement, held to the thing it replaced.** `devices_in` used
        // to clone all 1,648 rows and `.filter` them; it now asks `on_shelf`. If
        // the two ever disagree, a shelf gains or loses instruments and every
        // total elsewhere stays right — which is the shape of failure the
        // expansions gate was written for.
        for &shelf in freally_library::presets::Collection::ALL {
            let narrowed: Vec<&Instrument> = on_shelf(shelf).collect();
            let filtered: Vec<&Instrument> = catalogue()
                .iter()
                .filter(|i| i.collection == shelf)
                .collect();
            assert_eq!(
                narrowed.len(),
                filtered.len(),
                "⛔ on_shelf({shelf:?}) returned {} rows and the filter returned {}",
                narrowed.len(),
                filtered.len()
            );
            // ⚠ Same rows in the same order — the browser sorts afterwards, but a
            // narrowing that reordered would make that sort the only thing
            // holding the list together.
            assert!(
                narrowed.iter().zip(&filtered).all(|(a, b)| a.id == b.id),
                "⛔ on_shelf({shelf:?}) returned different instruments from the filter"
            );
        }
    }

    #[test]
    fn the_shelves_partition_the_roster() {
        // ⛔⛔ **EVERY INSTRUMENT IS ON EXACTLY ONE SHELF.** Not a tag set: if the
        // five shelves double-counted or dropped one, the browser would show a
        // roster that adds up to something other than the library and nothing
        // else would notice. ⚠ This is the anti-vacuity half of the test above —
        // `on_shelf` agreeing with a filter that was itself wrong would pass it.
        let counted: usize = freally_library::presets::Collection::ALL
            .iter()
            .map(|&shelf| on_shelf(shelf).count())
            .sum();
        assert_eq!(
            counted,
            catalogue().len(),
            "⛔ the five shelves hold {counted} instruments and the roster holds {}",
            catalogue().len()
        );
        assert!(
            freally_library::presets::Collection::ALL
                .iter()
                .all(|&shelf| on_shelf(shelf).count() > 0),
            "⛔ a shelf is empty — a folder a producer can open onto nothing"
        );
    }

    #[test]
    fn the_roster_is_the_import_and_the_factory_shelf_is_still_248() {
        // ⛔⛔ **248 IS NOW THE *FACTORY SHELF*, NOT THE ROSTER.**
        //
        // ▶ The four Factory Expansions landed 2026-09-05 and took the roster to
        // 1,648. ⚠ **The 248 is still asserted, on the shelf**, because that is
        // the number with a meaning: *Instruments* on the browser's home screen
        // holds exactly what it held before the packs arrived, and a change that
        // poured 1,400 rows into that folder would leave the total right and the
        // screen wrong.
        assert_eq!(
            catalogue()
                .iter()
                .filter(|row| row.collection == freally_library::presets::Collection::Factory)
                .count(),
            248,
            "the Factory shelf moved"
        );
        assert_eq!(catalogue().len(), 1_648);
        assert_eq!(
            catalogue().len(),
            freally_library::presets::Instrument::ALL.len()
        );
        // ⛔ Names come from the taxonomy or they are invented. This is the
        // assertion that made the difference the first time.
        for (row, &imported) in catalogue()
            .iter()
            .zip(freally_library::presets::Instrument::ALL)
        {
            assert_eq!(row.name, imported.name(), "a name drifted from the import");
        }
    }

    #[test]
    fn every_id_is_unique_and_stable() {
        // ⚠ An id goes in a project file, so a collision is two instruments that
        // reopen as one — and a rename is a device that stops resolving.
        let mut ids: Vec<&str> = catalogue().iter().map(|i| i.id.as_str()).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "two instruments share an id");

        // A sample, pinned: `slug` is a `Debug` impl doing load-bearing work.
        assert!(find("factory.cello").is_some());
        assert!(find("factory.subbass").is_some());
        assert!(find("factory.grandpiano").is_some());
        assert!(find("factory.chaugong").is_some());
    }

    #[test]
    fn a_project_saved_against_the_old_roster_still_opens() {
        // ⛔ FR-042: a device that vanishes takes its automation's meaning with
        // it. `bowed.2` was `Cello` before 2026-09-02.
        let cello = find("bowed.2").expect("the old Cello id no longer resolves");
        assert_eq!(cello.name, "Cello");
        assert_eq!(cello.id, "factory.cello");
        // ⚠ And an id from the old scheme that never named anything is still
        // `None` rather than silently resolving to the first row.
        assert!(find("bowed.9999").is_none());
        assert!(find("nosuchengine.0").is_none());
    }

    #[test]
    fn the_wavetable_instruments_are_the_ones_the_walk_could_not_see() {
        // ⛔⛔ **THE WHOLE GAP BETWEEN 197 AND 248, AS AN ASSERTION.**
        //
        // A walk over each engine's `Kind::ALL` produces only instruments a
        // modelled engine names. These are defined by a patch instead, so no
        // walk could ever have reached them — and each one is a row a producer
        // asked for by name.
        for id in [
            "factory.subbass",
            "factory.sawlead",
            "factory.warmpad",
            "factory.riser",
            "factory.voxchop",
        ] {
            let found = find(id).unwrap_or_else(|| panic!("{id} is missing"));
            assert_eq!(
                found.engine,
                EngineKind::Wavetable,
                "{id} should be a wavetable instrument"
            );
        }
    }

    #[test]
    fn ninety_one_of_them_can_have_their_pitch_modulated() {
        // ⛔ TASK-195 § 1: *"91 of 248 have it, 157 do not"*, and the split cuts
        // through the families — which is why the browser filters rather than
        // folders. ⚠ Counted here so a change to `engine_map` that moves an
        // instrument between engines is visible rather than silent.
        // ⚠ **Counted over the FACTORY SHELF**, because that is the roster
        // TASK-195 measured. The four Factory Expansions arrived 2026-09-05 and
        // every one of their 1,400 instruments is a wavetable patch — so all of
        // them have it, and folding them into this number would replace a
        // measured split with an arithmetic identity that can never go red.
        let factory = || {
            catalogue()
                .iter()
                .filter(|i| i.collection == freally_library::presets::Collection::Factory)
        };
        let with = factory().filter(|i| i.pitch_mod).count();
        assert_eq!(with, 91, "the pitch-modulation split moved");
        assert_eq!(factory().count() - with, 157);

        // ⛔ **The packs are wavetable to the last one**, which is what makes the
        // narrowing above honest rather than convenient. A pack instrument that
        // mapped to a modelled engine would lose its pitch modulation without
        // anything saying so.
        assert!(
            catalogue()
                .iter()
                .filter(|i| i.collection != freally_library::presets::Collection::Factory)
                .all(|i| i.pitch_mod),
            "an expansion instrument cannot have its pitch modulated"
        );

        // And it follows the engine, never the family.
        for row in catalogue() {
            assert_eq!(row.pitch_mod, has_pitch_mod(row.engine), "{}", row.name);
        }
    }

    #[test]
    fn the_percussion_family_is_split_and_that_is_the_point() {
        // ⛔ TASK-195 § 3: *"Percussion alone is 11 with, 82 without"* — a folder
        // would have to duplicate most of the tree.
        let perc: Vec<&Instrument> = catalogue()
            .iter()
            .filter(|i| i.family == Family::Percussion)
            .collect();
        let with = perc.iter().filter(|i| i.pitch_mod).count();
        assert!(
            with > 0 && with < perc.len(),
            "Percussion is {with} with / {} without — if it ever becomes all or \
             nothing, the filter could become a folder and this test should say so",
            perc.len() - with
        );
    }

    #[test]
    fn a_patch_is_the_imports_own_and_names_itself() {
        // ⛔ The guarantee: the same `PresetId` builds the same patch. Anything
        // that made this a locally-assembled patch would break it silently.
        for row in catalogue().iter().take(24) {
            let patch = patch_for(row);
            assert!(
                !patch.name.is_empty(),
                "{} builds an unnamed patch",
                row.name
            );
            assert_eq!(
                patch.engine, row.engine,
                "{} claims one engine and builds another",
                row.name
            );
        }
    }

    #[test]
    fn an_unpitched_instrument_is_marked_as_one() {
        // ⚠ A cabasa has no key. Read off the taxonomy's `Role::None`, not a
        // family guess.
        let cabasa = find("factory.cabasa").expect("Cabasa is missing");
        assert!(!cabasa.pitched);
        let cello = find("factory.cello").expect("Cello is missing");
        assert!(cello.pitched);
    }
}
