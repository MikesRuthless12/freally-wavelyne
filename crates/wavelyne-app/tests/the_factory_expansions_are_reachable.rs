//! ⛔⛔ **THE FOUR FACTORY EXPANSIONS ARE REACHABLE FROM THE BROWSER.**
//!
//! ▶ Owner instruction, 2026-09-05: *"the factory expansions aren't showing"*,
//! then *"you need to get the factory expansions from 'Freally MIDI Master' so i
//! can test them in my DAW (Freally Wavelyne)"*, of *"those are Factory Expansions
//! that I made last night"*.
//!
//! ## ⛔ Why this file exists at all, given the catalogue is the upstream's own
//!
//! The catalogue is `freally_library::presets`, Freally MIDI Master's own crate
//! pinned by tag (TASK-312; a vendored copy held to it by a byte-for-byte fork
//! gate until then). That says **nothing** about whether a producer
//! can reach one of the sounds, and this repository's single most repeated
//! defect is exactly that gap:
//!
//! - all 197 Secretarium instruments were compiled in and **nothing listed
//!   them**, while the browser drew eleven invented names;
//! - the whole 75-device roster was unreachable from the browser while every
//!   gate stayed green;
//! - the browser said `Plugins 0` over a scanner holding 59.
//!
//! ⚠ **So the assertion here is deliberately the boring one**: 1,400 rows come
//! back from the command the page actually calls, on the places the page
//! actually draws. A gate over `Instrument::ALL` would have passed on every one
//! of the failures above.
//!
//! ## ⛔ And that `Instruments` did NOT change
//!
//! The upstream's reason for making the packs their own shelves came across with
//! them: they are *"their own shelves in the browser rather than being poured
//! into folders a producer already knows, so Instruments still holds exactly
//! what it held yesterday"*. A change that quietly poured 1,400 rows into that
//! folder would leave every total right and the one screen a producer knows
//! wrong — so the 248 is asserted here as well as the 1,648.

use wavelyne_app::preview::{devices_in, Place};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// The four packs, with what each one is meant to hold.
///
/// ⚠ **350 each, and the number is asserted per pack rather than only in
/// total.** Four packs summing to 1,400 is also what you get from one pack of
/// 1,400 and three empty ones, and three empty shelves is precisely the shape
/// the owner reported.
const PACKS: &[(Place, &str, &str)] = &[
    (Place::Expansion, "places.expansion", "subtractive analog"),
    (
        Place::Expansion2,
        "places.expansion2",
        "FM and early digital",
    ),
    (
        Place::Expansion3,
        "places.expansion3",
        "texture, tape and dust",
    ),
    (
        Place::Expansion4,
        "places.expansion4",
        "voice, world bodies and the extreme registers",
    ),
];

#[test]
fn every_expansion_shelf_lists_its_three_hundred_and_fifty() {
    for (place, _, what) in PACKS {
        let rows = devices_in(*place);
        assert_eq!(
            rows.len(),
            350,
            "⛔ the {what} pack lists {} instruments, not 350 — this is the \
             owner's report, `the factory expansions aren't showing`",
            rows.len()
        );
    }
}

#[test]
fn instruments_still_holds_exactly_what_it_held_before_the_packs() {
    // ⛔ **The regression the shelving exists to prevent.** ▶ *"so Instruments
    // still holds exactly what it held yesterday"*.
    assert_eq!(
        devices_in(Place::Instruments).len(),
        248,
        "⛔ the packs were poured into `Instruments` instead of being shelved"
    );
}

#[test]
fn a_pack_row_is_a_playable_instrument_and_not_a_placeholder() {
    // ⛔⛔ **THE ROW HAS TO BE USABLE, NOT MERELY PRESENT.** A shelf of 350 names
    // that cannot be dragged onto a lane is the same defect as an empty shelf,
    // one screen further along.
    for (place, _, what) in PACKS {
        for row in devices_in(*place) {
            assert!(!row.name.is_empty(), "an unnamed row in the {what} pack");
            // ⚠ **The id goes in a `.wavelyne` file.** `factory.<variant>`, never a
            // position in a list — inserting an instrument must not renumber the
            // ones after it.
            assert!(
                row.type_id.starts_with("factory."),
                "⛔ `{}` has id `{}` — a pack instrument that is not addressed \
                 as a factory instrument cannot be reopened from a saved project",
                row.name,
                row.type_id
            );
            // ⛔ **A lane has to accept it.** The rack refuses a drop whose
            // domain does not fit, so a row declaring anything else here is a
            // row that draws and cannot be used.
            assert_eq!(
                row.domain, "instrument",
                "⛔ `{}` does not declare itself an instrument, so no lane takes it",
                row.name
            );
        }
    }
}

#[test]
fn no_instrument_is_on_two_shelves_and_none_is_on_none() {
    // ⛔ **The partition, asserted as a partition.** An instrument reachable from
    // two places is drawn twice and makes the library look bigger than it is; one
    // reachable from none is compiled in and invisible, which is the defect this
    // whole file is about.
    let mut seen: Vec<String> = Vec::new();
    for place in [
        Place::Instruments,
        Place::Expansion,
        Place::Expansion2,
        Place::Expansion3,
        Place::Expansion4,
    ] {
        seen.extend(devices_in(place).into_iter().map(|row| row.type_id));
    }
    let total = seen.len();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(total, seen.len(), "⛔ an instrument is on two shelves");
    assert_eq!(
        total, 1_648,
        "⛔ the shelves do not cover the roster — {} of 1,648 instruments are \
         reachable, and the rest are compiled in and invisible",
        total
    );
}

#[test]
fn a_pack_shelf_needs_no_midi_lane_and_says_so_the_same_way_instruments_does() {
    // ⚠ Owner, 2026-09-04: *"if you click on MIDI Effects when you have an Audio
    // track selected, then it should say so somewhere"*. The packs are
    // instruments, so they must answer that question identically — a pack that
    // said something different would put a notice on the screen for a shelf that
    // does not need one, or omit it from one that does.
    let instruments = Place::Instruments.needs_notes();
    for (place, key, what) in PACKS {
        assert_eq!(
            place.needs_notes(),
            instruments,
            "⛔ the {what} pack disagrees with `Instruments` about whether it \
             needs a MIDI lane"
        );
        assert_eq!(
            place.label_key(),
            *key,
            "⛔ the {what} pack's label key moved — the shelf would draw its own \
             key as its name in all eighteen languages"
        );
    }
}
