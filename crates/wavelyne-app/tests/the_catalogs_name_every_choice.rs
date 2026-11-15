//! ⛔⛔ **The link that makes the choices' localisation chain non-vacuous** — the choices'
//! `the_catalogs_name_every_control`.
//!
//! ▶ Three gates carry a device's choices from the registry to a producer's panel, and **each one
//! is worthless without the others**:
//!
//! 1. `wavelyne-dsp`'s `every_choice_has_a_key` — one key per meaning, and the count of them.
//! 2. **This** — English's `controlChoices` is *precisely* the roster's keys, each reading the
//!    choice the DSP offers.
//! 3. `locales.test.ts` — the other seventeen resolve every key English has, and none is still
//!    the English string without a written reason.
//!
//! ⚠ **Without step 2 the chain is a circle.** `locales.test.ts` reads its key list *from
//! English*, so English losing a key would delete it from the check that was supposed to catch
//! English losing a key.

use std::collections::BTreeMap;

use wavelyne_dsp::device::{ParamSpec, Status};
use wavelyne_dsp::registry;

// ⚠ Named rather than the lint weakened.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_app as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// One catalogue's `controlChoices`, read from the file the app ships.
///
/// ⚠ `panic!` rather than `expect`, as `the_catalogs_name_every_control` does: a sentence naming
/// the file beats `called Option::expect`.
fn choices_in(path: &std::path::Path) -> serde_json::Map<String, serde_json::Value> {
    let Ok(text) = std::fs::read_to_string(path) else {
        panic!("{} could not be read", path.display())
    };
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(parsed) => parsed,
        Err(error) => panic!("{} is not JSON: {error}", path.display()),
    };
    match parsed.get("controlChoices").and_then(|s| s.as_object()) {
        Some(section) => section.clone(),
        None => panic!("{} has no controlChoices section", path.display()),
    }
}

/// Where the catalogues live.
fn catalogs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/i18n/locales")
}

/// The English catalogue's `controlChoices`.
fn english() -> serde_json::Map<String, serde_json::Value> {
    choices_in(&catalogs().join("en.json"))
}

/// A choice's words with case and the separators that only space them set aside — as
/// `every_choice_has_a_key` compares the spellings that share a key.
fn spelling(choice: &str) -> String {
    choice
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '/'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// ⛔ **Every choice key the roster asks for, with the English it reads** — the built roster's
/// Wavelyne Wavetable's effects racks' own units (TASK-671), as `every_choice_has_a_key`
/// counts them, and Wavelyne Stutter's lane mixer. ⚠ One of the spellings when the roster spells a meaning two ways.
fn wanted() -> BTreeMap<String, &'static str> {
    let roster = registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
        .flat_map(|spec| spec.params.iter());
    let rack_units = wavelyne_dsp::devices::wavetable::rack::units::UNITS
        .iter()
        .flat_map(|(_, _, params)| params.iter());
    // ⚠ And Wavelyne Stutter's lane mixer, which its face draws as panel controls (TASK-652):
    // its Timing's *Dotted* is asked for there and nowhere else in the roster.
    let stutter_lanes = wavelyne_dsp::devices::stutter_face::MIXER.iter();
    let mut wanted = BTreeMap::new();
    for param in roster.chain(rack_units).chain(stutter_lanes) {
        let param: &ParamSpec = param;
        for (key, choice) in param.choice_keys().into_iter().zip(param.choices) {
            wanted.insert(key, *choice);
        }
    }
    wanted
}

#[test]
fn the_english_catalog_names_every_choice_in_the_roster() {
    let have = english();
    let want = wanted();

    let missing: Vec<&String> = want.keys().filter(|key| !have.contains_key(*key)).collect();
    assert!(
        missing.is_empty(),
        "⛔ these choices have no English string, so every language falls back to the DSP's own \
         English and no catalogue can translate them: {missing:?}"
    );

    // ⛔ **And the other direction.** A key nobody asks for is seventeen translations of a
    // choice no control offers — dead weight a translator paid for, and a name somebody will
    // later reuse for something else.
    let extra: Vec<&String> = have.keys().filter(|key| !want.contains_key(*key)).collect();
    assert!(
        extra.is_empty(),
        "⛔ these strings name no choice in the roster: {extra:?}"
    );
}

#[test]
fn the_english_string_is_the_choice_the_dsp_actually_offers() {
    // ⚠ **The key matching is not enough.** English is the fallback the panel shows for a choice
    // no catalogue has yet, so an English string that drifted from the spec's would make the
    // same choice read two ways depending on which language was selected. ▶ Compared by
    // spelling: where the roster writes one meaning two ways (`Low cut`, `Low Cut`), English
    // reads the one most controls use.
    let catalog = english();
    for (key, choice) in wanted() {
        let Some(value) = catalog.get(&key).and_then(|v| v.as_str()) else {
            continue; // the test above reports this properly
        };
        assert_eq!(
            spelling(value),
            spelling(choice),
            "{key} reads {value:?} in English and {choice:?} in the DSP"
        );
    }
}

#[test]
fn no_choice_is_left_empty_in_any_language() {
    // ⛔ An empty string renders as an option with no name — a list a producer cannot read.
    let mut checked = 0_usize;
    let mut catalogs_read = 0_usize;
    for entry in std::fs::read_dir(catalogs()).expect("the catalogs are in the tree") {
        let path = entry.expect("a readable entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        catalogs_read += 1;
        for (key, value) in &choices_in(&path) {
            let text = value.as_str().unwrap_or_default();
            assert!(
                !text.trim().is_empty(),
                "{} leaves {key} empty",
                path.display()
            );
            checked += 1;
        }
    }
    // ⛔ The presence half: every catalogue holds every choice English does — derived from
    // English's own size, as the labels' gate is.
    let per_catalog = english().len();
    assert_eq!(
        checked,
        catalogs_read * per_catalog,
        "{catalogs_read} catalogues of {per_catalog} choices should be {} reads, not {checked}",
        catalogs_read * per_catalog
    );
    assert_eq!(catalogs_read, 18, "a locale catalogue has gone missing");
}
