//! ⛔⛔ **A TAKE OF NOTES BECOMES A CLIP — TASK-089.**
//!
//! ▶ **The end of a pipeline that had no end.** A plugin emits notes;
//! `wavelyne-host` drains them; `proto` carries them back; `hosting.rs` translates
//! them; `Channel::notes_from` routes them; `capture::NoteCapture` keeps them.
//! This is where they become something a producer can edit.
//!
//! ⛔ **ONE `Operation`, and that is the rule the roadmap has carried since it
//! was written.** A `Gesture` is `(OpKind, Vec<Edit>)`, so the pattern and the
//! clip that places it go in **one** gesture — which makes the whole take one
//! undo step and one line in the ledger. Two gestures would let *undo* leave a
//! pattern behind with nothing playing it.
//!
//! ⚠ **This module has no Tauri in it and no audio thread.** It takes a list of
//! captured notes and answers a gesture, so the pairing rules below are tested
//! without a device, a plugin or a window.

use wavelyne_audio::capture::CapturedNote;
use wavelyne_audio::midi::Message;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::clip::{Clip, ClipContent};
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, TrackId};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::source::{MidiSource, Note};

/// ⛔ **The shortest note a take can produce**, in ticks.
///
/// ⚠ **Zero-length notes are refused on apply** — `Note`'s own doc says so — so
/// a note-on and note-off inside one tick has to become something rather than
/// be dropped. One tick is the smallest thing the grid can hold.
pub const MIN_LENGTH_TICKS: u64 = 1;

/// ⛔ **What a note still held down at Stop is worth**, in ticks.
///
/// ▶ **A held note has no note-off, and dropping it would silently lose the
/// last chord of every take that ended on one** — which is most of them. It runs
/// to the end of the take instead, which is what the producer heard.
const HELD: u64 = 0;

/// ⛔ **The release velocity of a note nobody said how fast was let go** — MIDI's 64, what
/// `ops::note` gives a note and what a take's note-off carries when nobody said (R6-7).
const NEUTRAL_RELEASE: u8 = 64;

/// ⛔⛔ **PAIR THE ON/OFFS INTO NOTES.**
///
/// `captured` is in the order the audio thread wrote it. `from_subtick` is where
/// recording began — every note's position is relative to it, so the clip starts
/// at zero and can be dragged.
///
/// ⚠ **Last-on-wins for a repeated pitch.** A note-on for a pitch already
/// sounding closes the first one and starts a second, which is what a keyboard
/// sends when a key is retriggered faster than its release. ⛔ Ignoring it would
/// merge two notes into one long one and lose the rhythm.
///
/// ⚠ **A note-off with no note-on is dropped**, not turned into a zero-length
/// note: it belongs to a note that started before recording did.
#[must_use]
pub fn notes_from(
    captured: &[CapturedNote],
    from_subtick: u64,
    until_subtick: u64,
    author: AuthorId,
) -> Vec<Note> {
    // ⛔⛔ **WHERE THE TAKE ENDS IS WHERE THE TRANSPORT WAS, NOT WHERE THE LAST
    // NOTE WAS.**
    //
    // ▶ **This was `captured.iter().map(at_subtick).max()`, and it collapsed
    // every held note to a single tick.** A producer holding a chord from bar 1
    // to Stop at bar 5 captures only note-ONs — there is no note-off — so the
    // last captured event *is* that chord's own note-on, `end` equalled its own
    // `start`, and the sweep below gave it `MIN_LENGTH_TICKS`. The final chord
    // of nearly every take came back as a one-tick blip.
    //
    // ⚠ **And the gate passed on the broken value**, because it asserted only
    // `length_ticks >= MIN_LENGTH_TICKS`. ⛔ Found by `/code-review`.
    //
    // ⚠ `max` with the last captured event, so a take whose stop position is
    // somehow before its last note still gives every note a real length.
    let last = captured
        .iter()
        .map(|note| note.at_subtick)
        .max()
        .unwrap_or(from_subtick)
        .max(until_subtick);

    let tick_of = |at: u64| at.saturating_sub(from_subtick) / SUBTICKS_PER_TICK;
    let end = tick_of(last);

    // (pitch, start_tick, velocity, index into `out`)
    let mut sounding: Vec<(u8, u64, u8, usize)> = Vec::new();
    let mut out: Vec<Note> = Vec::new();

    let close = |sounding: &mut Vec<(u8, u64, u8, usize)>,
                 out: &mut Vec<Note>,
                 pitch: u8,
                 at: u64,
                 release: u8| {
        let Some(position) = sounding.iter().rposition(|(held, _, _, _)| *held == pitch) else {
            // ⚠ A note-off for something that was not sounding belongs to a note
            // that started before recording did.
            return;
        };
        let (_, start, _, index) = sounding.remove(position);
        if let Some(note) = out.get_mut(index) {
            note.length_ticks = at.saturating_sub(start).max(MIN_LENGTH_TICKS);
            note.release_velocity = release;
        }
    };

    for event in captured {
        let at = tick_of(event.at_subtick);
        match event.message {
            Message::NoteOn { note, velocity, .. } => {
                // ⛔ **A retrigger closes the first.** See the note above. ⛔ VA-2 (488.2): at the
                // neutral release, MIDI's 64 — nobody said how fast it was let go, and R6-7
                // keeps that as 64 on every other path. ▶ It closed at 0, so that one note's
                // release lane read 0.
                close(&mut sounding, &mut out, note, at, NEUTRAL_RELEASE);
                sounding.push((note, at, velocity, out.len()));
                // ⛔ **A note a producer just PLAYED sounds every time**, at the
                // velocity their hands chose — `ops::note`'s defaults. B5-2 and
                // B5-3 are things they add to it afterwards, never something a
                // recorder invents on their behalf.
                out.push(ops::note(
                    author,
                    at,
                    // ⚠ Filled in when the note-off arrives, or by the held
                    // sweep below.
                    HELD,
                    note,
                    // ⛔ **Never zero.** A velocity of zero is a note-off in
                    // MIDI, and `Note` says so: a take that recorded one would
                    // be a note that could not be heard and could not be
                    // explained.
                    velocity.max(1),
                ));
            }
            Message::NoteOff { note, velocity } => {
                close(&mut sounding, &mut out, note, at, velocity);
            }
            // ⚠ `NoteCapture::push` refuses anything else, so nothing else can
            // arrive here.
            _ => {}
        }
    }

    // ⛔ **Everything still held runs to the end of the take.**
    for (_, start, _, index) in sounding {
        if let Some(note) = out.get_mut(index) {
            note.length_ticks = end.saturating_sub(start).max(MIN_LENGTH_TICKS);
        }
    }

    out
}

/// ⛔⛔ **THE WHOLE TAKE, AS ONE UNDOABLE GESTURE.**
///
/// Answers `None` when nothing was captured — ⚠ **a take with no notes must not
/// commit an operation.** An empty clip in the arrangement and an entry in the
/// ledger for a performance that did not happen are both worse than nothing, and
/// a producer who armed a track and played nothing has not made an edit.
///
/// ⛔ **One gesture, two edits**: the pattern and the clip that places it. See
/// the module header.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn take_gesture(
    // ⛔ **A borrow, never a clone.** ▶ The caller used to hand over a whole
    // `Project` copy — 400 000 clips and every note of every pattern on
    // FR-013's project — taken under the session lock, so that this could read
    // three scalars. ⚠ It now runs inside the caller's own `with_session`.
    project: &wavelyne_project::Project,
    captured: &[CapturedNote],
    from_subtick: u64,
    until_subtick: u64,
    start_tick: u64,
    track: TrackId,
    name: &str,
    author: AuthorId,
) -> Option<(Gesture, usize)> {
    let mut notes = notes_from(captured, from_subtick, until_subtick, author);
    // ⛔⛔ **B5-9 REACHES A RECORDING TOO** — owner, 2026-09-16: *"only be able
    // to play in keys with their midi keyboard"*.
    //
    // ⚠ **Here rather than at the live input**, and the difference matters. ▶ A
    // snap applied where the MIDI arrives would change what a producer HEARS
    // while they play — so pressing a black key would sound a white one under
    // their finger, which reads as a broken keyboard rather than as a helpful
    // rule. Snapping the take instead lets them play what they like, hear what
    // they played, and keep a part that is in key.
    //
    // ⛔ **`Project::in_key` derives it**, so a kit is exempt and the setting is
    // read from the project rather than passed in.
    for note in &mut notes {
        note.pitch = project.in_key(track, note.pitch);
    }
    let notes = notes;
    if notes.is_empty() {
        return None;
    }

    // ⚠ **The pattern is as long as the performance**, rounded up to a whole
    // tick. A pattern shorter than its notes would clip the last one the moment
    // a producer looped it.
    let length_ticks = notes
        .iter()
        .map(Note::end_tick)
        .max()
        .unwrap_or(MIN_LENGTH_TICKS)
        .max(MIN_LENGTH_TICKS);

    let source = MidiSource {
        id: MidiSourceId::new(),
        name: name.to_owned(),
        length_ticks,
        notes: notes.iter().map(|note| (note.id, note.clone())).collect(),
        cc_lanes: Vec::new(),
        swing: 0,
        classic: None,
    };

    let clip = Clip {
        id: ClipId::new(),
        track_id: track,
        start_tick,
        length_ticks,
        content_offset_ticks: 0,
        // ⚠ **Not looping.** A take is a performance, and a performance that
        // repeated itself the moment it was recorded would be a surprise nobody
        // asked for.
        loop_enabled: false,
        fade_in: wavelyne_project::clip::Fade::default(),
        fade_out: wavelyne_project::clip::Fade::default(),
        gain_db: 0.0,
        color: None,
        name: name.to_owned(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        take_lane: 0,
        // ⚠ **No words**, and a captured MIDI take is the one case where that is
        // certainly right: § F-14's snapshot is the sheet a *vocal* was sung
        // against, and nobody sang this.
        lyric_snapshot: None,
        content: ClipContent::Midi {
            source_id: source.id,
            transpose_semis: 0,
        },
    };

    let count = notes.len();
    Some((wavelyne_project::ops::capture_take(source, clip), count))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine's subticks per tick, so the arithmetic below reads.
    const PER_TICK: u64 = SUBTICKS_PER_TICK;

    fn on(at_ticks: u64, note: u8, velocity: u8) -> CapturedNote {
        CapturedNote {
            at_subtick: at_ticks * PER_TICK,
            message: Message::note_on(note, velocity),
        }
    }

    fn off(at_ticks: u64, note: u8) -> CapturedNote {
        CapturedNote {
            at_subtick: at_ticks * PER_TICK,
            message: Message::NoteOff { note, velocity: 64 },
        }
    }

    /// A TAKE BECOMES NOTES.
    #[test]
    fn an_on_and_an_off_become_one_note() {
        let notes = notes_from(&[on(0, 60, 100), off(480, 60)], 0, 0, AuthorId::new());
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].start_tick, 0);
        assert_eq!(notes[0].length_ticks, 480);
        assert_eq!(notes[0].pitch, 60);
        assert_eq!(notes[0].velocity, 100);
    }

    /// EVERY NOTE KEEPS ITS OWN PLACE.
    ///
    /// The failure this prevents is a take where every note lands on beat one -
    /// which is what a capture that dropped the position would produce. It would
    /// look almost right in a list and be unusable in a piano roll.
    #[test]
    fn a_chord_and_a_melody_keep_their_own_positions() {
        let notes = notes_from(
            &[
                on(0, 60, 100),
                on(0, 64, 100),
                off(240, 60),
                off(240, 64),
                on(480, 67, 90),
                off(960, 67),
            ],
            0,
            0,
            AuthorId::new(),
        );
        let mut placed: Vec<(u64, u8, u64)> = notes
            .iter()
            .map(|note| (note.start_tick, note.pitch, note.length_ticks))
            .collect();
        placed.sort_unstable();
        assert_eq!(placed, vec![(0, 60, 240), (0, 64, 240), (480, 67, 480)]);
    }

    /// A NOTE STILL HELD AT STOP IS KEPT, NOT LOST.
    ///
    /// Most takes end on one. Dropping an unmatched note-on would silently lose
    /// the last chord of nearly every performance, and the producer would see a
    /// take that stopped a bar early for no reason they could name.
    #[test]
    fn a_note_still_held_at_stop_runs_to_the_end_of_the_take() {
        // ⛔⛔ **STOP IS AT BAR 5; THE HELD NOTE STARTS AT BEAT 2.**
        //
        // ▶ **This gate used to assert `>= MIN_LENGTH_TICKS` and passed on a
        // one-tick blip.** `notes_from` took the take's end from the last
        // CAPTURED EVENT, and a held note's own note-on is that event — so
        // every note held at Stop was one tick long and the gate agreed. ⚠ It
        // asserts the real length now, and `until_subtick` is why there is one.
        let stop = 1_920 * PER_TICK;
        let notes = notes_from(
            &[on(0, 60, 100), off(240, 60), on(480, 67, 100)],
            0,
            stop,
            AuthorId::new(),
        );
        assert_eq!(notes.len(), 2, "the held note was dropped");
        let held = notes
            .iter()
            .find(|note| note.pitch == 67)
            .expect("the held note is there");
        assert_eq!(
            held.length_ticks,
            1_920 - 480,
            "a note held until Stop did not run to Stop"
        );
        assert!(
            held.length_ticks > MIN_LENGTH_TICKS,
            "the held note collapsed to the minimum, which is the defect this gate exists for"
        );
    }

    /// A RETRIGGER IS TWO NOTES, NOT ONE LONG ONE.
    ///
    /// A keyboard retriggered faster than its release sends a second note-on
    /// before the first note-off. Ignoring it merges the two and loses the
    /// rhythm, which is exactly the part a producer recorded.
    #[test]
    fn a_pitch_struck_twice_becomes_two_notes() {
        let notes = notes_from(
            &[on(0, 60, 100), on(240, 60, 110), off(480, 60)],
            0,
            0,
            AuthorId::new(),
        );
        assert_eq!(notes.len(), 2, "the retrigger was merged into one note");
        let mut starts: Vec<u64> = notes.iter().map(|note| note.start_tick).collect();
        starts.sort_unstable();
        assert_eq!(starts, vec![0, 240]);
    }

    /// ⛔ **VA-2 (488.2): A NOTE CLOSED BY ITS OWN RETRIGGER LETS GO AT THE NEUTRAL.** ▶ The
    /// retrigger closed the first note with a release velocity of 0, while R6-7 keeps "nobody
    /// said" as MIDI's 64 everywhere else (a note-off heard, a note held to the take's end): that
    /// one note's release lane read 0.
    #[test]
    fn a_note_closed_by_its_retrigger_lets_go_at_the_neutral_release() {
        let notes = notes_from(
            &[on(0, 60, 100), on(240, 60, 110), off(480, 60)],
            0,
            0,
            AuthorId::new(),
        );
        let first = notes
            .iter()
            .find(|note| note.start_tick == 0)
            .expect("the first note");
        assert_eq!(
            first.release_velocity, 64,
            "⛔ the note its retrigger closed lets go at {}, not the neutral 64",
            first.release_velocity
        );
    }

    /// A note-off with no note-on belongs to a note that started before
    /// recording did, and must not become a zero-length note apply refuses.
    #[test]
    fn an_orphan_note_off_is_dropped() {
        let notes = notes_from(&[off(240, 60)], 0, 0, AuthorId::new());
        assert!(notes.is_empty());
    }

    /// A note is never zero-length, because apply refuses one.
    #[test]
    fn an_instant_note_still_has_a_length() {
        let notes = notes_from(&[on(0, 60, 100), off(0, 60)], 0, 0, AuthorId::new());
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].length_ticks, MIN_LENGTH_TICKS);
    }

    /// Velocity is never zero, because a velocity of zero IS a note-off.
    #[test]
    fn a_note_recorded_at_zero_velocity_is_still_audible() {
        let notes = notes_from(&[on(0, 60, 0), off(240, 60)], 0, 0, AuthorId::new());
        assert_eq!(notes[0].velocity, 1);
    }

    /// POSITIONS ARE RELATIVE TO WHERE RECORDING BEGAN.
    ///
    /// A take that started at bar 5 must produce a clip whose first note is at
    /// zero - otherwise the clip is placed at bar 5 AND its notes are five bars
    /// in, so the performance lands ten bars late.
    #[test]
    fn a_take_that_started_late_still_begins_at_zero() {
        let from = 1_920 * PER_TICK;
        let notes = notes_from(
            &[
                CapturedNote {
                    at_subtick: from,
                    message: Message::note_on(60, 100),
                },
                CapturedNote {
                    at_subtick: from + 480 * PER_TICK,
                    message: Message::NoteOff {
                        note: 60,
                        velocity: 64,
                    },
                },
            ],
            from,
            from,
            AuthorId::new(),
        );
        assert_eq!(notes[0].start_tick, 0);
        assert_eq!(notes[0].length_ticks, 480);
    }

    /// A project with the lock OFF, so `in_key` is the identity here.
    ///
    /// ⚠ **These cases are about the SHAPE of a take**, not about B5-9 — which
    /// has its own gate. A fixture that locked would make every pitch assertion
    /// below secretly about the scale.
    fn unlocked() -> wavelyne_project::Project {
        wavelyne_project::Project::new(AuthorId::nil(), "Take", 0)
    }

    /// ONE GESTURE, TWO EDITS - the pattern AND the clip.
    ///
    /// Two gestures would be a real defect: undo would remove the clip and leave
    /// the pattern behind, so a producer would need a second undo to finish the
    /// job and would watch their take half-vanish.
    #[test]
    fn a_take_is_one_undoable_operation() {
        let (gesture, kept) = take_gesture(
            &unlocked(),
            &[on(0, 60, 100), off(480, 60)],
            0,
            0,
            0,
            TrackId::new(),
            "Take",
            AuthorId::new(),
        )
        .expect("a take with notes in it makes a gesture");
        assert_eq!(kept, 1);
        assert_eq!(gesture.1.len(), 2, "the take is not one operation");
    }

    /// A TAKE WITH NO NOTES COMMITS NOTHING.
    ///
    /// An empty clip in the arrangement and a line in the ledger for a
    /// performance that did not happen are both worse than nothing. A producer
    /// who armed a track and played nothing has not made an edit.
    #[test]
    fn a_silent_take_is_not_an_edit() {
        assert!(take_gesture(
            &unlocked(),
            &[],
            0,
            0,
            0,
            TrackId::new(),
            "Take",
            AuthorId::new()
        )
        .is_none());
    }

    /// The pattern is at least as long as the notes in it: a shorter one clips
    /// the last note the moment a producer loops it.
    #[test]
    fn the_pattern_is_long_enough_for_what_is_in_it() {
        let (gesture, _) = take_gesture(
            &unlocked(),
            &[on(0, 60, 100), off(1_920, 60)],
            0,
            0,
            0,
            TrackId::new(),
            "Take",
            AuthorId::new(),
        )
        .expect("a take with notes in it makes a gesture");
        // The source edit is first, because the clip names it.
        let wavelyne_project::op::Value::MidiSource(source) = &gesture.1[0].after else {
            panic!("the first edit is not the pattern");
        };
        assert!(source.length_ticks >= 1_920);
        assert_eq!(source.notes.len(), 1);
    }
}
