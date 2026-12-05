//! ⛔⛔ **A RETIRED CONTROL CHANGES NOTHING** — the owner, 2026-12-05: *"anything to do with
//! something someone patented i do not want in any of my apps from now on, including the one's
//! that await my decision"*.
//!
//! A live patent (US 10,559,295 B1) claims a reverb's room-size control: an impulse resampled
//! for it, or a reverberation network's delay lines moved from their nominal lengths. Every such
//! control was taken out on 2026-12-05 (`docs/legal-review.md`, *Patents* (d)), its place kept so
//! a saved project's later controls stay theirs (`ParamSpec::retired`).
//!
//! Two things are held here:
//!
//! - **the list**: exactly these controls are retired, so a new one is a decision written down
//!   and an old one cannot come back by accident;
//! - **the silence**: each, moved to either end of its range, leaves every sample of every
//!   device that has it as it was, bit for bit. A retired control the audio still read would be
//!   the patented control with its knob hidden.

// ⚠ The crate's own dependencies are not this test binary's. `-W unused-crate-dependencies` is
// on workspace-wide, so the ones a gate has no use for are named rather than the lint weakened.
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

use wavelyne_dsp::registry;
use wavelyne_dsp::testing::{host_signal, render_stereo, GATE_RATE};

/// ⛔ **Every retired control on the roster**, by device and id, and why.
const RETIRED: &[(&str, &str)] = &[
    // The room-size controls (US 10,559,295 B1, claims 1, 8, 10).
    ("reverb", "size"),
    ("reverb", "early_size"),
    // "Follow Size" read its decay from the size: with no size there is nothing to follow.
    ("reverb", "decay_mode"),
    ("reverb", "decay_scale"),
    ("plate", "size"),
    // The plate's Tension only ever scaled its lines with Size: with no size it would be dead.
    ("plate", "tension"),
    // The spring's Tension only ever moved its tank's lines.
    ("spring", "tension"),
    ("room", "length"),
    ("room", "width"),
    ("room", "height"),
    ("cabinet", "room"),
    ("stutter", "reverb_size"),
    ("shaper", "reverb_size"),
];

/// A second of the host's signal, long enough for every reverb's early field and its tank.
const FRAMES: usize = 48_000;

/// The host block.
const BLOCK: usize = 480;

#[test]
fn exactly_these_controls_are_retired() {
    let mut found: Vec<(&str, &str)> = registry::ALL
        .iter()
        .flat_map(|spec| {
            spec.params
                .iter()
                .filter(|param| param.retired)
                .map(move |param| (spec.type_id, param.id))
        })
        .collect();
    found.sort_unstable();
    let mut wanted = RETIRED.to_vec();
    wanted.sort_unstable();
    assert_eq!(found, wanted);
}

#[test]
fn a_retired_control_at_either_end_changes_no_sample() {
    let (left, right) = host_signal(FRAMES);
    let mut moved_something = Vec::new();
    for (type_id, id) in RETIRED {
        let spec = registry::find(type_id).expect("on the roster");
        let index = spec.index_of(id).expect("a control of its device");
        let param = spec.params[index];
        let mut plain = registry::build(type_id, GATE_RATE, BLOCK).expect("built");
        plain.settle();
        let heard_plain = render_stereo(plain.as_mut(), &left, &right, BLOCK);
        for end in [param.min, param.max] {
            let mut device = registry::build(type_id, GATE_RATE, BLOCK).expect("built");
            device.set_param(index, end);
            device.settle();
            let heard = render_stereo(device.as_mut(), &left, &right, BLOCK);
            if heard != heard_plain {
                moved_something.push(format!("{type_id}.{id} at {end}"));
            }
        }
    }
    assert!(
        moved_something.is_empty(),
        "retired, and still heard: {moved_something:?}"
    );
}
