//! Why this model says what it says (FMM-M11).
//!
//! ⛔⛔ **THE FEATURE NO TRAINED COMPETITOR CAN BUILD, AND IT IS ONLY WORTH
//! ANYTHING IF IT IS EXACT.** The entry: *"it turns 'engineered, not trained'
//! from a marketing line into something the user can look at"*. A panel that
//! showed a plausible-looking chain, or attributed a value to the wrong
//! ancestor, would be worse than no panel — it would be the marketing line with
//! a screenshot. So provenance is computed **by replaying the merge**, not by
//! guessing from the resolved document.
//!
//! ## How a value's owner is decided
//!
//! [`super::inherit::merge_ancestors`] is a deep merge over the ancestors
//! lowest-precedence first, with the child last. A leaf therefore belongs to
//! **the last model in that order that authors it** — which is exactly what
//! [`owners`] records by walking the same list.
//!
//! ⚠ **An array is a leaf**, because `deep_merge` replaces one wholesale: a
//! model that narrows `progressionFamilies` owns the whole list, not the
//! entries it happens to share with its parent.
//!
//! ⛔ **Paths that no longer exist in the resolved model are dropped.**
//! `drop_orphaned_companions` removes keys after a merge step, so a model can
//! author something that does not survive; reporting it would be the inspector
//! claiming a value is in force when it is not.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::inherit;
use super::DatasetError;

/// One resolved parameter, and who supplied it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct Resolved {
    /// Dotted path into the model, e.g. `drums.hihat.rolls.vocab`.
    pub path: String,
    /// The value in force, as JSON text.
    ///
    /// ⚠ **Text rather than a typed value**, because a style model holds
    /// numbers, strings, booleans, ranges and arrays of any of them, and the
    /// panel draws all of them the same way — as what the model says.
    pub value: String,
    /// The model that supplied it.
    pub from: String,
    /// Whether `from` is the model being inspected rather than an ancestor.
    ///
    /// ⚠ **Precomputed rather than left as a string comparison on the page.**
    /// It is what the panel colours on, and it is the one question a producer
    /// asks of every row: *is this Rage 2020s · 152 BPM · bright bell, or is this rage?*
    pub own: bool,
}

/// A model, explained.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct Provenance {
    /// The inheritance chain, **highest precedence first** — the model itself,
    /// then its parents, ending at `_defaults`.
    ///
    /// ⚠ **Reversed from the merge order on purpose.** The merge runs
    /// lowest-first because that is how a merge works; a producer reads
    /// *"rage-2020s-152-bright-bell ← rage ← _defaults"*, which is the other way round, and
    /// flipping it on the page would be a second place to get it wrong.
    pub chain: Vec<String>,
    /// Every parameter in force, sorted by path.
    pub values: Vec<Resolved>,
}

/// Explain `id` as it would be resolved — optionally over `base` (TASK-158C).
pub fn explain(
    id: &str,
    base: Option<&str>,
    registry: &BTreeMap<String, Value>,
) -> Result<Provenance, DatasetError> {
    let order = inherit::ancestor_order(id, base, registry)?;
    let resolved = inherit::resolve_over(id, base, registry)?;

    let owners = owners(id, &order, registry);
    let mut values: Vec<Resolved> = Vec::new();
    let mut alive: BTreeMap<String, Value> = BTreeMap::new();
    flatten(&resolved, String::new(), &mut alive);

    for (path, value) in alive {
        if !is_parameter(&path) {
            continue;
        }
        let from = owners.get(&path).cloned().unwrap_or_else(|| id.to_owned());
        values.push(Resolved {
            own: from == id,
            path,
            value: value.to_string(),
            from,
        });
    }

    // Highest precedence first: the model, then its parents outward.
    let mut chain = vec![id.to_owned()];
    chain.extend(order.into_iter().rev());

    Ok(Provenance { chain, values })
}

/// Whether a leaf path is a **style parameter** rather than bookkeeping.
///
/// ⛔⛔ **THE INSPECTOR IS A LIST OF THINGS THAT SHAPE A SOUND, AND EVERY ROW
/// THAT IS NOT ONE COSTS THE PANEL ITS MEANING.** Mike, 2026-08-29, looking at
/// Trap 2000s · 140 BPM · soft keys: *"why is the schema and all showing up in the style for the
/// artists"*. The first two rows of every artist were `$schema` — the path to a
/// JSON schema file — and `aliases`, the search names, followed by the research
/// block. Twelve rows of prose and provenance before the first parameter a
/// producer could act on.
///
/// Three kinds are refused here, and the reasons differ:
///
/// - **Identity** — `id`, `name`, `type` are what a model *is*, and
///   `child_over` forces them to the child regardless, so their provenance
///   would be a tautology.
/// - **The file's own bookkeeping** — `$schema` is addressed at a validator,
///   not at a producer, and `extends` is the chain the panel already draws
///   across its top.
/// - **The research block** — `aliases`, `tier`, `confidence`, `sources` and
///   `notes` are how the model was *authored*: who it is also called, how sure
///   the research was, and a paragraph of prose that renders as a wall of text
///   in a value column.
///
/// ⚠ **`era`, `genres` and `relatedGenres` stay**, and that is deliberate
/// rather than an oversight: `style_sound::genre_of` reads the last two to
/// choose which taxonomy genre an artist's instruments come from, so they do
/// shape what is heard. A row that changes a sound belongs in a panel about
/// sound.
fn is_parameter(path: &str) -> bool {
    !matches!(
        path,
        "id" | "name"
            | "type"
            | "$schema"
            | "extends"
            | "aliases"
            | "tier"
            | "confidence"
            | "sources"
            | "notes"
    )
}

/// Which model last authored each leaf path.
///
/// ⛔ **Walked in merge order, child last**, because that is the order the
/// values themselves are merged in — anything else would be a second opinion
/// about precedence, and the two would part company the first time the merge
/// changed.
fn owners(
    id: &str,
    order: &[String],
    registry: &BTreeMap<String, Value>,
) -> BTreeMap<String, String> {
    let mut from: BTreeMap<String, String> = BTreeMap::new();
    for ancestor in order.iter().chain(std::iter::once(&id.to_owned())) {
        let Some(model) = registry.get(ancestor) else {
            continue;
        };
        let mut leaves = BTreeMap::new();
        flatten(model, String::new(), &mut leaves);
        for path in leaves.into_keys() {
            from.insert(path, ancestor.clone());
        }
    }
    from
}

/// Every leaf in `value`, by dotted path.
///
/// ⚠ **An array is a leaf and is not descended into**, matching `deep_merge`'s
/// whole-array replacement. Indexing into one would report `anchors.0` as a
/// parameter a producer could override, which is not a thing the merge can
/// express.
fn flatten(value: &Value, at: String, into: &mut BTreeMap<String, Value>) {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (key, child) in fields {
                let path = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                flatten(child, path, into);
            }
        }
        // ⚠ An *empty* object is a leaf, not nothing: a model that clears a
        // block by authoring `{}` has said something, and skipping it would
        // attribute the block to whoever set it last.
        _ => {
            if !at.is_empty() {
                into.insert(at, value.clone());
            }
        }
    }
}

/// Apply the session's overrides to a model (FMM-M11).
///
/// ⛔⛔ **AFTER THE MODE, AND BEFORE THE LINT.** Both halves are load-bearing.
///
/// **After the mode**, because a mode is itself *"a partial override of its own
/// model"* — `bridge::generate` says so — and one that restates `swing` would
/// silently beat the value a producer had just pinned. The whole loop the entry
/// describes is *"override, listen"*; an override that can be quietly outranked
/// is a control that lies about a third of the time and works the rest, which is
/// worse than one that does not exist.
///
/// **Before the lint**, which is the rule `Registry::resolve_over` states for a
/// swapped genre: *"if the combination produces something the linter refuses, it
/// is refused here rather than generated from"*. An override that puts
/// `swing: 4.0` into a model has to fail the way a bad model fails, not reach a
/// generator that then divides by it.
///
/// ⚠ **A path that names nothing is ignored, not created.** The overrides come
/// from a webview and outlive the model they were set against — a producer who
/// switches artist keeps their session — so an override for a block the new
/// model does not have must not invent one. The inspector shows what is in
/// force, and an invented key is in force nowhere.
pub fn with_overrides(mut model: Value, overrides: &BTreeMap<String, Value>) -> Value {
    for (path, value) in overrides {
        set_existing(&mut model, path, value);
    }
    model
}

fn set_existing(model: &mut Value, path: &str, value: &Value) {
    let mut parts = path.split('.').peekable();
    let mut at = model;
    while let Some(key) = parts.next() {
        let Value::Object(fields) = at else {
            return;
        };
        if parts.peek().is_none() {
            // ⛔ Only over something that is already there — see the doc above.
            if let Some(slot) = fields.get_mut(key) {
                *slot = value.clone();
            }
            return;
        }
        let Some(next) = fields.get_mut(key) else {
            return;
        };
        at = next;
    }
}

/// The overrides that name something in `model`, as `(path, value)`.
///
/// ⚠ **For the page to mark a stale override rather than silently drop it.** A
/// producer who pinned `drums.hihat.rolls.vocab` on one artist and switched to
/// another that has no hats should be told their override is not in force, not
/// left looking at a panel that quietly ignores it.
pub fn live_overrides(model: &Value, overrides: &BTreeMap<String, Value>) -> Vec<String> {
    let mut leaves = BTreeMap::new();
    flatten(model, String::new(), &mut leaves);
    overrides
        .keys()
        .filter(|path| leaves.contains_key(*path))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn registry() -> BTreeMap<String, Value> {
        let mut all = BTreeMap::new();
        all.insert(
            "_defaults".to_owned(),
            json!({
                "id": "_defaults",
                "type": "defaults",
                "name": "Defaults",
                "swing": { "amount": 0.5, "grid": "sixteenth" },
                "drums": { "kick": { "densityPerBar": [2, 3] } }
            }),
        );
        all.insert(
            "rage".to_owned(),
            json!({
                "id": "rage",
                "type": "genre",
                "name": "Rage",
                "extends": ["_defaults"],
                "swing": { "amount": 0.54 },
                "drums": { "hihat": { "rolls": { "vocab": [3, 6] } } }
            }),
        );
        all.insert(
            "rage-2020s-152-bright-bell".to_owned(),
            json!({
                "id": "rage-2020s-152-bright-bell",
                "type": "artist",
                "name": "Rage 2020s · 152 BPM · bright bell",
                "extends": ["rage"],
                "drums": { "kick": { "densityPerBar": [4, 5] } }
            }),
        );
        all
    }

    /// ⛔ The entry's own example, in the order a producer reads it:
    /// *"`rage-2020s-152-bright-bell` ← `rage` ← `_defaults`"*.
    #[test]
    fn the_chain_reads_from_the_model_outwards() {
        let explained = explain("rage-2020s-152-bright-bell", None, &registry()).expect("a chain");
        assert_eq!(
            explained.chain,
            vec!["rage-2020s-152-bright-bell", "rage", "_defaults"]
        );
    }

    /// ⛔⛔ **THE CLAIM THE WHOLE PANEL RESTS ON.** Each value must be
    /// attributed to the model that actually supplied it — one level up, two
    /// levels up, or the model itself.
    #[test]
    fn every_value_names_the_model_that_supplied_it() {
        let explained = explain("rage-2020s-152-bright-bell", None, &registry()).expect("a chain");
        let owner = |path: &str| {
            explained
                .values
                .iter()
                .find(|value| value.path == path)
                .unwrap_or_else(|| panic!("no row for {path}"))
                .from
                .clone()
        };

        // The child's own narrowing.
        assert_eq!(
            owner("drums.kick.densityPerBar"),
            "rage-2020s-152-bright-bell"
        );
        // The genre's, which the child never mentions.
        assert_eq!(owner("drums.hihat.rolls.vocab"), "rage");
        assert_eq!(owner("swing.amount"), "rage");
        // And the one only `_defaults` ever set, which `rage` did not restate.
        assert_eq!(owner("swing.grid"), "_defaults");
    }

    #[test]
    fn a_value_from_the_model_itself_is_marked_as_its_own() {
        let explained = explain("rage-2020s-152-bright-bell", None, &registry()).expect("a chain");
        let row = |path: &str| {
            explained
                .values
                .iter()
                .find(|value| value.path == path)
                .expect("a row")
        };
        assert!(row("drums.kick.densityPerBar").own);
        assert!(!row("swing.amount").own);
    }

    /// ⚠ Identity is what a model *is*, not a parameter the chain supplied.
    #[test]
    fn identity_is_not_listed_as_a_parameter() {
        let explained = explain("rage-2020s-152-bright-bell", None, &registry()).expect("a chain");
        for key in ["id", "name", "type"] {
            assert!(
                !explained.values.iter().any(|value| value.path == key),
                "{key} was listed"
            );
        }
    }

    /// ⛔⛔ **THE SHAPE A SHIPPED MODEL ACTUALLY HAS**, which the fixture above
    /// does not: every artist in `data/` carries `$schema`, `aliases`, `tier`,
    /// `confidence`, `sources` and `notes`, and every one of them was a row at
    /// the top of the inspector until 2026-08-29. `notes` is a paragraph of
    /// prose; `sources` is a research citation. Neither shapes a sound.
    #[test]
    fn the_research_block_is_not_listed_as_a_parameter() {
        let mut all = registry();
        all.insert(
            "trap-2000s-140-soft-keys".to_owned(),
            json!({
                "$schema": "../schema/artist-style.schema.json",
                "id": "trap-2000s-140-soft-keys",
                "type": "artist",
                "name": "Trap 2000s · 140 BPM · soft keys",
                "aliases": ["soft keys trap", "trap soft keys"],
                "tier": "flagship",
                "extends": ["rage"],
                "era": "2009-present",
                "genres": ["rap", "trap"],
                "confidence": "high",
                "sources": ["style-research ch.3 Trap 2000s · 140 BPM · soft keys (flagship)"],
                "notes": "Knock-forward drums, a hard snare on 3.",
                "melody": { "timbreHint": "soft_keys" }
            }),
        );
        let explained = explain("trap-2000s-140-soft-keys", None, &all).expect("a chain");
        let has = |path: &str| explained.values.iter().any(|value| value.path == path);

        for key in [
            "$schema",
            "aliases",
            "tier",
            "extends",
            "confidence",
            "sources",
            "notes",
        ] {
            assert!(!has(key), "{key} was listed as a style parameter");
        }
        // ⚠ And the panel still says what it exists to say.
        assert!(has("melody.timbreHint"), "a real parameter went missing");
        // ⚠ The two that decide which instruments an artist loads stay.
        assert!(has("genres") && has("era"));
    }

    /// ⚠ An array is one value, because `deep_merge` replaces one wholesale.
    /// Indexing into it would offer a row nobody can override.
    #[test]
    fn an_array_is_one_row_rather_than_one_row_per_entry() {
        let explained = explain("rage-2020s-152-bright-bell", None, &registry()).expect("a chain");
        assert!(explained
            .values
            .iter()
            .any(|value| value.path == "drums.kick.densityPerBar"));
        assert!(!explained
            .values
            .iter()
            .any(|value| value.path.starts_with("drums.kick.densityPerBar.")));
    }

    #[test]
    fn an_override_replaces_the_value_in_force() {
        let model = json!({ "swing": { "amount": 0.54 } });
        let mut overrides = BTreeMap::new();
        overrides.insert("swing.amount".to_owned(), json!(0.62));

        let out = with_overrides(model, &overrides);
        assert_eq!(out["swing"]["amount"], json!(0.62));
    }

    /// ⛔⛔ **AN OVERRIDE MAY NOT INVENT A PARAMETER.** The overrides come from
    /// a webview and outlive the model they were set against; a producer who
    /// switches artist keeps their session. Creating the key would put a value
    /// into a model that never authored it, which is the one thing the whole
    /// "engineered, not trained" claim cannot survive.
    #[test]
    fn an_override_for_something_the_model_does_not_have_is_ignored() {
        let model = json!({ "swing": { "amount": 0.54 } });
        let mut overrides = BTreeMap::new();
        overrides.insert("drums.hihat.rolls.vocab".to_owned(), json!([3, 6]));
        overrides.insert("swing.grid".to_owned(), json!("eighth"));
        overrides.insert("nothing".to_owned(), json!(1));

        let out = with_overrides(model.clone(), &overrides);
        assert_eq!(out, model);
    }

    /// ⚠ ...and the page is told which ones are live, so a stale override is
    /// marked rather than silently dropped.
    #[test]
    fn the_live_overrides_are_the_ones_the_model_actually_has() {
        let model = json!({ "swing": { "amount": 0.54 } });
        let mut overrides = BTreeMap::new();
        overrides.insert("swing.amount".to_owned(), json!(0.62));
        overrides.insert("drums.kick.densityPerBar".to_owned(), json!([4]));

        assert_eq!(live_overrides(&model, &overrides), vec!["swing.amount"]);
    }

    /// ⚠ A path that walks *through* a scalar cannot be set, and must not
    /// panic — `swing.amount.grid` is a real thing a stale session can hold.
    #[test]
    fn an_override_through_a_scalar_is_ignored() {
        let model = json!({ "swing": { "amount": 0.54 } });
        let mut overrides = BTreeMap::new();
        overrides.insert("swing.amount.grid".to_owned(), json!("eighth"));
        assert_eq!(with_overrides(model.clone(), &overrides), model);
    }

    /// ⚠ Resolving over a different genre changes the chain, which is what
    /// TASK-158C's "Trap 2000s · 140 BPM · soft keys, but in R&B" means — and the inspector has to show
    /// the chain that actually ran.
    #[test]
    fn a_swapped_base_is_the_chain_that_is_reported() {
        let mut all = registry();
        all.insert(
            "rnb".to_owned(),
            json!({
                "id": "rnb",
                "type": "genre",
                "name": "R&B",
                "extends": ["_defaults"],
                "swing": { "amount": 0.58 }
            }),
        );
        let explained = explain("rage-2020s-152-bright-bell", Some("rnb"), &all).expect("a chain");
        assert_eq!(
            explained.chain,
            vec!["rage-2020s-152-bright-bell", "rnb", "_defaults"]
        );
        assert!(!explained.chain.contains(&"rage".to_owned()));
    }
}
