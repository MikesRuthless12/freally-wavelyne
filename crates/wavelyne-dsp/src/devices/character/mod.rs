//! `Wavelyne Stutter`, `Wavelyne Lo-Fi`, `Wavelyne Saturator` and `Wavelyne Radio` — the four signature devices whose
//! advantage is a **seed** or a model rather than the arrangement.
//!
//! ## ⛔ Why a seed is an advantage and not a detail
//!
//! ▶ Randomised effects everywhere else are unrepeatable: a stutter that sounded
//! right on the third pass is gone by the fourth, and a producer's only recourse
//! is to bounce it before it changes. Here the randomness is a **function of the
//! project's seed**, so the same session renders the same record — and a
//! *re-roll* is a seed change, which is one undoable operation rather than a
//! gamble.
//!
//! ⛔ So no device in this module reads a clock, and none keeps a generator
//! running between renders. `reset` puts every stream back where it started.

mod lo_fi;
mod radio;
mod saturator;
mod stutter;
#[cfg(test)]
mod test_util;

/// ⛔ `Wavelyne Lo-Fi`'s face side: the module order and the locks (TASK-654's seams).
pub use lo_fi::face as lo_fi_face;
/// ⛔ Where each of `Wavelyne Lo-Fi`'s live readings sits — its face reads by these (TASK-654).
pub use lo_fi::face_reading as lo_fi_reading;
pub(crate) use lo_fi::LoFi;
/// ⛔ The lo-fi's crusher and tape stop — `Wavelyne Pitch Delay`'s bit reducer and
/// `Wavelyne Stutter`'s crush and tape-stop lanes run them (TASK-646, TASK-652), never a second.
pub(crate) use lo_fi::{CrushSettings, Crusher, TapeStop};
pub(crate) use radio::Radio;
pub(crate) use saturator::Saturator;
/// ⛔ `Wavelyne Saturator`'s controls (TASK-641), written as macros over their numbers.
pub(crate) use saturator::PARAMS as SATURATOR_PARAMS;
/// ⛔ Its one file: the convolution stage's own impulse.
pub(crate) use saturator::SAMPLE_SLOTS as SATURATOR_SAMPLES;
/// ⛔ `Wavelyne Stutter`'s face side: its bank as a grid, the editor's moves, its readings' places
/// (TASK-654).
pub use stutter::face as stutter_face;
pub(crate) use stutter::Stutter;

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[cfg(test)]
mod tests {
    use super::test_util::device;
    use super::*;
    use crate::registry;
    use crate::testing::{measure_latency, render, silence_in_silence_out, sine, GATE_RATE};

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("saturator", saturator::COUNT, "drive"),
            ("lo_fi", lo_fi::COUNT, "medium"),
            ("stutter", stutter::COUNT, "density"),
            ("radio", radio::COUNT, "bandwidth"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn a_seeded_device_renders_the_same_thing_twice() {
        // ⛔⛔ **THE ADVANTAGE.** § 2 asks for a render to be reproducible and a
        // re-roll to be a seed change. Two fresh devices on the same input must
        // agree sample for sample.
        let input = sine(300.0, 0.4, 24_000, GATE_RATE);
        for type_id in ["lo_fi", "stutter", "radio"] {
            let mut first = device(type_id);
            let mut second = device(type_id);
            if type_id == "lo_fi" {
                first.set_param(lo_fi::DROPOUTS, 90.0);
                second.set_param(lo_fi::DROPOUTS, 90.0);
                first.set_param(lo_fi::CRACKLE, -30.0);
                second.set_param(lo_fi::CRACKLE, -30.0);
            }
            let a = render(first.as_mut(), &input, 128);
            let b = render(second.as_mut(), &input, 128);
            assert_eq!(a, b, "{type_id} rendered two different takes");
        }
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["saturator", "lo_fi", "stutter", "radio"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn each_declares_the_latency_it_has() {
        // ⛔ `Wavelyne Saturator` oversamples and `Wavelyne Lo-Fi`'s wobble needs somewhere to wander;
        // both are real delay and both are declared. `Wavelyne Stutter` and `Wavelyne Radio` add
        // none.
        for type_id in ["saturator", "lo_fi"] {
            let mut device = device(type_id);
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "{type_id} declared nothing");
            let measured = measure_latency(device.as_mut(), 8_192).expect("an impulse came out");
            assert!(
                measured >= declared && measured - declared <= 8,
                "{type_id} declared {declared} and measured {measured}"
            );
        }
        for type_id in ["stutter", "radio"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }
}
