//! ⛔⛔ **EVERY ID A STOCK DEVICE WAS EVER SAVED UNDER STILL FINDS IT** — the owner's rename,
//! 2026-11-12.
//!
//! ▶ *"do not call my eq Whetstone...give it normal names like Wavelyne EQ or whatever, the
//! same with all my other plugins"*. The names became `Wavelyne <plain name>` and the ids the
//! same plain words (`whetstone` is `eq`), the owner's choice, on the condition that every old
//! project still opens. These hold the one table that makes that true
//! (`wavelyne_dsp::renamed`) against the roster it points into:
//!
//! - every old id leads to a device the roster has;
//! - no old id is still on the roster, and none is another device's new id, so a file can
//!   never mean two devices by one word;
//! - a recipe line written before the rename (`wavelyne:1:vise:…`) still reads, as the very
//!   same device with the very same controls.

use std::collections::HashSet;

use wavelyne_dsp::device::Status;
use wavelyne_dsp::preset::{from_recipe, to_recipe};
use wavelyne_dsp::registry::{self, ALL};
use wavelyne_dsp::renamed::{canonical_type_id, renamed_type_id, RENAMED};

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
use wavelyne_wavetable as _;
use wavelyne_tune as _;

#[test]
fn every_old_id_resolves_to_a_device_on_the_roster() {
    for &(old, new) in RENAMED {
        assert_eq!(renamed_type_id(old), Some(new), "{old}");
        assert_eq!(registry::renamed_type_id(old), Some(new), "{old}");
        assert_eq!(canonical_type_id(old), new, "{old}");
        let Some(spec) = registry::find(new) else {
            panic!("{old} became {new}, which is not on the roster");
        };
        assert_eq!(spec.type_id, new);
    }
}

#[test]
fn no_old_id_is_still_on_the_roster() {
    let roster: HashSet<&str> = ALL.iter().map(|spec| spec.type_id).collect();
    let mut olds = HashSet::new();
    let mut news = HashSet::new();
    for &(old, new) in RENAMED {
        assert!(!roster.contains(old), "{old} is still on the roster");
        assert!(registry::find(old).is_none(), "{old} still finds a device");
        assert!(olds.insert(old), "{old} is in the table twice");
        assert!(news.insert(new), "two old ids became {new}");
    }
    for old in &olds {
        assert!(
            !news.contains(old),
            "{old} is an old id and a new one, so a file would mean two devices by it"
        );
    }
    // ⚠ Today's ids pass through untouched — a reader can ask the table about any id.
    for spec in ALL {
        assert_eq!(canonical_type_id(spec.type_id), spec.type_id);
    }
    assert_eq!(canonical_type_id("factory.cello"), "factory.cello");
}

#[test]
fn every_stock_device_is_called_wavelyne_something() {
    // ⛔ The rule the rename made: `Wavelyne <plain name>`, every device on the roster.
    for spec in ALL {
        assert!(
            spec.name.starts_with("Wavelyne ") && spec.name.len() > "Wavelyne ".len(),
            "{} is called {:?}",
            spec.type_id,
            spec.name
        );
    }
}

/// Every control of `type_id` moved off its default, in panel order.
fn moved(type_id: &str) -> Vec<f64> {
    let spec = registry::find(type_id).unwrap_or_else(|| panic!("{type_id} is on the roster"));
    spec.params
        .iter()
        .map(|param| {
            if param.choices.is_empty() {
                let span = param.max - param.min;
                let first = param.clamp(span.mul_add(0.37, param.min));
                if (first - param.default).abs() > f64::EPSILON {
                    first
                } else {
                    param.clamp(span.mul_add(0.61, param.min))
                }
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = param.default.round().max(0.0) as usize;
                #[allow(clippy::cast_precision_loss)]
                let next = ((at + 1) % param.choices.len()) as f64;
                next
            }
        })
        .collect()
}

#[test]
fn a_recipe_line_written_before_the_rename_still_reads() {
    let mut read = 0;
    for &(old, new) in RENAMED {
        let Some(spec) = registry::find(new) else {
            continue;
        };
        if spec.status != Status::Built {
            continue;
        }
        let values = moved(new);
        let mut device = registry::build(new, 48_000.0, 512).expect("a built device builds");
        for (index, value) in values.iter().enumerate() {
            device.set_param(index, *value);
        }
        let line = to_recipe(device.as_ref());
        let prefix = format!(":{new}:");
        assert!(line.contains(&prefix), "{line}");
        // ⚠ The line as a build before the rename wrote it: the same settings, the old id.
        let old_line = line.replacen(&prefix, &format!(":{old}:"), 1);
        let recipe = from_recipe(&old_line)
            .unwrap_or_else(|error| panic!("{old}'s line ({old_line}) was refused: {error}"));
        assert_eq!(recipe.type_id, new, "{old_line}");
        let wanted = from_recipe(&line).expect("today's line reads");
        assert_eq!(recipe.values, wanted.values, "{old} read other settings");
        read += 1;
    }
    assert!(read > 60, "only {read} renamed devices were built");
}
