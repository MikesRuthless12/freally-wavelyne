//! ⛔⛔ **The link that makes the localisation chain non-vacuous.**
//!
//! ▶ Three gates carry the control labels from the registry to a producer's
//! panel, and **each one is worthless without the others**:
//!
//! 1. `wavelyne-dsp`'s `every_label_has_a_key` — the keys are unique and there
//!    are 319 of them.
//! 2. **This** — English's `controlLabels` is *precisely* the registry's keys.
//! 3. `locales.test.ts` — the other seventeen catalogs match English exactly,
//!    and none of them is still the English string without a written reason.
//!
//! ⚠ **Without step 2 the chain is a circle.** `locales.test.ts` reads its
//! member list *from English*, so English losing a key would delete it from the
//! check that was supposed to catch English losing a key. This test is the one
//! that compares the catalog to something outside itself.

use std::collections::BTreeSet;

use wavelyne_dsp::device::Status;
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

/// One catalog's `controlLabels`, read from the file the app ships.
///
/// ⚠ `panic!` rather than `expect`: `allow-expect-in-tests` covers a `#[test]`
/// body and not a helper beside one, and a sentence naming the file beats
/// `called Option::expect` either way.
fn labels_in(path: &std::path::Path) -> serde_json::Map<String, serde_json::Value> {
    let Ok(text) = std::fs::read_to_string(path) else {
        panic!("{} could not be read", path.display())
    };
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(parsed) => parsed,
        Err(error) => panic!("{} is not JSON: {error}", path.display()),
    };
    match parsed.get("controlLabels").and_then(|s| s.as_object()) {
        Some(section) => section.clone(),
        None => panic!("{} has no controlLabels section", path.display()),
    }
}

/// Where the catalogs live.
fn catalogs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/i18n/locales")
}

/// The English catalog's `controlLabels`.
fn english() -> serde_json::Map<String, serde_json::Value> {
    labels_in(&catalogs().join("en.json"))
}

/// Every label key the roster asks for.
fn wanted() -> BTreeSet<String> {
    let roster = registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
        .flat_map(|spec| spec.params.iter());
    // ⛔ Wavelyne Wavetable's effects racks' own units (TASK-671): their controls are drawn by the
    // same knob and translated by the same keys as any device's — as `every_label_has_a_key`
    // counts them.
    let rack_units = wavelyne_dsp::devices::wavetable::rack::units::UNITS
        .iter()
        .flat_map(|(_, _, params)| params.iter());
    roster
        .chain(rack_units)
        .map(wavelyne_dsp::device::ParamSpec::label_key)
        .collect()
}

#[test]
fn the_english_catalog_names_every_control_in_the_roster() {
    let have: BTreeSet<String> = english().keys().cloned().collect();
    let want = wanted();

    let missing: Vec<&String> = want.difference(&have).collect();
    assert!(
        missing.is_empty(),
        "⛔ these controls have no English string, so every language falls back \
         to the DSP's own label and no catalog can translate them: {missing:?}"
    );

    // ⛔ **And the other direction.** A key nobody asks for is seventeen
    // translations of a control that does not exist — dead weight a translator
    // paid for, and a name somebody will later reuse for something else.
    let extra: Vec<&String> = have.difference(&want).collect();
    assert!(
        extra.is_empty(),
        "⛔ these strings name no control in the roster: {extra:?}"
    );
}

#[test]
fn the_english_string_is_the_label_the_dsp_actually_uses() {
    // ⚠ **The key matching is not enough.** English is the fallback the panel
    // shows for a control no catalog has yet, so an English string that drifted
    // from `ParamSpec::name` would make the same control read two different
    // ways depending on which language was selected.
    let catalog = english();
    for spec in registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
    {
        for param in spec.params {
            let key = param.label_key();
            let Some(value) = catalog.get(&key).and_then(|v| v.as_str()) else {
                continue; // the test above reports this properly
            };
            assert_eq!(
                value, param.name,
                "{key} reads {value:?} in English and {:?} in the DSP",
                param.name
            );
        }
    }
}

#[test]
fn no_control_label_is_left_empty_in_any_language() {
    // ⛔ An empty string renders as nothing at all — a knob with no name, which
    // looks like a rendering fault rather than a missing translation.
    let mut checked = 0_usize;
    for entry in std::fs::read_dir(catalogs()).expect("the catalogs are in the tree") {
        let path = entry.expect("a readable entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        for (key, value) in &labels_in(&path) {
            let text = value.as_str().unwrap_or_default();
            assert!(
                !text.trim().is_empty(),
                "{} leaves {key} empty",
                path.display()
            );
            checked += 1;
        }
    }
    // ⛔ **The presence half: every catalog holds every label English does.**
    //
    // ⚠ **Derived, and it was a hard-coded `18 * 319`.** That number is a
    // property of the roster, so it moved the moment a device was added — and a
    // gate whose only failure mode is "somebody added a control" teaches the
    // next person to bump the constant without reading what it protects. ⛔ The
    // count it is really asserting is *"eighteen files were read and none was
    // short"*, and English's own size is the honest way to say that.
    let per_catalog = english().len();
    let catalogs = std::fs::read_dir(catalogs())
        .expect("the catalogs are in the tree")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("json"))
        .count();
    assert_eq!(
        checked,
        catalogs * per_catalog,
        "{catalogs} catalogs of {per_catalog} labels should be {} reads, not {checked}",
        catalogs * per_catalog
    );
    // ⚠ And the eighteen are still eighteen: a derived count would otherwise
    // pass against a tree with one catalog in it.
    assert_eq!(catalogs, 18, "a locale catalog has gone missing");
}
