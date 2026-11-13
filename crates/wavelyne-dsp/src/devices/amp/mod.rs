//! `Wavelyne Tape`, `Wavelyne Amp Head` and `Wavelyne Cabinet` — the tape machine, the amplifier head and
//! the cabinet — and the `Wavelyne Guitar Amp`, Freally Handscore's amp and 4×12 in one
//! (`wavelyne-amp`, TASK-379), which is not either of the last two and is
//! measured against both: see [`Wavelyne Guitar Amp`].
//!
//! ⛔ **They are meant to be used in that order and they are three devices
//! anyway.** A producer wants the cabinet without the head as often as with it,
//! and the head into a real cabinet more often than either; folding them into
//! one device with three sections would be a device that cannot be taken apart.
//!
//! ## ⚠ The honest limit, per § 5 — and it is different for each
//!
//! ⛔ **`Wavelyne Tape`'s gap loss is the real physics.** A playback head cannot resolve
//! a wavelength shorter than its own gap, and the loss is exactly
//! `|sin(x)/x|` with `x = π·f·g/v` — one formula, no fitting, and the reason the
//! same tape is duller at 7½ ips than at 15. The head bump's *frequency* moving
//! with speed is real for the same reason.
//!
//! ⚠ **`Wavelyne Tape`'s hysteresis is NOT a Jiles-Atherton solve.** § 2 asks for the
//! magnetisation loop to be integrated; what is built is the anhysteretic
//! Langevin curve with a directional lag — so it has a loop, its width moves
//! with Bias, and it distorts asymmetrically on a rising edge against a falling
//! one, but it is not the differential equation.
//!
//! ⚠ **`Wavelyne Amp Head`'s tone stack is NOT the nodal solution.** § 2 asks for the
//! passive stack to be solved as a circuit that loads the stage before it, and
//! for the response to sit within ±0.3 dB of that solution. What is built is
//! three interacting sections with the characteristic mid scoop — so the
//! controls interact and the stack has the shape, but **the ±0.3 dB criterion
//! is not claimed**. What *is* gated is that the curve the panel draws is the
//! curve the audio has, and that the power section compresses by the specified
//! amount past clip.
//!
//! ⚠ **`Wavelyne Amp Head` driven hard puts −60 dB of energy off the harmonics, and that
//! is its design's limit, measured** (TASK-379A, `tests/the_amps_measured.rs`).
//! All of its gain is in front of the first triode, so from about 36 dB of Gain
//! a loud note drives that stage 30–45 dB past its knee, and the edges it makes
//! are steeper than 8× and first-order averaging can band-limit: on a 3.1 kHz
//! tone at full scale, the harmonics near the 8× rate fold to −60 dB in the
//! band. Class A reads the same, so it is the triodes and not the crossover.
//! Up to 24 dB of Gain a −12 dBFS tone stays under −100 dB. What would move
//! the hard-driven figure is a higher factor (at its cost) or a Miller pole in
//! front of each stage, as the Wavelyne Guitar Amp has — a different voice, so the
//! owner's ear's to choose, not a fix to slip in.
//!
//! ⚠ **`Wavelyne Cabinet` is a lumped model, and "no impulse responses" is the part that
//! is literally true.** There is not a sample of convolution in it: a resonant
//! high-pass for the driver, a bell for the cone break-up, a fourth-order
//! alignment for a ported box, a shelf for the baffle edge and a short tank for
//! the room. Its free-air resonance is where its panel says it is, which is
//! gated; its Thiele-Small parameters are not derived from a real driver.

mod amp_head;
mod cabinet;
mod compander;
mod guitar_amp;
mod tape;
/// ⛔⛔ **The tape machine — ONE engine** (TASK-641): `Wavelyne Tape` runs it
/// on an insert, and `Wavelyne Tape Echo`'s tape style is to run it in its
/// loop (`TapeTrack::tick`), never a second model. See the module.
pub(crate) mod tape_machine;
#[cfg(test)]
mod test_util;

pub(crate) use amp_head::AmpHead;
pub(crate) use cabinet::Cabinet;
pub(crate) use guitar_amp::GuitarAmp;
pub(crate) use tape::Tape;

/// The flat Q every simple section in this module uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[cfg(test)]
mod tests {
    use super::guitar_amp as guitar;
    use super::test_util::device;
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, measure_latency, silence_in_silence_out, GATE_RATE};

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let it = registry::find("tape").expect("in the roster");
        assert_eq!(it.params.len(), tape::COUNT);
        assert_eq!(it.params[tape::SPEED].id, "speed");
        assert_eq!(it.params[tape::HEAD_BUMP].id, "head_bump");

        let it = registry::find("amp_head").expect("in the roster");
        assert_eq!(it.params.len(), amp_head::COUNT);
        assert_eq!(it.params[amp_head::PRESENCE].id, "presence");
        assert_eq!(it.params[amp_head::SAG].id, "sag");

        let it = registry::find("cabinet").expect("in the roster");
        assert_eq!(it.params.len(), cabinet::COUNT);
        assert_eq!(it.params[cabinet::MIC_AXIS].id, "mic_axis");
        assert_eq!(it.params[cabinet::ENCLOSURE].id, "enclosure");

        let it = registry::find("guitar_amp").expect("in the roster");
        assert_eq!(it.params.len(), guitar::COUNT);
        assert_eq!(it.params[guitar::MODEL].id, "model");
        assert_eq!(it.params[guitar::MODEL].choices, ["Crunch", "High Gain"]);
        assert_eq!(it.params[guitar::INPUT].id, "input");
        assert_eq!(it.params[guitar::OUTPUT].id, "output");
    }

    #[test]
    fn the_curve_each_of_them_draws_is_the_curve_it_applies() {
        // ⛔ Gate 8, made structural. ⚠ Measured with the nonlinear parts out of
        // the way — a saturator has no single magnitude response to compare
        // against, so `Wavelyne Tape` is measured at unity input and `Wavelyne Amp Head` at unity
        // gain and master.
        let mut tape = device("tape");
        tape.set_param(tape::INPUT, 0.0);
        tape.set_param(tape::WOW, 0.0);
        tape.set_param(tape::FLUTTER, 0.0);
        tape.set_param(tape::HISS, -120.0);
        tape.set_param(tape::MIX, 100.0);

        let mut cabinet = device("cabinet");
        cabinet.set_param(cabinet::ROOM_BLEND, 0.0);

        for (name, device) in [("tape", &mut tape), ("cabinet", &mut cabinet)] {
            for probe in [80.0, 250.0, 1_000.0, 4_000.0] {
                let drawn = device.curve_db_at(probe).expect("draws a curve");
                let mut fresh = registry::build(name, GATE_RATE, 512).expect("built");
                let spec = registry::find(name).expect("in the roster");
                for index in 0..spec.params.len() {
                    fresh.set_param(index, device.param(index));
                }
                let measured = measure_db_at(fresh.as_mut(), probe, GATE_RATE);
                assert!(
                    (drawn - measured).abs() < 1.5,
                    "{name} at {probe} Hz draws {drawn:.2} dB and does {measured:.2} dB"
                );
            }
        }
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["tape", "amp_head", "cabinet", "guitar_amp"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn the_oversampled_ones_declare_the_latency_they_have() {
        // ⚠ The Wavelyne Guitar Amp's allowance is the gate suite's own `DELAY_SLACK`:
        // after its oversampler comes a whole 4×12 — a fourth-order low-pass at
        // 5.5 kHz and two presence resonances, at 2.2 and 3.6 kHz — and its
        // impulse peaks **54**, twelve samples (0.25 ms) after the 42 of pure
        // delay it declares. Declaring 54 would pull the track twelve samples
        // early, onset and all.
        for (type_id, phase) in [("tape", 8), ("amp_head", 8), ("guitar_amp", 16)] {
            let mut device = device(type_id);
            let declared = device.latency_samples() as usize;
            assert!(declared > 0, "{type_id} declared no latency");
            let measured = measure_latency(device.as_mut(), 8_192).expect("an impulse came out");
            // ⛔ **The declaration is the PURE DELAY and the tolerance is the
            // phase.** ▶ Each of these runs a chain of minimum-phase filters
            // after its oversampler — a transformer roll-off, a tone stack, a
            // head bump, a cabinet — and every one of those moves an impulse's
            // peak a few samples without delaying anything. That is phase, and
            // compensating it would be as wrong as compensating an equaliser.
            // `Wavelyne Amp Head` declares 56 and peaks at 61 for exactly that reason —
            // at its default Gain. ⚠ At every Gain, and why a full-scale
            // impulse is the wrong ruler for a head driven hard, see
            // `the_amp_head_declares_its_latency_at_every_gain` in
            // `tests/effects_hold_their_shape.rs` (TASK-379A).
            assert!(
                measured >= declared && measured - declared <= phase,
                "{type_id} declared {declared} and measured {measured}"
            );
        }
        // ⛔ A microphone's distance is not latency — see `Wavelyne Cabinet`.
        assert_eq!(device("cabinet").latency_samples(), 0);
    }
}
