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
//!
//! ## ⛔⛔ Every factory preset, not only each instrument's signature — TASK-361I
//!
//! ▶ Owner, 2026-10-29: *"Yes, every variant, in M2"*. A part dragged from
//! MIDI Master's Song Mode names its preset by MIDI Master's `format_id` —
//! `instrument.genre.variation.articulation.tone` — and every row above is one
//! preset of its instrument: the **signature**, `<instrument>.0.0.0.0`. Any
//! other genre, variation, articulation or tone landed on that signature.
//!
//! ⛔ **A variant is a type id**: `factory.<instrument>@<genre>.<variation>.
//! <articulation>.<tone>` — `factory.cello@3.5.0.0` — the last four fields
//! exactly as `freally_library::library::format_id` writes them, and read back
//! by its own `parse_id`, so this file forks none of the library's code.
//!
//! ⚠ **Why a type id and not the device's state or a control**, which is the
//! smallest change to the model that carries a variant everywhere a project
//! goes:
//!
//! - **The model does not change.** `DeviceKind::Stock { type_id }` is already
//!   a string, and a save and a load, an undo, a recipe line and a peer in a
//!   room all carry it as it is. The project format is untouched, and a project
//!   saved before this opens exactly as it did: a signature keeps its plain
//!   `factory.<instrument>`.
//! - **The render graph builds a device from its type id alone**
//!   (`registry::build`, then the saved controls), so the id is the one thing
//!   that reaches the patch. A variant in `Device::state` or in a control would
//!   need every door that builds a device widened to carry it, and a control
//!   would add a knob to Crucible's panel that turns between every preset the
//!   library has.
//! - **The instrument by its slug, the rest by MIDI Master's indices.** The
//!   slug is this file's rule — inserting an instrument must not renumber the
//!   ones after it. The genre, variation, articulation and tone lists are
//!   append-only upstream because MIDI Master's own sessions store those same
//!   indices.
//!
//! ⛔ **One spelling per sound.** The signature is the plain id and never
//! `@0.0.0.0`, and a variant reads back only in the form [`id_of`] writes —
//! no leading zero, no `+`, no fifth field — because a type id is compared as a
//! string (the render graph's carry, the latency cache, a peer's copy), and two
//! spellings of one sound would be two devices that disagree about whether they
//! are the same.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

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
    /// ⛔⛔ **WHICH PRESET IT PLAYS** — TASK-361I.
    ///
    /// ▶ The instrument's signature for every row of the [`catalogue`], and the
    /// variant's own for a row [`find`] makes for `factory.<instrument>@…`.
    /// [`patch_for`] builds exactly this, so the id a device holds and the
    /// sound it makes are one fact rather than two kept in step.
    pub preset: PresetId,
}

impl Instrument {
    /// ⚠ **Whether this is its instrument's signature** — a row of the
    /// [`catalogue`], which is what the browser lists.
    #[must_use]
    pub fn is_signature(&self) -> bool {
        self.preset == signature_preset(self.instrument)
    }

    /// ⛔ **Its instrument's signature row** — itself, for a catalogue row; the
    /// row a variant is a variant of, otherwise. ⚠ The browser lists this one,
    /// so a caller that finds a device through the browser's index finds a
    /// variant's instrument here.
    #[must_use]
    pub fn signature(&self) -> Option<&'static Self> {
        CATALOGUE
            .iter()
            .find(|row| row.instrument == self.instrument)
    }

    /// The preset's own name — *"Cinematic Dark Cello Legato 02"* — as MIDI
    /// Master's browser shows it. ⚠ The taxonomy's proper nouns, untranslated,
    /// which is how upstream treats it too (`PresetId::name`).
    #[must_use]
    pub fn preset_name(&self) -> String {
        self.preset.name()
    }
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
/// than every preset. `Genre::ALL[0]` is the neutral archetype — variation 0 of
/// the first genre is the **signature** preset for the pair, per
/// `PresetId::build`. ⚠ Every other preset is reached by its id
/// (`factory.<instrument>@…`, TASK-361I) — a part dragged from MIDI Master
/// carries one — and not by a list millions of rows long.
fn browser_genre() -> Genre {
    Genre::ALL[0]
}

/// ⛔ **An instrument's signature preset** — the browser's genre, variation 0,
/// sustained and natural: what `format_id` writes as `<instrument>.0.0.0.0`.
fn signature_preset(instrument: freally_library::presets::Instrument) -> PresetId {
    PresetId::new(instrument, browser_genre(), 0)
}

/// ⛔ **What separates an instrument's id from one of its presets** —
/// `factory.cello@3.5.0.0`. See the module note.
pub const VARIANT_MARK: char = '@';

/// ⛔⛔ **THE TYPE ID A PROJECT HOLDS FOR A PRESET** — TASK-361I.
///
/// ▶ The signature is its instrument's plain id, `factory.cello`, exactly as
/// before; any other preset is that id, [`VARIANT_MARK`], and the last four
/// fields of MIDI Master's own `format_id` — written by its function, not
/// re-spelled here. ⚠ The one writer: [`find`] reads back only what this
/// writes.
#[must_use]
pub fn id_of(preset: PresetId) -> String {
    let instrument = format!("factory.{}", slug(preset.instrument));
    if preset == signature_preset(preset.instrument) {
        return instrument;
    }
    let address = freally_library::library::format_id(&preset);
    // ⚠ `format_id` always writes five fields; the first is the instrument,
    // which the slug has already said.
    let fields = address.split_once('.').map_or("", |(_, rest)| rest);
    format!("{instrument}{VARIANT_MARK}{fields}")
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
                preset: signature_preset(instrument),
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
///
/// ⛔⛔ **And every variant, `factory.<instrument>@…`** — TASK-361I — answered
/// with a row of its own: its instrument's name, family, note and shelf, and
/// **its own preset and the engine that preset plays on.** ⚠ The engine is
/// the reason it is a row of its own and not the instrument's: a Pizzicato
/// moves a bowed instrument onto the String engine (`articulation::apply`),
/// and the Engine selector a device is seeded with is read off this row
/// (`wavelyne_app::panel::defaults_of`) — a selector that disagreed with the
/// patch would un-pin it, and a Pizzicato cello would play the bowed engine's
/// default sound. See `variant` below.
#[must_use]
pub fn find(id: &str) -> Option<&'static Instrument> {
    // ⚠ No catalogue id holds the mark, so a variant never matches a row below,
    // and a signature never reaches the parser.
    if id.contains(VARIANT_MARK) {
        return variant(id);
    }
    if let Some(hit) = CATALOGUE.iter().find(|i| i.id == id) {
        return Some(hit);
    }
    legacy(id)
}

/// ⛔ **A preset by MIDI Master's own id** — `format_id`'s
/// `instrument.genre.variation.articulation.tone` — as the row [`find`]
/// answers for it: the catalogue's for a signature, a variant's otherwise.
///
/// ⚠ **Read by MIDI Master's own `parse_id`**, which range-checks every field
/// against the taxonomy, and then held to be exactly what `format_id` writes
/// back — the one-spelling rule the module note gives, at the other door. A
/// field this build's library does not have is `None`.
#[must_use]
pub fn find_by_format_id(text: &str) -> Option<&'static Instrument> {
    let preset = freally_library::library::parse_id(text)?;
    if freally_library::library::format_id(&preset) != text {
        return None;
    }
    // ⚠ Read once: the instrument's row is the signature's, and any other
    // preset is that row's variant — never parsed again through its type id.
    let base = CATALOGUE
        .iter()
        .find(|row| row.instrument == preset.instrument)?;
    if preset == base.preset {
        return Some(base);
    }
    let id = id_of(preset);
    if let Some(&hit) = variants().get(&id) {
        return Some(hit);
    }
    kept(&id, base, preset)
}

/// ⛔⛔ **THE MOST VARIANT ROWS ONE PROCESS MAKES.**
///
/// ⚠ A variant's row is made once and kept for the life of the process —
/// [`find`] answers `&'static`, as it always has, and every caller across the
/// workspace relies on that. So the rows are bounded: a hostile project naming
/// a million distinct variants must not grow this table for ever. ⚠ Past it a
/// new variant is `None`: a named placeholder that keeps its position and its
/// state, exactly what a device this build does not know already is.
///
/// ⛔⛔ **A HOSTILE INPUT'S BOUND, NEVER A PRODUCER'S** — B-8 of the M2
/// closeout review. ▶ It was sixteen thousand, and a long session could
/// spend it: every variant after that — a Song Mode drop included — played as
/// a placeholder until the application restarted. ⚠ **Why not an LRU**: a row
/// is leaked to be `&'static`, so a table that forgot one could not free it,
/// and the next ask would leak a fresh copy — every plan rebuild asks for every
/// device it builds, fifty times a second while automation plays, so a session
/// one row past the table would leak a row per device per rebuild. A table
/// that never forgets leaks each distinct variant once. ▶ So the ceiling is
/// sized in memory instead: a quarter of a million rows is some tens of
/// megabytes at worst, and only a stream of distinct ids nobody's sessions
/// would name reaches it — every row comes from a project or a drop.
const MAX_VARIANTS: usize = 262_144;

/// Every variant row made so far, by its id.
static VARIANTS: LazyLock<Mutex<HashMap<String, &'static Instrument>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// ⚠ The table, whatever a panicking holder left it as: an insert either
/// happened or did not, so a poisoned lock still holds rows that are whole.
fn variants() -> MutexGuard<'static, HashMap<String, &'static Instrument>> {
    VARIANTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// ⛔ **A variant's row, made the first time its id is asked for.**
fn variant(id: &str) -> Option<&'static Instrument> {
    if let Some(&hit) = variants().get(id) {
        return Some(hit);
    }
    let (base, preset) = parse_variant(id)?;
    kept(id, base, preset)
}

/// ⛔ **`preset`'s row, made and kept under `id`** — `base`, its instrument's
/// signature row, on the preset and the engine its patch plays.
///
/// ⚠ The patch is built OUTSIDE the lock — it is the slow half, microseconds
/// rather than nanoseconds — and the table is asked again before the row is
/// kept, so two threads racing one id keep one row.
///
/// ⛔ **And never for a row the table will refuse** — B-8. The cap was looked
/// at after the build, so every lookup past it built a patch only to throw it
/// away, on every ask.
fn kept(id: &str, base: &'static Instrument, preset: PresetId) -> Option<&'static Instrument> {
    {
        let held = variants();
        if let Some(&hit) = held.get(id) {
            return Some(hit);
        }
        if held.len() >= MAX_VARIANTS {
            return None;
        }
    }
    // ⛔ **The engine its patch plays on, asked of the patch** — never decided
    // here from the articulation. `PresetId::build` is the one place that knows.
    let engine = preset.build().engine;

    let mut held = variants();
    if let Some(&hit) = held.get(id) {
        return Some(hit);
    }
    if held.len() >= MAX_VARIANTS {
        return None;
    }
    let row: &'static Instrument = Box::leak(Box::new(Instrument {
        id: id.to_owned(),
        engine,
        pitch_mod: has_pitch_mod(engine),
        preset,
        ..base.clone()
    }));
    held.insert(id.to_owned(), row);
    Some(row)
}

/// ⛔ **A variant id read back** — its instrument's catalogue row and the
/// preset — or `None`.
///
/// ⚠ The instrument by its catalogue id only — never a legacy alias — and the
/// four fields through MIDI Master's `parse_id`, which refuses an index past
/// any of the taxonomy's lists. ⛔ Then the one-spelling rule: the preset must
/// write back as exactly `id`, so `@0.0.0.0` (the signature's plain id),
/// `@03.5.0.0` and `@+3.5.0.0` are not variants.
fn parse_variant(id: &str) -> Option<(&'static Instrument, PresetId)> {
    let (instrument, fields) = id.split_once(VARIANT_MARK)?;
    // ⚠ The catalogue is `Instrument::ALL` in its own order, so its position is
    // the index `format_id` writes — and the round trip below proves it.
    let at = CATALOGUE.iter().position(|row| row.id == instrument)?;
    let preset = freally_library::library::parse_id(&format!("{at}.{fields}"))?;
    (id_of(preset) == id).then(|| (&CATALOGUE[at], preset))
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
///
/// ⛔ **The row's own preset** — TASK-361I. A catalogue row's is the signature
/// this always built, `PresetId::new(instrument, Genre::ALL[0], 0)`, so every
/// signature's patch is the one it was to the bit; a variant row's is its own
/// (`tests/a_variant_sounds_as_the_library_makes_it.rs`).
#[must_use]
pub fn patch_for(instrument: &Instrument) -> Patch {
    instrument.preset.build()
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

    // ── TASK-361I: every factory preset ────────────────────────────────────

    fn cello() -> &'static Instrument {
        find("factory.cello").expect("Cello is missing")
    }

    /// A preset of the Cello by MIDI Master's four indices.
    fn cello_at(genre: usize, variation: usize, articulation: usize, tone: usize) -> PresetId {
        PresetId {
            genre: Genre::ALL[genre],
            articulation: freally_library::library::ARTICULATIONS[articulation],
            tone: freally_library::library::TONES[tone],
            ..PresetId::new(cello().instrument, Genre::ALL[0], variation)
        }
    }

    #[test]
    fn a_preset_s_id_is_its_instrument_s_and_four_of_midi_master_s_fields() {
        // ⛔ The signature keeps the id every project already holds.
        assert_eq!(id_of(cello_at(0, 0, 0, 0)), "factory.cello");
        // ⛔ Any other is the instrument, the mark, and `format_id`'s last four.
        let variant = cello_at(3, 5, 6, 2);
        assert_eq!(id_of(variant), "factory.cello@3.5.6.2");
        let address = freally_library::library::format_id(&variant);
        assert!(address.ends_with(".3.5.6.2"), "{address}");
        // ⚠ And it reads back as that preset.
        let found = find("factory.cello@3.5.6.2").expect("a variant id does not resolve");
        assert_eq!(found.preset, variant);
        assert_eq!(found.id, "factory.cello@3.5.6.2");
        // ⛔ Every catalogue row is its own signature, under the id it had.
        for row in catalogue() {
            assert!(row.is_signature(), "{} is not a signature", row.id);
            assert_eq!(id_of(row.preset), row.id);
        }
    }

    #[test]
    fn a_preset_has_one_spelling_and_nothing_else_resolves() {
        // ⛔ A type id is compared as a string; two spellings of one sound would
        // be two devices. And a field the library does not have is not guessed.
        for refused in [
            "factory.cello@0.0.0.0",
            "factory.cello@03.5.0.0",
            "factory.cello@+3.5.0.0",
            "factory.cello@3.5.0",
            "factory.cello@3.5.0.0.0",
            "factory.cello@3.24.0.0",
            "factory.cello@69.0.0.0",
            "factory.cello@0.0.14.0",
            "factory.cello@0.0.0.10",
            "factory.cello@3.5.0.0@1",
            "factory.cello@",
            "@3.5.0.0",
            "bowed.2@3.5.0.0",
            "factory.there-is-no-such-instrument@3.5.0.0",
        ] {
            assert!(find(refused).is_none(), "{refused} resolved");
        }
    }

    #[test]
    fn a_variant_is_its_instrument_on_the_engine_its_patch_plays() {
        // ⛔ Pizzicato moves a bowed instrument onto the String engine; the row
        // says so, or the Engine selector a device is seeded with un-pins it.
        let pizzicato = find("factory.cello@0.0.6.0").expect("the Pizzicato does not resolve");
        assert_eq!(pizzicato.engine, EngineKind::String);
        assert_eq!(patch_for(pizzicato).engine, EngineKind::String);
        assert!(!pizzicato.pitch_mod);
        assert!(!pizzicato.is_signature());
        // ⚠ Everything else is the instrument's.
        let cello = cello();
        assert_eq!(pizzicato.name, cello.name);
        assert_eq!(pizzicato.family, cello.family);
        assert_eq!(pizzicato.note, cello.note);
        assert_eq!(pizzicato.collection, cello.collection);
        assert_eq!(
            pizzicato.signature().map(|row| row.id.as_str()),
            Some("factory.cello")
        );
        assert!(pizzicato.preset_name().contains("Cello"));
        // ⚠ A variant on its own engine keeps it.
        assert_eq!(
            find("factory.cello@3.5.0.0").map(|row| row.engine),
            Some(EngineKind::Bowed)
        );
    }

    #[test]
    fn a_variant_row_is_made_once() {
        let first = find("factory.cello@7.1.0.4").expect("resolves");
        let again = find("factory.cello@7.1.0.4").expect("resolves");
        assert!(
            std::ptr::eq(first, again),
            "⛔ a second ask made a second row"
        );
    }

    #[test]
    fn midi_master_s_id_finds_the_same_row() {
        let at = catalogue()
            .iter()
            .position(|row| row.id == "factory.cello")
            .expect("Cello is missing");
        let signature = find_by_format_id(&format!("{at}.0.0.0.0")).expect("the signature");
        assert!(std::ptr::eq(signature, cello()));
        let variant = find_by_format_id(&format!("{at}.3.5.6.2")).expect("a variant");
        assert_eq!(variant.id, "factory.cello@3.5.6.2");
        // ⚠ MIDI Master's spelling only, and only what its library has.
        for refused in [
            format!("{at}.03.5.6.2"),
            format!("{at}.3.5.6"),
            format!("{at}.3.24.0.0"),
            "999999.0.0.0.0".to_owned(),
        ] {
            assert!(find_by_format_id(&refused).is_none(), "{refused} resolved");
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
