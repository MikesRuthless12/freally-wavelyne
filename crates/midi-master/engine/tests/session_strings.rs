//! The session block's string vocabularies, against the data that ships.
//!
//! `session.keys` and `session.scales` are authored as strings and read by
//! `SessionContext::from_model` and `SessionDefaults::of`, both of which drop a
//! name they cannot parse and fall back. A typo therefore costs the model its
//! key or its scale in complete silence — the same failure mode the lane names
//! had before `humanize.rs` grew a test for them.
//!
//! This is that test for the session block. It is the fifth string vocabulary
//! in the dataset and the last one that had no gate.

mod common;
use common::shipped_models;

use engine::context::SessionDefaults;
use engine::pattern::Scale;
use engine::theory::key_pitch_class;

#[test]
fn every_authored_key_name_parses_to_a_pitch_class() {
    let mut unreadable: Vec<String> = Vec::new();

    for (id, model) in shipped_models() {
        let Some(keys) = model.session.as_ref().and_then(|s| s.keys.as_ref()) else {
            continue;
        };
        for name in keys.options() {
            if key_pitch_class(&name).is_none() {
                unreadable.push(format!("{id}: session.keys \"{name}\""));
            }
        }
    }

    assert!(
        unreadable.is_empty(),
        "these key names are dropped and the model silently loses them: {unreadable:#?}"
    );
}

#[test]
fn every_authored_scale_name_parses_to_a_scale() {
    let mut unreadable: Vec<String> = Vec::new();

    for (id, model) in shipped_models() {
        let Some(scales) = model.session.as_ref().and_then(|s| s.scales.as_ref()) else {
            continue;
        };
        for name in scales.options() {
            let parsed: Option<Scale> =
                serde_json::from_value(serde_json::Value::String(name.clone())).ok();
            if parsed.is_none() {
                unreadable.push(format!("{id}: session.scales \"{name}\""));
            }
        }
    }

    assert!(
        unreadable.is_empty(),
        "these scale names are dropped and the model silently loses them: {unreadable:#?}"
    );
}

#[test]
fn the_defaults_a_model_reports_are_the_ones_it_generates_with() {
    // The chips read `SessionDefaults`; generation reads `from_model`. Two
    // readers of one block is how a readout starts lying, so the deterministic
    // fields are asserted equal across every shipped model.
    use engine::context::{SessionContext, SessionOverrides};

    for (id, model) in shipped_models() {
        let defaults = SessionDefaults::of(&model);
        // Any seed: the three fields compared here are not sampled.
        let ctx = SessionContext::from_model(&model, &SessionOverrides::default(), 99);

        assert_eq!(defaults.bpm, ctx.bpm, "{id} bpm");
        assert_eq!(defaults.swing, ctx.swing, "{id} swing");
        assert_eq!(defaults.half_time, ctx.half_time, "{id} halfTime");
    }
}

/// ⛔ **The range the pane and the BPM chip name holds every take on "Any"**
/// (found by the app leg, 2026-11-14). The seed picks a mood and a mood may
/// retune the tempo: Trap 2000s · 138 BPM · church organ's pane said 125–145 while his takes on trap's
/// `bounce` came out at 148.
#[test]
fn with_no_mood_pinned_every_moods_tempo_is_inside_the_range_the_chips_name() {
    use engine::context::{SessionContext, SessionOverrides};
    use engine::dataset::modes;

    let mut outside: Vec<String> = Vec::new();
    for (id, model) in shipped_models() {
        let any = SessionDefaults::for_mood(&model, None);
        for mode in modes::modes_of(&model) {
            let applied = modes::apply(&model, &mode.name).expect("a shipped mood applies");
            let bpm = SessionContext::from_model(&applied, &SessionOverrides::default(), 99).bpm;
            if !(any.bpm_min..=any.bpm_max).contains(&bpm) {
                outside.push(format!(
                    "{id} `{}` at {bpm}, against {}–{}",
                    mode.name, any.bpm_min, any.bpm_max
                ));
            }
        }
    }
    assert!(
        outside.is_empty(),
        "{} takes outside: {outside:#?}",
        outside.len()
    );
}

#[test]
fn a_key_a_model_offers_is_a_key_the_engine_can_generate_in() {
    // The other half of the same claim: what the chip lists must round-trip
    // through the pitch class an override carries.
    for (id, model) in shipped_models() {
        let defaults = SessionDefaults::of(&model);
        for name in &defaults.keys {
            let pitch = key_pitch_class(name)
                .unwrap_or_else(|| panic!("{id} offers \"{name}\", which has no pitch class"));
            assert!(pitch < 12, "{id}: \"{name}\" is not a pitch class");
        }
    }
}
