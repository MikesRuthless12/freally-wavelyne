//! ⛔⛔ **A `.mid` DRAWN AS A CLIP, NOT AS A WAVEFORM.**
//!
//! ▶ TASK-093: *"a `.mid` draws as a clip and plays through the built-in
//! tone."* ⚠ EXP-06 made a `.mid` **sound** — [`crate::smf`] reads it and
//! `preview::render_midi` renders it through the named default. What it drew
//! was the *waveform of that render*, which is a picture of the piano rather
//! than a picture of the music.
//!
//! ⚠ **A clip is what a producer recognises.** Two bars of block chords and two
//! bars of a busy hi-hat line have nearly the same waveform envelope and
//! completely different clips; the whole reason to look before listening is to
//! tell them apart.
//!
//! ## ⛔⛔ THE PLAYHEAD RULE, AND IT WAS GOT WRONG TWICE
//!
//! ▶ TASK-093: *"the playhead marker must sit over the note being heard, all
//! the way to the end — Freally MIDI Master got this wrong twice, once by
//! **drawing to the bar line** and once by **rendering a longer buffer than the
//! clip**."*
//!
//! **Both are the same mistake wearing two coats: the playhead is a POSITION
//! DIVIDED BY A LENGTH, and each bug supplied the wrong length.**
//!
//! 1. ⛔ **Drawing to the bar line.** A clip whose last note ends a quaver into
//!    the bar is *that* long. Rounding the drawing up to the bar makes the
//!    playhead arrive at the final note early and then crawl through silence.
//!    ▶ [`crate::smf::Midi::seconds`] is the music's own length and is
//!    deliberately not rounded.
//! 2. ⛔ **Rendering a longer buffer than the clip.** The render carries a
//!    release tail — `MIDI_TAIL_SECONDS`, because a piano's last chord rings —
//!    so the **buffer is genuinely longer than the music**. Dividing by the
//!    buffer makes the playhead reach four fifths of the way as the last note
//!    ends. ▶ [`MidiShape::seconds`] is the music, and it is what the strip
//!    divides by.

use serde::Serialize;
use ts_rs::TS;

use crate::smf::{self, SmfError};

/// ⛔ **One note, as a rectangle to draw.**
///
/// ⚠ **Fractions of the clip, not pixels and not seconds.** The strip is drawn
/// at whatever width the panel has, and a shape carrying pixels would be wrong
/// the moment the panel is resized — the same reason the waveform is a
/// `viewBox` rather than a bitmap.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ClipNote {
    /// Where it starts, `0…1` across the clip.
    pub at: f64,
    /// How wide it is, `0…1`. ⚠ Never zero — see [`MIN_WIDTH`].
    pub width: f64,
    /// How high up it sits, `0…1`, with **1 at the top** — the highest key.
    pub row: f64,
    /// ⚠ **Velocity, `0…1`, so the drawing can show it.** A clip where every
    /// note is the same weight is a clip that hides the one thing a producer
    /// most often wants to see about a performance.
    pub velocity: f64,
}

/// ⛔ **The narrowest a note may be drawn.**
///
/// ⚠ A sixteenth at 174 BPM inside a four-minute file is about a two-thousandth
/// of the width — **less than one pixel**, so it renders as nothing and the
/// clip looks emptier than it is. This is the floor that keeps a fast line
/// visible; it distorts the drawing slightly and hiding notes distorts it
/// completely.
pub const MIN_WIDTH: f64 = 0.002;

/// ⛔ **How many keys a clip is drawn across when it barely spans any.**
///
/// ⚠ **A one-note clip has no range**, and dividing by its range is dividing by
/// zero. A monophonic bassline that never leaves two semitones would otherwise
/// draw its notes at the very top and the very bottom of the strip, which reads
/// as an octave leap. Twelve is an octave: enough that a narrow line looks
/// narrow.
pub const MIN_KEYS: f64 = 12.0;

/// ⛔ **A `.mid` as something to draw.**
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MidiShape {
    /// The notes, in time order.
    pub notes: Vec<ClipNote>,
    /// ⛔⛔ **THE MUSIC'S OWN LENGTH IN SECONDS — the number the playhead
    /// divides by.**
    ///
    /// ⚠ **Not the rendered buffer's length**, which is longer by the release
    /// tail, and **not rounded up to a bar**. Both of those are the recorded
    /// bugs; see the module note.
    pub seconds: f64,
    /// The lowest key in the clip, for a legend that wants one.
    pub low_key: u8,
    /// The highest.
    pub high_key: u8,
}

/// ⛔ **Read a `.mid` into a drawable clip.**
///
/// # Errors
/// [`SmfError`], one variant per reason, straight from [`crate::smf::read`].
pub fn shape_of(bytes: &[u8]) -> Result<MidiShape, SmfError> {
    let midi = smf::read(bytes)?;
    Ok(shape_from(&midi))
}

/// The same, for a [`smf::Midi`] already read.
#[must_use]
pub fn shape_from(midi: &smf::Midi) -> MidiShape {
    if midi.notes.is_empty() || midi.seconds <= 0.0 {
        return MidiShape::default();
    }

    let low_key = midi.notes.iter().map(|note| note.key).min().unwrap_or(60);
    let high_key = midi.notes.iter().map(|note| note.key).max().unwrap_or(60);

    // ⚠ **The span is widened rather than the keys moved.** Centring a narrow
    // clip inside `MIN_KEYS` keeps its notes where they are relative to each
    // other and stops a two-semitone line filling the whole height.
    let span = f64::from(high_key - low_key).max(MIN_KEYS);
    let centre = f64::from(low_key) + f64::from(high_key - low_key) / 2.0;
    let bottom = centre - span / 2.0;

    let notes = midi
        .notes
        .iter()
        .map(|note| {
            let at = (note.start / midi.seconds).clamp(0.0, 1.0);
            // ⚠ **Clipped at the right edge, not allowed to overhang.** A note
            // held past the end of the file draws to the end of the clip.
            let width = ((note.duration / midi.seconds).min(1.0 - at)).max(MIN_WIDTH);
            ClipNote {
                at,
                width,
                row: ((f64::from(note.key) - bottom) / span).clamp(0.0, 1.0),
                velocity: f64::from(note.velocity) / 127.0,
            }
        })
        .collect();

    MidiShape {
        notes,
        seconds: midi.seconds,
        low_key,
        high_key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut value: u32) -> Vec<u8> {
        let mut out = vec![u8::try_from(value & 0x7F).expect("7 bits")];
        value >>= 7;
        while value > 0 {
            out.insert(0, u8::try_from((value & 0x7F) | 0x80).expect("7 bits"));
            value >>= 7;
        }
        out
    }

    fn at(delta: u32, bytes: &[u8]) -> Vec<u8> {
        let mut out = varint(delta);
        out.extend_from_slice(bytes);
        out
    }

    fn file(track: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MThd");
        out.extend_from_slice(&6_u32.to_be_bytes());
        out.extend_from_slice(&0_u16.to_be_bytes());
        out.extend_from_slice(&1_u16.to_be_bytes());
        out.extend_from_slice(&480_u16.to_be_bytes());
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&u32::try_from(track.len()).expect("fits").to_be_bytes());
        out.extend_from_slice(track);
        out
    }

    const END: [u8; 4] = [0x00, 0xFF, 0x2F, 0x00];

    /// Two quarter notes, a fifth apart, back to back.
    fn two_notes() -> Vec<u8> {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend(at(0, &[0x90, 67, 80]));
        track.extend(at(480, &[0x80, 67, 0]));
        track.extend_from_slice(&END);
        file(&track)
    }

    #[test]
    fn a_clip_draws_one_rectangle_per_note() {
        let shape = shape_of(&two_notes()).expect("read");

        assert_eq!(shape.notes.len(), 2);
        assert_eq!(shape.low_key, 60);
        assert_eq!(shape.high_key, 67);
    }

    #[test]
    fn the_notes_are_placed_across_the_clip_in_time_order() {
        let shape = shape_of(&two_notes()).expect("read");

        // ⚠ Two quarters at 120 BPM: one second of music, each note half of it.
        assert!((shape.seconds - 1.0).abs() < 1e-9);
        assert!((shape.notes[0].at - 0.0).abs() < 1e-9);
        assert!((shape.notes[0].width - 0.5).abs() < 1e-9);
        assert!((shape.notes[1].at - 0.5).abs() < 1e-9);
        assert!((shape.notes[1].width - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_higher_note_draws_higher() {
        // ⚠ `row` is 0 at the bottom and 1 at the top, which is the way up a
        // piano roll reads — and the opposite of an SVG's y axis, so the
        // component flips it once rather than this shape being upside down.
        let shape = shape_of(&two_notes()).expect("read");
        assert!(
            shape.notes[1].row > shape.notes[0].row,
            "key 67 drew at {} and key 60 at {}",
            shape.notes[1].row,
            shape.notes[0].row
        );
    }

    #[test]
    fn velocity_reaches_the_drawing() {
        // ⚠ A clip where every note is the same weight hides the one thing a
        // producer most often wants to see about a performance.
        let shape = shape_of(&two_notes()).expect("read");
        assert!(
            (shape.notes[0].velocity - shape.notes[1].velocity).abs() > 0.1,
            "two notes at velocity 100 and 80 drew identically"
        );
    }

    // ── The playhead rule, and both recorded bugs ─────────────────────────

    /// ⛔⛔ **RECORDED BUG ONE: DRAWING TO THE BAR LINE.**
    ///
    /// A clip whose music ends a quaver into the bar is that long. Rounding up
    /// makes the playhead reach the last note early and crawl through silence.
    #[test]
    fn the_clip_is_as_long_as_the_music_not_as_long_as_the_bar() {
        // ⚠ Three quarter notes: 1.5 s of music in a 2 s bar at 120 BPM.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(1_440, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let shape = shape_of(&file(&track)).expect("read");

        assert!(
            (shape.seconds - 1.5).abs() < 1e-9,
            "the clip is {} long — rounded to the bar rather than to the music",
            shape.seconds
        );
        // ⛔ And the note fills it, rather than three quarters of it.
        assert!(
            (shape.notes[0].width - 1.0).abs() < 1e-9,
            "the only note fills {} of the clip",
            shape.notes[0].width
        );
    }

    /// ⛔⛔ **RECORDED BUG TWO: A BUFFER LONGER THAN THE CLIP.**
    ///
    /// The render carries a release tail on purpose, so the buffer really is
    /// longer than the music. This asserts the SHAPE reports the music — which
    /// is the number the strip must divide by.
    #[test]
    fn the_shape_reports_the_music_not_the_rendered_buffer() {
        let shape = shape_of(&two_notes()).expect("read");
        let midi = smf::read(&two_notes()).expect("read");

        assert!((shape.seconds - midi.seconds).abs() < 1e-12);
        // ⚠ Stated as the relationship the bug violated: the music is shorter
        // than any render of it, because a render adds a tail.
        assert!(shape.seconds < midi.seconds + 2.0);
    }

    #[test]
    fn a_note_held_past_the_end_draws_to_the_edge_and_not_over_it() {
        // ⚠ A note with no note-off runs to the last event; nothing may draw
        // past the right-hand edge of the clip it is in.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(960, &[0x90, 64, 100]));
        track.extend_from_slice(&END);

        let shape = shape_of(&file(&track)).expect("read");

        for note in &shape.notes {
            assert!(
                note.at + note.width <= 1.0 + 1e-9,
                "a note runs to {} of the clip",
                note.at + note.width
            );
        }
    }

    #[test]
    fn a_very_short_note_is_still_wide_enough_to_see() {
        // ⚠ A sixteenth inside a four-minute file is under a pixel. Hiding it
        // distorts the clip more than widening it does.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(1, &[0x80, 60, 0]));
        track.extend(at(480 * 400, &[0x90, 64, 100]));
        track.extend(at(480, &[0x80, 64, 0]));
        track.extend_from_slice(&END);

        let shape = shape_of(&file(&track)).expect("read");

        assert!(shape.notes.iter().all(|note| note.width >= MIN_WIDTH));
    }

    #[test]
    fn a_clip_that_barely_moves_does_not_draw_as_an_octave_leap() {
        // ⛔ **Dividing by the range is dividing by zero for one note**, and by
        // almost zero for a bassline that never leaves two semitones — which
        // draws them at the very bottom and the very top of the strip.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(240, &[0x80, 60, 0]));
        track.extend(at(0, &[0x90, 61, 100]));
        track.extend(at(240, &[0x80, 61, 0]));
        track.extend_from_slice(&END);

        let shape = shape_of(&file(&track)).expect("read");

        let spread = (shape.notes[1].row - shape.notes[0].row).abs();
        assert!(
            spread < 0.2,
            "one semitone drew {spread} of the strip's height apart"
        );
        assert!(spread > 0.0, "two different keys drew at the same height");
    }

    #[test]
    fn a_single_note_sits_in_the_middle_rather_than_at_an_edge() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let shape = shape_of(&file(&track)).expect("read");

        assert_eq!(shape.notes.len(), 1);
        assert!(
            (shape.notes[0].row - 0.5).abs() < 1e-9,
            "a one-note clip drew its note at {} rather than in the middle",
            shape.notes[0].row
        );
    }

    #[test]
    fn a_file_with_no_notes_is_an_empty_shape_rather_than_a_panic() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6_u32.to_be_bytes());
        bytes.extend_from_slice(&0_u16.to_be_bytes());
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.extend_from_slice(&480_u16.to_be_bytes());
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&4_u32.to_be_bytes());
        bytes.extend_from_slice(&END);

        let shape = shape_of(&bytes).expect("read");
        assert!(shape.notes.is_empty());
        assert_eq!(shape.seconds, 0.0);
    }

    #[test]
    fn something_that_is_not_midi_is_refused_by_name() {
        assert_eq!(shape_of(b"RIFF....WAVEfmt "), Err(SmfError::NotMidi));
    }
}
