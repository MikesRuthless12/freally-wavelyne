//! `Wavelyne Tape Echo`, `Wavelyne Pitch Delay`, `Wavelyne Flanger` and `Wavelyne Chorus` — the delays that are not `Wavelyne Delay`, and
//! the two modulation devices that are delays underneath.
//!
//! ⛔ **All four are the same three parts in different orders**: a delay line,
//! something that moves where it is read from, and something that decides what
//! comes back. What separates them is which part is the point.
//!
//! | | the line | what moves it | what it is for |
//! |---|---|---|---|
//! | `Wavelyne Tape Echo` | [`Bucket`] or tape | wow and flutter | the repeat itself |
//! | `Wavelyne Pitch Delay` | one line, many read heads | grain scheduling | the repeat, transposed |
//! | `Wavelyne Flanger` | two lines that cross | an LFO through zero | the notches |
//! | `Wavelyne Chorus` | up to six [`Bucket`]s | six LFOs | the width |
//!
//! ## ⛔ Why `Wavelyne Chorus` and `Wavelyne Flanger` are here and not in `time/`
//!
//! `Wavelyne Phaser` is a phaser — all-pass stages, no delay line. `Wavelyne Flanger` and `Wavelyne Chorus` have
//! delay lines and belong with the things that do. A "modulation" module holding
//! a phaser and a flanger would be grouping by what a shop puts them under
//! rather than by what they are.

mod chorus;
mod flanger;
mod pitch_delay;
mod tape_echo;
#[cfg(test)]
mod test_util;

pub(crate) use chorus::Chorus;
pub(crate) use flanger::Flanger;
/// ⛔ `Wavelyne Pitch Delay`'s face side: the morph's corners and the shapes' targets (TASK-654's
/// seams).
pub use pitch_delay::face as pitch_delay_face;
/// ⛔ Where each of `Wavelyne Pitch Delay`'s live readings sits — its face reads by these
/// (TASK-654).
pub use pitch_delay::face_reading as pitch_delay_reading;
pub(crate) use pitch_delay::PitchDelay;
/// ⛔ The pitch delay's shared parts (TASK-646): the transport's beat clock, the splice engine
/// (the one `Wavelyne Lo-Fi`'s echo and `Wavelyne Stutter`'s pitch lane use), and a hosted
/// Wavelyne device (a slot, a lane).
pub(crate) use pitch_delay::{reading, BeatClock, Hosted, SpliceSettings, Splicer};
pub(crate) use tape_echo::TapeEcho;

use crate::delay::MAX_BUCKET_STAGES;
use crate::device::Context;
use crate::devices::DIVISIONS;

/// The longest delay any device in this module offers, in seconds.
const MAX_DELAY_S: f64 = 4.0;

/// The flat Q every simple filter in this module uses.
const FLAT_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// ⛔ **The delay a control asks for, in samples**, sync or free.
///
/// ⚠ One function, four devices. A division that meant one thing in `Wavelyne Tape Echo` and
/// another in `Wavelyne Flanger` is a session where two delays on the same eighth drift
/// apart.
fn delay_samples(
    division: usize,
    free_ms: f64,
    context: &Context,
    sample_rate: f64,
    max_samples: f64,
) -> f64 {
    let beats = DIVISIONS.get(division).copied().unwrap_or(0.0);
    let seconds = if beats <= 0.0 {
        free_ms / 1_000.0
    } else {
        // ⚠ `tempo_bpm` is in beats per minute and a beat is a quarter note.
        beats * 60.0 / context.tempo_bpm.max(1.0)
    };
    (seconds * sample_rate).clamp(1.0, max_samples)
}

/// The stage counts its Stages selector offers.
const TAPE_ECHO_STAGES: [usize; 3] = [1_024, 2_048, MAX_BUCKET_STAGES];

#[cfg(test)]
mod tests {
    use super::test_util::device;
    use super::*;
    use crate::registry;
    use crate::testing::silence_in_silence_out;

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let it = registry::find("tape_echo").expect("in the roster");
        assert_eq!(it.params.len(), tape_echo::COUNT);
        assert_eq!(it.params[tape_echo::MEDIUM].id, "medium");
        assert_eq!(it.params[tape_echo::FLUTTER].id, "flutter");

        let it = registry::find("pitch_delay").expect("in the roster");
        assert_eq!(it.params.len(), pitch_delay::COUNT);
        assert_eq!(it.params[pitch_delay::GRAIN_SIZE].id, "grain_size");
        assert_eq!(it.params[pitch_delay::PITCH].id, "pitch");

        let it = registry::find("flanger").expect("in the roster");
        assert_eq!(it.params.len(), flanger::COUNT);
        assert_eq!(it.params[flanger::THROUGH_ZERO].id, "through_zero");

        let it = registry::find("chorus").expect("in the roster");
        assert_eq!(it.params.len(), chorus::COUNT);
        assert_eq!(it.params[chorus::VOICES].id, "voices");
        assert_eq!(it.params[chorus::COMPANDING].id, "companding");
    }

    #[test]
    fn the_sync_labels_name_the_divisions_the_dsp_uses() {
        // ⛔ *"When two pieces of code can answer the same question, add a test
        // that they agree."* The labels live in the roster and the beat values
        // live here; a panel saying 1/8 while the line waits a quarter is a
        // delay a producer cannot sync by ear.
        let expected = ["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar"];
        let beats = [0.0, 0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.0, 2.0, 4.0];
        assert_eq!(DIVISIONS.len(), expected.len());
        for (index, value) in beats.iter().enumerate() {
            assert!((DIVISIONS[index] - value).abs() < 1e-12, "index {index}");
        }
        for type_id in ["tape_echo", "pitch_delay", "flanger"] {
            let spec = registry::find(type_id).expect("in the roster");
            let sync = spec
                .params
                .iter()
                .find(|param| param.id == "sync")
                .expect("has a sync control");
            // ⚠ `Wavelyne Tape Echo`'s list goes on past the eight (TASK-642): appended, so a
            // project's index still means the note it meant.
            assert_eq!(&sync.choices[..expected.len()], expected, "{type_id}");
        }
        let spool = registry::find("tape_echo").expect("in the roster");
        let sync = spool.params[tape_echo::SYNC].choices;
        assert_eq!(
            &sync[expected.len()..],
            crate::devices::echo_kit::NOTE_EXTENSION
        );
    }

    #[test]
    fn none_of_them_makes_a_sound_out_of_silence() {
        for type_id in ["tape_echo", "pitch_delay", "flanger", "chorus"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn a_delay_is_not_latency() {
        // ⛔ Their output is late because that is what was asked for; the dry
        // path is not late at all. ⚠ `Wavelyne Flanger` in through-zero mode is the one
        // exception and has its own gate.
        for type_id in ["tape_echo", "pitch_delay", "chorus"] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }
}
