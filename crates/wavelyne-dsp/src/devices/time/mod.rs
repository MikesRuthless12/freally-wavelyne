//! The time-based devices: `Wavelyne Delay` and `Wavelyne Phaser`.
//!
//! ⛔ **`Wavelyne Delay` syncs to the transport's tempo**, and it does it from
//! [`crate::device::Context::tempo_bpm`] rather than from a number a producer
//! typed twice. A delay whose sync setting reads a stale tempo is the classic
//! way a device and the session disagree about the same thing.

mod delay;
mod phaser;

pub(crate) use delay::Delay;
pub(crate) use delay::{
    CHOP_SHAPES, FILTER_ROUTINGS, FILTER_SLOPES, FILTER_STYLES, FILTER_TYPES, TAP_FEEDBACK,
};
pub(crate) use phaser::Phaser;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::silence_in_silence_out;

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let check = |type_id: &str, ids: &[&str]| {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), ids.len(), "{type_id}");
            for (index, id) in ids.iter().enumerate() {
                assert_eq!(spec.params[index].id, *id, "{type_id} at {index}");
            }
        };
        // ⚠ `Wavelyne Delay`'s list is checked whole by its own tests (TASK-642 made it 328
        // long); its first ten are what they always were.
        let spec = registry::find("delay").expect("in the roster");
        assert_eq!(spec.params.len(), delay::COUNT);
        for (index, id) in [
            "time",
            "sync",
            "feedback",
            "diffusion",
            "duck",
            "duck_release",
            "low_cut",
            "high_cut",
            "freeze",
            "mix",
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(spec.params[index].id, id, "delay at {index}");
        }
        assert_eq!(delay::MIX, 9);
        check(
            "phaser",
            &[
                "stages",
                "rate",
                "depth",
                "centre",
                "spread",
                "feedback",
                "envelope",
                "mix",
                "output",
                // ⛔ TASK-644's, appended.
                "style",
                "peaks",
                "resonance_offset",
                "notch_colour",
                "intensity",
                "circuit_polarity",
                "resonance_polarity",
                "character",
                "input_drive",
                "output_drive",
                "mod_source",
                "mod_depth",
                "lfo_shape",
                "grid",
                "bars",
                "swing",
                "threshold",
                "sensitivity",
                "attack",
                "decay",
                "sustain",
                "release",
                "smoothing",
                "trigger_source",
                "midi_source",
                "cc_number",
                "response_curve",
                "steps",
                "step_glide",
                "follower_mode",
                "resonance_mod",
                "offset_mod",
                "frequency_offset",
                "mod_phase",
                "seed",
                "lfo_range",
            ],
        );
        assert_eq!(phaser::OUTPUT, 8);
        assert_eq!(phaser::SEED, 43);
        assert_eq!(phaser::COUNT, 45);
        assert_eq!(
            registry::find("phaser").expect("in the roster").params[phaser::STYLE]
                .choices
                .len(),
            phaser::STYLES + 1
        );
    }

    #[test]
    fn neither_time_device_makes_a_sound_out_of_silence() {
        for type_id in ["delay", "phaser"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }
}
