//! ⛔⛔ **THE PICTURE AN INSTRUMENT DRAWS: THE NOTE IT PLAYS** — TASK-679C, the owner's note on
//! the look's samples (2026-11-15): *an instrument card with no picture (Grand Piano) leaves its
//! body empty — instruments need a picture too*.
//!
//! ▶ The look's rule is that **the picture is the device**, from the engine's own answer, never a
//! stand-in drawn from the knobs. An effect answers a hit (`picture.rs`). An instrument answers a
//! NOTE: so the instrument, as the project holds it, is played its own demonstration
//! ([`Audition`]) and what comes out is measured — its level over time, whole and in three bands.
//! A piano draws a strike and a long fall, a pad a slow swell, a kick a thump, and a filter closed
//! shows the top band gone.
//!
//! ⚠ **Each note is drawn against its own loudest moment.** Instruments are not level-matched
//! against each other (`audition::Rendered::match_level` records by how much), and a card's
//! picture is a shape, not a meter. The true peak is reported beside it.
//!
//! ⚠ **An instrument that sounds nothing has no picture** — a sampler holding no file, a hardware
//! instrument, a player with nothing to replay: `None`, and its card says so in words.
//!
//! ⛔ Off the audio thread: it renders seconds of sound.

use crate::audition;
use crate::device::{Audition, StockDevice, CHANNELS};

use super::picture::{nice_span, Splitter, FLOOR_DB, RATE, STEP, STEP_S};

/// ⛔ How many bins a note is drawn in.
pub const NOTE_BINS: usize = 96;
/// ⛔ How far under its loudest moment a note has died away, dB: where its picture ends.
const DIED_DB: f64 = 60.0;
/// ⛔ **The longest a picture holds its note, and the longest it waits after**, milliseconds. A
/// picture, not an audition: a pad's four-second demonstration would be four seconds of rendering
/// each time a knob moved.
pub const LONGEST_HOLD_MS: u32 = 1_000;
/// See [`LONGEST_HOLD_MS`].
pub const LONGEST_TAIL_MS: u32 = 1_500;
/// ⛔ **The note for an instrument that declares none** — one silent until it holds a file, which
/// has no demonstration of its own: middle C, struck firmly, held a second.
pub const PLAIN_NOTE: Audition = Audition {
    note: 60,
    velocity: 100,
    hold_ms: LONGEST_HOLD_MS,
    tail_ms: LONGEST_TAIL_MS,
};

/// ⛔⛔ **A note as an instrument plays it now.**
#[derive(Clone, Debug, PartialEq)]
pub struct NotePicture {
    /// The MIDI note sounded.
    pub note: u8,
    /// How long the key was held, seconds.
    pub held_s: f64,
    /// The time drawn, seconds: until the note has died away, or the whole demonstration.
    pub span_s: f64,
    /// ⛔ The level in each of [`NOTE_BINS`] bins, dB under the note's loudest bin: `0` there,
    /// never above it, never under the pictures' floor (`picture::FLOOR_DB`). ⚠ How much of that
    /// a screen shows is the screen's, as for every picture.
    pub whole_db: Vec<f64>,
    /// The same of its low, middle and high bands (`picture::SPLITS_HZ`), against the same
    /// loudest moment, so each band sits under the whole.
    pub bands_db: [Vec<f64>; 3],
    /// The loudest sample it reached, linear — the instrument's own level, unmatched.
    pub peak: f64,
}

/// One measuring step's energies: the whole, then low, middle, high.
type Step = [f64; 4];

/// The rendered note a step at a time: the mean square of both sides, whole and by band.
fn steps_of(samples: &[f32]) -> Vec<Step> {
    let mut splitters = [Splitter::new(), Splitter::new()];
    let mut steps = Vec::with_capacity(samples.len() / (CHANNELS * STEP) + 1);
    #[allow(clippy::cast_precision_loss)]
    let scale = 1.0 / (CHANNELS * STEP) as f64;
    for chunk in samples.chunks(CHANNELS * STEP) {
        let mut step: Step = [0.0; 4];
        for frame in chunk.chunks_exact(CHANNELS) {
            for (side, sample) in frame.iter().enumerate() {
                let sample = f64::from(*sample);
                // ⚠ A device that answered a NaN draws silence there, never a hole in the path.
                let sample = if sample.is_finite() { sample } else { 0.0 };
                step[0] = sample.mul_add(sample, step[0]);
                for (band, part) in splitters[side].split(sample).into_iter().enumerate() {
                    step[band + 1] = part.mul_add(part, step[band + 1]);
                }
            }
        }
        steps.push(step.map(|energy| energy * scale));
    }
    steps
}

/// ⛔⛔ **`device`'s picture of `audition`** — the device as it is built and set, played the note
/// and measured. `None` when it sounds nothing.
///
/// ⚠ The note is held and waited on for at most [`LONGEST_HOLD_MS`] and [`LONGEST_TAIL_MS`].
#[must_use]
pub fn note_picture(device: &mut dyn StockDevice, audition: Audition) -> Option<NotePicture> {
    let audition = Audition {
        hold_ms: audition.hold_ms.min(LONGEST_HOLD_MS),
        tail_ms: audition.tail_ms.min(LONGEST_TAIL_MS),
        ..audition
    };
    let rendered = audition::render_device(device, audition, RATE);
    let peak = rendered
        .samples
        .iter()
        .filter(|sample| sample.is_finite())
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    // ⚠ `Rendered::is_audible`'s own floor: under it a producer hears nothing.
    if peak <= 1e-4 {
        return None;
    }
    let steps = steps_of(&rendered.samples);
    let loudest = steps.iter().map(|step| step[0]).fold(0.0_f64, f64::max);
    if loudest <= 0.0 {
        return None;
    }
    let floor = loudest * 10.0_f64.powf(-DIED_DB / 10.0);
    let last = steps.iter().rposition(|step| step[0] > floor).unwrap_or(0);
    let whole_s = f64::from(audition.total_ms()) / 1_000.0;
    #[allow(clippy::cast_precision_loss)]
    let span_s = nice_span((last + 1) as f64 * STEP_S * 1.1, whole_s);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let edge = |bin: usize| ((bin as f64 / NOTE_BINS as f64) * span_s / STEP_S).round() as usize;
    // ⛔ Each bin's mean energy first, then every bin against the loudest BIN: a bin is many
    // steps, so against the loudest step no bin would stand at 0 dB and the picture's top
    // would sit empty.
    let means = |part: usize| -> Vec<f64> {
        (0..NOTE_BINS)
            .map(|bin| {
                let from = edge(bin).min(steps.len());
                let to = edge(bin + 1).max(edge(bin) + 1).min(steps.len());
                if from >= to {
                    return 0.0;
                }
                #[allow(clippy::cast_precision_loss)]
                let mean =
                    steps[from..to].iter().map(|step| step[part]).sum::<f64>() / (to - from) as f64;
                mean
            })
            .collect()
    };
    let whole = means(0);
    let top = whole.iter().copied().fold(0.0_f64, f64::max);
    if top <= 0.0 {
        return None;
    }
    let levels = |means: &[f64]| -> Vec<f64> {
        means
            .iter()
            .map(|mean| {
                if *mean <= 0.0 {
                    FLOOR_DB
                } else {
                    (10.0 * (mean / top).log10()).clamp(FLOOR_DB, 0.0)
                }
            })
            .collect()
    };
    let lane = |part: usize| levels(&means(part));
    Some(NotePicture {
        note: audition.note,
        held_s: f64::from(audition.hold_ms) / 1_000.0,
        span_s,
        whole_db: levels(&whole),
        bands_db: [lane(1), lane(2), lane(3)],
        peak: f64::from(peak),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Domain;
    use crate::registry;

    const BLOCK: usize = 512;

    fn built(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, RATE, BLOCK).unwrap_or_else(|| panic!("{type_id} did not build"))
    }

    /// A factory instrument's id by its name.
    fn factory(name: &str) -> (String, Audition) {
        let row = crate::secretarium::all()
            .into_iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("no factory instrument is named {name}"));
        (
            row.id,
            Audition {
                note: row.note,
                ..PLAIN_NOTE
            },
        )
    }

    fn drawn(name: &str) -> NotePicture {
        let (id, audition) = factory(name);
        note_picture(built(&id).as_mut(), audition).unwrap_or_else(|| panic!("{name} is silent"))
    }

    /// The first bin within `db` of the loudest.
    fn reaches(picture: &NotePicture, db: f64) -> usize {
        picture
            .whole_db
            .iter()
            .position(|level| *level >= db)
            .expect("its loudest bin is at 0 dB")
    }

    #[test]
    fn a_piano_is_a_strike_that_falls_and_a_pad_is_a_swell() {
        let piano = drawn("Grand Piano");
        let pad = drawn("Warm Pad");
        for picture in [&piano, &pad] {
            assert_eq!(picture.whole_db.len(), NOTE_BINS);
            assert!(picture.bands_db.iter().all(|band| band.len() == NOTE_BINS));
            assert!(
                picture.span_s > 0.0 && picture.span_s <= 2.5,
                "{}",
                picture.span_s
            );
            assert!(picture.peak > 1e-4);
            for lane in core::iter::once(&picture.whole_db).chain(picture.bands_db.iter()) {
                assert!(lane
                    .iter()
                    .all(|level| level.is_finite() && (FLOOR_DB..=0.0).contains(level)));
            }
            // ⛔ A band is part of the whole: never above it (half a dB for the filters' skirts).
            for band in &picture.bands_db {
                for (part, whole) in band.iter().zip(&picture.whole_db) {
                    assert!(*part <= whole + 0.5, "{part} over {whole}");
                }
            }
        }
        // ⛔ The piano is struck: at its loudest within the first tenth of what is drawn, and
        // well down by the time the key comes up.
        let struck = reaches(&piano, -3.0);
        assert!(struck < NOTE_BINS / 10, "the piano peaks at bin {struck}");
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at_release =
            ((piano.held_s / piano.span_s) * NOTE_BINS as f64).min(NOTE_BINS as f64 - 1.0) as usize;
        assert!(
            piano.whole_db[at_release] < -6.0,
            "the piano has not fallen by its release: {} dB",
            piano.whole_db[at_release]
        );
        // ⛔ The pad swells: it takes longer to arrive than the piano does, in seconds.
        #[allow(clippy::cast_precision_loss)]
        let seconds =
            |picture: &NotePicture, bin: usize| bin as f64 / NOTE_BINS as f64 * picture.span_s;
        let (piano_s, pad_s) = (seconds(&piano, struck), seconds(&pad, reaches(&pad, -3.0)));
        assert!(
            pad_s > piano_s + 0.02,
            "the pad arrives at {pad_s} s, the piano at {piano_s} s"
        );
    }

    #[test]
    fn the_picture_is_the_instrument_as_it_is_set() {
        // ▶ The look's rule: never a stand-in drawn from the knobs — so a knob that changes
        // the sound changes the picture, and only because the sound changed.
        let spec = registry::find("modelled_synth").expect("on the roster");
        let audition = spec.audition.expect("it declares one");
        let plain = note_picture(built("modelled_synth").as_mut(), audition).expect("it sounds");
        let again = note_picture(built("modelled_synth").as_mut(), audition).expect("it sounds");
        assert_eq!(plain, again, "the same instrument draws the same note");
        // ⚠ Whichever of its controls moves the note's shape: at least one must, and the
        // picture must follow it.
        let moved = spec.params.iter().enumerate().any(|(at, param)| {
            [param.min, param.max].into_iter().any(|value| {
                let mut device = built("modelled_synth");
                device.set_param(at, value);
                device.settle();
                note_picture(device.as_mut(), audition).is_some_and(|picture| picture != plain)
            })
        });
        assert!(moved, "no control of the synth changed its note's picture");
    }

    #[test]
    fn every_instrument_on_the_roster_is_drawn_or_is_silent_and_says_so() {
        let mut drawn = Vec::new();
        let mut silent = Vec::new();
        for spec in registry::ALL
            .iter()
            .filter(|spec| spec.domain == Domain::Instrument)
        {
            let Some(mut device) = registry::build(spec.type_id, RATE, BLOCK) else {
                continue;
            };
            match note_picture(device.as_mut(), spec.audition.unwrap_or(PLAIN_NOTE)) {
                Some(picture) => {
                    assert_eq!(picture.whole_db.len(), NOTE_BINS, "{}", spec.type_id);
                    assert!(
                        picture.whole_db.contains(&0.0),
                        "{}: no bin is its loudest",
                        spec.type_id
                    );
                    drawn.push(spec.type_id);
                }
                None => silent.push(spec.type_id),
            }
        }
        // ⛔ An instrument that declares a demonstration sounds it, so it is drawn.
        for spec in registry::ALL
            .iter()
            .filter(|spec| spec.domain == Domain::Instrument && spec.audition.is_some())
        {
            if registry::build(spec.type_id, RATE, BLOCK).is_some() {
                assert!(
                    drawn.contains(&spec.type_id),
                    "{} declares a demonstration and drew nothing",
                    spec.type_id
                );
            }
        }
        // ⛔ And one that holds no file yet draws nothing rather than a made-up shape.
        assert!(
            silent.contains(&"sampler"),
            "an empty sampler was drawn: {drawn:?}"
        );
        assert!(!drawn.is_empty());
    }
}
