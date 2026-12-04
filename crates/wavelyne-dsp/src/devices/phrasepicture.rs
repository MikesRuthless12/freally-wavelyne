//! ⛔⛔ **THE PICTURE A NOTE DEVICE DRAWS: WHAT IT DOES TO A PLAYED PHRASE** — TASK-679L (the
//! owner, 2026-11-16: *"ensure that you do the rest of the fleet's app faces and UI cards, all of
//! them, not just a few of them"*, *"i mean for this app"*).
//!
//! ▶ The look's rule is that **the picture is the device**, from the engine's own answer, never a
//! stand-in drawn from the knobs. An effect answers a hit (`picture.rs`), an instrument a note
//! (`notepicture.rs`). A note device makes no sound at all: it answers NOTES. So the device, as
//! the project holds it, is played one short phrase ([`PHRASE`]) and what it sends on is written
//! down: every note it starts, where, how long and how hard. An arpeggiator draws a held chord
//! turned into a run, a chord builder single notes grown into chords, a scale the notes moved
//! onto it, an echo the phrase again and again, a velocity shaper the same notes at other
//! strengths, and a device that changes nothing its phrase back.
//!
//! ⚠ **The phrase is the same for every device**, so two devices are read against one another:
//! a triad held for two beats (what an arpeggiator, a strummer and a voice-leader work on), then
//! four rising eighth notes, two of them off the major scale and each struck harder than the
//! last (what a scale, a chord builder, a velocity shaper and a randomizer work on), then two
//! beats of room (where an echo, a latched run and a held tail show).
//!
//! ⛔ **What is sent on is read as a DAW records it.** A device that strikes a pitch already
//! sounding (an echo over its own original, a chord builder stacking one note twice) sends ONE
//! release for both: the engine lets a pitch up only when nothing still holds it
//! (`Emitted::let_up`). So a strike ends the note still sounding at its pitch, and a release ends
//! every strike of its pitch: no two notes of one pitch overlap in the picture, and none runs on
//! past the release that ended it. (Paired with the oldest strike alone, the others ran to the
//! picture's end.)
//!
//! ⚠ **Expression is counted, not drawn**: a device that sends pressure, timbre or bend
//! (Wavelyne MPE Shaper) changes no note's place, so its notes are its phrase and the count
//! says how much it sent.
//!
//! ⛔ Off the audio thread: it runs seconds of blocks. ⛔ Repeatable: the same seed every time,
//! so a device that rolls dice draws one picture, not a new one at each turn of a knob.

use crate::device::{Context, NoteMessage, NoteStream, TimedNote, MAX_BLOCK_NOTES};
use crate::registry;

/// The rate the phrase is run at.
pub const PHRASE_RATE: f64 = 48_000.0;
/// The block the phrase is run in, frames.
const BLOCK: usize = 512;
/// ⛔ How long the phrase is, beats.
pub const PHRASE_BEATS: f64 = 4.0;
/// ⛔ How long the picture is: the phrase, and two beats of room after it.
pub const PHRASE_SPAN_BEATS: f64 = 6.0;
/// The seed every picture is run with: one picture for one setting.
const SEED: u64 = 0x5EED_0679;

/// ⛔ **The phrase every note device is played**: where each note starts and how long it is held
/// (beats), its pitch, and how hard it is struck (0 to 1).
pub const PHRASE: [(f64, f64, u8, f32); 7] = [
    // A C major triad, held two beats.
    (0.0, 2.0, 60, 0.8),
    (0.0, 2.0, 64, 0.8),
    (0.0, 2.0, 67, 0.8),
    // Four rising eighths, each harder than the last; F♯ and C♯ are off the C major scale.
    (2.0, 0.5, 62, 0.55),
    (2.5, 0.5, 66, 0.7),
    (3.0, 0.5, 69, 0.85),
    (3.5, 0.5, 73, 1.0),
];

/// One note of a phrase: where it starts and how long it sounds (beats), its pitch, its strike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhraseNote {
    /// Where it starts, beats from the phrase's start.
    pub at_beats: f64,
    /// How long it sounds, beats.
    pub length_beats: f64,
    /// Its pitch, a MIDI note number.
    pub note: u8,
    /// How hard it is struck, 0 to 1.
    pub velocity: f32,
}

/// ⛔⛔ **A note device's answer to the phrase.**
#[derive(Clone, Debug, PartialEq)]
pub struct PhrasePicture {
    /// How long the picture is, beats.
    pub span_beats: f64,
    /// The phrase that went in.
    pub played: Vec<PhraseNote>,
    /// The notes the device sent on, in the order they started.
    pub answered: Vec<PhraseNote>,
    /// How many expression messages it sent (pressure, timbre, bend).
    pub expression: usize,
}

/// A note that has started and not ended yet.
struct Open {
    note: u8,
    velocity: f32,
    frame: u64,
}

/// ⛔⛔ **`type_id`'s picture** with `values` its stored controls (in panel order) at `tempo_bpm`
/// — `None` for a device the roster cannot build.
///
/// ⚠ Every device answers, a note device or not: one that does nothing to notes answers its
/// phrase back (`StockDevice::process_notes`' default), and the caller decides whose is drawn.
#[must_use]
pub fn phrase_picture(type_id: &str, values: &[f64], tempo_bpm: f64) -> Option<PhrasePicture> {
    let spec = registry::find(type_id)?;
    let mut device = registry::build(type_id, PHRASE_RATE, BLOCK)?;
    device.prepare(PHRASE_RATE, BLOCK);
    for (at, value) in values.iter().take(spec.params.len()).enumerate() {
        device.set_param(at, *value);
    }
    device.settle();
    let tempo = if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
        tempo_bpm
    } else {
        120.0
    };
    let beat_frames = PHRASE_RATE * 60.0 / tempo;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frame_of = |beats: f64| (beats * beat_frames).round() as u64;
    let span = frame_of(PHRASE_SPAN_BEATS);

    // ⚠ The phrase as events, in time order; at one moment a note ends before the next begins,
    // so a line of notes is a line and never two at once.
    let mut events: Vec<(u64, bool, NoteMessage)> = Vec::with_capacity(PHRASE.len() * 2);
    for (at, length, note, velocity) in PHRASE {
        events.push((frame_of(at), true, NoteMessage::on(note, velocity)));
        events.push((frame_of(at + length), false, NoteMessage::off(note)));
    }
    events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let played = PHRASE
        .iter()
        .map(|&(at_beats, length_beats, note, velocity)| PhraseNote {
            at_beats,
            length_beats,
            note,
            velocity,
        })
        .collect();

    let ppq = Context::default().ppq;
    let mut open: Vec<Open> = Vec::new();
    let mut answered: Vec<PhraseNote> = Vec::new();
    let mut expression = 0_usize;
    let mut next = 0_usize;
    let mut input: Vec<TimedNote> = Vec::with_capacity(MAX_BLOCK_NOTES);
    let mut output = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        MAX_BLOCK_NOTES
    ];
    let beats_of = |frame: u64| {
        #[allow(clippy::cast_precision_loss)]
        let frames = frame as f64;
        frames / beat_frames
    };
    let close = |held: Open, frame: u64, answered: &mut Vec<PhraseNote>| {
        answered.push(PhraseNote {
            at_beats: beats_of(held.frame),
            length_beats: beats_of(frame.saturating_sub(held.frame)),
            note: held.note,
            velocity: held.velocity,
        });
    };

    let mut start = 0_u64;
    while start < span {
        #[allow(clippy::cast_possible_truncation)]
        let frames = (span - start).min(BLOCK as u64) as usize;
        input.clear();
        while next < events.len() && events[next].0 < start + frames as u64 {
            #[allow(clippy::cast_possible_truncation)]
            let frame = events[next].0.saturating_sub(start) as u32;
            input.push(TimedNote {
                frame,
                message: events[next].2,
            });
            next += 1;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let playhead_ticks = (start as f64 / beat_frames * f64::from(ppq)).round() as u64;
        #[allow(clippy::cast_precision_loss)]
        let position_seconds = start as f64 / PHRASE_RATE;
        let context = Context {
            sample_rate: PHRASE_RATE,
            tempo_bpm: tempo,
            playhead_ticks,
            rolling: true,
            seed: SEED,
            position_seconds,
            ..Context::default()
        };
        let mut stream = NoteStream::new(&input, &mut output, frames, context);
        device.process_notes(&mut stream);
        for sent in stream.written() {
            let at = start + u64::from(sent.frame);
            match sent.message {
                NoteMessage::On { note, velocity, .. } => {
                    // ⛔ A strike ends the note still sounding at its pitch (as a DAW records a
                    // key struck again).
                    let mut index = 0;
                    while index < open.len() {
                        if open[index].note == note {
                            close(open.remove(index), at, &mut answered);
                        } else {
                            index += 1;
                        }
                    }
                    open.push(Open {
                        note,
                        velocity,
                        frame: at,
                    });
                }
                NoteMessage::Off { note, .. } => {
                    // ⛔ A release ends every strike of its pitch: the engine sends one for all.
                    let mut index = 0;
                    while index < open.len() {
                        if open[index].note == note {
                            close(open.remove(index), at, &mut answered);
                        } else {
                            index += 1;
                        }
                    }
                }
                NoteMessage::AllOff => {
                    for held in open.drain(..) {
                        close(held, at, &mut answered);
                    }
                }
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => expression += 1,
                // ⚠ A pedal change and a channel word sound no note and end none.
                NoteMessage::ChangePedal | NoteMessage::Channel(_) => {}
            }
        }
        start += frames as u64;
    }
    // ⚠ A note still held when the picture ends is drawn to its end: it was sounding.
    for held in open.drain(..) {
        close(held, span, &mut answered);
    }
    answered.sort_by(|a, b| a.at_beats.total_cmp(&b.at_beats).then(a.note.cmp(&b.note)));
    Some(PhrasePicture {
        span_beats: PHRASE_SPAN_BEATS,
        played,
        answered,
        expression,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Domain;

    /// `type_id`'s picture at its defaults, 120 BPM.
    fn at_rest(type_id: &str) -> PhrasePicture {
        let spec = registry::find(type_id).expect("in the roster");
        let values: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
        phrase_picture(type_id, &values, 120.0).expect("a picture")
    }

    /// `type_id`'s picture with control `id` at `value`, the rest at their defaults.
    fn with(type_id: &str, set: &[(&str, f64)]) -> PhrasePicture {
        let spec = registry::find(type_id).expect("in the roster");
        let mut values: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
        for (id, value) in set {
            let at = spec
                .params
                .iter()
                .position(|param| param.id == *id)
                .unwrap_or_else(|| panic!("{type_id} has no control {id}"));
            values[at] = *value;
        }
        phrase_picture(type_id, &values, 120.0).expect("a picture")
    }

    /// The pitches a picture answered, in the order they started.
    fn pitches(picture: &PhrasePicture) -> Vec<u8> {
        picture.answered.iter().map(|note| note.note).collect()
    }

    #[test]
    fn the_phrase_is_a_held_triad_then_four_rising_eighths_and_fits_its_span() {
        assert_eq!(PHRASE.len(), 7);
        for (at, length, note, velocity) in PHRASE {
            assert!(
                at >= 0.0 && at + length <= PHRASE_BEATS,
                "{note} runs past the phrase"
            );
            assert!((1..=127).contains(&note));
            assert!(velocity > 0.0 && velocity <= 1.0);
        }
        const { assert!(PHRASE_SPAN_BEATS > PHRASE_BEATS, "no room after the phrase") };
        // ⚠ Each of the four eighths is struck harder than the last: a velocity device has
        // something to show.
        let line: Vec<f32> = PHRASE[3..].iter().map(|note| note.3).collect();
        assert!(line.windows(2).all(|pair| pair[1] > pair[0]));
    }

    #[test]
    fn a_device_that_does_nothing_to_notes_answers_its_phrase_back() {
        // ⛔ **The scale's own check.** An audio effect passes every note through
        // (`process_notes`' default): its answer must be the phrase, note for note, to the frame.
        let picture = at_rest("compressor");
        assert_eq!(picture.span_beats, PHRASE_SPAN_BEATS);
        assert_eq!(picture.answered.len(), picture.played.len());
        let mut played = picture.played.clone();
        played.sort_by(|a, b| a.at_beats.total_cmp(&b.at_beats).then(a.note.cmp(&b.note)));
        for (sent, was) in picture.answered.iter().zip(&played) {
            assert_eq!(sent.note, was.note);
            assert!(
                (sent.at_beats - was.at_beats).abs() < 1e-3,
                "{sent:?} for {was:?}"
            );
            assert!(
                (sent.length_beats - was.length_beats).abs() < 1e-3,
                "{sent:?} for {was:?}"
            );
            assert!((sent.velocity - was.velocity).abs() < 1e-6);
        }
        assert_eq!(picture.expression, 0);
    }

    #[test]
    fn an_arpeggiator_turns_the_held_chord_into_a_run() {
        let picture = at_rest("arpeggiator");
        // ⛔ More notes than the three held, each one of the chord's or the line's own pitches,
        // and never two starting together while the chord is held.
        let during: Vec<&PhraseNote> = picture
            .answered
            .iter()
            .filter(|note| note.at_beats < 1.9)
            .collect();
        assert!(during.len() > 3, "the chord gave {} notes", during.len());
        for note in &during {
            assert!(
                [60, 64, 67].contains(&note.note),
                "{} was not held",
                note.note
            );
        }
        for pair in during.windows(2) {
            assert!(
                pair[1].at_beats - pair[0].at_beats > 1e-3,
                "two notes of the run start together"
            );
        }
        // ⚠ And it is not its phrase back.
        assert_ne!(pitches(&picture), pitches(&at_rest("compressor")));
    }

    #[test]
    fn a_velocity_shaper_keeps_every_note_where_it_was_and_changes_how_hard() {
        let quiet = with("velocity", &[("gain", -40.0)]);
        let plain = at_rest("compressor");
        assert_eq!(pitches(&quiet), pitches(&plain));
        for (sent, was) in quiet.answered.iter().zip(&plain.answered) {
            assert!((sent.at_beats - was.at_beats).abs() < 1e-3);
            assert!(
                sent.velocity < was.velocity,
                "{sent:?} is not softer than {was:?}"
            );
        }
    }

    #[test]
    fn every_note_device_answers_a_picture_whose_notes_are_real() {
        // ⛔ The roster's own list: every note device this build makes answers, every note it
        // answers lies inside the picture, has a length, a real pitch and a real strike.
        let mut seen = 0;
        for spec in registry::ALL {
            if spec.domain != Domain::Note {
                continue;
            }
            let Some(picture) = phrase_picture(
                spec.type_id,
                &spec
                    .params
                    .iter()
                    .map(|param| param.default)
                    .collect::<Vec<_>>(),
                120.0,
            ) else {
                continue;
            };
            seen += 1;
            assert_eq!(picture.played.len(), PHRASE.len(), "{}", spec.type_id);
            for note in &picture.answered {
                assert!(
                    note.at_beats.is_finite() && note.length_beats.is_finite(),
                    "{}",
                    spec.type_id
                );
                assert!(
                    note.at_beats >= 0.0,
                    "{}: a note before the phrase",
                    spec.type_id
                );
                assert!(
                    note.at_beats + note.length_beats <= PHRASE_SPAN_BEATS + 1e-6,
                    "{}: {note:?} runs past the picture",
                    spec.type_id
                );
                assert!(note.length_beats >= 0.0, "{}: {note:?}", spec.type_id);
                assert!(note.note <= 127, "{}", spec.type_id);
                assert!(
                    note.velocity > 0.0 && note.velocity <= 1.0,
                    "{}: {note:?}",
                    spec.type_id
                );
            }
            // ⚠ In the order they started.
            assert!(
                picture
                    .answered
                    .windows(2)
                    .all(|pair| pair[0].at_beats <= pair[1].at_beats),
                "{}: out of order",
                spec.type_id
            );
        }
        assert!(seen >= 15, "only {seen} note devices answered");
    }

    #[test]
    fn a_key_struck_again_ends_the_note_before_it_and_a_release_ends_every_strike() {
        // ⛔ No two notes of one pitch overlap, for any note device: the picture is what an
        // instrument hears, read as a DAW records it.
        for spec in registry::ALL {
            if spec.domain != Domain::Note {
                continue;
            }
            let values: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
            let Some(picture) = phrase_picture(spec.type_id, &values, 120.0) else {
                continue;
            };
            for (at, note) in picture.answered.iter().enumerate() {
                for later in &picture.answered[at + 1..] {
                    if later.note != note.note {
                        continue;
                    }
                    assert!(
                        note.at_beats + note.length_beats <= later.at_beats + 1e-6,
                        "{}: {note:?} overlaps {later:?}",
                        spec.type_id
                    );
                }
            }
        }
        // ⛔ An echo's repeats each end where the next strike of their pitch begins, and the
        // last where the original is let go: none runs on to the picture's end.
        let echo = at_rest("note_echo");
        assert!(
            echo.answered.len() > echo.played.len(),
            "the echo repeated nothing"
        );
        for note in &echo.answered {
            assert!(
                note.at_beats + note.length_beats < PHRASE_SPAN_BEATS - 0.5,
                "{note:?} runs on to the picture's end"
            );
        }
    }

    #[test]
    fn one_setting_draws_one_picture() {
        // ⛔ Repeatable: a device that rolls dice (a randomizer, a humanizer) is run with the
        // same seed every time, so its card does not change while nobody touches it.
        for type_id in ["randomizer", "humanizer", "arpeggiator", "note_echo"] {
            if registry::find(type_id).is_none() {
                continue;
            }
            assert_eq!(
                at_rest(type_id),
                at_rest(type_id),
                "{type_id} drew two pictures"
            );
        }
    }

    #[test]
    fn a_tempo_that_is_no_tempo_is_drawn_at_120() {
        let spec = registry::find("arpeggiator").expect("in the roster");
        let values: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
        let plain = phrase_picture("arpeggiator", &values, 120.0);
        assert_eq!(phrase_picture("arpeggiator", &values, 0.0), plain);
        assert_eq!(phrase_picture("arpeggiator", &values, f64::NAN), plain);
        assert!(phrase_picture("no_such_device", &[], 120.0).is_none());
    }
}
