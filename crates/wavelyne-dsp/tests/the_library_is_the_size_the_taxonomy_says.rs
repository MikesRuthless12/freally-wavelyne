//! ⛔ **The library's own numbers, counted rather than quoted — held where the
//! browser draws them.**
//!
//! ▶ Moved here from `factory/tests/` by TASK-312 (2026-10-28), when the
//! vendored `factory/` left the workspace and Freally MIDI Master's
//! `freally-library` came in at `shared-v25`. The catalogue is now read straight
//! from `freally_library::presets`, so nothing here can drift from the plugin's
//! — but a tag bump can still move what this product shows.
//!
//! ⚠ **Upstream's own `presets/mod.rs` tests cover half of these** (the total,
//! the seed tag, a preset built twice, the decay ceiling, the family filter).
//! The rest are this product's claims, and only this product checks them:
//! **248 on the Factory shelf and 350 on each Expansion's** (the browser's home
//! screen and its four shelves, and the numbers the owner asked for), the
//! **collection filter**, which nothing else here exercises, and **every
//! instrument building a named patch** (a row that draws and plays nothing).
//! A gate that
//! exists only in the other repository is one this repository does not have.

use freally_library::presets::{
    library_size, presets_for, Articulation, Collection, Family, Genre, Instrument, PresetId, Tone,
    VARIATIONS_PER_COMBO,
};

// ⚠ An integration test binary links the whole crate's dependency list.
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

#[test]
fn there_are_two_hundred_and_forty_eight_factory_instruments_and_four_expansions() {
    // ⛔⛔ **THE NUMBER THE OWNER ASKED FOR, 2026-09-02:** *"i need you to
    // update all 225 instruments that you should have right now with the
    // instruments that i fixed today ... so there will be 248 total
    // instruments."*
    //
    // ⚠ 225 until 2026-09-01, when 23 voices the DSP already synthesised but no
    // `Instrument` could reach were exposed — twenty drum-machine sounds (808
    // open hat, 909 tom, 707 cowbell and the rest), plus `SoloStrings`,
    // `Whistle` and a modal `CelestaBar`.
    //
    // ▶ **And Wavelyne's own previous roster was 197**, walked out of each engine's
    // `Kind::ALL` rather than taken from the taxonomy — which is why it could
    // not see a `SubBass`, a `SawLead` or a `WarmPad` at all. That walk is gone.
    //
    // ⛔⛔ **1,400 MORE ARRIVED ON 2026-09-05 — THE FOUR FACTORY EXPANSIONS.**
    //
    // ▶ Owner, that day: *"you need to get the factory expansions from 'Freally
    // MIDI Master' so i can test them in my DAW"*. ⚠ **This test is what caught
    // the import**: it was `assert_eq!(Instrument::ALL.len(), 248)` and it went
    // red the moment the expansion taxonomy landed, which is the only reason
    // anybody had to look at what else the count feeds.
    //
    // ⛔ **The 248 is asserted SEPARATELY rather than folded into the total**,
    // because the two halves answer different questions. `Instruments` on the
    // browser's home screen still holds exactly what it held before — the packs
    // are their own shelves — and a change that quietly poured 1,400 rows into
    // that folder would leave the total right and the screen wrong.
    let factory = Instrument::ALL
        .iter()
        .filter(|instrument| instrument.collection() == Collection::Factory)
        .count();
    assert_eq!(factory, 248, "the Factory shelf moved");

    // ⚠ **Each pack's own 350, counted off the taxonomy** rather than off the
    // roster tables — `expansion::roster_len` reads the tables, so asserting
    // both is what would catch a variant that is declared and unreachable.
    for shelf in [
        Collection::Expansion,
        Collection::Expansion2,
        Collection::Expansion3,
        Collection::Expansion4,
    ] {
        let held = Instrument::ALL
            .iter()
            .filter(|instrument| instrument.collection() == shelf)
            .count();
        assert_eq!(held, 350, "{} moved", shelf.name());
    }

    assert_eq!(Instrument::ALL.len(), 1_648, "instrument count moved");
    assert_eq!(Genre::ALL.len(), 69, "genre count moved");
    assert_eq!(Family::ALL.len(), 11, "family count moved");
    assert_eq!(library_size(), 1_648 * 69 * VARIATIONS_PER_COMBO);
    assert_eq!(library_size(), 2_729_088);
}

#[test]
fn the_seed_tag_is_the_one_it_shipped_with() {
    // ⛔⛔ **A regression test on a constant, which is unusual and deliberate.**
    // Every preset in the library is a pure function of this seed. Changing a
    // single bit of it changes **all 410,688 sounds at once** and moves any
    // sound a producer has already saved to a different patch under the same
    // name — silently, on their next reopen. This pins the exact bytes so a
    // rename sweep cannot do it by accident.
    let id = PresetId {
        instrument: Instrument::ALL[0],
        genre: Genre::ALL[0],
        variation: 0,
        articulation: Articulation::Sustain,
        tone: Tone::Natural,
    };
    assert_eq!(id.seed(), 0x4841_564F_4300_0001);
}

#[test]
fn a_preset_built_twice_is_the_same_preset() {
    // ⛔ The whole library rests on this: an id is an *address*, so the same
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
fn a_decay_multiplier_can_go_past_the_real_instrument() {
    // ⛔⛔ **THE CEILING BUG, AND WHY "UPDATED" IS LOAD-BEARING IN TASK-195.**
    //
    // `modal.decay`, `percussion.decay`, `worldperc.decay` and `impact.length`
    // are each documented as a MULTIPLIER whose neutral is 1.0. All four used to
    // run through a clamp to `0..1`, so **no patch in the library could ring
    // longer than the real instrument** — a marimba measured 250 ms against a
    // reference 510 and would not respond to a genre asking for more.
    //
    // ▶ **Importing a pre-fix snapshot ships four engines with that ceiling
    // intact**, which is precisely what this import was updated to avoid. ⚠ This
    // asserts the direction is *reachable*, not that any one preset is long.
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
        "{stuck:?} never exceeds 1.0 across the whole library — the 0..1 clamp \
         is back, and 1.0 means the real instrument"
    );
}

#[test]
fn a_family_filter_narrows_the_list() {
    let genre = Genre::ALL[0];
    let all = presets_for(genre, None, None);
    assert_eq!(all.len(), Instrument::ALL.len() * VARIATIONS_PER_COMBO);
    let first = presets_for(genre, Some(Family::ALL[0]), None);
    assert!(!first.is_empty());
    assert!(first.len() < all.len());
    assert!(first
        .iter()
        .all(|id| id.instrument.family() == Family::ALL[0]));
}

#[test]
fn a_collection_filter_narrows_the_list_too() {
    // ⛔⛔ **THE THIRD PARAMETER CAME FROM UPSTREAM AND ARRIVED UNTESTED HERE.**
    //
    // ▶ `Freally MIDI Master` added `collection` to `presets_for` on 2026-09-11
    // (`8ffe123`) because its File Explorer now enters the library at a *shelf*
    // rather than a family, and this product took that file byte for byte (the
    // vendored `factory/src/preset.rs`, until TASK-312) — so the parameter landed
    // here whether or not anything here uses it.
    //
    // ⚠ **Passing `None` at both call sites above would have compiled and told
    // nobody anything.** This product's own browser does not reach the library
    // through `presets_for` with a shelf, so the narrowing is exercised by nothing
    // else; an upstream change to it would be silent here until a producer found
    // it.
    let genre = Genre::ALL[0];
    let all = presets_for(genre, None, None);
    let shelf = Collection::ALL[0];
    let narrowed = presets_for(genre, None, Some(shelf));

    assert!(!narrowed.is_empty(), "no instrument is on the first shelf");
    assert!(
        narrowed.len() < all.len(),
        "the shelf filter narrowed nothing"
    );
    assert!(
        narrowed
            .iter()
            .all(|id| id.instrument.collection() == shelf),
        "an instrument from another shelf came back"
    );

    // ⚠ And every shelf together is the whole library, which is what makes the
    // shelves a partition rather than a set of tags.
    let total: usize = Collection::ALL
        .iter()
        .map(|&shelf| presets_for(genre, None, Some(shelf)).len())
        .sum();
    assert_eq!(
        total,
        all.len(),
        "the shelves do not partition the library — an instrument is on two of them or on none"
    );
}

#[test]
fn every_instrument_builds_a_patch_that_names_itself() {
    // ⛔ **All 248, not a sample.** The roster is what the browser lists, and an
    // instrument whose `build()` panics or whose engine is unset is a row that
    // draws fine and plays nothing — this project's own recurring failure.
    for &instrument in Instrument::ALL {
        let id = PresetId::new(instrument, Genre::ALL[0], 0);
        let patch = id.build();
        assert!(
            !patch.name.is_empty(),
            "{instrument:?} builds a patch with no name"
        );
        assert!(
            !instrument.name().is_empty(),
            "{instrument:?} has no display name"
        );
    }
}
