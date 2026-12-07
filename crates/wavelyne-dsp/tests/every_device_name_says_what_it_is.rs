//! ⛔⛔ **THE ROSTER READS AS ENGINEERING, NOT AS A THEME** — OWNER-D1.
//!
//! ▶ Owner, 2026-09-16: *"change all the names for my audio/midi effects plugins
//! to regular names, just not the same as Ableton/FL Studio, the same with
//! anything else across my app that has to do with 'Kiln' or anything like
//! that"*.
//!
//! ⚠ **Two halves, and both are needed.** A name has to say what the device
//! does, **and** it must not be a name somebody else's product already owns —
//! either half alone lets the roster drift back.
//!
//! # ⛔ WHAT THIS GATE CANNOT DO, SAID OUT LOUD
//!
//! ⚠ No test can tell *"Wavelyne Modelled Synth"* from *"Pale Hymnal"* by reading it.
//! What it **can** do is hold the two lists that a future change would have to
//! argue with: the fourteen codenames that were retired, and the competitors'
//! names that must never appear. ▶ A new device called `Anvil` slips past this
//! file — but a new device called `Simpler`, or a quiet revert of `Wavelyne Modelled Synth`,
//! does not, and those are the two ways this actually goes wrong.

use wavelyne_dsp::registry;

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

/// ⛔ **The fourteen instrument codenames, and the one effect name that
/// collided.** ▶ Retired 2026-09-16. ⚠ Listed so a revert is a failing test
/// rather than a thing somebody notices in a screenshot months later.
const RETIRED: &[&str] = &[
    "Crucible", "Flint", "Armory", "Bench", "Hammer", "Skin", "Bronze", "Sideband", "Quiver",
    "Outpost", "Ember", "Filings", "Muster", "Salvage",
    // ⚠ Live 12 ships a MIDI transformation called exactly this.
    "Strum",
];

/// ⛔ **Names Ableton Live and FL Studio already own.**
///
/// ⚠ **Compared whole, never as a substring.** *"Wavelyne Multiband"*
/// contains *"Compressor"* and is nobody's product name; a substring rule would
/// refuse half the roster and be switched off within a week, which is how a gate
/// stops being one.
const THEIRS: &[&str] = &[
    // Ableton Live 12 — instruments
    "Operator",
    "Analog",
    "Collision",
    "Electric",
    "Tension",
    "Wavetable",
    "Simpler",
    "Sampler",
    "Impulse",
    "Drum Rack",
    "Drum Sampler",
    "Instrument Rack",
    "External Instrument",
    "Granulator III",
    "Meld",
    "Bass",
    "Poli",
    // Ableton Live 12 — audio effects
    "EQ Eight",
    "EQ Three",
    "Channel EQ",
    "Glue Compressor",
    "Compressor",
    "Multiband Dynamics",
    "Gate",
    "Limiter",
    "Saturator",
    "Overdrive",
    "Amp",
    "Cabinet",
    "Echo",
    "Delay",
    "Reverb",
    "Hybrid Reverb",
    "Chorus-Ensemble",
    "Phaser-Flanger",
    "Auto Filter",
    "Auto Pan",
    "Utility",
    "Dynamic Tube",
    "Erosion",
    "Redux",
    "Vinyl Distortion",
    "Corpus",
    "Resonators",
    "Spectral Resonator",
    "Spectral Time",
    "Drum Buss",
    "Pedal",
    "Roar",
    "Shifter",
    "Beat Repeat",
    // Ableton Live 12 — MIDI effects and transformations
    "Arpeggiator",
    "Chord",
    "Note Length",
    "Pitch",
    "Random",
    "Scale",
    "Velocity",
    "Strum",
    "Ornament",
    "Recombine",
    "Connect",
    // FL Studio
    "Maximus",
    "Gross Beat",
    "Soundgoodizer",
    "Edison",
    "Patcher",
    "Harmor",
    "Sytrus",
    "Serum",
    "Flex",
    "Fruity Limiter",
    "Fruity Compressor",
    "Fruity Parametric EQ 2",
    "Fruity Reeverb 2",
    "Fruity Blood Overdrive",
];

#[test]
fn the_gate_is_looking_at_a_roster_at_all() {
    // ⛔ Without this, every assertion below passes over an empty list — the
    // failure mode HANDOFF trap 15 records: *"a gate that selects nothing must
    // never look like a pass."*
    assert!(
        registry::ALL.len() >= 70,
        "only {} devices — this gate is not seeing the roster",
        registry::ALL.len(),
    );
}

#[test]
fn no_device_carries_a_retired_codename() {
    // ⛔⛔ **THE REVERT GATE.** ▶ The fourteen instruments were forge-themed —
    // Wavelyne Modelled Synth, Wavelyne Sampler, Wavelyne Multisampler, Wavelyne Drum Sampler, Wavelyne Track Replay — and the owner asked for names
    // that say what the thing does. ⚠ A revert is otherwise completely silent:
    // the product builds, every test passes, and only a producer opening the
    // browser would see it.
    let offenders: Vec<&str> = registry::ALL
        .iter()
        .map(|spec| spec.name)
        .filter(|name| RETIRED.contains(name))
        .collect();
    assert!(
        offenders.is_empty(),
        "these devices went back to a codename: {offenders:?}",
    );
}

#[test]
fn no_device_borrows_ableton_or_fl_studios_name() {
    // ⛔ The owner's other half: *"just not the same as Ableton/FL Studio"*.
    let offenders: Vec<(&str, &str)> = registry::ALL
        .iter()
        .filter(|spec| THEIRS.contains(&spec.name))
        .map(|spec| (spec.type_id, spec.name))
        .collect();
    assert!(
        offenders.is_empty(),
        "these names belong to another product: {offenders:?}",
    );
}

#[test]
fn the_competitor_list_would_actually_catch_something() {
    // ⛔⛔ **THE NEGATIVE CONTROL, AND IT IS NOT OPTIONAL.** ▶ A comparison that
    // silently stopped matching — a trimmed string, a case change, a list that
    // was emptied — would make the test above pass for ever over any name at
    // all. ⚠ So the mechanism is exercised against a name that IS in the list.
    assert!(
        THEIRS.contains(&"Simpler"),
        "the competitor list no longer contains what it claims to",
    );
    assert!(
        !THEIRS.contains(&"Wavelyne Modelled Synth"),
        "the competitor list is matching this product's own names",
    );
}

#[test]
fn every_type_id_that_shipped_is_still_there() {
    // ⛔⛔ **THE RENAME MOVED `name` AND NOTHING ELSE.** ▶ `type_id` is the key a
    // `.wavelyne` stores. A producer who opened last week's project after a
    // `type_id` rename would find every instrument replaced by the
    // missing-device placeholder, with no way back — which is why the codenames
    // survive in there on purpose. ⚠ These fifteen are the ones the rename
    // touched, so they are the ones worth pinning.
    for wanted in [
        "modelled_synth",
        "sampler",
        "multisampler",
        "drum_machine",
        "drum_sampler",
        "drums",
        "cymbals",
        "fm_percussion",
        "instrument_rack",
        "hardware",
        "track_replay",
        "granular_player",
        "section_player",
        "folder_kit",
        "strummer",
    ] {
        assert!(
            registry::find(wanted).is_some(),
            "type_id `{wanted}` has gone — every saved project that used it just lost its device",
        );
    }
}

#[test]
fn no_two_devices_share_a_name() {
    // ⚠ Renaming fourteen things at once is exactly when two of them collide,
    // and a browser offering the same name twice is one a producer cannot use.
    let mut seen: Vec<&str> = registry::ALL.iter().map(|spec| spec.name).collect();
    seen.sort_unstable();
    let before = seen.len();
    seen.dedup();
    assert_eq!(before, seen.len(), "two devices share one name");
}

#[test]
fn every_name_is_words_a_producer_would_use() {
    // ⚠ **A shape check, not a judgement.** It cannot tell a good name from a
    // bad one — but a name that is empty, that is one character, or that is
    // shouting is one nobody meant to ship.
    for spec in registry::ALL {
        assert!(
            spec.name.len() >= 2,
            "`{}` has a name of {} characters",
            spec.type_id,
            spec.name.len(),
        );
        assert!(
            !spec.name.starts_with(' ') && !spec.name.ends_with(' '),
            "`{}` has a name with an edge space: {:?}",
            spec.type_id,
            spec.name,
        );
        assert!(
            spec.name.chars().any(char::is_lowercase),
            "`{}` is shouting: {:?}",
            spec.type_id,
            spec.name,
        );
    }
}
