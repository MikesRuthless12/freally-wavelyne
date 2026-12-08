//! ⛔⛔ **A RETIRED CONTROL CHANGES NOTHING** — the owner, 2026-12-05: *"anything to do with
//! something someone patented i do not want in any of my apps from now on, including the one's
//! that await my decision"*.
//!
//! A live patent (US 10,559,295 B1) claims a reverb's room-size control: an impulse resampled
//! for it, or a reverberation network's delay lines moved from their nominal lengths. Every such
//! control was taken out on 2026-12-05 (`docs/legal-review.md`, *Patents* (d)), its place kept so
//! a saved project's later controls stay theirs (`ParamSpec::retired`). So, the same afternoon,
//! was every control that marked *auditory events* in a device's own input and moved the sound on
//! them (Dolby's 2006 family, US 8,428,270 B2 and its members).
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
use wavelyne_tune as _;
use wavelyne_wavetable as _;

use wavelyne_dsp::registry;
use wavelyne_dsp::testing::{host_signal, render_stereo, GATE_RATE};

/// ⛔ **Every retired control on the roster**, by device and id, and why.
const RETIRED: &[(&str, &str)] = &[
    // Wavelyne Echo Reverb's Warp (US 10,559,295 B1, claim 10; the owner, 2026-12-07,
    // `docs/legal/decisions-2026-12-07-m12.md` § 9): each mode keeps fixed line lengths.
    ("echo_reverb", "warp"),
    // The Randomizer's pitch axis (US 11,640,815 B2; the owner, 2026-12-06).
    ("randomizer", "pitch"),
    ("randomizer", "pitch_bias"),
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
    // Auditory events marked in the input, the gain moved on them (Dolby's 2006 family): the
    // Transient Shaper's spectral mode and its seven controls, and its onset-armed sustain.
    ("transient_shaper", "mode"),
    ("transient_shaper", "sustain_shape"),
    ("transient_shaper", "sustain_time"),
    ("transient_shaper", "precision"),
    ("transient_shaper", "recovery_tilt"),
    ("transient_shaper", "window_size"),
    ("transient_shaper", "update_rate"),
    ("transient_shaper", "detect_low_cut"),
    ("transient_shaper", "detect_high_cut"),
    ("transient_shaper", "detector_tilt"),
    // The Shaper's detector on its own input: a hit marked there restarted its curves. It hears
    // the side-chain only (`shaper::tests::a_side_chain_hit_restarts_its_shaper_and_its_own_input_never_does`).
    ("shaper", "detector_source"),
    // The Reverb's Auto Gate: a hit's end marked by the input's fall from its own peak, the tail
    // cut on it; its hold and the hold's sync go with it.
    ("reverb", "auto_gate"),
    ("reverb", "gate_hold"),
    ("reverb", "gate_sync"),
    // The wavetable's spectral kind's Transients: a gain moved on the sample's transient frames.
    // The phase reset at them stays (`spectral::tests::transients_are_whole_frames_found_by_one_broadband_onset`).
    ("wavetable", "osc1_spectral_transients"),
    ("wavetable", "osc2_spectral_transients"),
    ("wavetable", "osc3_spectral_transients"),
];

/// ⛔ **What a device is set to before a retired control is moved**, where its defaults would do
/// nothing for the control to change: a Transient Shaper at 0 dB of attack and sustain shapes
/// nothing, so a retired shape on it would pass unheard.
fn voiced(type_id: &str) -> &'static [(&'static str, f64)] {
    match type_id {
        "transient_shaper" => &[("attack", 9.0), ("sustain", 9.0)],
        _ => &[],
    }
}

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
        let set = |device: &mut dyn wavelyne_dsp::device::StockDevice| {
            for (id, value) in voiced(type_id) {
                device.set_param(spec.index_of(id).expect("a control of its device"), *value);
            }
        };
        let mut plain = registry::build(type_id, GATE_RATE, BLOCK).expect("built");
        set(plain.as_mut());
        plain.settle();
        let heard_plain = render_stereo(plain.as_mut(), &left, &right, BLOCK);
        for end in [param.min, param.max] {
            let mut device = registry::build(type_id, GATE_RATE, BLOCK).expect("built");
            set(device.as_mut());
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
