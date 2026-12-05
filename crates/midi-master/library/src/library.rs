//! The factory library as the page asks for it: counted, paged and addressed by
//! a string (TASK-148, TASK-150).
//!
//! ## Why this is a second *source* rather than a second folder
//!
//! [`crate::explorer`] is saved roots, one folder listing and a canonical
//! containment check that refuses any path outside a root — all of which exists
//! because **a path arriving from a webview is untrusted**. The factory library
//! has no paths at all: a sound is addressed by [`PresetId`], five small
//! integers. So the containment rules do not apply to it, because there is
//! nothing to contain.
//!
//! ⛔⛔ **That does not make the id trusted, and this module's whole job is that
//! distinction.** The page sends back a string it was given, and a page can send
//! back any string it likes. [`parse_id`] therefore bounds-checks **every**
//! index against the taxonomy rather than indexing with it — the same boundary
//! discipline `explorer.rs` applies to a path, applied to an address.
//!
//! ## Paging, and why there is no "give me everything"
//!
//! ⚠ **`presets_for` is 5,400 rows for one genre with no family filter, and the
//! whole space is 410,688.** Serializing either across the bridge would be a
//! multi-megabyte JSON string built on the editor thread. [`page`] answers with
//! a window and a total, which is what a virtualized list actually needs.

use std::sync::OnceLock;

use serde::Serialize;

use super::presets::{
    Articulation, Collection, Family, Genre, Instrument, PresetId, Role, Tone, VARIATIONS_PER_COMBO,
};

/// The most rows one call will answer with.
///
/// ⚠ **A cap on the reply, not on the list.** The page asks for the window it
/// can see; this is what stops a page asking for 410,688 of them in one call and
/// building the string this module exists to avoid.
const MAX_PAGE: usize = 500;

/// One row of the browser.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// The address, as [`format_id`] writes it.
    pub id: String,
    /// Exactly [`PresetId::name`] and nothing assembled elsewhere.
    pub name: String,
    pub instrument: String,
    pub family: String,
}

/// A window into a slice of the library.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// How many rows the slice holds in total, so the list can size its
    /// scrollbar without fetching them.
    pub total: usize,
    /// Where `rows` starts within the slice.
    pub offset: usize,
    pub rows: Vec<Row>,
}

/// The eleven families, in taxonomy order.
pub fn families() -> Vec<String> {
    Family::ALL
        .iter()
        .map(|family| family.name().to_owned())
        .collect()
}

/// The shipped collections, in the order [`instrument_collections`] indexes them.
///
/// ⛔ Mike, 2026-09-04: *"put them as 'Factory Expansion' instead of in the
/// 'Instruments'"*. This is the browser's **outermost** grouping — collection,
/// then family, then instrument — so 1,400 new rows arrive as four shelves
/// instead of making every folder a producer already knows six times longer.
pub fn collections() -> Vec<String> {
    Collection::ALL
        .iter()
        .map(|collection| collection.name().to_owned())
        .collect()
}

/// The collection index of each instrument, parallel to [`instruments`].
///
/// ⚠ **Indices rather than names**, matching every other axis in this response.
/// ⚠ **A parallel array rather than "everything from index 248 up".** The
/// expansions happen to be contiguous at the end of the taxonomy today, and an
/// index would be one inserted Factory instrument away from silently reclassifying
/// every shelf at once.
pub fn instrument_collections() -> Vec<usize> {
    Instrument::ALL
        .iter()
        .map(|instrument| {
            let collection = instrument.collection();
            Collection::ALL
                .iter()
                .position(|candidate| *candidate == collection)
                .unwrap_or(0)
        })
        .collect()
}

/// The 1,648 instruments, in taxonomy order.
///
/// ⛔ **Added for the PACK rack (TASK-149), which picks ONE instrument** rather
/// than browsing a slice of the library. Without this the picker could only
/// offer indices, and "instrument 137" is a control that tells a producer
/// nothing. ⚠ 1,648 short strings is tens of kilobytes — nothing like the
/// 2,729,088 rows `page` exists to avoid serializing.
///
/// ⚠ **248 of these are Factory and 1,400 are the four Factory Expansions.**
/// Which is which is [`instrument_collections`]; this list is flat and stays flat,
/// because every other axis in this response indexes into it by position.
pub fn instruments() -> Vec<String> {
    Instrument::ALL
        .iter()
        .map(|instrument| instrument.name().to_owned())
        .collect()
}

/// The family index of each instrument, parallel to [`instruments`].
///
/// ⛔⛔ **THE BROWSER CANNOT BUILD A TREE WITHOUT IT.** Mike, 2026-09-01:
/// *"ensure you have mine separated into folders like Ableton is for its packs"*
/// and *"so i can go into subfolders and subfolders, etc."* The page knew the
/// 225 instrument names and the eleven family names and had **no way to say
/// which instrument was in which family** — family was only ever a filter it
/// passed back to `synth_page`. A folder tree is exactly that mapping, so
/// without this the page could draw folders it could not fill.
///
/// ⚠ **Indices rather than names**, matching every other axis in this
/// response: the page addresses a family by its position in [`families`].
pub fn instrument_families() -> Vec<usize> {
    Instrument::ALL
        .iter()
        .map(|instrument| {
            let family = instrument.family();
            Family::ALL
                .iter()
                .position(|candidate| *candidate == family)
                .unwrap_or(0)
        })
        .collect()
}

/// Which instruments a pitch-mod knob can move at one articulation, or at
/// `Sustain` when the index is out of range — computed **once** each.
///
/// ⛔⛔ **THIS RUNS ON THE THREAD A DAW DRAWS ITS WINDOW FROM.** The filter in
/// [`page_of`] called `id.build()` per row to ask the same question — roughly
/// six thousand full patch builds for every page, while a producer scrolls. The
/// answer cannot vary per row: `engine_map::engine_for` takes an **instrument**
/// and nothing else, so the engine — and therefore `has_pitch_mod` — is a pure
/// function of the instrument, identical across every genre, variation and
/// tone.
///
/// ⚠ So it is 1,648 builds the first time an articulation is asked about and an
/// index lookup ever after. ⚠ **Per articulation, on first ask** (the RC mark,
/// 2026-11-12): all fourteen were built together, 23,072 patches on the
/// thread that opens the browser, which asks for `Sustain`'s alone.
fn pitch_mod_for(articulation: usize) -> &'static [bool] {
    const COUNT: usize = ARTICULATIONS.len();
    static FLAGS: [OnceLock<Vec<bool>>; COUNT] = [const { OnceLock::new() }; COUNT];
    let at = if articulation < COUNT {
        articulation
    } else {
        0
    };
    FLAGS[at].get_or_init(|| {
        Instrument::ALL
            .iter()
            .map(|instrument| {
                // ⛔⛔ **THE ARTICULATION IS PART OF THE ANSWER, AND LEAVING IT
                // OUT MADE THE FILTER LIE.** `articulation::apply` sets
                // `p.engine = EngineKind::String` for **Pizzicato**, and
                // `has_pitch_mod(String)` is false. Computed at Sustain only, the
                // browser kept and MARKED every violin, viola and cello under a
                // "pitch mod: yes" chip while the knob did nothing to any of them.
                let id =
                    PresetId::new(*instrument, Genre::Jazz, 0).with_articulation(ARTICULATIONS[at]);
                crate::part_fx::has_pitch_mod(id.build().engine)
            })
            .collect()
    })
}

/// Which instruments have a pitch to modulate (FMM-M17), at the default
/// articulation.
///
/// ⛔⛔ **A THIRD TAG AXIS, BECAUSE FAMILY CANNOT ANSWER IT.** Mike, 2026-09-01:
/// *"can we separate the instruments for my app with one's you can use pitch
/// modulation on and one's you cannot"*. Measured across the 248: **91 have it
/// and 157 do not**, and the split cuts THROUGH the families rather than along
/// them — Percussion is 11 with against 82 without, Keys 8 against 10, FX 8
/// against 34. Filtering by family would hand a producer a folder that is mostly
/// the wrong answer.
///
/// ▶ **The engine decides, and it already knew.** `part_fx::has_pitch_mod` is
/// what the Pitch Mod knob asks before it draws itself; this exposes the same
/// answer per instrument so the browser and the knob cannot disagree. A second
/// list of "instruments with vibrato" would be exactly the drift class this
/// project keeps recording.
///
/// ⚠ **Built from the preset's own engine**, not from a table beside the
/// taxonomy: an instrument's engine is `engine_map`'s to decide and it changes
/// when a voice is re-homed.
///
/// ⚠ **`Sustain`, because that is what the browser opens on.** A producer who
/// moves the articulation chip re-fetches, and the page narrows with the flags
/// for the articulation they actually chose — see [`pitch_mod_for`].
pub fn pitch_mod() -> Vec<bool> {
    pitch_mod_for(0).to_vec()
}

/// The sixty-nine genres, in taxonomy order.
///
/// ⚠ **Untranslated on purpose.** These are the taxonomy's proper nouns and get
/// the same treatment artist names already do — see `src/i18n/locales.test.ts`,
/// where that decision is written into the registry rather than left implicit.
pub fn genres() -> Vec<String> {
    Genre::ALL
        .iter()
        .map(|genre| genre.name().to_owned())
        .collect()
}

/// How many variations each (instrument, genre) pair offers.
pub fn variations() -> usize {
    VARIATIONS_PER_COMBO
}

/// The articulations and the tones, in the order [`format_id`] numbers them.
///
/// ⛔⛔ **Two chips over the list, never two more levels of tree** (TASK-148).
/// They are orthogonal to the instrument — a violin can be legato, staccato,
/// pizzicato or ensemble, and *any* of those can be Dark — so nesting them would
/// multiply 410,688 rows by fourteen and by twelve. As chips they change the
/// **address** of the rows already listed and not how many there are, which is
/// why [`page`] applies them rather than filtering by them.
///
/// ⚠ **Untranslated, like the genres and instruments beside them.** These are
/// the taxonomy's proper nouns — the rule `locales.test.ts` records for artist
/// names and TASK-147 sets for the taxonomy.
pub fn articulations() -> Vec<String> {
    ARTICULATIONS
        .iter()
        .map(|articulation| articulation.name().to_owned())
        .collect()
}

pub fn tones() -> Vec<String> {
    TONES.iter().map(|tone| tone.name().to_owned()).collect()
}

/// The generator roles, in the order [`page_as`] numbers them (TASK-191).
///
/// ⛔⛔ **THE SECOND TAG AXIS, AND CONFLATING IT WITH THE FAMILY IS THE WHOLE
/// TRAP.** `Family` is the Ableton-style axis and is a property of *what the
/// instrument is*; a role is *which generator it is any good for*, and one
/// cannot be derived by renaming the other — a Pad serves Chords and never
/// Bassline, a Pluck serves Melody **or** Chords.
///
/// ⛔ **The four are the generators that have a voice**, which is
/// `part_fx::TWEAKABLE`. There is deliberately no fifth for drums: a drum lane
/// has no voice of its own and is tweaked per pad through `PadTweaks`.
pub const ROLES: [Role; 4] = [Role::Melody, Role::Counter, Role::Bass, Role::Chords];

/// The role names, for the chips over the list.
#[must_use]
pub fn roles() -> Vec<String> {
    ROLES
        .iter()
        .filter_map(|role| role.part().map(str::to_owned))
        .collect()
}

/// The axes that NARROW the list, as opposed to the chips that re-address it.
///
/// ⚠ **Every field defaults to "do not narrow"**, so a caller that does not
/// care about an axis says nothing about it. That is the property the positional
/// form could not have: adding `pitch_mod` to eight positional arguments meant
/// editing seventeen call sites to thread one more `None` through, and each edit
/// was a chance to put it in the wrong slot among three `Option<usize>` the
/// compiler cannot tell apart.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    /// Index into [`Genre::ALL`]. Out of range answers an empty page.
    pub genre: usize,
    /// ⛔⛔ **WHICH SHELF, AND WITHOUT IT THE SHELVES LEAKED INTO EACH OTHER.**
    /// `None` is every collection.
    ///
    /// ▶ The browser's outermost level is the shelf — Instruments, Factory
    /// Expansion, Factory Expansion 2, 3 and 4 — and a family sits *inside* one.
    /// Until this axis existed the page could only narrow by family, so opening
    /// **Factory Expansion 2 → Keys** listed every Keys instrument on every
    /// shelf: the producer navigated into one pack and was shown five. The shelf
    /// was a folder on screen and nothing at all in the query.
    ///
    /// ⚠ **Index into [`Collection::ALL`]**, matching every other axis here, and
    /// out of range answers an empty page rather than quietly widening back to
    /// "every shelf" — the refusal `family`, `role` and `instrument` all make.
    pub collection: Option<usize>,
    /// `None` is every family.
    pub family: Option<usize>,
    /// `None` is no restriction; a list keeps the instruments of any family in
    /// it. Indices into [`Family::ALL`].
    ///
    /// ⛔ **A pack in the browser can collect more than one family** (Aftermath
    /// is FX and Vocal), and with `family` alone, standing on one could only ask
    /// for one family or for all of them: it listed the whole shelf (found by
    /// the release app leg, 2026-11-14). It composes with `family` like every
    /// axis here, and an index past the end answers an empty page.
    pub families: Option<Vec<usize>>,
    /// `None` is every instrument in the family.
    pub instrument: Option<usize>,
    /// `None` is every role. Index into [`ROLES`].
    pub role: Option<usize>,
    /// `Some(true)` keeps only instruments whose engine a pitch-mod knob can
    /// move; `Some(false)` keeps only the ones it cannot; `None` is both.
    ///
    /// ⛔ **A real filter, like `role` and unlike the chips.** Mike,
    /// 2026-09-01: *"can we filter the list by one's we can and cannot use pitch
    /// modulation on ... to ensure that the end user knows exactly where to find
    /// these pitch modulatible instruments?"* — 91 of the 248 instruments have
    /// a pitch to bend and 157 do not, and the split cuts straight through the
    /// families (Percussion is 11 with, 82 without), so no folder in the tree
    /// can stand in for it.
    pub pitch_mod: Option<bool>,
}

/// As [`page`], with the articulation and tone chips applied (TASK-148).
///
/// ⛔ **They set the address, they do not filter it.** Every row exists at every
/// articulation and every tone, so `total` is the same number whichever chips
/// are up — and a producer who picks *Pizzicato* + *Dark* is asking for the same
/// list of instruments played differently, not for a shorter list.
///
/// ⚠ **Out of range is refused, never coerced to the default.** A stale index
/// from the page silently becoming `Sustain`/`Natural` would load a *different*
/// sound than the one on screen, which is the failure [`parse_id`] already
/// refuses one function over.
// ⚠ **The narrowing axes travel together; the chips and the window do not.**
// An earlier revision took all of these positionally and argued a struct would
// name a grouping that did not exist. The doc comment above is the refutation:
// this function is built on the distinction between axes that FILTER the list
// and axes that RE-ADDRESS it, so `Filters` names a grouping the file already
// relies on. It is also what stopped the count growing — three adjacent
// `Option<usize>` that the compiler cannot tell apart is a transposition
// waiting to happen, and `pitch_mod` would have made it four.
pub fn page_as(
    filters: Filters,
    articulation: usize,
    tone: usize,
    offset: usize,
    limit: usize,
) -> Page {
    let (Some(&articulation), Some(&tone)) = (ARTICULATIONS.get(articulation), TONES.get(tone))
    else {
        return Page::default();
    };
    // ⛔ **A role DOES narrow the list, unlike the two chips below it** — and the
    // asymmetry is the point of TASK-191. Articulation and tone are ways of
    // playing the same instrument; a role is a fact about which instruments a
    // generator can use at all, so filtering by Bassline must remove the pads.
    //
    // ⚠ **Out of range is refused, never coerced to "every role".** A stale
    // index silently widening the list would show a producer filtering for
    // Bassline a page of pads.
    let Some(role) = chosen(&ROLES, filters.role) else {
        return Page::default();
    };
    page_of(&filters, role, articulation, tone, offset, limit)
}

/// One window of the `(genre, family)` slice.
///
/// `genre` and `family` are indices from the page and are **checked, not
/// trusted**: an out-of-range genre answers an empty page rather than panicking
/// or wrapping to a different one.
pub fn page(genre: usize, family: Option<usize>, offset: usize, limit: usize) -> Page {
    page_of(
        &Filters {
            genre,
            family,
            ..Filters::default()
        },
        None,
        Articulation::Sustain,
        Tone::Natural,
        offset,
        limit,
    )
}

/// `Some(None)` for no narrowing, `Some(Some(_))` for the one asked for, and
/// `None` for an index past the end, which answers an empty page.
///
/// ⚠ **`None` means "every one"; an out-of-range index is a *different*
/// thing and must not silently become it**, or a page with a stale filter
/// quietly shows the unfiltered list.
fn chosen<T: Copy>(all: &[T], index: Option<usize>) -> Option<Option<T>> {
    match index {
        None => Some(None),
        Some(at) => all.get(at).copied().map(Some),
    }
}

/// [`chosen`] for a list: one index past the end refuses the whole page rather
/// than being dropped from it.
fn chosen_all<T: Copy>(all: &[T], indices: Option<&[usize]>) -> Option<Option<Vec<T>>> {
    match indices {
        None => Some(None),
        Some(list) => list
            .iter()
            .map(|&at| all.get(at).copied())
            .collect::<Option<Vec<T>>>()
            .map(Some),
    }
}

/// [`page`], with every axis (TASK-191).
fn page_of(
    filters: &Filters,
    role: Option<Role>,
    // ⚠ The articulation the page is being addressed AT, because whether a
    // pitch-mod knob can move a sound depends on it — Pizzicato re-engines a
    // bowed string to a plucked one. See `pitch_mod_for`.
    articulation: Articulation,
    tone: Tone,
    offset: usize,
    limit: usize,
) -> Page {
    let Some(&genre) = Genre::ALL.get(filters.genre) else {
        return Page::default();
    };
    // ⛔ **A folder tree ends at ONE instrument, so the page has to be able to
    // answer one.** Mike, 2026-09-01: *"so i can go into subfolders and
    // subfolders, etc."* — the leaf of that tree is an instrument and its
    // contents are its variations. Without this the page could only answer a
    // whole family, and the browser would have to load a family and throw most
    // of it away.
    //
    // ⛔ **Every axis is resolved before anything is listed, and refused rather
    // than widened** — see `Filters::collection` for the defect that shelf closes.
    let (Some(family), Some(families), Some(instrument), Some(collection)) = (
        chosen(Family::ALL, filters.family),
        chosen_all(Family::ALL, filters.families.as_deref()),
        chosen(Instrument::ALL, filters.instrument),
        chosen(Collection::ALL, filters.collection),
    ) else {
        return Page::default();
    };
    // ⛔ **Asked of the BUILT preset, never of the instrument name.** Whether a
    // pitch-mod knob does anything is a fact about the engine the preset resolves
    // to, and `has_pitch_mod` is the one function that decides it — for the
    // audition path, for the knob's own enablement and now for this. A second
    // list of "the pitched ones" here would be the drift `packs.ts` warns about.
    let pitch_mod = filters
        .pitch_mod
        .map(|want| (want, pitch_mod_for(articulation_index(articulation))));

    // ⛔⛔ **EVERY AXIS IS A FACT ABOUT THE INSTRUMENT, SO THE 1,648 ARE
    // NARROWED AND NOT THE 39,552 PRESETS.** Narrowed before the window is
    // taken, never after — TASK-189: filtering a materialised list of 1.6 M rows
    // is the stall that entry exists to prevent. Since the RC mark (2026-11-12)
    // no preset list is built at all: a row's place is its instrument's place
    // times the variations, plus its variation — the order `presets_for` lists.
    let kept: Vec<Instrument> = Instrument::ALL
        .iter()
        .copied()
        .filter(|candidate| {
            family.is_none_or(|family| candidate.family() == family)
                && families
                    .as_ref()
                    .is_none_or(|families| families.contains(&candidate.family()))
                && collection.is_none_or(|collection| candidate.collection() == collection)
                && instrument.is_none_or(|instrument| *candidate == instrument)
                && role.is_none_or(|role| candidate.roles().contains(&role))
                && pitch_mod.is_none_or(|(want, flags)| {
                    flags
                        .get(super::presets::index_of_instrument(*candidate))
                        .is_some_and(|has| *has == want)
                })
        })
        .collect();
    let total = kept.len() * VARIATIONS_PER_COMBO;
    let offset = offset.min(total);
    let end = offset.saturating_add(limit.min(MAX_PAGE)).min(total);
    let rows = (offset..end)
        .map(|at| {
            // ⚠ Addressed at the chips here, so a row is written once: it was
            // written plain, parsed back and written again.
            let id = PresetId::new(
                kept[at / VARIATIONS_PER_COMBO],
                genre,
                at % VARIATIONS_PER_COMBO,
            )
            .with_articulation(articulation)
            .with_tone(tone);
            Row {
                id: format_id(&id),
                name: id.name(),
                instrument: id.instrument.name().to_owned(),
                family: id.instrument.family().name().to_owned(),
            }
        })
        .collect();

    Page {
        total,
        offset,
        rows,
    }
}

// Write an address as the page will hand it back.
///
/// ⚠ **Indices rather than names.** A name is a display string that a rename
/// would change; the index is what [`PresetId`] is actually made of, and a
/// stored session has to keep resolving after the taxonomy's prose is edited.
pub fn format_id(id: &PresetId) -> String {
    format!(
        "{}.{}.{}.{}.{}",
        super::presets::index_of_instrument(id.instrument),
        super::presets::index_of_genre(id.genre),
        id.variation,
        articulation_index(id.articulation),
        tone_index(id.tone),
    )
}

/// Read an address the page sent back.
///
/// ⛔⛔ **Every field is range-checked against the taxonomy.** This is the one
/// function in the subsystem that takes input from the webview, and the
/// temptation it exists to refuse is `Instrument::ALL[parsed]` — which panics on
/// a hostile index and, worse, silently loads a *different* sound on a merely
/// stale one. `None` here becomes a rejected bridge call, which is what the page
/// is equipped to handle.
pub fn parse_id(text: &str) -> Option<PresetId> {
    let mut parts = text.split('.');
    let mut next = || parts.next()?.parse::<usize>().ok();
    let instrument = *Instrument::ALL.get(next()?)?;
    let genre = *Genre::ALL.get(next()?)?;
    let variation = next()?;
    if variation >= VARIATIONS_PER_COMBO {
        return None;
    }
    let articulation = *ARTICULATIONS.get(next()?)?;
    let tone = *TONES.get(next()?)?;
    // ⚠ A trailing sixth field is a message from something this build does not
    // understand, and guessing at it is how a forward-compatible-looking parser
    // loads the wrong sound.
    if parts.next().is_some() {
        return None;
    }
    Some(PresetId {
        instrument,
        genre,
        variation,
        articulation,
        tone,
    })
}

/// The articulations, in the order [`format_id`] numbers them.
///
/// ⛔⛔ **`Articulation::ALL` itself, not a copy of it.** The first cut of this
/// module hand-wrote a six-entry list beside the fourteen-variant enum, which is
/// the "second copy drifts" failure this repo has recorded repeatedly — and here
/// it drifts *silently into a wire format*, so a session saved with an
/// articulation past the sixth would reopen on a different one.
///
/// ⚠ **The order is therefore the taxonomy's, and it may only be appended to.**
/// A saved session stores the index; reordering the enum moves every sound a
/// producer saved to a different technique under the same name.
pub const ARTICULATIONS: &[Articulation] = Articulation::ALL;

/// The tones, in the order [`format_id`] numbers them. The enum's own list, and
/// append-only, for the same reasons as [`ARTICULATIONS`].
pub const TONES: &[Tone] = Tone::ALL;

fn articulation_index(articulation: Articulation) -> usize {
    ARTICULATIONS
        .iter()
        .position(|&x| x == articulation)
        .unwrap_or(0)
}

fn tone_index(tone: Tone) -> usize {
    TONES.iter().position(|&x| x == tone).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **A SHELF WAS A FOLDER ON SCREEN AND NOTHING AT ALL IN THE QUERY.**
    ///
    /// The browser's outermost level is the collection, so opening **Factory
    /// Expansion 2 → Keys** has to list that shelf's Keys instruments. Before
    /// [`Filters::collection`] existed the page could only narrow by family, so
    /// it listed every Keys instrument on every shelf — a producer navigated into
    /// one pack and was shown five.
    ///
    /// ⚠ **Asserted against the family total rather than a magic number**, so the
    /// gate survives a taxonomy that grows: the point is that the shelf is a
    /// strict, non-empty subset of the family, and that the shelves partition it.
    #[test]
    fn a_shelf_lists_only_its_own_instruments() {
        // The family every collection is known to stock, found rather than named
        // so this cannot rot against a renamed family.
        let family = (0..Family::ALL.len())
            .find(|&at| {
                Collection::ALL.iter().all(|collection| {
                    Instrument::ALL.iter().any(|instrument| {
                        instrument.family() == Family::ALL[at]
                            && instrument.collection() == *collection
                    })
                })
            })
            .expect("some family is stocked on every shelf");

        let page_for = |collection: Option<usize>| {
            page_as(
                Filters {
                    genre: 0,
                    collection,
                    family: Some(family),
                    ..Filters::default()
                },
                0,
                0,
                0,
                1,
            )
            .total
        };

        let every_shelf = page_for(None);
        assert!(every_shelf > 0, "the family has to be stocked at all");

        let mut summed = 0;
        for (at, _) in Collection::ALL.iter().enumerate() {
            let one_shelf = page_for(Some(at));
            assert!(one_shelf > 0, "shelf {at} stocks this family");
            assert!(
                one_shelf < every_shelf,
                "shelf {at} listed the whole family — the collection axis did nothing",
            );
            summed += one_shelf;
        }
        assert_eq!(
            summed, every_shelf,
            "the shelves partition the family: no preset in two of them or in none",
        );
    }

    /// ⚠ **Out of range is refused, never widened** — the same property `family`,
    /// `role` and `instrument` each have their own line for. A stale shelf index
    /// silently becoming "every shelf" would show a producer five packs' worth of
    /// sounds inside the one pack they opened.
    #[test]
    fn a_shelf_index_past_the_end_answers_an_empty_page() {
        let page = page_as(
            Filters {
                genre: 0,
                collection: Some(Collection::ALL.len()),
                ..Filters::default()
            },
            0,
            0,
            0,
            10,
        );
        assert_eq!(page.total, 0);
        assert!(page.rows.is_empty());
    }

    #[test]
    fn an_address_survives_the_round_trip() {
        let id = PresetId::new(Instrument::ALL[77], Genre::ALL[12], 5)
            .with_articulation(Articulation::Pizzicato)
            .with_tone(Tone::Gritty);
        let parsed = parse_id(&format_id(&id)).expect("its own output must parse");
        assert_eq!(parsed, id);
    }

    #[test]
    fn a_hostile_address_is_refused_rather_than_indexed() {
        // ⛔⛔ **The boundary this module exists for.** Each of these is a string
        // a page can send, and the failure being tested for is `ALL[n]` panicking
        // inside a DAW's process — or, quieter and worse, resolving to a
        // different sound than the one that was saved.
        for hostile in [
            "99999.0.0.0.0",                // instrument past the end
            "0.999.0.0.0",                  // genre past the end
            "0.0.999.0.0",                  // variation past VARIATIONS_PER_COMBO
            "0.0.0.999.0",                  // articulation past the end
            "0.0.0.0.999",                  // tone past the end
            "-1.0.0.0.0",                   // negative
            "0.0.0.0",                      // too few fields
            "0.0.0.0.0.0",                  // too many
            "",                             // empty
            "a.b.c.d.e",                    // not numbers
            "18446744073709551616.0.0.0.0", // past u64
        ] {
            assert!(
                parse_id(hostile).is_none(),
                "{hostile:?} was accepted as an address"
            );
        }
    }

    #[test]
    fn a_page_is_a_window_and_says_how_big_the_slice_is() {
        let full = page(0, None, 0, MAX_PAGE);
        assert_eq!(full.total, Instrument::ALL.len() * VARIATIONS_PER_COMBO);
        assert_eq!(full.rows.len(), MAX_PAGE);
        assert_eq!(full.offset, 0);

        let window = page(0, None, 100, 10);
        assert_eq!(window.total, full.total);
        assert_eq!(window.rows.len(), 10);
        assert_eq!(window.rows[0].id, full.rows[100].id);
    }

    #[test]
    fn a_page_cannot_be_asked_for_the_whole_library() {
        // ⚠ The cap is on the reply, so an over-large ask is clamped rather than
        // refused — the page still gets its window.
        let greedy = page(0, None, 0, 1_000_000);
        assert_eq!(greedy.rows.len(), MAX_PAGE);
    }

    #[test]
    fn the_two_pitch_mod_halves_partition_the_list() {
        // ⛔⛔ **THE PROPERTY THAT MAKES THIS A SEPARATION AND NOT JUST A
        // FILTER.** Mike asked for the list split so *"the end user knows exactly
        // where to find these pitch modulatible instruments"* — which only holds
        // if the two halves are exhaustive and disjoint. An instrument in neither
        // half is one a producer can never reach through the chip; one in both is
        // a lie about what the knob will do.
        let f = |pitch_mod| {
            page_as(
                Filters {
                    genre: 3,
                    pitch_mod,
                    ..Filters::default()
                },
                0,
                0,
                0,
                1,
            )
            .total
        };
        let (every, with, without) = (f(None), f(Some(true)), f(Some(false)));
        // ⚠ **The sum is a tautology, kept only as a tripwire.** Two `retain`s
        // on `flag == true` and `flag == false` partition by construction, so
        // this can only fail if the filter stops being a partition at all.
        assert_eq!(with + without, every, "{with} + {without} != {every}");
        // ⛔ **THIS is the claim**: both halves are real and neither is the
        // whole library. A filter that kept everything — or nothing — would
        // satisfy the sum above and fail here.
        assert!(
            with < every && without < every,
            "a half equals the whole library ({with}/{without} of {every}), so \
             the filter is not narrowing"
        );
        assert!(
            with > 0 && without > 0,
            "one half is empty: {with}/{without}"
        );
    }

    #[test]
    fn pizzicato_removes_the_pitch_mod_a_bowed_string_had() {
        // ⛔⛔ **THE FILTER MUST ANSWER FOR THE ARTICULATION ON SCREEN.**
        // `articulation::apply` re-engines Pizzicato to `EngineKind::String`, and
        // `has_pitch_mod(String)` is false — a plucked note has no sustain to
        // bend. Computed at Sustain only, the browser kept and marked every
        // violin, viola and cello under "pitch mod: yes" while the knob did
        // nothing to a single one of them.
        //
        // ⚠ The sibling test below uses articulation 0, which is exactly why it
        // could not see this.
        let pizzicato = ARTICULATIONS
            .iter()
            .position(|a| *a == Articulation::Pizzicato)
            .expect("Pizzicato is a shipped articulation");

        let sustained = pitch_mod_for(0);
        let plucked = pitch_mod_for(pizzicato);
        assert_eq!(sustained.len(), plucked.len());

        let lost = sustained
            .iter()
            .zip(plucked.iter())
            .filter(|(before, after)| **before && !**after)
            .count();
        assert!(
            lost > 0,
            "no instrument lost its pitch mod under Pizzicato, but Pizzicato \
             re-engines a bowed string to a plucked one"
        );
        assert!(
            plucked.iter().zip(sustained.iter()).all(|(a, b)| !*a || *b),
            "Pizzicato GAVE an instrument pitch mod it did not have sustained"
        );
    }

    #[test]
    fn the_pitch_mod_chip_agrees_with_the_flag_the_taxonomy_ships() {
        // ⚠ The page NARROWS by the flag and `pitch_mod()` LABELS by it, and the
        // browser uses both — a row from the first, the mark on it from the
        // second. Two readers of one fact, so they are checked against each other
        // rather than trusted to stay in step.
        let flags = pitch_mod();
        let rows = page_as(
            Filters {
                genre: 3,
                pitch_mod: Some(true),
                ..Filters::default()
            },
            0,
            0,
            0,
            MAX_PAGE,
        )
        .rows;
        assert!(!rows.is_empty());
        for row in &rows {
            let id = parse_id(&row.id).expect("the page writes its own ids");
            let at = Instrument::ALL
                .iter()
                .position(|i| *i == id.instrument)
                .expect("every row names a shipped instrument");
            assert!(
                flags[at],
                "{} was kept by the chip but the taxonomy says it has no pitch mod",
                row.name
            );
        }
    }

    #[test]
    fn an_out_of_range_slice_is_empty_rather_than_a_different_one() {
        assert_eq!(page(999, None, 0, 10).total, 0);
        assert_eq!(page(0, Some(999), 0, 10).total, 0);
        // ⚠ And past the end of a real slice is empty rather than wrapping.
        let total = page(0, None, 0, 1).total;
        assert!(page(0, None, total + 50, 10).rows.is_empty());
    }

    #[test]
    fn a_row_shows_exactly_the_name_the_preset_has() {
        let rows = page(3, Some(0), 0, 5).rows;
        assert!(!rows.is_empty());
        for row in rows {
            let id = parse_id(&row.id).expect("a row's own id must parse");
            assert_eq!(row.name, id.name());
            assert_eq!(row.family, id.instrument.family().name());
        }
    }

    #[test]
    fn the_chips_re_address_the_rows_and_do_not_shorten_the_list() {
        // ⛔⛔ **The whole reason they are chips and not tree levels** (TASK-148).
        // A violin can be legato, staccato, pizzicato or ensemble and any of
        // those can be Dark, so the two axes multiply the library rather than
        // dividing it — and a browser that *filtered* by them would show a
        // producer a shorter list of instruments for asking how they are played.
        let plain = page_as(
            Filters {
                genre: 3,
                family: Some(0),
                ..Filters::default()
            },
            0,
            0,
            0,
            5,
        );
        let played = page_as(
            Filters {
                genre: 3,
                family: Some(0),
                ..Filters::default()
            },
            2,
            1,
            0,
            5,
        );
        assert_eq!(
            plain.total, played.total,
            "a chip must not shorten the list"
        );
        assert_eq!(plain.rows.len(), played.rows.len());

        for (plain, played) in plain.rows.iter().zip(&played.rows) {
            let a = parse_id(&plain.id).expect("a row's own id must parse");
            let b = parse_id(&played.id).expect("a row's own id must parse");
            assert_eq!(
                a.instrument, b.instrument,
                "the same instrument, played differently"
            );
            assert_eq!(a.variation, b.variation);
            assert_ne!(a.articulation, b.articulation);
            assert_ne!(a.tone, b.tone);
            // ⛔ The name has to move with the address, or a row loads a sound
            // other than the one it names — the worst of the failures here.
            assert_eq!(played.name, b.name());
            assert_ne!(plain.name, played.name);
        }
    }

    #[test]
    fn a_stale_chip_answers_nothing_rather_than_the_default_sound() {
        // ⛔ Coercing an out-of-range index to `Sustain`/`Natural` would load a
        // *different* sound than the one on screen — the same refusal
        // `parse_id` makes, in the one other place the page's numbers arrive.
        assert_eq!(
            page_as(
                Filters {
                    genre: 0,
                    ..Filters::default()
                },
                999,
                0,
                0,
                5
            )
            .total,
            0
        );
        assert_eq!(
            page_as(
                Filters {
                    genre: 0,
                    ..Filters::default()
                },
                0,
                999,
                0,
                5
            )
            .total,
            0
        );
    }

    #[test]
    fn the_default_chips_are_the_rows_the_browser_always_had() {
        // ⚠ Index 0 of each is `Sustain` / `Natural`, which is what `page`
        // answered before the chips existed — so a caller written before them
        // sees exactly what it always did.
        assert_eq!(articulations()[0], "Sustain");
        assert_eq!(tones()[0], "Natural");
        let chips = page_as(
            Filters {
                genre: 3,
                family: Some(0),
                ..Filters::default()
            },
            0,
            0,
            0,
            5,
        )
        .rows;
        let plain = page(3, Some(0), 0, 5).rows;
        assert_eq!(chips.len(), plain.len());
        for (chips, plain) in chips.iter().zip(&plain) {
            assert_eq!(chips.id, plain.id);
            assert_eq!(chips.name, plain.name);
        }
    }

    #[test]
    fn a_role_narrows_the_list_where_a_chip_does_not() {
        // ⛔⛔ THE ASYMMETRY THAT IS THE POINT OF TASK-191. Articulation and tone
        // are ways of playing the *same* instrument, so they re-address the rows;
        // a role is a fact about which instruments a generator can use at all,
        // so filtering by Bassline must genuinely remove the pads.
        let all = page_as(
            Filters {
                genre: 3,
                ..Filters::default()
            },
            0,
            0,
            0,
            1,
        )
        .total;
        let bass = page_as(
            Filters {
                genre: 3,
                role: Some(2),
                ..Filters::default()
            },
            0,
            0,
            0,
            1,
        )
        .total;
        assert!(bass > 0, "Bassline must reach some instruments");
        assert!(bass < all, "a role must narrow the list, not re-address it");
    }

    #[test]
    fn a_role_and_a_family_compose() {
        // The entry's verify line: "filtering by a family narrows the list;
        // filtering by a role narrows it further; the two compose."
        let family = Family::ALL
            .iter()
            .position(|&f| f == Family::Plucked)
            .expect("Plucked is a family");
        let melody = ROLES.iter().position(|&r| r == Role::Melody).unwrap();

        let genre_only = page_as(
            Filters {
                genre: 3,
                ..Filters::default()
            },
            0,
            0,
            0,
            1,
        )
        .total;
        let with_family = page_as(
            Filters {
                genre: 3,
                family: Some(family),
                ..Filters::default()
            },
            0,
            0,
            0,
            1,
        )
        .total;
        let with_both = page_as(
            Filters {
                genre: 3,
                family: Some(family),
                role: Some(melody),
                ..Filters::default()
            },
            0,
            0,
            0,
            1,
        )
        .total;

        assert!(with_family < genre_only);
        assert!(with_both <= with_family);
        assert!(with_both > 0, "a plucked instrument does carry the tune");
    }

    #[test]
    fn every_row_a_role_answers_actually_serves_that_role() {
        for (index, &role) in ROLES.iter().enumerate() {
            for row in page_as(
                Filters {
                    genre: 3,
                    role: Some(index),
                    ..Filters::default()
                },
                0,
                0,
                0,
                200,
            )
            .rows
            {
                let id = parse_id(&row.id).expect("a row's own id must parse");
                assert!(
                    id.instrument.roles().contains(&role),
                    "{} came back under {role:?} and does not serve it",
                    row.name
                );
            }
        }
    }

    #[test]
    fn no_role_is_a_dead_end_in_any_genre() {
        // ⛔⛔ THE GATE THIS ENTRY ASKS FOR, AND ITS REASON: "a role that filters
        // to an empty list is a dead end a producer meets instead of a sound."
        // Run over every genre so it grows with TASK-186 rather than being
        // re-checked by hand.
        let mut empty = Vec::new();
        for genre in 0..Genre::ALL.len() {
            for (index, &role) in ROLES.iter().enumerate() {
                if page_as(
                    Filters {
                        genre,
                        role: Some(index),
                        ..Filters::default()
                    },
                    0,
                    0,
                    0,
                    1,
                )
                .total
                    == 0
                {
                    empty.push((Genre::ALL[genre].name(), format!("{role:?}")));
                }
            }
        }
        assert!(
            empty.is_empty(),
            "these (genre, role) pairs are empty: {empty:?}"
        );
    }

    #[test]
    fn every_pitched_instrument_carries_at_least_one_role() {
        // ⚠ **`Role::None` is the honest exception, not a gap.** Percussion,
        // rhythmic and FX instruments genuinely have no pitched generator that
        // wants them — a randomize that assigned a downlifter to the bass would
        // be worse than one that did nothing. What must not happen is a *pitched*
        // instrument serving nothing.
        let mut orphaned = Vec::new();
        for instrument in Instrument::ALL {
            let roles = instrument.roles();
            let expected_none = matches!(
                instrument.family(),
                Family::Percussion | Family::Rhythmic | Family::Fx
            );
            if roles.is_empty() != expected_none {
                orphaned.push(instrument.name());
            }
        }
        assert!(
            orphaned.is_empty(),
            "these instruments disagree with their family: {orphaned:?}"
        );
    }

    #[test]
    fn a_stale_role_answers_nothing_rather_than_every_role() {
        // ⛔ Widening back to "every role" on a stale index would show a producer
        // filtering for Bassline a page of pads.
        assert_eq!(
            page_as(
                Filters {
                    genre: 0,
                    role: Some(999),
                    ..Filters::default()
                },
                0,
                0,
                0,
                5
            )
            .total,
            0
        );
    }

    /// ⛔ **The leaf of the folder tree is one instrument.** Mike, 2026-09-01:
    /// *"so i can go into subfolders and subfolders, etc."* Opening an
    /// instrument has to answer its variations and nothing else.
    #[test]
    fn an_instrument_narrows_the_page_to_its_own_variations() {
        let family = Family::ALL
            .iter()
            .position(|f| *f == Family::Keys)
            .expect("Keys");
        let whole_family = page_as(
            Filters {
                genre: 3,
                family: Some(family),
                ..Filters::default()
            },
            0,
            0,
            0,
            1,
        )
        .total;
        let index = Instrument::ALL
            .iter()
            .position(|i| *i == Instrument::GrandPiano)
            .expect("GrandPiano");
        let one = page_as(
            Filters {
                genre: 3,
                family: Some(family),
                instrument: Some(index),
                ..Filters::default()
            },
            0,
            0,
            0,
            200,
        );

        assert_eq!(
            one.total, VARIATIONS_PER_COMBO,
            "one instrument in one genre is exactly its variations, got {}",
            one.total
        );
        assert!(
            whole_family > one.total,
            "the family should hold more than the one instrument"
        );
        assert!(
            one.rows.iter().all(|row| row.instrument == "Grand Piano"),
            "every row should be the instrument that was asked for"
        );
    }

    /// ⚠ Out of range is refused rather than widened, the same way `family`
    /// and `role` are — a stale index must not quietly show the whole family.
    #[test]
    fn an_instrument_index_out_of_range_answers_nothing() {
        assert_eq!(
            page_as(
                Filters {
                    genre: 0,
                    instrument: Some(9_999),
                    ..Filters::default()
                },
                0,
                0,
                0,
                5
            )
            .total,
            0
        );
    }

    /// ⛔⛔ **An instrument that contradicts another filter answers NOTHING.**
    ///
    /// `page_of` narrows and then `retain`s, all against one list, so asking for
    /// a Grand Piano *inside the Bass family* leaves no ids at all — and the same
    /// for a role it does not serve, and for the pitch-mod flag it does not
    /// carry. It is the one property of the instrument axis nothing pinned, and
    /// it is exactly where `ipc-mock.ts` had drifted: its `only` branch answered
    /// a full page of variations for any in-range instrument whatever else was
    /// asked, so two UI deadlocks survived a green component suite. A mock is
    /// only checkable against a contract something states.
    #[test]
    fn an_instrument_that_contradicts_another_filter_answers_nothing() {
        let piano = Instrument::ALL
            .iter()
            .position(|i| *i == Instrument::GrandPiano)
            .expect("GrandPiano");
        let bass_family = Family::ALL
            .iter()
            .position(|&f| f == Family::Bass)
            .expect("Bass is a family");
        let bass_role = ROLES
            .iter()
            .position(|&r| r == Role::Bass)
            .expect("Bassline is a role");

        // A Grand Piano is in Keys, so the Bass family cannot hold it.
        assert_eq!(
            page_as(
                Filters {
                    genre: 3,
                    family: Some(bass_family),
                    instrument: Some(piano),
                    ..Filters::default()
                },
                0,
                0,
                0,
                200
            )
            .total,
            0,
            "an instrument outside the family asked for is not in that family's page"
        );

        // And it is not a bassline, whatever family the page is addressed at.
        assert_eq!(
            page_as(
                Filters {
                    genre: 3,
                    role: Some(bass_role),
                    instrument: Some(piano),
                    ..Filters::default()
                },
                0,
                0,
                0,
                200
            )
            .total,
            0,
            "an instrument that does not serve the role asked for answers nothing"
        );

        // ⚠ Asked of the built preset, so this reads `page_as` twice rather than
        // asserting a flag: whichever way the piano's pitch mod resolves, asking
        // for the *other* half must be empty.
        let has = page_as(
            Filters {
                genre: 3,
                instrument: Some(piano),
                pitch_mod: Some(true),
                ..Filters::default()
            },
            0,
            0,
            0,
            200,
        )
        .total;
        let has_not = page_as(
            Filters {
                genre: 3,
                instrument: Some(piano),
                pitch_mod: Some(false),
                ..Filters::default()
            },
            0,
            0,
            0,
            200,
        )
        .total;
        assert_eq!(
            has.min(has_not),
            0,
            "one of the two pitch-mod halves must exclude the instrument entirely"
        );
        assert_eq!(
            has.max(has_not),
            VARIATIONS_PER_COMBO,
            "and the other must be the whole of it"
        );
    }

    /// ⚠ **The filter is applied without a family**, too: the browser reaches an
    /// instrument through a pack, and a pack is not always one family.
    #[test]
    fn an_instrument_can_be_asked_for_without_a_family() {
        let index = Instrument::ALL
            .iter()
            .position(|i| *i == Instrument::GrandPiano)
            .expect("GrandPiano");
        assert_eq!(
            page_as(
                Filters {
                    genre: 3,
                    instrument: Some(index),
                    ..Filters::default()
                },
                0,
                0,
                0,
                1
            )
            .total,
            VARIATIONS_PER_COMBO
        );
    }

    /// ⛔⛔ **A PACK OF TWO FAMILIES LISTED THE WHOLE SHELF** (found by the
    /// release app leg, 2026-11-14). Aftermath collects FX and Vocal; standing
    /// on it could only ask for no family at all, so its count and its list
    /// were every family's. A list of families answers exactly theirs.
    #[test]
    fn a_list_of_families_answers_exactly_their_instruments() {
        let at = |wanted: Family| {
            Family::ALL
                .iter()
                .position(|&family| family == wanted)
                .expect("a shipped family")
        };
        let (fx, vocal) = (at(Family::Fx), at(Family::Vocal));
        // On the first shelf, as the browser asks: a pack sits inside one.
        let shelf = |filters: Filters| Filters {
            genre: 3,
            collection: Some(0),
            ..filters
        };
        let total = |filters: Filters| page_as(shelf(filters), 0, 0, 0, 1).total;
        let one = |family: usize| {
            total(Filters {
                family: Some(family),
                ..Filters::default()
            })
        };
        let both = |families: Vec<usize>| {
            total(Filters {
                families: Some(families),
                ..Filters::default()
            })
        };

        assert!(
            one(fx) > 0 && one(vocal) > 0,
            "both are stocked on the shelf"
        );
        assert_eq!(
            both(vec![fx, vocal]),
            one(fx) + one(vocal),
            "the count is the two families' and nothing else"
        );
        assert!(
            both(vec![fx, vocal]) < total(Filters::default()),
            "two families are not the whole shelf"
        );
        let rows = page_as(
            shelf(Filters {
                families: Some(vec![fx, vocal]),
                ..Filters::default()
            }),
            0,
            0,
            0,
            MAX_PAGE,
        )
        .rows;
        assert!(
            rows.iter()
                .all(|row| row.family == "FX" || row.family == "Vocal"),
            "every row is one of the two families"
        );

        // ⚠ A family folder inside the pack keeps the pack's list, and the two
        // compose to that one family.
        assert_eq!(
            total(Filters {
                family: Some(vocal),
                families: Some(vec![fx, vocal]),
                ..Filters::default()
            }),
            one(vocal)
        );
        // ⚠ Refused rather than narrowed to the families that are in range.
        assert_eq!(both(vec![fx, Family::ALL.len()]), 0);
    }

    #[test]
    fn the_taxonomy_lists_are_the_size_the_library_is_built_on() {
        assert_eq!(genres().len(), 69);
        assert_eq!(families().len(), 11);
        assert_eq!(variations(), 24);
    }
}

/// [`random_for_role`], never answering with `not` (TASK-192).
///
/// ⛔⛔ **"NEVER ROLL THE SOUND THAT IS ALREADY LOADED."** A dice button that
/// visibly does nothing one press in N reads as broken, and with a role's list
/// possibly being one instrument long the honest answer when there is nothing
/// else to pick is **`None`** — which the page draws as "nothing else fits" —
/// rather than a silent re-roll of the same sound.
///
/// ⚠ **Bounded, and it derives rather than draws.** Each retry walks one
/// `derive_seed` from the last, so the whole chain is reproducible from its
/// entry point; a role with two instruments finds the other one in a press or
/// two, and a role with one exhausts the budget and says so.
#[must_use]
pub fn random_for_role_besides(
    genre: usize,
    role: Role,
    seed: u64,
    not: Option<&str>,
) -> Option<String> {
    let mut seed = seed;
    for _ in 0..RE_ROLL_TRIES {
        let picked = random_for_role(genre, role, seed)?;
        // ⚠ **Compared on the INSTRUMENT, not the whole address.** The same
        // instrument at a different variation is the same sound to a producer
        // looking at the name, and a dice that answered "Techno Reese Bass 04"
        // over "Techno Reese Bass 03" would look like it had done nothing.
        let same = not.is_some_and(|not| match (parse_id(&picked), parse_id(not)) {
            (Some(a), Some(b)) => a.instrument == b.instrument,
            _ => false,
        });
        if !same {
            return Some(picked);
        }
        seed = engine::rng::derive_seed(seed, "synth.randomize.again");
    }
    None
}

/// How many times a roll redraws before it admits there is nothing else.
///
/// ⚠ Comfortably more than the largest role's instrument count, so exhausting it
/// genuinely means "this role has one instrument" rather than "the draw was
/// unlucky".
const RE_ROLL_TRIES: u8 = 32;

/// The instrument a model gets for a part its research does not describe.
///
/// ⛔⛔ **THE SAME DRAW AS [`random_for_role`], BOUNDED BY THE GENRE'S OWN
/// SHELF, AND ALWAYS AT THE SIGNATURE VARIATION.** The unbounded draw is what
/// gave Trap 2000s · 140 BPM · soft keys a **Recorder** on his counter-melody and Trap 2010s · 140 BPM · pad a **Solo
/// Tenor** on his chords — see `super::presets::palette`, which carries the
/// measurements and the table.
///
/// ⚠ **Deliberately not the same function as the dice.** `random_for_role` is
/// what the producer presses when they want to hear something else, and Mike's
/// instruction for it was *"randomize … based on what those generators would
/// use"* — the whole role pool, on purpose. This is the app choosing on the
/// artist's behalf, where being idiomatic matters more than being surprising.
///
/// ⚠ **Falls back to the whole role pool** rather than to nothing if a palette
/// somehow holds no instrument for the part; `palette`'s own test makes that
/// unreachable, and a silent no-sound would be worse than an odd one.
#[must_use]
pub fn signature_for_role(
    genre: usize,
    role: Role,
    seed: u64,
    prefer: &[super::presets::taxonomy::Family],
) -> Option<String> {
    if role == Role::None {
        return None;
    }
    let &genre_kind = Genre::ALL.get(genre)?;
    let shortlist = super::presets::palette::instruments_for(genre_kind, role);
    // ⚠ **The whole role pool only if a genre somehow has no shortlist** —
    // `palette`'s own gate makes that unreachable, and silence would be a worse
    // answer than an odd instrument.
    let narrowed = super::presets::palette::preferring(shortlist, prefer);
    let suited: Vec<Instrument> = if narrowed.is_empty() {
        Instrument::ALL
            .iter()
            .copied()
            .filter(|instrument| instrument.roles().contains(&role))
            .collect()
    } else {
        narrowed
    };
    // ⛔⛔ **DELIBERATELY NOT "AND NOT WHAT ANOTHER PART GOT".** That was written
    // and taken back out the same night: two parts of one model can land on one
    // instrument, and filtering the others out of the draw fixes it by making
    // every part's sound depend on every other part's. A producer who names
    // their own lead would then watch their chords change — and
    // `a_model_naming_its_own_lead_keeps_its_derived_bass` failed exactly that
    // way, which is the codebase's own rule about independent streams catching
    // it. A doubled instrument is a re-roll away; a control that moves things
    // it did not name is not.
    if suited.is_empty() {
        return None;
    }

    // ⚠ **The same domain as the dice's instrument draw**, so an artist whose
    // palette happens to hold every instrument of their role gets the same
    // instrument they got before this existed. Changing the domain would move
    // every model's sound for no reason a producer could hear.
    let instrument = suited[engine::rng::index(seed, "synth.randomize.instrument", suited.len())?];
    Some(format_id(&PresetId::new(instrument, genre_kind, 0)))
}

/// Pick an instrument at random that suits one generator (TASK-192).
///
/// ⛔⛔ **ITS OWN RNG STREAM, AND THAT IS NOT A DETAIL.** `rng::stream(root,
/// domain)` derives a separate sequence per domain precisely so that drawing a
/// number in one place cannot move every other draw downstream — this codebase
/// has already had a drum velocity on the kick's stream fail a bassline gate two
/// lanes away. A randomize that borrowed the pattern's stream would change the
/// beat every time somebody pressed it.
///
/// ⛔ **Filtered by [`Role`], not by family.** TASK-191's whole point: a
/// producer pressing randomize on the bass wants a bass, and `Role::None` —
/// risers, textures, percussion — is what must never be offered to a pitched
/// generator. A randomize that loaded a downlifter onto the melody is worse than
/// one that did nothing.
///
/// ⚠ **`None` when nothing suits**, rather than falling back to the whole
/// library. A genre with no instrument for this part is a real answer, and
/// quietly loading something from another role would be the silent-wrong-thing
/// this file's `page` note already refuses elsewhere.
#[must_use]
pub fn random_for_role(genre: usize, role: Role, seed: u64) -> Option<String> {
    // ⛔⛔ **`Role::None` IS NOT A GENERATOR AND MUST NOT BE ASKED FOR.**
    // Instruments genuinely *have* this role — risers, textures, percussion — so
    // the filter below matches them happily. The refusal belongs here: there is
    // no part called "none", and answering with a downlifter would be the exact
    // wrong-thing-silently this function's role filter exists to prevent.
    if role == Role::None {
        return None;
    }
    let &genre_kind = Genre::ALL.get(genre)?;
    // ⚠ Collected rather than sampled with rejection: 248 instruments is a
    // trivial scan, and rejection sampling against a role that matches nothing
    // does not terminate.
    // ⛔ **Through `roles()`, not `role()`** (TASK-191/192). Mike asked for the
    // dice to draw *"based on what those generators would use"*, and the relation
    // is many-to-many: a Pluck serves Melody **or** Chords, so a Chords roll that
    // only offered instruments whose *primary* role is Chords would never reach
    // half the instruments a producer means by "chord-capable".
    let suited: Vec<&Instrument> = Instrument::ALL
        .iter()
        .filter(|instrument| instrument.roles().contains(&role))
        .collect();
    if suited.is_empty() {
        return None;
    }

    // ⛔ **A domain of its own, and two of them.** `rng::index` is the engine's
    // own helper and its note says why the plugin uses it rather than taking a
    // `rand` dependency: *"adding `rand` to a crate that loads into somebody
    // else's DAW, to draw one number, is a dependency for nothing."*
    //
    // ⚠ **Two domains rather than two draws from one**, so that changing how
    // many instruments suit a role cannot move which variation comes out. That
    // is the same rule the engine states for its own streams, and this codebase
    // has been caught by it: a drum velocity drawn on the kick's stream failed
    // a bassline gate two lanes away.
    let instrument = *suited[engine::rng::index(seed, "synth.randomize.instrument", suited.len())?];
    let variation = engine::rng::index(
        seed,
        "synth.randomize.variation",
        super::presets::VARIATIONS_PER_COMBO,
    )?;

    Some(format_id(&PresetId {
        instrument,
        genre: genre_kind,
        variation,
        // ⚠ The plain address, matching what the browser lists — see this
        // module's own note that articulation and tone are chips over the list
        // rather than levels in it.
        articulation: Articulation::Sustain,
        tone: Tone::Natural,
    }))
}

#[cfg(test)]
mod randomize_tests {
    use super::*;

    /// ⛔⛔ **A RANDOMIZE THAT LOADS A RISER ONTO THE MELODY IS WORSE THAN
    /// NONE.** TASK-191's roles exist so this cannot happen: `Role::None`
    /// covers percussion, risers and textures, and no pitched generator is ever
    /// offered one.
    #[test]
    fn a_randomize_never_offers_a_part_something_from_another_role() {
        for role in [Role::Melody, Role::Counter, Role::Bass, Role::Chords] {
            let picked = random_for_role(0, role, 42).expect("nothing suited a pitched role");
            // The id's first field is the instrument index — resolve it back and
            // check the role it actually has.
            let index: usize = picked.split('.').next().unwrap().parse().unwrap();
            let instrument = Instrument::ALL[index];
            // ⚠ **`roles()`, not `role()`** — the dice draws from everything
            // that *serves* the part, which is the many-to-many relation
            // TASK-191 exists to model. What must never happen is an instrument
            // that serves it in no sense at all.
            assert!(
                instrument.roles().contains(&role),
                "{instrument:?} was offered for {role:?} and serves it in no sense"
            );
        }
    }

    #[test]
    fn a_roll_never_answers_the_sound_already_loaded() {
        // ⛔ TASK-192: "never roll the sound that is already loaded — a dice
        // button that visibly does nothing one press in N reads as broken."
        for role in ROLES {
            let held = random_for_role(0, role, 7).expect("a pitched role picks");
            let next = random_for_role_besides(0, role, 7, Some(&held))
                .expect("every role here has more than one instrument");
            let a = parse_id(&held).unwrap();
            let b = parse_id(&next).unwrap();
            assert_ne!(a.instrument, b.instrument, "{role:?} rolled itself");
        }
    }

    #[test]
    fn a_role_with_one_instrument_says_so_rather_than_re_rolling_it() {
        // ⛔ The honest answer when there is nothing else to pick is nothing —
        // the page draws that as "nothing else fits". `Role::None` is the only
        // role with an empty list, and it is refused one function up; this holds
        // the shape of the refusal itself.
        assert_eq!(random_for_role_besides(0, Role::None, 7, None), None);
    }

    #[test]
    fn rolling_twice_does_not_land_on_the_same_instrument() {
        // ⛔ TASK-192's verify line: "rolling twice in a row never returns the
        // same instrument while the role has more than one." A dice that visibly
        // does nothing one press in N reads as broken.
        for role in ROLES {
            let suited = Instrument::ALL
                .iter()
                .filter(|instrument| instrument.roles().contains(&role))
                .count();
            assert!(suited > 1, "{role:?} must have more than one instrument");

            // Two different seeds, which is what two presses of the dice are.
            let first = random_for_role(0, role, 42).expect("a pitched role picks");
            let mut different = false;
            for seed in 43..60 {
                if random_for_role(0, role, seed) != Some(first.clone()) {
                    different = true;
                    break;
                }
            }
            assert!(different, "{role:?} rolled the same instrument every time");
        }
    }

    /// ⚠ **Deterministic from the seed**, like everything else in this product:
    /// the same seed is the same instrument, which is what makes a re-roll a
    /// decision rather than a lottery a producer cannot get back to.
    #[test]
    fn the_same_seed_picks_the_same_instrument() {
        let once = random_for_role(0, Role::Bass, 7);
        let twice = random_for_role(0, Role::Bass, 7);
        assert_eq!(once, twice);
        // ⚠ And a different seed genuinely moves — a "random" that returned one
        // instrument for every seed would pass the test above.
        let seeds: std::collections::BTreeSet<Option<String>> = (0..40)
            .map(|seed| random_for_role(0, Role::Bass, seed))
            .collect();
        assert!(seeds.len() > 1, "every seed picked the same instrument");
    }

    /// ⛔ **`Role::None` has no generator**, so asking for one is `None` rather
    /// than a fallback into the rest of the library.
    #[test]
    fn a_role_with_no_pitched_part_answers_nothing() {
        assert_eq!(random_for_role(0, Role::None, 1), None);
    }

    /// ⚠ An out-of-range genre is not "the first genre" — the same rule `page`
    /// states, and for the same reason.
    #[test]
    fn a_genre_that_does_not_exist_is_not_quietly_the_first_one() {
        assert_eq!(random_for_role(9_999, Role::Bass, 1), None);
    }
}
