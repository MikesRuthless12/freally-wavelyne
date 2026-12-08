//! ⛔⛔ **The device choices' locale keys** — the half of the choices' localisation that lives
//! in Rust, as `every_label_has_a_key` is for the labels.
//!
//! ▶ **Every stock device's modes, styles, types and shapes read in English in all eighteen
//! languages**, for the reason the labels once did: nothing gave a choice a key, so there was
//! nothing for a catalogue to answer (charter rule 6). `ParamSpec::choice_key` is that key, and
//! these are the properties a translator is entitled to rely on.

use std::collections::{BTreeMap, BTreeSet};

use wavelyne_dsp::device::{choice_key_for, ParamSpec, Status, CHOICE_SENSES};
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

/// One choice where the roster offers it: its English, the control's label, the device.
type Offered = (&'static str, &'static str, &'static str);

/// Every control the panel draws: the built roster's, and Wavelyne Wavetable's effects racks'
/// own units (TASK-671), which are drawn by the same panel as any device's.
fn controls() -> Vec<(&'static str, &'static ParamSpec)> {
    let roster = registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
        .flat_map(|spec| spec.params.iter().map(move |param| (spec.type_id, param)));
    let rack_units = wavelyne_dsp::devices::wavetable::rack::units::UNITS
        .iter()
        .flat_map(|(unit, _, params)| params.iter().map(move |param| (*unit, param)));
    roster.chain(rack_units).collect()
}

/// ⛔ **Every choice in the roster, by the key it resolves to.**
fn choices() -> BTreeMap<String, Vec<Offered>> {
    let mut found: BTreeMap<String, Vec<Offered>> = BTreeMap::new();
    for (device, param) in controls() {
        for (index, choice) in param.choices.iter().enumerate() {
            let Some(key) = param.choice_key(index) else {
                panic!(
                    "{device} · {} has choice {index} and no key for it",
                    param.name
                );
            };
            found
                .entry(key)
                .or_default()
                .push((choice, param.name, device));
        }
    }
    found
}

/// A choice's words, the way a reader takes them in: case and the separators that only space
/// the words (` `, `-`, `/`) set aside. `Low cut`, `Low Cut` and `Low-Cut` are one spelling.
fn spelling(choice: &str) -> String {
    choice
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '/'))
        .flat_map(char::to_lowercase)
        .collect()
}

#[test]
fn no_two_different_choices_share_a_key() {
    // ⛔⛔ **THE ONE THAT WOULD RUIN A TRANSLATION SILENTLY.** Two choices collapsing to one key
    // means one of them gets the other's translation on every panel, in every language — and
    // English still reads correctly, so nothing else in this tree would ever notice. ▶ It is why
    // the key spells its symbols out: `1/2` and `12`, `C` and `C#`, `+12` and `-12`.
    //
    // ⚠ **One meaning spelt two ways shares its key, and that is the point**: the EQ's `Low cut`
    // and the compressor's `Low Cut` are one word, translated once. English reads the spelling
    // most of the roster uses (`the_catalogs_name_every_choice`), so the minority's case changes.
    for (key, offered) in choices() {
        let distinct: BTreeSet<String> = offered
            .iter()
            .map(|(choice, _, _)| spelling(choice))
            .collect();
        assert_eq!(
            distinct.len(),
            1,
            "{key} is the key for {offered:?} — two choices, one translation"
        );
    }
}

#[test]
fn every_choice_produces_a_usable_key() {
    // ⚠ An empty key would resolve to `controlChoices.` and render as that string in the middle
    // of a panel; a dot would split the catalogue's path and land somewhere nobody put a string.
    for (key, offered) in choices() {
        assert!(!key.is_empty(), "{offered:?} has no key");
        assert!(
            key.chars().all(|c| c.is_ascii_alphanumeric()),
            "{key} (from {offered:?}) is not a plain key"
        );
    }
}

/// ⛔ **The senses whose control a builder's branch brings** (M12–M14, 2026-11-14): Wavelyne
/// Shaper's, the Pitch Delay, Lo-Fi and Stutter's, the Program EQ and Channel Strip's, the
/// saturators', the echoes' and the amp suite's. ⚠ Each leaves this list when its branch lands.
const AWAITING: &[(&str, &str)] = &[];

#[test]
fn every_sense_still_names_a_word_the_roster_offers() {
    // ⛔ A sense that outlives its word is a key nobody can reach — and the next word spelt the
    // same would take it without anyone deciding it should.
    let offered = controls();
    for sense in CHOICE_SENSES {
        let reached = offered.iter().any(|(_, param)| {
            param.name.contains(sense.label_word) && param.choices.contains(&sense.choice)
        });
        let awaited = AWAITING.contains(&(sense.choice, sense.label_word));
        assert!(
            reached || awaited,
            "{sense:?} names no control of the roster that offers {:?}",
            sense.choice
        );
        assert_ne!(
            sense.key,
            choice_key_for("", sense.choice),
            "{sense:?} gives its word the key it would have had anyway"
        );
    }
}

#[test]
fn the_slug_spells_out_what_a_choice_means() {
    // ⚠ Every one of these is a real choice from the roster, or the pair a real one would
    // collide with if the slug were `key_for`'s.
    assert_eq!(choice_key_for("Mode", "Off"), "off");
    assert_eq!(choice_key_for("Shape", "Low Shelf"), "lowShelf");
    assert_eq!(choice_key_for("Sync", "1/2"), "1Over2");
    assert_eq!(choice_key_for("Voices", "12"), "12");
    assert_eq!(choice_key_for("Sync", "1/8 T"), "1Over8T");
    assert_eq!(choice_key_for("Root", "C"), "c");
    assert_eq!(choice_key_for("Root", "C#"), "cSharp");
    assert_eq!(choice_key_for("Offset", "+12"), "plus12");
    assert_eq!(choice_key_for("Offset", "-12"), "minus12");
    assert_eq!(choice_key_for("Rate", "1.5x"), "1Point5x");
    assert_eq!(choice_key_for("Rate", "15x"), "15x");
    assert_eq!(choice_key_for("Slope", "12 dB/oct"), "12DBOct");
    assert_eq!(choice_key_for("Ratio", "4:1"), "4To1");
    assert_eq!(choice_key_for("Shape", "S&H"), "sAndH");
    assert_eq!(choice_key_for("Mix", "50%"), "50Percent");
    assert_eq!(choice_key_for("Curve", "Bézier"), "bezier");
    assert_eq!(choice_key_for("Range", "÷3"), "dividedBy3");
    assert_eq!(choice_key_for("Range", "×3"), "times3");
    assert_eq!(
        choice_key_for("Zone Map", "Keys × Velocity"),
        "keysTimesVelocity"
    );
}

#[test]
fn a_word_with_two_meanings_takes_a_key_for_each() {
    // ⛔ The senses at work: the same English, two controls, two keys — and the word's other
    // meaning keeps its plain one.
    assert_eq!(choice_key_for("Sense", "Peak"), "peak");
    assert_eq!(
        choice_key_for("Osc 1 Spectral Filter", "Peak"),
        "peakFilter"
    );
    assert_eq!(choice_key_for("Cell", "Tube"), "tube");
    assert_eq!(choice_key_for("Object", "Tube"), "tubeObject");
    assert_eq!(choice_key_for("Scale", "Major"), "major");
    assert_eq!(choice_key_for("Shape", "Major"), "majorChord");
    assert_eq!(choice_key_for("Root", "A"), "a");
    assert_eq!(choice_key_for("Class", "A"), "ampClassA");
    assert_eq!(choice_key_for("Math 1 Operation", "Scale"), "scaleBy");
}

#[test]
fn the_roster_carries_the_number_of_choices_the_catalogs_are_written_for() {
    // ⛔ **The count the 18 catalogues were authored against** — the labels' tripwire, for the
    // choices. A device added with a new choice makes this fail rather than shipping one option
    // in English in seventeen translated lists: the drift the catalogues' own parity gate cannot
    // see, because it only compares the catalogues to each other.
    //
    // ⚠ Raise it deliberately, and translate the new choice in the same change. HARD-CODED on
    // purpose, as the labels' is: a derived count would pass silently.
    //
    // ▶ 0 → 1 242 on 2026-11-14: the choices' keys, one per meaning across the roster, translated
    // into all 18 catalogues in the fragment `choices-1.json`. ⚠ The builders' branches bring
    // more, each translated in its own fragment (`choices-2.json` to `choices-7.json`): +126
    // with Wavelyne Shaper, +116 with the Pitch Delay, Lo-Fi and Stutter, +60 with the Program
    // EQ, Channel Strip and Utility, +237 with the saturators, +194 with the echoes and +93 with
    // the amp suite, less whatever an earlier one already brought.
    // ▶ 1 242 → 1 540 at the integration (2026-11-14): the Shaper's, the Pitch Delay, Lo-Fi and
    // Stutter's and the Program EQ, Channel Strip and Utility's, all three merged before it
    // (choices-2, choices-3, choices-4).
    // ▶ 1 540 → 1 775 with the saturators (choices-5).
    // ▶ 1 775 → 1 898 with the echoes (choices-6).
    // ▶ 1 898 → 1 986 with the amp suite (choices-7): every branch's choices are in.
    // ▶ 1 986 → 1 987: Wavelyne Compressor's Three-Band style (the integration's follow-ups,
    // TASK-622), translated with it.
    // ▶ 1 987 → 2 009: the Wavetable's 22 factory tables M14 added (Bit Steps … Tine), named in
    // all 18 catalogues (review of M12–M14's gates).
    assert_eq!(
        choices().len(),
        // ▶ 2 009 → 2 010: Wavelyne Tune's Mode (Tracking), translated with it (TASK-1340.8).
        // ▶ 2 010 → 2 009: Wavelyne Sub's Light retired (the owner, 2026-12-07), its key out of
        // the 18 catalogues.
        2_009,
        "the roster's choices changed — translate the new ones and move this number"
    );
}
