//! `Wavelyne Resonator` and `Wavelyne Room` — the two signature devices that build a *thing* and put
//! the signal through it.
//!
//! ⛔ **`Wavelyne Resonator` makes any sound ring like a struck object.** It is the modal bank
//! from [`crate::modal`] with the input's own transient as its beater: what goes
//! in is not a note, it is a force, and the object answers it. So a snare
//! through a tube rings like a tube being hit by a snare.
//!
//! ⛔ **`Wavelyne Room` computes a reverb from a room a producer dials in metres.**
//! Early reflections come from an image-source pass over the box; the late field
//! is the shared feedback delay network with its lines set from the room's own
//! mode spacing. Change the height and the sound changes, because the height is
//! in the arithmetic rather than in a preset name.
//!
//! ## ⚠ The honest limits
//!
//! - **`Wavelyne Resonator`'s geometry solver is five mode tables, not a mesh.** Bar, plate,
//!   tube, membrane and bell each have a known modal series; the Size and
//!   Material controls scale and damp them. § 2 asks for a solver, and a series
//!   is what a solver would converge to for these five shapes.
//! - **`Wavelyne Room`'s image sources go to order 1, not 3**, in the room you
//!   build. Order 3 is 342 sources per block and the audible difference against
//!   order 1 plus a diffuse tail is small; order 1 is 6 and it is what is built.
//!   Said here rather than left to be counted. ⚠ TASK-643's chambers go to
//!   order 2 (25 images, a loudspeaker and three microphones placed) — see
//!   `chamber`.
//! - **Neither models air absorption per reflection.** One filter on the whole
//!   early field, not one per path.

/// ⛔ TASK-643: `Wavelyne Room`'s modelled chambers — room, loudspeaker and
/// microphones placed, never captured.
mod chamber;
mod resonator;
mod room;
#[cfg(test)]
mod test_util;

pub(crate) use resonator::Resonator;
pub(crate) use room::Room;

/// The flat Q every simple filter here uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[cfg(test)]
mod tests {
    use super::test_util::device;
    use super::*;
    use crate::registry;
    use crate::testing::silence_in_silence_out;

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("resonator", resonator::COUNT, "object"),
            ("room", room::COUNT, "length"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn neither_makes_a_sound_out_of_silence() {
        for type_id in ["resonator", "room"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn neither_declares_latency() {
        // ⛔ A pre-delay is not latency, and a resonator has none.
        for type_id in ["resonator", "room"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }
}
