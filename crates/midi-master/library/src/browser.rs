//! The File Explorer's home screen: a small number of **places** you navigate
//! into, each saying how much is inside it.
//!
//! ⛔⛔ **MIKE, 2026-09-10, AND THE REFERENCE IS A SHIPPING PRODUCT.** *"my 'File
//! Explorer' needs to be just like 'Freally Wavelyne's' is right now with the
//! categories that lists the numbers, plus goes to the next section with the
//! factory packs or the instruments and you can filter by almost anything with
//! those chips and it does it right"*, then *"the categories lists the numbers
//! underneath the packs like the number of instruments and the number of factory
//! packs and the number of expansion packs, and then goes on into them"*.
//!
//! ⛔ **The count is RUST's, and the browser draws exactly it.** The screen used
//! to list `taxonomy.families` in whatever order the taxonomy held them with no
//! count at all, so there was nothing for a drift gate to compare. A count
//! computed on the page would be a second answer to *"how big is the library"*
//! that could disagree with the one the roster gives — which is the whole reason
//! this is a command rather than an `Object.keys().length` in a component.
//!
//! ⚠ **A count is UNFILTERED.** It says how much is on the shelf, whatever the
//! chips over the list are doing. A row whose number moved when a producer
//! pressed *Bassline* would be telling them their library had shrunk.
//!
//! ## ⛔ What was deliberately NOT ported from Wavelyne
//!
//! Mike, the same day: *"i do not need the MIDI Effects/Audio Effects/etc. i
//! only need what i have for 'Freally MIDI Master'."* Wavelyne is a DAW and has
//! shelves this product has no equivalent for. Two more of its ideas stayed
//! behind for the same reason:
//!
//! - **`needs_notes` on a row.** There it answers *"you clicked MIDI Effects
//!   with an audio track selected"*. This product has five generators and no
//!   lanes that could refuse a place, so the field could only ever be a constant.
//! - **The producer's own folders as part of this reply.** They are already held
//!   by `plugin/src/explorer.rs` with their names, their availability and their
//!   removal gesture, and `useExplorer` already draws them. Answering them here
//!   as well would be two sources for one fact.

use serde::{Serialize, Serializer};

use crate::presets::{Collection, Instrument};

/// One shelf of the library, or one shipped pack tree.
///
/// ⚠ **The five instrument shelves are [`Collection`] and are not re-declared.**
/// `Collection::ALL` is already the roster's answer to *"what shelves are
/// there"*, with the names Mike chose on it; a second enum listing them would be
/// a copy that can only drift. What this type adds is the two places that are
/// **not** made of factory instruments at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The 248 instruments that shipped before 2026-09-04.
    Instruments,
    /// ⛔ **Unnumbered, then counting from two** — Mike, 2026-09-04: *"call them
    /// 'Factory Expansion 2', 'Factory Expansion 3' and 'Factory Expansion
    /// 4'"*. It reads oddly written down and correctly on screen, which is the
    /// only place it is read.
    ///
    /// ⛔ **Their own shelves, never folders inside [`Self::Instruments`]** — so
    /// Instruments still holds exactly what it held yesterday, and a producer
    /// who knows where their Cello is still finds it there after 1,400 sounds
    /// arrived.
    Expansion,
    /// FM and early-digital character. See [`Self::Expansion`].
    Expansion2,
    /// Texture, tape and dust. See [`Self::Expansion`].
    Expansion3,
    /// Voice, world bodies and the two extreme registers. See [`Self::Expansion`].
    Expansion4,
    /// ⛔ **The shipped drum kits** — eleven of them, 407 one-shots.
    ///
    /// ⚠ **One place, not two, and the second is what you get by opening the
    /// first.** A kit *is* a folder of one-shots; a flat list of all 407 beside
    /// it would be the same audio under a second name, and a producer would have
    /// to know which of two copies of `trap kick.wav` to reach for.
    DrumPacks,
    /// ⛔ **The shipped MIDI loop packs** — 5,085 loops in 84 packs.
    ///
    /// ⚠ **FMM-only.** Wavelyne has no equivalent, so this place is designed
    /// here rather than copied. Its count is the number of **packs**, which is
    /// the number of rows opening it draws — see [`home`].
    FactoryPacks,
}

impl Place {
    /// ⛔ **In the roster's order, which is not the screen's.** The browser
    /// re-sorts these alphabetically by their *translated* label, so this order
    /// is only ever what a reply lists — never what a producer reads.
    pub const ALL: &'static [Self] = &[
        Self::Instruments,
        Self::Expansion,
        Self::Expansion2,
        Self::Expansion3,
        Self::Expansion4,
        Self::DrumPacks,
        Self::FactoryPacks,
    ];

    /// The locale key for its name.
    ///
    /// ⚠ **A key rather than a word**: this is drawn in eighteen languages.
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Instruments => "places.instruments",
            Self::Expansion => "places.expansion",
            Self::Expansion2 => "places.expansion2",
            Self::Expansion3 => "places.expansion3",
            Self::Expansion4 => "places.expansion4",
            Self::DrumPacks => "places.drumPacks",
            Self::FactoryPacks => "places.factoryPacks",
        }
    }

    /// How the page spells it on the wire.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Instruments => "instruments",
            Self::Expansion => "expansion",
            Self::Expansion2 => "expansion2",
            Self::Expansion3 => "expansion3",
            Self::Expansion4 => "expansion4",
            Self::DrumPacks => "drumPacks",
            Self::FactoryPacks => "factoryPacks",
        }
    }

    /// Which shelf of the factory library this place draws, or `None` for a
    /// place that is not made of factory instruments at all.
    ///
    /// ⚠ **The one mapping between a screen and the catalogue.** A place cannot
    /// list a shelf's instruments without also being the place that says it
    /// does, and adding a sixth shelf is one arm here rather than a second list
    /// somewhere else.
    #[must_use]
    pub const fn collection(self) -> Option<Collection> {
        match self {
            Self::Instruments => Some(Collection::Factory),
            Self::Expansion => Some(Collection::Expansion),
            Self::Expansion2 => Some(Collection::Expansion2),
            Self::Expansion3 => Some(Collection::Expansion3),
            Self::Expansion4 => Some(Collection::Expansion4),
            Self::DrumPacks | Self::FactoryPacks => None,
        }
    }

    /// Which index into [`Collection::ALL`] this place's shelf is, or `None` for
    /// a place that is not made of factory instruments.
    ///
    /// ⛔ **Carried on the row so the page never re-derives it.** `synth_page`
    /// narrows by a collection *index*, and the page used to rebuild that index
    /// from a hard-coded `['instruments', 'expansion', …]` array — a second
    /// ordered copy of `Collection::ALL` that a sixth shelf inserted anywhere but
    /// the end would silently misalign against this one.
    #[must_use]
    pub fn collection_index(self) -> Option<usize> {
        let collection = self.collection()?;
        Collection::ALL.iter().position(|held| *held == collection)
    }

    /// How many instruments are on this shelf, or `None` for a place that holds
    /// no factory instruments.
    #[must_use]
    pub fn instrument_count(self) -> Option<usize> {
        let collection = self.collection()?;
        Some(
            Instrument::ALL
                .iter()
                .filter(|instrument| instrument.collection() == collection)
                .count(),
        )
    }
}

/// ⛔ **Serialized through [`Place::id`], never through a `rename_all`.** A serde
/// attribute would be a *second* spelling of every variant, and the only thing
/// that would notice them drifting apart is a producer whose browser stopped
/// navigating.
impl Serialize for Place {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id())
    }
}

/// One row on the home screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceRow {
    /// Which place it is, for the click.
    pub place: Place,
    /// The locale key for its name, so the page draws it in eighteen languages
    /// without a second copy of the mapping.
    pub label_key: &'static str,
    /// Which shelf of the factory library this row narrows the list to, or `None`
    /// for the two places that hold no factory instruments. See
    /// [`Place::collection_index`].
    pub collection: Option<usize>,
    /// How many things are inside it, so a producer can see an empty one is
    /// empty — and so the browser and the roster cannot drift.
    pub count: usize,
}

/// What the home screen holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Home {
    pub places: Vec<PlaceRow>,
}

/// The home screen, given what the calling surface actually ships.
///
/// ⛔⛔ **`None` IS "THIS SURFACE DOES NOT SHIP IT"; `Some(0)` IS "SHIPPED AND
/// EMPTY".** The kits are 38 MB of audio and the loops are 9.1 MB of MIDI, and
/// `scripts/build-web-data.mjs` stages neither — so the browser tab passes `None`
/// twice and draws five rows where the plugin draws seven, while
/// `src/lib/webapp/files.ts` says *"the shipped loop pack is in the desktop app"*
/// in words a producer can act on. Wavelyne's own `home` records the inverse
/// failure: *"a place that said '0' beside eleven kits would read as an empty
/// library"*.
///
/// ⚠ **The caller is the only thing that knows which it is**, which is why this
/// takes an `Option` rather than inferring absence from a count of zero — an
/// inference that then needed a second rule to stop it reaching the shelves.
/// Those are compiled into this crate and are always listed: a zero there is a
/// library defect, and hiding it would hide what the drift gate is for.
#[must_use]
pub fn home(drum_packs: Option<usize>, factory_packs: Option<usize>) -> Home {
    Home {
        places: Place::ALL
            .iter()
            .filter_map(|place| {
                let count = match place {
                    Place::DrumPacks => drum_packs?,
                    Place::FactoryPacks => factory_packs?,
                    shelf => shelf.instrument_count().unwrap_or(0),
                };
                Some(PlaceRow {
                    place: *place,
                    label_key: place.label_key(),
                    collection: place.collection_index(),
                    count,
                })
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shelf_counts_the_instruments_it_lists() {
        // ⛔ **The drift gate, and the non-zero half of it.** A gate that only
        // asserted "the count equals the length" passes perfectly when every
        // count is zero — Wavelyne's own note warns about exactly that — so the
        // totals are named as well.
        let home = home(Some(11), Some(84));
        let shelves: Vec<&PlaceRow> = home
            .places
            .iter()
            .filter(|row| row.place.collection().is_some())
            .collect();
        assert_eq!(shelves.len(), Collection::ALL.len());
        for row in &shelves {
            let listed = Instrument::ALL
                .iter()
                .filter(|instrument| Some(instrument.collection()) == row.place.collection())
                .count();
            assert_eq!(row.count, listed, "{:?} counts what it lists", row.place);
            assert!(row.count > 0, "{:?} is not empty", row.place);
        }
        assert_eq!(
            shelves.iter().map(|row| row.count).sum::<usize>(),
            Instrument::ALL.len(),
            "the shelves partition the taxonomy — no instrument is on two or none",
        );
    }

    #[test]
    fn the_four_expansions_are_three_hundred_and_fifty_each() {
        for place in [
            Place::Expansion,
            Place::Expansion2,
            Place::Expansion3,
            Place::Expansion4,
        ] {
            assert_eq!(place.instrument_count(), Some(350), "{place:?}");
        }
        assert_eq!(Place::Instruments.instrument_count(), Some(248));
    }

    #[test]
    fn the_packs_carry_the_count_they_were_given() {
        let home = home(Some(11), Some(84));
        let of = |want: Place| {
            home.places
                .iter()
                .find(|row| row.place == want)
                .map(|row| row.count)
        };
        assert_eq!(of(Place::DrumPacks), Some(11));
        assert_eq!(of(Place::FactoryPacks), Some(84));
    }

    #[test]
    fn a_surface_that_ships_no_packs_does_not_draw_an_empty_shelf() {
        // The browser tab: `build-web-data.mjs` stages neither directory, so it
        // passes `None` — which is a different answer from `Some(0)`.
        let home = home(None, None);
        assert!(home
            .places
            .iter()
            .all(|row| row.place.collection().is_some()));
        assert_eq!(home.places.len(), Collection::ALL.len());

        // ⚠ And a place that IS shipped and IS empty stays listed, because that
        // is a fact a producer can act on rather than a missing download.
        let empty = super::home(Some(0), Some(0));
        assert_eq!(empty.places.len(), Place::ALL.len());
    }

    #[test]
    fn a_shelf_row_carries_the_index_synth_page_narrows_by() {
        // ⛔ The page used to rebuild this from its own ordered copy of the
        // shelves. Two orderings of one roster is how they come to disagree.
        for (at, row) in home(Some(11), Some(84))
            .places
            .iter()
            .filter(|row| row.place.collection().is_some())
            .enumerate()
        {
            assert_eq!(row.collection, Some(at));
        }
    }

    #[test]
    fn a_place_serializes_as_its_own_id() {
        // ⛔ The wire spelling has exactly one source, and this is the only thing
        // that says so — a `rename_all` would be a second one.
        for place in Place::ALL {
            let wire = serde_json::to_value(place).expect("a place serializes");
            assert_eq!(wire, serde_json::Value::String(place.id().to_owned()));
        }
    }

    #[test]
    fn every_place_has_its_own_label_key() {
        let mut keys: Vec<&str> = Place::ALL.iter().map(|place| place.label_key()).collect();
        keys.sort_unstable();
        let count = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), count, "two places share a locale key");
    }
}
