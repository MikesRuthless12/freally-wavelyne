//! What human drummers actually do, measured (TASK-078).
//!
//! `engine/data/humanize/groove.json` is the output of `tools/groovestats` over the
//! **Groove MIDI Dataset** — Gillick, Roberts, Engel, Eck & Bamman, *Learning to
//! Groove with Inverse Sequence Transformations*, Magenta, CC BY 4.0. That tool's
//! module note carries the three measurement decisions the numbers depend on and
//! the one negative result; this module only reads what it wrote.
//!
//! ⛔ **`include_str!` rather than a file read**, for the reason `novelty.rs` gives
//! at its own bundle: the engine has no filesystem on `wasm32`, and a table a
//! browser tab could not load would be a feature that silently differs between the
//! plugin and the web app.
//!
//! ⚠ **Nothing here is a default.** A model reaches these numbers by authoring
//! `session.humanize.groove`, and no shipped model does — see
//! `crate::context::SessionContext`'s builder for why that matters.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::pattern::Lane;

/// The measured tables, as written by `tools/groovestats`.
const BUNDLED: &str = include_str!("../data/humanize/groove.json");

/// What one lane measured, within one style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feel {
    /// Where this lane sits relative to the rest of the kit, in milliseconds.
    ///
    /// ⛔ **Negative leads.** It is centred on each performance's own median, so
    /// this is not "early against the click" — it is early against the other drums
    /// in the same take, which is the only version of the question that survives
    /// one drummer starting a session a few milliseconds ahead.
    pub lean_ms: f32,
    /// Half this lane's notes fall within this many milliseconds of its lean.
    ///
    /// ⚠ A median absolute deviation, not a standard deviation — a drum take's
    /// triplets and flams sit tens of milliseconds off a 16th grid by construction,
    /// and σ reports those ornaments as feel.
    pub spread_ms: f32,
    /// The 10th, 50th and 90th percentile velocity this lane actually plays.
    pub ghost: u8,
    pub main: u8,
    pub accent: u8,
}

/// One style's measurements.
#[derive(Debug, Clone, Default)]
pub struct Groove {
    /// The MPC swing ratio, when enough performances carried 8th-note pairs.
    ///
    /// ⚠ Published for authors to copy into `session.swing.amount` rather than
    /// applied from here. Only jazz (0.638) and afro-cuban (0.516) differ from
    /// straight by anything a listener would name.
    pub swing: Option<f32>,
    pub lanes: BTreeMap<Lane, Feel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFeel {
    lean_ms: f32,
    spread_ms: f32,
    ghost: u8,
    main: u8,
    accent: u8,
}

#[derive(Deserialize)]
struct RawGroove {
    #[serde(default)]
    swing: Option<f32>,
    #[serde(default)]
    lanes: BTreeMap<String, RawFeel>,
}

fn table() -> &'static BTreeMap<String, Groove> {
    static TABLE: OnceLock<BTreeMap<String, Groove>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let raw: BTreeMap<String, RawGroove> = serde_json::from_str(BUNDLED).unwrap_or_default();
        raw.into_iter()
            .map(|(style, groove)| {
                let lanes = groove
                    .lanes
                    .into_iter()
                    .filter_map(|(name, feel)| {
                        // A lane name this engine does not know is dropped, the
                        // same way an authored one is in `context.rs`. The tool
                        // writes these from `Lane`'s own serialisation, so a miss
                        // means the enum lost a variant rather than a typo.
                        serde_json::from_value::<Lane>(serde_json::Value::String(name))
                            .ok()
                            .map(|lane| {
                                (
                                    lane,
                                    Feel {
                                        lean_ms: feel.lean_ms,
                                        spread_ms: feel.spread_ms,
                                        ghost: feel.ghost,
                                        main: feel.main,
                                        accent: feel.accent,
                                    },
                                )
                            })
                    })
                    .collect();
                (
                    style,
                    Groove {
                        swing: groove.swing,
                        lanes,
                    },
                )
            })
            .collect()
    })
}

/// The measurements for one style, or `None` if nothing was measured under that
/// name.
///
/// ⚠ **`None` is not an error and must not become one.** A model naming a groove
/// this table does not hold gets the engine's own defaults, which is the same
/// outcome as authoring no groove at all — and a refusal would turn a typo in one
/// artist's file into a style that cannot generate.
pub fn named(style: &str) -> Option<&'static Groove> {
    table().get(style)
}

/// Every style name the table holds, for `datasetc` to check an authored one
/// against and for the tool's own report.
pub fn styles() -> impl Iterator<Item = &'static str> {
    table().keys().map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_table_parses_and_is_not_empty() {
        // The failure this catches is a build one: `include_str!` succeeds on any
        // text, so a truncated or half-written table would reach a producer as a
        // groove key that silently does nothing.
        assert!(table().len() >= 10, "only {} styles parsed", table().len());
    }

    #[test]
    fn jazz_swings_and_rock_does_not() {
        // ⛔ The one measurement in this corpus that a listener would bet money on,
        // pinned so a regenerated table that lost its swing column cannot pass.
        let jazz = named("jazz").expect("jazz was measured");
        let rock = named("rock").expect("rock was measured");
        let jazz_swing = jazz.swing.expect("jazz had enough 8th-note pairs");
        let rock_swing = rock.swing.expect("rock had enough 8th-note pairs");
        assert!(
            jazz_swing > 0.60,
            "jazz measured {jazz_swing}, expected a swung feel"
        );
        assert!(
            (rock_swing - 0.5).abs() < 0.02,
            "rock measured {rock_swing}, expected straight"
        );
    }

    #[test]
    fn the_pedal_hat_leads_the_kit_everywhere() {
        // ⛔⛔ **THE FINDING THIS FEATURE EXISTS TO CARRY.** The foot arrives before
        // the hands, in every style with enough of it to measure — and it is the
        // only lane whose lean is large. If a regenerated table lost the centring
        // step, every lane's lean would be dominated by where each take started
        // against the click and this would stop holding.
        let mut checked = 0;
        for style in styles() {
            let groove = named(style).expect("a listed style resolves");
            let Some(pedal) = groove.lanes.get(&Lane::PedalHat) else {
                continue;
            };
            assert!(
                pedal.lean_ms < -3.0,
                "{style}'s pedal hat measured {}, expected it to lead",
                pedal.lean_ms
            );
            checked += 1;
        }
        assert!(
            checked >= 6,
            "only {checked} styles had a measurable pedal hat"
        );
    }

    #[test]
    fn no_lane_leans_further_than_a_thirty_second() {
        // A lean is a feel, not a displacement: past about 60 ms at any usable
        // tempo the note is on a different subdivision, and a table saying
        // otherwise is a measurement bug rather than a groove.
        for style in styles() {
            for (lane, feel) in &named(style).expect("a listed style resolves").lanes {
                assert!(
                    feel.lean_ms.abs() <= 60.0,
                    "{style}/{lane:?} leans {} ms",
                    feel.lean_ms
                );
                assert!(
                    (0.0..=60.0).contains(&feel.spread_ms),
                    "{style}/{lane:?} spreads {} ms",
                    feel.spread_ms
                );
            }
        }
    }

    #[test]
    fn every_velocity_tier_is_ordered_and_playable() {
        for style in styles() {
            for (lane, feel) in &named(style).expect("a listed style resolves").lanes {
                assert!(
                    feel.ghost <= feel.main && feel.main <= feel.accent,
                    "{style}/{lane:?} tiers are out of order: {}/{}/{}",
                    feel.ghost,
                    feel.main,
                    feel.accent
                );
                assert!(feel.accent <= 127, "{style}/{lane:?} accents past MIDI");
                assert!(feel.ghost >= 1, "{style}/{lane:?} ghosts are silent");
            }
        }
    }

    #[test]
    fn an_unmeasured_name_is_none_rather_than_an_error() {
        // ⚠ The contract `context.rs` depends on: a typo costs a model its groove,
        // never its ability to generate.
        assert!(named("no-such-groove").is_none());
        assert!(named("").is_none());
    }
}
