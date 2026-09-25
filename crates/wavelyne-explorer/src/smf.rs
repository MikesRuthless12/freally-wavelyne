//! ⛔⛔ **STANDARD MIDI FILES, READ BY WAVELYNE AND NOBODY ELSE.**
//!
//! ▶ `build-explorer-prompts.md` § 4A: *"the midi plays with a 'default' sound
//! like in Ableton for midi files."* A `.mid` in the browser has to become
//! notes before it can become a sound, and before EXP-06 nothing in this
//! product could read one — `midir` talks to live MIDI **ports**, not files,
//! and `wavelyne-midiex` was an empty stub.
//!
//! ⛔ **Hand-written rather than a dependency, and the reason is `deny.toml`.**
//! Adding a crate to the graph means widening an allowlist that HANDOFF trap 2
//! is written against, for a format whose reader is two hundred lines. ⚠ It is
//! also the half of a pair: **TASK-097 exports MIDI**, so this module's opposite
//! number is already owed, and one module that reads and writes SMF is one
//! definition of the format rather than two that can disagree.
//!
//! ⚠ **What it deliberately does NOT do.** No SysEx interpretation, no SMPTE
//! division, no format 2. Those are answered with [`SmfError`] rather than
//! guessed at — a preview that plays the wrong notes is worse than one that
//! says it cannot read the file.

use std::collections::HashMap;

/// ⛔ **One sounding note, in seconds from the start of the file.**
///
/// ⚠ **Seconds, not ticks, and the conversion happens once — here.** A caller
/// that received ticks would need the division and every tempo change to do
/// anything with them, and the second caller to work that out would get it
/// subtly wrong. ▶ The playhead rule in TASK-093 (*"the marker must sit over
/// the note being heard, all the way to the end"*) is only checkable against a
/// note whose end is a real time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it sounds.
    pub start: f64,
    /// How long it sounds for. ⚠ Never zero — see [`MIN_NOTE_SECONDS`].
    pub duration: f64,
    /// MIDI key, 0–127.
    pub key: u8,
    /// MIDI velocity, 1–127. ⚠ A zero-velocity note-on is a note-*off* and
    /// never reaches this type.
    pub velocity: u8,
}

impl Note {
    /// When it stops sounding.
    #[must_use]
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
}

/// ⛔ **What a `.mid` turned out to be.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Midi {
    /// Every note in every track, **sorted by start time**.
    ///
    /// ⚠ Tracks are merged deliberately. A preview is one sound; keeping the
    /// tracks apart would only matter to something that could route them, and
    /// nothing in the browser can.
    pub notes: Vec<Note>,
    /// How long the file is, in seconds — the last note's end, or the
    /// end-of-track, whichever is later.
    ///
    /// ⛔ **NOT rounded up to a bar.** ▶ Freally MIDI Master got the preview
    /// playhead wrong twice, and *"drawing to the bar line"* was one of the two
    /// ways. The clip is as long as it is.
    pub seconds: f64,
}

/// Why a `.mid` could not be read.
///
/// ⚠ **Each one is a different sentence**, because "this file is not MIDI" and
/// "this file is MIDI that Wavelyne does not handle" are different things to tell
/// a producer, and a single `None` would make them the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmfError {
    /// No `MThd` at the front — not a Standard MIDI File at all.
    NotMidi,
    /// Ran out of bytes in the middle of something.
    Truncated,
    /// ⛔ SMPTE time division. Wavelyne reads ticks-per-quarter-note only.
    SmpteDivision,
    /// Format 2 — a set of independent patterns rather than one piece.
    UnsupportedFormat(u16),
    /// A division of zero, which no tick can be divided by.
    ZeroDivision,
}

/// ⛔ **The shortest a previewed note may be.**
///
/// ⚠ A note-on immediately followed by its note-off is legal MIDI and is
/// **inaudible** — the envelope never opens. Rather than drop it (a note the
/// file contains and the preview does not play) it is given the smallest
/// duration that makes a sound. ▶ 5 ms is roughly a fast attack; anything less
/// is a click rather than a pitch.
pub const MIN_NOTE_SECONDS: f64 = 0.005;

/// ⛔ **The tempo assumed when a file never states one.**
///
/// ⚠ 120 BPM — 500 000 µs per quarter note — is the MIDI specification's own
/// default, and it is written here as a named constant rather than inline so
/// that a file which *does* state a tempo and a file which does not are visibly
/// taking two different paths.
pub const DEFAULT_MICROS_PER_QUARTER: u32 = 500_000;

/// ⛔ **A bound against a hostile or corrupt file**, not a product limit.
///
/// ⚠ Same distinction, and the same reason, as `MAX_CHAIN_LENGTH` and
/// `MAX_ROOTS_CARRIED`: a `.mid` arrives off a disk the producer pointed at, so
/// it is untrusted input. A file claiming four million notes is four million
/// allocations before anybody hears anything. ▶ The longest real MIDI files in
/// a sample library are a few thousand notes.
pub const MAX_NOTES: usize = 100_000;

/// A cursor over a byte slice that cannot run off the end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn left(&self) -> usize {
        self.bytes.len().saturating_sub(self.at)
    }

    fn u8(&mut self) -> Result<u8, SmfError> {
        let byte = *self.bytes.get(self.at).ok_or(SmfError::Truncated)?;
        self.at += 1;
        Ok(byte)
    }

    fn u16(&mut self) -> Result<u16, SmfError> {
        Ok(u16::from(self.u8()?) << 8 | u16::from(self.u8()?))
    }

    fn u32(&mut self) -> Result<u32, SmfError> {
        Ok(u32::from(self.u16()?) << 16 | u32::from(self.u16()?))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], SmfError> {
        let end = self.at.checked_add(n).ok_or(SmfError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(SmfError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    /// ⛔ **A MIDI variable-length quantity**: seven bits per byte, high bit set
    /// on every byte but the last.
    ///
    /// ⚠ **Bounded at four bytes, which is the specification's own limit.** A
    /// corrupt file of nothing but `0xFF` bytes would otherwise spin this loop
    /// over the whole file and overflow the accumulator on the way.
    fn varint(&mut self) -> Result<u32, SmfError> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let byte = self.u8()?;
            value = (value << 7) | u32::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(SmfError::Truncated)
    }
}

/// ⛔⛔ **READ A STANDARD MIDI FILE INTO NOTES ON A TIMELINE.**
///
/// Formats 0 and 1. ⚠ Format 1's tracks are merged into one stream, because a
/// preview is one sound.
///
/// # Errors
/// [`SmfError`], one variant per reason, so the caller can say which.
pub fn read(bytes: &[u8]) -> Result<Midi, SmfError> {
    let mut file = Reader::new(bytes);

    if file.take(4)? != b"MThd" {
        return Err(SmfError::NotMidi);
    }
    let header_len = file.u32()? as usize;
    // ⚠ The header is six bytes today and the specification says to skip any
    // extra rather than refuse — a longer one is a later revision, not damage.
    let mut header = Reader::new(file.take(header_len)?);
    let format = header.u16()?;
    let _tracks = header.u16()?;
    let division = header.u16()?;

    if format > 1 {
        return Err(SmfError::UnsupportedFormat(format));
    }
    // ⛔ **The top bit is the SMPTE flag.** Ticks-per-quarter and frames-per-
    // second are two different clocks, and reading one as the other gives a file
    // that plays at some unrelated speed rather than one that fails.
    if division & 0x8000 != 0 {
        return Err(SmfError::SmpteDivision);
    }
    if division == 0 {
        return Err(SmfError::ZeroDivision);
    }
    let ticks_per_quarter = f64::from(division);

    // ⛔⛔ **TEMPO IS A PROPERTY OF THE FILE, NOT OF A TRACK.**
    //
    // ⚠ In format 1 the tempo map lives in track 1 and the notes live in the
    // others, so a reader that converted ticks to seconds *as it walked each
    // track* would convert every note in track 2 before it had read the tempo
    // that applies to them. **Every event is collected in TICKS first**, and the
    // whole timeline is converted once, afterwards, against the assembled map.
    let mut tempo_map: Vec<(u64, u32)> = Vec::new();
    let mut events: Vec<(u64, u8, u8, bool)> = Vec::new();
    let mut end_tick: u64 = 0;

    while file.left() >= 8 {
        let kind = file.take(4)?;
        let len = file.u32()? as usize;
        let chunk = file.take(len.min(file.left()))?;
        // ⚠ **An unknown chunk is skipped, not refused.** The specification
        // says so, and files in the wild carry vendor chunks.
        if kind != b"MTrk" {
            continue;
        }
        read_track(chunk, &mut tempo_map, &mut events, &mut end_tick)?;
        if events.len() > MAX_NOTES * 2 {
            return Err(SmfError::Truncated);
        }
    }

    tempo_map.sort_by_key(|(tick, _)| *tick);
    events.sort_by_key(|(tick, _, _, _)| *tick);

    let notes = pair_notes(&events, &tempo_map, ticks_per_quarter);
    let last_note = notes.iter().map(Note::end).fold(0.0_f64, f64::max);
    let seconds = seconds_at(end_tick, &tempo_map, ticks_per_quarter).max(last_note);

    Ok(Midi { notes, seconds })
}

/// Walks one `MTrk`, collecting note events and tempo changes **in ticks**.
fn read_track(
    chunk: &[u8],
    tempo_map: &mut Vec<(u64, u32)>,
    events: &mut Vec<(u64, u8, u8, bool)>,
    end_tick: &mut u64,
) -> Result<(), SmfError> {
    let mut track = Reader::new(chunk);
    let mut tick: u64 = 0;
    // ⛔ **Running status: a MIDI event may omit its status byte** and mean the
    // previous one. A reader that does not carry it reads the first data byte
    // as a status and desynchronises for the rest of the track — which is the
    // single most common way a hand-written SMF reader is wrong.
    let mut status: u8 = 0;

    while track.left() > 0 {
        tick += u64::from(track.varint()?);
        let mut byte = track.u8()?;
        if byte & 0x80 == 0 {
            // ⚠ A data byte where a status was expected: running status. Put it
            // back and reuse the last one.
            track.at -= 1;
            if status == 0 {
                return Err(SmfError::Truncated);
            }
            byte = status;
        } else if byte < 0xF0 {
            // ⚠ System messages (`0xF0`+) CLEAR running status rather than
            // becoming it.
            status = byte;
        }

        match byte {
            0xFF => {
                let meta = track.u8()?;
                let len = track.varint()? as usize;
                let data = track.take(len)?;
                match meta {
                    // Set Tempo — three bytes of microseconds per quarter note.
                    0x51 if data.len() == 3 => {
                        let micros =
                            u32::from(data[0]) << 16 | u32::from(data[1]) << 8 | u32::from(data[2]);
                        if micros > 0 {
                            tempo_map.push((tick, micros));
                        }
                    }
                    // End of Track.
                    0x2F => {
                        *end_tick = (*end_tick).max(tick);
                        return Ok(());
                    }
                    _ => {}
                }
                status = 0;
            }
            0xF0 | 0xF7 => {
                let len = track.varint()? as usize;
                let _ = track.take(len)?;
                status = 0;
            }
            _ => {
                let message = byte & 0xF0;
                let first = track.u8()?;
                // ⚠ Program change and channel pressure carry ONE data byte;
                // everything else carries two. Reading two for those two
                // messages is the other classic desynchronisation.
                let second = if message == 0xC0 || message == 0xD0 {
                    0
                } else {
                    track.u8()?
                };
                match message {
                    0x90 => {
                        // ⛔ **A note-on with velocity zero IS a note-off**, and
                        // most files in the wild are written that way rather
                        // than with `0x80`. Treating it as an on leaves every
                        // note sounding for ever.
                        events.push((tick, first & 0x7F, second & 0x7F, second > 0));
                    }
                    0x80 => events.push((tick, first & 0x7F, 0, false)),
                    _ => {}
                }
            }
        }
    }
    *end_tick = (*end_tick).max(tick);
    Ok(())
}

/// ⛔ **Pairs note-ons with their note-offs**, in tick order, converting to
/// seconds against the tempo map.
///
/// ⚠ **A stack per key, not one open note per key.** The same key can be struck
/// again before the first is released — a sustained pedal chord, or two merged
/// tracks playing in unison — and keeping one slot makes the second on discard
/// the first, so a note that sounded never appears.
fn pair_notes(
    events: &[(u64, u8, u8, bool)],
    tempo_map: &[(u64, u32)],
    ticks_per_quarter: f64,
) -> Vec<Note> {
    let mut open: HashMap<u8, Vec<(u64, u8)>> = HashMap::new();
    let mut notes: Vec<Note> = Vec::new();

    for &(tick, key, velocity, on) in events {
        if on {
            open.entry(key).or_default().push((tick, velocity));
        } else if let Some(stack) = open.get_mut(&key) {
            // ⚠ **First in, first out.** A note-off releases the OLDEST sounding
            // copy of that key, which is what a synthesiser does.
            if !stack.is_empty() {
                let (start_tick, started_at) = stack.remove(0);
                notes.push(note_between(
                    start_tick,
                    tick,
                    key,
                    started_at,
                    tempo_map,
                    ticks_per_quarter,
                ));
            }
        }
        if notes.len() >= MAX_NOTES {
            break;
        }
    }

    // ⛔ **A note-on with no note-off still sounds.** Files are written this way
    // by accident and by hardware that lost a message; dropping them would make
    // a preview silent for a file a producer can hear elsewhere. It runs to the
    // end of the last thing that happened.
    let last = events.last().map_or(0, |&(tick, _, _, _)| tick);
    let mut dangling: Vec<(u8, u64, u8)> = open
        .into_iter()
        .flat_map(|(key, stack)| stack.into_iter().map(move |(tick, vel)| (key, tick, vel)))
        .collect();
    dangling.sort_unstable();
    for (key, start_tick, velocity) in dangling {
        if notes.len() >= MAX_NOTES {
            break;
        }
        notes.push(note_between(
            start_tick,
            last.max(start_tick),
            key,
            velocity,
            tempo_map,
            ticks_per_quarter,
        ));
    }

    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.key.cmp(&b.key)));
    notes
}

fn note_between(
    from: u64,
    to: u64,
    key: u8,
    velocity: u8,
    tempo_map: &[(u64, u32)],
    ticks_per_quarter: f64,
) -> Note {
    let start = seconds_at(from, tempo_map, ticks_per_quarter);
    let end = seconds_at(to, tempo_map, ticks_per_quarter);
    Note {
        start,
        duration: (end - start).max(MIN_NOTE_SECONDS),
        key,
        // ⚠ Clamped to 1: a note that reached here had a non-zero velocity, and
        // a 0 would be silence for a note the file says sounds.
        velocity: velocity.max(1),
    }
}

/// ⛔⛔ **A TICK IN SECONDS, ACROSS EVERY TEMPO CHANGE BEFORE IT.**
///
/// ▶ **Not `tick * micros_per_tick`.** A file with a tempo change halfway
/// through has two rates, and multiplying by either one puts every note after
/// the change in the wrong place — increasingly wrong the further in it is.
/// This walks the map and accumulates the time each segment actually took.
fn seconds_at(tick: u64, tempo_map: &[(u64, u32)], ticks_per_quarter: f64) -> f64 {
    let mut seconds = 0.0_f64;
    let mut at: u64 = 0;
    let mut micros = DEFAULT_MICROS_PER_QUARTER;

    for &(change_tick, next_micros) in tempo_map {
        if change_tick >= tick {
            break;
        }
        let span = change_tick.saturating_sub(at);
        seconds += span_seconds(span, micros, ticks_per_quarter);
        at = change_tick;
        micros = next_micros;
    }
    seconds + span_seconds(tick.saturating_sub(at), micros, ticks_per_quarter)
}

fn span_seconds(ticks: u64, micros_per_quarter: u32, ticks_per_quarter: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let ticks = ticks as f64;
    ticks * (f64::from(micros_per_quarter) / 1_000_000.0) / ticks_per_quarter
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A variable-length quantity, as a file would carry it.
    fn varint(mut value: u32) -> Vec<u8> {
        let mut out = vec![u8::try_from(value & 0x7F).expect("7 bits")];
        value >>= 7;
        while value > 0 {
            out.insert(0, u8::try_from((value & 0x7F) | 0x80).expect("7 bits"));
            value >>= 7;
        }
        out
    }

    /// Builds a one-track file at `division` ticks per quarter.
    fn file(division: u16, track: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MThd");
        out.extend_from_slice(&6_u32.to_be_bytes());
        out.extend_from_slice(&0_u16.to_be_bytes()); // format 0
        out.extend_from_slice(&1_u16.to_be_bytes()); // one track
        out.extend_from_slice(&division.to_be_bytes());
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&u32::try_from(track.len()).expect("fits").to_be_bytes());
        out.extend_from_slice(track);
        out
    }

    /// `delta`, then the bytes.
    fn at(delta: u32, bytes: &[u8]) -> Vec<u8> {
        let mut out = varint(delta);
        out.extend_from_slice(bytes);
        out
    }

    const END: [u8; 4] = [0x00, 0xFF, 0x2F, 0x00];

    #[test]
    fn a_note_on_and_its_note_off_become_one_note() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 1);
        let note = midi.notes[0];
        assert_eq!(note.key, 60);
        assert_eq!(note.velocity, 100);
        assert!((note.start - 0.0).abs() < 1e-9);
        // ⚠ 480 ticks at 480 per quarter, 120 BPM: one quarter, half a second.
        assert!((note.duration - 0.5).abs() < 1e-9, "{}", note.duration);
    }

    #[test]
    fn a_note_on_with_velocity_zero_is_a_note_off() {
        // ⛔ **The way most files in the wild are written.** Read as an on, the
        // note never ends and the preview drones for ever.
        let mut track = at(0, &[0x90, 64, 90]);
        track.extend(at(240, &[0x90, 64, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(
            midi.notes.len(),
            1,
            "a zero-velocity on did not end the note"
        );
        assert!((midi.notes[0].duration - 0.25).abs() < 1e-9);
    }

    #[test]
    fn running_status_is_carried() {
        // ⛔ **A status byte omitted means the previous one.** Without this the
        // first data byte is read as a status and the track desynchronises —
        // the commonest way a hand-written SMF reader is wrong.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(0, &[62, 100])); // no status byte
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend(at(0, &[62, 0])); // running status again
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 2, "running status dropped a note");
        assert_eq!(midi.notes[0].key, 60);
        assert_eq!(midi.notes[1].key, 62);
    }

    #[test]
    fn a_program_change_carries_one_data_byte_not_two() {
        // ⚠ The other classic desynchronisation: reading two bytes for a
        // message that has one swallows the next event's delta.
        let mut track = at(0, &[0xC0, 5]);
        track.extend(at(0, &[0x90, 60, 100]));
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 1);
        assert_eq!(midi.notes[0].key, 60);
    }

    #[test]
    fn the_same_key_struck_twice_before_release_gives_two_notes() {
        // ⛔ **One open slot per key loses the first strike.** A sustained
        // chord, or two merged tracks in unison, is exactly this shape.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(120, &[0x90, 60, 80]));
        track.extend(at(120, &[0x80, 60, 0]));
        track.extend(at(240, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 2, "a re-struck key lost a note");
    }

    #[test]
    fn a_tempo_change_moves_every_note_after_it() {
        // ⛔⛔ **The reason ticks are converted once, at the end.** At 120 BPM a
        // quarter is 0.5 s; at 240 BPM it is 0.25 s. A note two quarters in,
        // with the change at one quarter, starts at 0.75 s — NOT 1.0 s (one
        // rate) and not 0.5 s (the other).
        let mut track = at(0, &[0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]); // 120 BPM
        track.extend(at(480, &[0xFF, 0x51, 0x03, 0x03, 0xD0, 0x90])); // 240 BPM
        track.extend(at(480, &[0x90, 60, 100]));
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 1);
        assert!(
            (midi.notes[0].start - 0.75).abs() < 1e-6,
            "started at {} rather than 0.75",
            midi.notes[0].start
        );
        assert!((midi.notes[0].duration - 0.25).abs() < 1e-6);
    }

    #[test]
    fn a_file_with_no_tempo_plays_at_120() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert!((midi.notes[0].duration - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_note_that_is_never_released_still_sounds() {
        // ⚠ Files are written this way by accident. Dropping the note would
        // make the preview silent for a file a producer can hear elsewhere.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(960, &[0x90, 67, 100]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 2);
        assert!(midi.notes.iter().all(|n| n.duration >= MIN_NOTE_SECONDS));
    }

    #[test]
    fn a_zero_length_note_is_given_the_shortest_audible_duration() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(0, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert_eq!(midi.notes.len(), 1);
        assert!(
            (midi.notes[0].duration - MIN_NOTE_SECONDS).abs() < 1e-12,
            "an instantaneous note is inaudible rather than short"
        );
    }

    #[test]
    fn the_length_is_the_music_and_not_the_bar_line() {
        // ⛔ **Freally MIDI Master got the playhead wrong twice**, and drawing
        // to the bar line was one of them. A file whose last note ends a
        // quaver into the bar is that long.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend(at(240, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        assert!(
            (midi.seconds - 0.25).abs() < 1e-9,
            "the file is {} long, not the 0.25 s of music in it",
            midi.seconds
        );
    }

    #[test]
    fn two_tracks_merge_and_the_tempo_in_track_one_applies_to_track_two() {
        // ⛔⛔ **THE FORMAT 1 TRAP.** The tempo map lives in track 1 and the
        // notes in track 2, so a reader converting ticks as it walks each track
        // converts every note before it has read the tempo that applies.
        let mut header = Vec::new();
        header.extend_from_slice(b"MThd");
        header.extend_from_slice(&6_u32.to_be_bytes());
        header.extend_from_slice(&1_u16.to_be_bytes()); // format 1
        header.extend_from_slice(&2_u16.to_be_bytes());
        header.extend_from_slice(&480_u16.to_be_bytes());

        let mut tempo_track = at(0, &[0xFF, 0x51, 0x03, 0x03, 0xD0, 0x90]); // 240 BPM
        tempo_track.extend_from_slice(&END);

        let mut note_track = at(0, &[0x90, 60, 100]);
        note_track.extend(at(480, &[0x80, 60, 0]));
        note_track.extend_from_slice(&END);

        let mut bytes = header;
        for track in [tempo_track, note_track] {
            bytes.extend_from_slice(b"MTrk");
            bytes.extend_from_slice(&u32::try_from(track.len()).expect("fits").to_be_bytes());
            bytes.extend_from_slice(&track);
        }

        let midi = read(&bytes).expect("read");

        assert_eq!(midi.notes.len(), 1);
        assert!(
            (midi.notes[0].duration - 0.25).abs() < 1e-9,
            "track 2's note was timed at {} — track 1's tempo did not reach it",
            midi.notes[0].duration
        );
    }

    #[test]
    fn notes_come_back_in_time_order() {
        let mut track = at(0, &[0x90, 72, 100]);
        track.extend(at(480, &[0x80, 72, 0]));
        track.extend(at(0, &[0x90, 60, 100]));
        track.extend(at(480, &[0x80, 60, 0]));
        track.extend_from_slice(&END);

        let midi = read(&file(480, &track)).expect("read");

        let starts: Vec<f64> = midi.notes.iter().map(|n| n.start).collect();
        let mut sorted = starts.clone();
        sorted.sort_by(f64::total_cmp);
        assert_eq!(starts, sorted);
    }

    // ── What it refuses, and each refusal is its own sentence ──────────────

    #[test]
    fn something_that_is_not_midi_is_refused_as_not_midi() {
        assert_eq!(read(b"RIFF....WAVEfmt "), Err(SmfError::NotMidi));
        assert_eq!(read(&[]), Err(SmfError::Truncated));
    }

    #[test]
    fn smpte_division_is_refused_rather_than_read_as_ticks() {
        // ⛔ Reading frames-per-second as ticks-per-quarter gives a file that
        // plays at some unrelated speed rather than one that fails.
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend_from_slice(&END);
        assert_eq!(read(&file(0xE728, &track)), Err(SmfError::SmpteDivision));
    }

    #[test]
    fn format_two_is_refused_by_name() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6_u32.to_be_bytes());
        bytes.extend_from_slice(&2_u16.to_be_bytes());
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.extend_from_slice(&480_u16.to_be_bytes());
        assert_eq!(read(&bytes), Err(SmfError::UnsupportedFormat(2)));
    }

    #[test]
    fn a_division_of_zero_is_refused_rather_than_dividing_by_it() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend_from_slice(&END);
        assert_eq!(read(&file(0, &track)), Err(SmfError::ZeroDivision));
    }

    #[test]
    fn a_truncated_file_is_refused_rather_than_panicking() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend_from_slice(&END);
        let whole = file(480, &track);
        // ⚠ Every prefix of a real file, because "it does not panic" is a claim
        // about all of them and a single hand-picked cut proves one.
        for cut in 0..whole.len() {
            let _ = read(&whole[..cut]);
        }
    }

    #[test]
    fn a_varint_of_nothing_but_continuation_bytes_terminates() {
        // ⛔ A corrupt file of `0xFF` bytes would otherwise spin the varint loop
        // over the whole file and overflow the accumulator on the way.
        let track = vec![0xFF_u8; 64];
        let _ = read(&file(480, &track));
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ THE WRITER — TASK-125, § F-29
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **One note on its way OUT, in ticks.**
///
/// ⚠ **Ticks, and the asymmetry with [`Note`] is deliberate.** The reader
/// converts to seconds once because a preview needs a time; the writer takes
/// ticks because the project stores ticks, and converting to seconds and back
/// would put a rounding error into a file format that does not need one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutNote {
    /// Where it starts, in ticks from the start of the song.
    pub start_tick: u64,
    /// How long it lasts, in ticks.
    pub length_ticks: u64,
    /// MIDI pitch, 0–127.
    pub pitch: u8,
    /// Velocity, 1–127. ⚠ Zero would be a note-off in disguise.
    pub velocity: u8,
}

/// One part of the song — a named MIDI track.
#[derive(Clone, Debug, Default)]
pub struct OutTrack {
    /// What the producer calls it. Written as a track-name meta event.
    pub name: String,
    /// Its notes. ⚠ Need not be sorted; [`write`] sorts.
    pub notes: Vec<OutNote>,
}

/// ⛔ **A whole song, ready to be written as a type-1 file.**
#[derive(Clone, Debug, Default)]
pub struct OutSong {
    /// Ticks per quarter note. ⚠ The project's own, so nothing is re-quantised.
    pub ppq: u16,
    /// Tempo changes, as `(tick, bpm)`. A song with none is written at 120.
    pub tempo: Vec<(u64, f64)>,
    /// Time-signature changes, as `(tick, numerator, denominator)`.
    pub time_sig: Vec<(u64, u8, u8)>,
    /// One entry per part.
    pub tracks: Vec<OutTrack>,
}

/// A variable-length quantity, as SMF stores every delta time.
fn push_varlen(out: &mut Vec<u8>, mut value: u32) {
    let mut buffer = [0_u8; 5];
    let mut count = 0;
    loop {
        buffer[count] = u8::try_from(value & 0x7F).unwrap_or(0);
        count += 1;
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    // ⚠ Written most-significant first with the continuation bit on every byte
    // but the last, which is why it is collected backwards and then reversed.
    for index in (0..count).rev() {
        let last = index == 0;
        out.push(if last {
            buffer[index]
        } else {
            buffer[index] | 0x80
        });
    }
}

/// Wraps a run of events in a chunk with its length.
fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_be_bytes());
    out.extend_from_slice(body);
}

/// The gap since the last event, advancing the cursor.
fn delta(tick: u64, last: &mut u64) -> u32 {
    let gap = tick.saturating_sub(*last);
    *last = tick;
    u32::try_from(gap).unwrap_or(u32::MAX)
}

/// ⛔ **Writes a type-1 Standard MIDI File.**
///
/// ▶ **Format 1, and that is the whole point of § F-29's `midi/` folder.**
/// Format 0 flattens every part onto one track, which is exactly the information
/// a collaborator opening this in another DAW needs kept: *"one per MIDI track"*.
/// Track 0 carries the tempo map and nothing else, as the format requires.
///
/// ⚠ **The tempo map is written once, on track 0.** A tempo event on a note
/// track is legal and ignored by roughly half the DAWs that will open this.
#[must_use]
pub fn write(song: &OutSong) -> Vec<u8> {
    let ppq = if song.ppq == 0 { 960 } else { song.ppq };
    let mut out = Vec::new();

    // ⚠ Track 0 is the tempo map, so the count is parts plus one.
    let tracks = u16::try_from(song.tracks.len().saturating_add(1)).unwrap_or(u16::MAX);
    let mut header = Vec::with_capacity(6);
    header.extend_from_slice(&1_u16.to_be_bytes());
    header.extend_from_slice(&tracks.to_be_bytes());
    header.extend_from_slice(&ppq.to_be_bytes());
    push_chunk(&mut out, b"MThd", &header);

    push_chunk(&mut out, b"MTrk", &tempo_track(song));
    for track in &song.tracks {
        push_chunk(&mut out, b"MTrk", &note_track(track));
    }
    out
}

/// Track 0: the tempo map and the time signatures.
fn tempo_track(song: &OutSong) -> Vec<u8> {
    let mut events: Vec<(u64, Vec<u8>)> = Vec::new();

    // ⚠ A song with no tempo mark is written at 120, which is what every DAW
    // assumes for a file that omits one. Writing nothing would be legal and
    // would leave the reader guessing.
    let tempo = if song.tempo.is_empty() {
        vec![(0_u64, 120.0_f64)]
    } else {
        song.tempo.clone()
    };
    for (tick, bpm) in tempo {
        // ⛔ Microseconds per quarter note, which is what the format stores —
        // never BPM. A bpm at or below zero would divide badly, so it is clamped
        // to something a file can actually hold.
        let safe = if bpm.is_finite() && bpm > 1.0 {
            bpm
        } else {
            120.0
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let micros = (60_000_000.0 / safe) as u32;
        let bytes = micros.to_be_bytes();
        events.push((tick, vec![0xFF, 0x51, 0x03, bytes[1], bytes[2], bytes[3]]));
    }
    for &(tick, numerator, denominator) in &song.time_sig {
        // ⛔ The denominator is stored as a POWER OF TWO, not the number itself.
        // A 4 becomes 2 and an 8 becomes 3; writing the number is the classic
        // error and produces a file that reads as 4/4 whatever was meant.
        let power = match denominator {
            1 => 0,
            2 => 1,
            8 => 3,
            16 => 4,
            32 => 5,
            _ => 2,
        };
        events.push((tick, vec![0xFF, 0x58, 0x04, numerator.max(1), power, 24, 8]));
    }
    events.sort_by_key(|(tick, _)| *tick);

    let mut body = Vec::new();
    let mut last = 0_u64;
    for (tick, bytes) in events {
        push_varlen(&mut body, delta(tick, &mut last));
        body.extend_from_slice(&bytes);
    }
    body.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
    body
}

/// One part's notes, as note-on and note-off pairs.
fn note_track(track: &OutTrack) -> Vec<u8> {
    let mut body = Vec::new();

    if !track.name.is_empty() {
        let name = track.name.as_bytes();
        let len = name.len().min(127);
        body.extend_from_slice(&[0x00, 0xFF, 0x03]);
        push_varlen(&mut body, u32::try_from(len).unwrap_or(0));
        body.extend_from_slice(&name[..len]);
    }

    // ⛔ **Every edge, sorted, rather than note after note.** A track written as
    // on-off-on-off per note is wrong the moment two notes overlap — which is
    // every chord — because the second note's on would land after the first
    // note's off in file order regardless of when it is actually played.
    let mut edges: Vec<(u64, u8, u8, u8)> = Vec::new();
    for note in &track.notes {
        let pitch = note.pitch.min(127);
        let velocity = note.velocity.clamp(1, 127);
        edges.push((note.start_tick, 0x90, pitch, velocity));
        edges.push((
            note.start_tick.saturating_add(note.length_ticks.max(1)),
            0x80,
            pitch,
            0,
        ));
    }
    // ⚠ Note-offs before note-ons at the same tick, so a repeated pitch is
    // released before it is struck again — otherwise the second strike is
    // silenced by the first note's off.
    //
    // ⛔⛔ CRAPP6 — **ASCENDING by status, and the comment above was always the
    // intent.** `0x80 < 0x90`, so the off sorts first; the old `b.1.cmp(&a.1)`
    // was DESCENDING and wrote every on first. Our own reader pairs a second on
    // as a new note, so the round-trip test passed — and every other DAW, which
    // pairs an off with the latest on, silenced each repeated note at birth.
    edges.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut last = 0_u64;
    for (tick, status, pitch, velocity) in edges {
        push_varlen(&mut body, delta(tick, &mut last));
        body.extend_from_slice(&[status, pitch, velocity]);
    }
    body.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
    body
}

#[cfg(test)]
mod writer_tests {
    use super::*;

    fn song() -> OutSong {
        OutSong {
            ppq: 480,
            tempo: vec![(0, 174.0)],
            time_sig: vec![(0, 7, 8)],
            tracks: vec![OutTrack {
                name: "Bass".to_owned(),
                notes: vec![
                    OutNote {
                        start_tick: 0,
                        length_ticks: 480,
                        pitch: 36,
                        velocity: 100,
                    },
                    OutNote {
                        start_tick: 480,
                        length_ticks: 240,
                        pitch: 43,
                        velocity: 80,
                    },
                ],
            }],
        }
    }

    #[test]
    fn what_is_written_reads_back_as_the_same_notes() {
        // ⛔⛔ THE GATE THAT MAKES ONE MODULE ONE DEFINITION. The reader in this
        // file is what a producer's DAW stands in for, and a writer nobody reads
        // back is a writer that can be confidently wrong about the format.
        let bytes = write(&song());
        let read_back = read(&bytes).expect("what we wrote is a MIDI file we can read");
        assert_eq!(
            read_back.notes.len(),
            2,
            "the notes did not survive the round trip"
        );
        assert_eq!(read_back.notes[0].key, 36);
        assert_eq!(read_back.notes[1].key, 43);
        // ⚠ At 174 BPM a 480-tick quarter is ~0.345 s. The point is not the exact
        // figure but that the TEMPO reached the file: a writer that dropped the
        // tempo event would read back at 120 and this would be ~0.5 s.
        let quarter = 60.0 / 174.0;
        assert!(
            (read_back.notes[1].start - quarter).abs() < 0.01,
            "the second note landed at {} s, not {quarter} s — the tempo did not reach the file",
            read_back.notes[1].start
        );
    }

    #[test]
    fn a_chord_does_not_silence_itself() {
        // ⛔ THE OVERLAP BUG THIS WRITER IS SORTED TO AVOID. Three notes struck
        // together and released together must all survive; a writer emitting
        // on-off per note in turn would interleave them wrongly.
        let chord = OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![],
            tracks: vec![OutTrack {
                name: "Keys".to_owned(),
                notes: vec![
                    OutNote {
                        start_tick: 0,
                        length_ticks: 960,
                        pitch: 60,
                        velocity: 90,
                    },
                    OutNote {
                        start_tick: 0,
                        length_ticks: 960,
                        pitch: 64,
                        velocity: 90,
                    },
                    OutNote {
                        start_tick: 0,
                        length_ticks: 960,
                        pitch: 67,
                        velocity: 90,
                    },
                ],
            }],
        };
        let read_back = read(&write(&chord)).expect("a chord is readable");
        assert_eq!(
            read_back.notes.len(),
            3,
            "the chord lost notes in the round trip"
        );
        let mut pitches: Vec<u8> = read_back.notes.iter().map(|n| n.key).collect();
        pitches.sort_unstable();
        assert_eq!(pitches, vec![60, 64, 67]);
    }

    #[test]
    fn a_repeated_pitch_is_released_before_it_is_struck_again() {
        // ⛔ Two notes on the same pitch, back to back. If the note-off for the
        // first is written AFTER the note-on for the second, the second is
        // silenced instantly and a DAW shows one note where there were two.
        let repeated = OutSong {
            ppq: 480,
            tempo: vec![(0, 120.0)],
            time_sig: vec![],
            tracks: vec![OutTrack {
                name: "Hat".to_owned(),
                notes: vec![
                    OutNote {
                        start_tick: 0,
                        length_ticks: 480,
                        pitch: 42,
                        velocity: 100,
                    },
                    OutNote {
                        start_tick: 480,
                        length_ticks: 480,
                        pitch: 42,
                        velocity: 100,
                    },
                ],
            }],
        };
        let bytes = write(&repeated);
        let read_back = read(&bytes).expect("readable");
        assert_eq!(
            read_back.notes.len(),
            2,
            "a repeated pitch collapsed to one note"
        );

        // ⛔⛔ **CRAPP6 — AND IN THE FILE, NOT JUST THROUGH OUR OWN READER.** The
        // count above passes whatever the order, because `read` pairs a second
        // on as a new note. Another DAW pairs the OFF with the most recent on,
        // so an on-before-off at tick 480 is a second note killed at birth.
        let off = [0x80, 42, 0];
        let on = [0x90, 42, 100];
        let at = |needle: [u8; 3], nth: usize| {
            bytes
                .windows(3)
                .enumerate()
                .filter(|(_, window)| *window == needle)
                .nth(nth)
                .map(|(at, _)| at)
                .expect("the event is in the file")
        };
        assert!(
            at(off, 0) < at(on, 1),
            "⛔ the second strike was written before the first note's release — \
             another DAW silences it the instant it starts"
        );
    }

    #[test]
    fn it_is_a_type_one_file_with_a_track_per_part_plus_the_tempo_map() {
        // ⛔ Format 1, not 0. Format 0 flattens the parts, which is the one thing
        // § F-29's midi/ folder exists to keep apart.
        let two_parts = OutSong {
            ppq: 960,
            tempo: vec![(0, 90.0)],
            time_sig: vec![],
            tracks: vec![
                OutTrack {
                    name: "Drums".to_owned(),
                    notes: vec![],
                },
                OutTrack {
                    name: "Bass".to_owned(),
                    notes: vec![],
                },
            ],
        };
        let bytes = write(&two_parts);
        assert_eq!(&bytes[0..4], b"MThd");
        assert_eq!(
            u16::from_be_bytes([bytes[8], bytes[9]]),
            1,
            "not a type-1 file"
        );
        assert_eq!(
            u16::from_be_bytes([bytes[10], bytes[11]]),
            3,
            "two parts should be three tracks — the tempo map is track 0"
        );
        assert_eq!(
            u16::from_be_bytes([bytes[12], bytes[13]]),
            960,
            "the division was not kept"
        );
    }

    #[test]
    fn a_long_gap_survives_the_variable_length_encoding() {
        // ⛔ A delta over 127 needs more than one byte, and a varlen writer that
        // truncated would put the note in the wrong bar. Two whole minutes at
        // 960 ppq and 120 BPM is far past every byte boundary that matters.
        let far = OutSong {
            ppq: 960,
            tempo: vec![(0, 120.0)],
            time_sig: vec![],
            tracks: vec![OutTrack {
                name: "Late".to_owned(),
                notes: vec![OutNote {
                    start_tick: 960 * 240,
                    length_ticks: 960,
                    pitch: 60,
                    velocity: 100,
                }],
            }],
        };
        let read_back = read(&write(&far)).expect("readable");
        assert_eq!(read_back.notes.len(), 1);
        assert!(
            (read_back.notes[0].start - 120.0).abs() < 0.05,
            "the late note landed at {} s rather than 120 s",
            read_back.notes[0].start
        );
    }
}
