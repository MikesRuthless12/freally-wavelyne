//! ⛔⛔ **INSTRUMENT TAGS ON TWO AXES, AND A FILTER THAT INTERSECTS THEM.**
//!
//! ▶ **Owner's requirement, 2026-08-26:** *"I need a feature to have tags for
//! my instruments in my file explorer, just like Ableton, where it has Brass,
//! Woodwind, etc., to filter them all, but I also need stuff like 'Melody',
//! 'Chords', etc. to filter them further, so that way someone can fine-tune
//! their generators, not just use an instrument."*
//!
//! ⛔ **TWO AXES, NOT ONE LIST, AND THAT IS THE WHOLE REQUIREMENT.** Ableton
//! filters by *what an instrument is*. What it does not do, and what was asked
//! for, is filter by *what a part needs*. A single flat tag list cannot express
//! **"a plucked instrument that works for chords"**, and that intersection is
//! the entire point — it is how a producer fine-tunes a generator rather than
//! scrolling a thousand names.
//!
//! ## ⛔⛔ WHAT WAS ALREADY HERE, AND WHAT WAS NOT
//!
//! ▶ **TASK-091B says the family axis is the crate's and the role axis is
//! Wavelyne's own, "authored beside the import". That is out of date: BOTH were
//! already authored upstream** — `wavelyne_factory::Instrument::roles()` is a
//! many-to-many role set, derived-with-overrides, written against the owner's
//! own words of 2026-08-27.
//!
//! ⛔⛔ **AND NOTHING IN WAVELYNE CALLED IT.** `roles()` had **zero** callers;
//! `role()` had exactly one, asking only *"is this pitched?"*. **Instance eight
//! of this project's signature defect** — a correct mechanism with nothing
//! reaching it — and the reason this module is an *index over existing data*
//! rather than a table of new data. ▶ [[ronin-mechanism-outlived-its-caller]]
//!
//! ## ⚠ The one thing Wavelyne does add: `Percussion`
//!
//! Upstream's `Role::None` means *"no pitched generator wants this"* and is
//! deliberately honest about risers, textures and drums. ⛔ But TASK-091B
//! requires that **every instrument carries at least one role tag** — *"an
//! untagged instrument is invisible to the feature that exists to find it"* —
//! and `&[]` is exactly that invisibility. So Wavelyne's vocabulary adds
//! `Percussion`, which is the bucket upstream's `None` describes, and every one
//! of the 248 lands somewhere.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔ **What a part NEEDS — Wavelyne's axis.**
///
/// ⚠ **Five, and `Percussion` is the one that is not upstream's.** The other
/// four map one-for-one onto `wavelyne_factory::Role`, so a producer filtering
/// here and a generator asking there cannot mean different things by *Bassline*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// The tune.
    Melody,
    /// The answering line.
    Counter,
    /// The low end.
    Bassline,
    /// The harmony.
    Chords,
    /// ⛔ **Wavelyne's own, and the reason nothing is untagged.** Upstream answers
    /// `Role::None` for percussion, rhythmic loops and FX — honest for a
    /// generator, invisible for a browser filter.
    Percussion,
}

impl Role {
    /// ⛔ **Every role, in the order the filter draws them.**
    ///
    /// ⚠ **Not alphabetical, and deliberately so.** These are the parts of an
    /// arrangement and a producer reads them in that shape — the tune, the line
    /// answering it, the bass under it, the harmony around it, and the drums.
    /// Sorting them would be tidy and would stop meaning anything.
    pub const ALL: &'static [Self] = &[
        Self::Melody,
        Self::Counter,
        Self::Bassline,
        Self::Chords,
        Self::Percussion,
    ];

    /// ⛔⛔ **THE STABLE TOKEN, AND TRAP 11 IS WHY IT IS A METHOD.**
    ///
    /// ⚠ A role name is a **string vocabulary** the moment it crosses the seam,
    /// and this project's own trap 11 says what that costs: *a typo in a role
    /// name costs that filter in total silence* — no error, no empty state, just
    /// a filter that never matches. Every reader goes through here, and
    /// `the_role_vocabulary_is_closed` walks `ALL` to prove the set is what the
    /// bindings say it is.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Melody => "melody",
            Self::Counter => "counter",
            Self::Bassline => "bassline",
            Self::Chords => "chords",
            Self::Percussion => "percussion",
        }
    }

    /// ⚠ The locale key, so the pill reads in eighteen languages.
    #[must_use]
    pub fn label_key(self) -> String {
        format!("roles.{}", self.token())
    }

    /// ⛔ **Upstream's role, in Wavelyne's vocabulary.** `None` has no answer here
    /// — see [`roles_of`], which is where the percussion decision is made,
    /// because it needs the family and this does not have one.
    #[must_use]
    const fn from_factory(role: wavelyne_dsp::secretarium::Role) -> Option<Self> {
        match role {
            wavelyne_dsp::secretarium::Role::Melody => Some(Self::Melody),
            wavelyne_dsp::secretarium::Role::Counter => Some(Self::Counter),
            wavelyne_dsp::secretarium::Role::Bass => Some(Self::Bassline),
            wavelyne_dsp::secretarium::Role::Chords => Some(Self::Chords),
            wavelyne_dsp::secretarium::Role::None => None,
        }
    }
}

/// ⛔ **One instrument's tags, on both axes.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Tags {
    /// `factory.cello`.
    pub type_id: String,
    /// ⛔ **The crate's axis** — what the instrument *is*. Its own token, never
    /// translated: a family is the taxonomy's word.
    pub family: String,
    /// ⛔ **Wavelyne's axis** — what a part *needs*. Never empty; see the module
    /// note on `Percussion`.
    pub roles: Vec<Role>,
}

/// ⛔⛔ **WHICH ROLES AN INSTRUMENT SERVES, WITH NOTHING LEFT UNTAGGED.**
///
/// ⚠ **The family decides the percussion case, which is why this is not a
/// method on [`Role`].** Upstream answers `&[]` for `Percussion`, `Rhythmic`
/// and `Fx` alike; a riser is not a drum, but both are things no pitched
/// generator wants, and both must remain findable in a browser.
#[must_use]
pub fn roles_of(instrument: wavelyne_dsp::secretarium::FactoryInstrument) -> Vec<Role> {
    let mapped: Vec<Role> = instrument
        .roles()
        .iter()
        .filter_map(|role| Role::from_factory(*role))
        .collect();
    if !mapped.is_empty() {
        return mapped;
    }
    // ⛔ **Nothing pitched wants it, so it is percussion in this vocabulary.**
    // ⚠ An empty answer here would satisfy upstream's honesty and break
    // TASK-091B's rule that every instrument is reachable by the filter.
    vec![Role::Percussion]
}

/// ⛔⛔ **THE INDEX — BUILT ONCE, NEVER A SCAN PER KEYSTROKE.**
///
/// ▶ TASK-091B: *"It has to scale to the crate that is coming."* `synth/`'s own
/// Phase 4.8 takes it from 248 instruments to **975** across 37 engines. ⚠ **A
/// browser that is usable at 248 and unusable at 975 is a browser that fails on
/// the day the import lands**, so the filter reads a map rather than walking the
/// taxonomy and calling `roles()` for every row on every keystroke.
///
/// ⚠ **`OnceLock`, not a `lazy_static` or a rebuild per call.** The taxonomy is
/// compiled in and cannot change at run time, so the index is built on first ask
/// and lives for the process.
fn index() -> &'static HashMap<String, Tags> {
    static INDEX: OnceLock<HashMap<String, Tags>> = OnceLock::new();
    INDEX.get_or_init(|| {
        wavelyne_dsp::secretarium::all()
            .into_iter()
            .map(|instrument| {
                (
                    instrument.id.clone(),
                    Tags {
                        type_id: instrument.id,
                        family: instrument.family.name().to_owned(),
                        roles: roles_of(instrument.instrument),
                    },
                )
            })
            .collect()
    })
}

/// Every instrument's tags. ⚠ Order is the roster's, so the browser's list and
/// this agree without a second sort.
#[must_use]
pub fn all() -> Vec<Tags> {
    wavelyne_dsp::secretarium::all()
        .into_iter()
        .filter_map(|instrument| index().get(&instrument.id).cloned())
        .collect()
}

/// One instrument's tags, or `None` for an id this build does not know.
#[must_use]
pub fn of(type_id: &str) -> Option<&'static Tags> {
    index().get(type_id)
}

/// ⛔ **Every family that has at least one instrument in it**, in the
/// taxonomy's own order, for drawing the axis.
///
/// ⚠ **Not `Family::ALL`.** A family with nothing in it is a pill that can only
/// ever produce an empty list, and a producer who presses it learns the filter
/// is broken rather than that the roster is.
#[must_use]
pub fn families() -> Vec<String> {
    let present: Vec<String> = index().values().map(|tags| tags.family.clone()).collect();
    wavelyne_dsp::secretarium::Family::ALL
        .iter()
        .map(|family| family.name().to_owned())
        .filter(|name| present.iter().any(|had| had == name))
        .collect()
}

/// ⛔ **The two axes, as the filter draws them.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Axes {
    /// ⚠ Family names in the taxonomy's own order, and only those with
    /// instruments in them — see [`families`].
    pub families: Vec<String>,
    /// ⚠ Every role, in arrangement order rather than alphabetical.
    pub roles: Vec<RoleRow>,
}

/// ⛔ **One role pill**: the token the filter sends, and the key it reads by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RoleRow {
    /// The role itself, so the page never re-derives it from a string.
    pub role: Role,
    /// ⚠ **The locale key, not the English.** This ships in eighteen languages.
    pub label_key: String,
}

/// The axes to draw.
#[must_use]
pub fn axes() -> Axes {
    Axes {
        families: families(),
        roles: Role::ALL
            .iter()
            .map(|role| RoleRow {
                role: *role,
                label_key: role.label_key(),
            })
            .collect(),
    }
}

/// ⛔⛔ **THE INTERSECTION, AND IT IS THE FEATURE.**
///
/// ▶ *"A single flat tag list cannot express 'a plucked instrument that works
/// for chords', and that intersection is the entire point."*
///
/// **The rule, stated once so both axes cannot drift apart:**
/// - **Within an axis, OR.** *Bass* + *Keys* means either — pressing a second
///   family widens the answer, which is what a producer expects of a set of
///   pills.
/// - **Between the axes, AND.** *Keys* + *Chords* means a keyboard instrument
///   that serves chords. ⛔ Making this an OR would return every keyboard **and**
///   every chordal instrument, which is a longer list than no filter at all on
///   one of the two axes — and it is the shape that makes people conclude the
///   feature does not work.
/// - **An empty axis is not a filter.** No families chosen means every family,
///   not none. ⚠ The alternative is a screen that starts empty and stays empty
///   until two separate discoveries have been made.
#[must_use]
pub fn matching(families: &[String], roles: &[Role]) -> Vec<Tags> {
    all()
        .into_iter()
        .filter(|tags| families.is_empty() || families.contains(&tags.family))
        .filter(|tags| roles.is_empty() || roles.iter().any(|role| tags.roles.contains(role)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_instrument_is_tagged_on_both_axes() {
        // ⛔⛔ **TASK-091B's own rule:** *"Every instrument carries at least one
        // role tag, and a test walks the shipped data to prove it; an untagged
        // instrument is invisible to the feature that exists to find it."*
        let tagged = all();
        assert_eq!(
            tagged.len(),
            wavelyne_dsp::secretarium::all().len(),
            "the index does not cover the roster"
        );

        let untagged: Vec<&str> = tagged
            .iter()
            .filter(|tags| tags.roles.is_empty())
            .map(|tags| tags.type_id.as_str())
            .collect();
        assert!(
            untagged.is_empty(),
            "{} instrument(s) carry no role and cannot be found by the filter: {:?}",
            untagged.len(),
            &untagged[..untagged.len().min(5)]
        );

        assert!(
            tagged.iter().all(|tags| !tags.family.is_empty()),
            "an instrument reached the index with no family"
        );
    }

    #[test]
    fn the_unpitched_instruments_land_in_percussion_rather_than_nowhere() {
        // ⚠ Upstream answers `&[]` for these, and it is right to for a
        // generator. This is where that honesty would have become invisibility.
        let percussive = all()
            .into_iter()
            .filter(|tags| tags.roles.as_slice() == [Role::Percussion])
            .count();
        assert!(
            percussive > 0,
            "nothing landed in Percussion, so either the roster has no drums or the mapping is \
             not running"
        );
    }

    /// ⛔⛔ **THE GATE THAT CATCHES THE AXES COLLAPSING INTO ONE.**
    ///
    /// ▶ The role set is *derived* from the family with overrides, so the
    /// obvious failure is that it becomes a synonym for it — at which point the
    /// second axis adds nothing and the intersection cannot express the thing
    /// the owner asked for.
    ///
    /// ⛔⛔ **THE FIRST DRAFT OF THIS GATE WAS NOT LOAD-BEARING, AND THE ONLY
    /// REASON I KNOW IS THAT IT WAS WATCHED FAILING AND DIDN'T.** It asserted
    /// only that *the role SETS vary within some family*, and it went green
    /// against a deliberately broken version that returned one role per
    /// instrument straight off `role()` — because `role()`'s own override table
    /// (`Clavinet`, `PluckBass`, `VocalLead`, `FluteLead`) already makes them
    /// vary. **A handful of overrides is not a second axis.**
    ///
    /// ⚠ What actually makes the intersection work is that the relation is
    /// **many-to-many** — `roles()` rather than `role()` — so that is what is
    /// asserted now, and the old claim is kept beneath it as the weaker half.
    #[test]
    fn the_two_axes_are_not_the_same_information() {
        // ⛔ **The many-to-many half, and it is the one with teeth.** A Pluck
        // serves Melody *or* Chords; a piano serves Chords, Melody and Counter.
        // If every instrument carried exactly one role, the role axis would be
        // a partition — and a partition of the roster is what the FAMILY axis
        // already is.
        let multi = all()
            .into_iter()
            .filter(|tags| tags.roles.len() > 1)
            .count();
        assert!(
            multi > 0,
            "no instrument serves more than one role, so the role axis partitions the roster \
             exactly as the family axis does and `roles()` is being read as `role()`"
        );

        let mut by_family: HashMap<String, HashSet<Vec<Role>>> = HashMap::new();
        for tags in all() {
            by_family
                .entry(tags.family.clone())
                .or_default()
                .insert(tags.roles.clone());
        }
        let varies = by_family.values().filter(|sets| sets.len() > 1).count();
        assert!(
            varies > 0,
            "every family maps to exactly one role set, so the role axis is the family axis \
             wearing a different name and the intersection cannot narrow anything"
        );
    }

    #[test]
    fn the_intersection_narrows_more_than_either_axis_alone() {
        // ⛔ **The feature, asserted as a feature.** Two axes that intersect
        // must return fewer than either does on its own — otherwise the second
        // one is decoration.
        let keys_only = matching(&["Keys".to_owned()], &[]);
        let chords_only = matching(&[], &[Role::Chords]);
        let both = matching(&["Keys".to_owned()], &[Role::Chords]);

        assert!(!both.is_empty(), "Keys + Chords found nothing at all");
        assert!(
            both.len() < keys_only.len() || both.len() < chords_only.len(),
            "the intersection ({}) is no narrower than Keys ({}) or Chords ({}) alone",
            both.len(),
            keys_only.len(),
            chords_only.len()
        );
        // ⚠ And it really is an intersection, not a union.
        assert!(both.iter().all(|tags| tags.family == "Keys"));
        assert!(both.iter().all(|tags| tags.roles.contains(&Role::Chords)));
    }

    #[test]
    fn within_an_axis_a_second_pill_widens_rather_than_narrows() {
        // ⚠ **OR within, AND between.** Pressing a second family must add
        // instruments; a producer who presses Bass and then Keys and sees the
        // list shrink to nothing has met a filter that does the opposite of
        // what a set of pills says it does.
        let bass = matching(&["Bass".to_owned()], &[]);
        let both = matching(&["Bass".to_owned(), "Keys".to_owned()], &[]);

        assert!(
            both.len() > bass.len(),
            "Bass + Keys ({}) is not wider than Bass alone ({})",
            both.len(),
            bass.len()
        );
    }

    #[test]
    fn an_empty_filter_is_every_instrument_rather_than_none() {
        // ⚠ The alternative is a screen that starts empty and stays empty until
        // the producer has made two separate discoveries.
        assert_eq!(
            matching(&[], &[]).len(),
            wavelyne_dsp::secretarium::all().len()
        );
    }

    /// ⛔⛔ **TRAP 11 — THE STRING VOCABULARY.**
    ///
    /// ⚠ *"A typo in a role name costs that filter in total silence."* There is
    /// no error and no empty state to notice: a token nothing matches simply
    /// never returns anything, for ever.
    #[test]
    fn the_role_vocabulary_is_closed_and_every_token_is_distinct() {
        let tokens: Vec<&str> = Role::ALL.iter().map(|role| role.token()).collect();
        assert_eq!(
            tokens.len(),
            tokens.iter().collect::<HashSet<_>>().len(),
            "two roles share a token, so one of them is unreachable: {tokens:?}"
        );
        assert!(
            tokens.iter().all(|token| {
                !token.is_empty() && token.chars().all(|c| c.is_ascii_lowercase())
            }),
            "a role token is not a plain lower-case identifier: {tokens:?}"
        );
        // ⛔ Every role a shipped instrument carries is one this vocabulary
        // knows. A role that reached the data without reaching `ALL` would be
        // filterable by nothing.
        for tags in all() {
            for role in &tags.roles {
                assert!(
                    Role::ALL.contains(role),
                    "{} carries {role:?}, which is not in Role::ALL",
                    tags.type_id
                );
            }
        }
    }

    #[test]
    fn every_family_drawn_has_something_in_it() {
        // ⚠ A pill that can only ever produce an empty list teaches a producer
        // that the filter is broken.
        for family in families() {
            assert!(
                !matching(std::slice::from_ref(&family), &[]).is_empty(),
                "the family pill `{family}` is drawn and matches nothing"
            );
        }
    }

    #[test]
    fn an_unknown_id_is_answered_rather_than_guessed_at() {
        assert!(of("factory.nonexistent").is_none());
        assert!(of("factory.cello").is_some());
    }
}
