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

use std::collections::{HashMap, VecDeque};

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

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ A WHOLE SONG, TRACK BY TRACK, IN TICKS — TASK-361C
// ─────────────────────────────────────────────────────────────────────────────
//
// ▶ Owner, 2026-10-28: Song Mode's song is **dragged onto the arrangement** as
// tracks and sections. [`Midi`] cannot carry that — it merges every track into
// one stream of seconds, which is right for a preview and is exactly the
// information a song drop needs kept apart. ⛔ **So this is a second READING of
// the same file, not a second reader**: [`read_song`] walks the bytes with the
// same `Reader`, the same running status, the same note pairing and the same
// hostile bounds as [`read`], and answers in TICKS, track by track, with the
// meta events a song is made of.
//
// ⚠ **Ticks, not seconds, and the asymmetry with [`Note`] is deliberate.** A
// song brings its own tempo map into the project, and ticks are the project's
// truth (`wavelyne_project::timeline`); converting to seconds here and back
// again there would put a rounding error into every note of every part.

/// ⛔ **One note in a song, in the file's own ticks.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickNote {
    /// Where it starts, in ticks from the start of the file.
    pub start_tick: u64,
    /// How long it lasts, in ticks. ⚠ **May be zero** — a note-on with its
    /// note-off on the same tick is legal MIDI. The floor is the caller's,
    /// because only the caller knows what one tick is worth on its grid.
    pub length_ticks: u64,
    /// MIDI key, 0–127.
    pub key: u8,
    /// MIDI velocity, 1–127.
    pub velocity: u8,
    /// The channel its note-on was sent on, 0–15.
    pub channel: u8,
}

/// One controller message (`Bn cc vv`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controller {
    /// When it was sent.
    pub tick: u64,
    /// Which channel, 0–15.
    pub channel: u8,
    /// Which controller, 0–127.
    pub controller: u8,
    /// Its value, 0–127.
    pub value: u8,
}

/// One Set Tempo meta event (`FF 51`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TempoChange {
    /// Where it takes effect.
    pub tick: u64,
    /// ⚠ **What the file stores: microseconds per quarter note, never BPM.**
    pub micros_per_quarter: u32,
}

impl TempoChange {
    /// The same tempo in beats per minute.
    #[must_use]
    pub fn bpm(&self) -> f64 {
        60_000_000.0 / f64::from(self.micros_per_quarter.max(1))
    }
}

/// One Time Signature meta event (`FF 58`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metre {
    /// Where it takes effect.
    pub tick: u64,
    /// Beats per bar.
    pub numerator: u8,
    /// ⛔ **The beat itself — 4, 8, 16 — not the power of two the file
    /// stores.** Converted here, once; a reader that handed the power on would
    /// have every caller learn the format's one surprising field.
    pub denominator: u8,
}

/// One Marker meta event (`FF 06`) — what a DAW draws on its ruler, and what
/// Song Mode writes at every section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerAt {
    /// Where it sits.
    pub tick: u64,
    /// What it says. ⚠ Read leniently as UTF-8: a marker in another encoding
    /// is still a marker at a place, and a lost accent is better than a lost
    /// section.
    pub text: String,
}

/// One Sequencer-Specific meta event (`FF 7F`), kept whole.
///
/// ⚠ **Its bytes are not interpreted here.** The format says only that a
/// reader skips one it does not recognise; what is inside belongs to whoever
/// wrote it, and the one this product reads (TASK-361D's preset carrier) is
/// decoded where it is used, in `wavelyne_app::smf_import`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequencerSpecific {
    /// When it was sent.
    pub tick: u64,
    /// Everything after the length.
    pub payload: Vec<u8>,
}

/// ⛔ **One `MTrk` of a song**, kept apart from the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongTrack {
    /// Its first Track Name (`FF 03`), if it has one.
    pub name: Option<String>,
    /// Its notes, paired exactly as [`read`] pairs them, **sorted by start
    /// tick and then by key**.
    pub notes: Vec<TickNote>,
    /// Its controllers, in the order the file sent them.
    pub controllers: Vec<Controller>,
    /// Its `FF 7F` events, in file order.
    pub sequencer_specific: Vec<SequencerSpecific>,
    /// The tick its End of Track sits on, or its last event's.
    pub end_tick: u64,
}

/// ⛔⛔ **What a `.mid` is, as a song.**
///
/// ⚠ **The tempo map, the metres and the markers are the FILE's**, gathered
/// from every track: format 1 puts them on the conductor track, and a reader
/// that looked for them only there would lose every one a looser writer put
/// elsewhere — the same trap [`read`]'s tempo note describes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Song {
    /// 0 (one track) or 1 (a track per part).
    pub format: u16,
    /// Ticks per quarter note — the file's own division.
    pub ticks_per_quarter: u16,
    /// Every `MTrk`, in file order — the conductor track included.
    pub tracks: Vec<SongTrack>,
    /// ⛔ **Every tempo event, in tick order, none merged.** A ramp is written
    /// in MIDI as a run of consecutive tempo events, and keeping every one is
    /// what lets the file's own timing land unchanged.
    pub tempo: Vec<TempoChange>,
    /// Every time signature, in tick order.
    pub metres: Vec<Metre>,
    /// Every marker, in tick order (file order within a tick).
    pub markers: Vec<MarkerAt>,
    /// The last tick anything in the file happens on.
    pub end_tick: u64,
}

impl Song {
    /// The tracks that play something, each with its place in
    /// [`Self::tracks`] — what becomes a track on the arrangement
    /// (`wavelyne_app::smf_import::shape`). ⚠ The conductor track has no
    /// notes and is not one.
    pub fn parts(&self) -> impl Iterator<Item = (usize, &SongTrack)> {
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| !track.notes.is_empty())
    }
}

/// ⛔⛔ **READ A STANDARD MIDI FILE AS A SONG: TRACK BY TRACK, IN TICKS.**
///
/// Formats 0 and 1, refused exactly as [`read`] refuses — the two share every
/// step from the header to the note pairing.
///
/// # Errors
/// [`SmfError`], one variant per reason.
pub fn read_song(bytes: &[u8]) -> Result<Song, SmfError> {
    let (mut file, format, division) = header(bytes)?;

    let mut song = Song {
        format,
        ticks_per_quarter: division,
        ..Song::default()
    };
    // ⛔ **The same hostile bounds [`read`] keeps**, counted across every
    // track AS each is walked — and on everything only this reading collects.
    // See [`MAX_EVENTS`].
    let mut counts = Counts::default();

    while let Some(chunk) = next_track(&mut file)? {
        // ⛔ Asked before the track is walked, so the one past the bound is
        // never kept — see [`MAX_TRACKS`].
        if song.tracks.len() >= MAX_TRACKS {
            return Err(SmfError::Truncated);
        }
        let walked = read_track(chunk, Detail::Song, &mut counts)?;

        song.tempo
            .extend(walked.tempo.iter().map(|&(tick, micros)| TempoChange {
                tick,
                micros_per_quarter: micros,
            }));
        song.metres.extend(walked.metres);
        song.markers.extend(walked.markers);
        song.end_tick = song.end_tick.max(walked.end_tick);

        let mut track_edges = walked.edges;
        track_edges.sort_by_key(|edge| edge.tick);
        let mut notes: Vec<TickNote> = pair(&track_edges)
            .into_iter()
            .map(|paired| TickNote {
                start_tick: paired.from,
                length_ticks: paired.to.saturating_sub(paired.from),
                key: paired.key,
                // ⚠ Floored at 1 for the reason `note_between` floors it.
                velocity: paired.velocity.max(1),
                channel: paired.channel,
            })
            .collect();
        notes.sort_by_key(|note| (note.start_tick, note.key));

        song.tracks.push(SongTrack {
            name: walked.name,
            notes,
            controllers: walked.controllers,
            sequencer_specific: walked.sequencer_specific,
            end_tick: walked.end_tick,
        });
    }

    // ⚠ **Stable sorts**, so two events on one tick keep the order the file
    // gave them — which, for two markers on one section's downbeat, is the
    // order the writer meant them read in.
    song.tempo.sort_by_key(|change| change.tick);
    song.metres.sort_by_key(|metre| metre.tick);
    song.markers.sort_by_key(|marker| marker.tick);
    Ok(song)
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

/// ⛔ **The most of any one kind of event a file may carry** — note edges,
/// controllers, tempo events, metres, markers, `FF 7F` payloads — a bound
/// against a hostile file, not a product limit: every one kept is an
/// allocation, and a `String` or a `Vec` for some.
///
/// ⛔⛔ **Counted AS the walk goes** — B-3, review of 2026-10-30. ▶ The note
/// edges and the controllers were counted only after a whole `MTrk` had been
/// walked and kept, so one track of thirty million mod-wheel messages was half
/// a gigabyte before the check; and the markers, metres, tempo events and
/// payloads were never counted at all.
pub const MAX_EVENTS: usize = MAX_NOTES * 2;

/// ⛔ **The most `MTrk` chunks a song reading keeps** — a `SongTrack` each,
/// empty ones included, so a file of nothing but empty chunks was a struct per
/// eight bytes. ⚠ A song is a few dozen tracks; a file past this is refused,
/// and a drop then lands it as the one clip it always was.
pub const MAX_TRACKS: usize = 1_024;

/// ⛔ **How many of each kind of event the walk has kept so far**, across
/// every track of the file — see [`MAX_EVENTS`].
#[derive(Debug, Default)]
struct Counts {
    edges: usize,
    controllers: usize,
    tempo: usize,
    metres: usize,
    markers: usize,
    sequencer_specific: usize,
}

impl Counts {
    /// ⛔ **One more of a kind, or the refusal** — asked BEFORE it is kept.
    fn one_more(count: &mut usize) -> Result<(), SmfError> {
        *count += 1;
        if *count > MAX_EVENTS {
            Err(SmfError::Truncated)
        } else {
            Ok(())
        }
    }
}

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
    let (mut file, _format, division) = header(bytes)?;
    let ticks_per_quarter = f64::from(division);

    // ⛔⛔ **TEMPO IS A PROPERTY OF THE FILE, NOT OF A TRACK.**
    //
    // ⚠ In format 1 the tempo map lives in track 1 and the notes live in the
    // others, so a reader that converted ticks to seconds *as it walked each
    // track* would convert every note in track 2 before it had read the tempo
    // that applies to them. **Every event is collected in TICKS first**, and the
    // whole timeline is converted once, afterwards, against the assembled map.
    let mut tempo_map: Vec<(u64, u32)> = Vec::new();
    let mut events: Vec<Edge> = Vec::new();
    let mut end_tick: u64 = 0;
    let mut counts = Counts::default();

    while let Some(chunk) = next_track(&mut file)? {
        // ⛔ The note edges and tempo events are bounded AS they are walked —
        // see [`MAX_EVENTS`].
        let walked = read_track(chunk, Detail::Notes, &mut counts)?;
        tempo_map.extend(walked.tempo);
        events.extend(walked.edges);
        end_tick = end_tick.max(walked.end_tick);
    }

    tempo_map.sort_by_key(|(tick, _)| *tick);
    events.sort_by_key(|edge| edge.tick);

    let notes = pair_notes(&events, &tempo_map, ticks_per_quarter);
    let last_note = notes.iter().map(Note::end).fold(0.0_f64, f64::max);
    let seconds = seconds_at(end_tick, &tempo_map, ticks_per_quarter).max(last_note);

    Ok(Midi { notes, seconds })
}

/// ⛔ **The header, checked, and the file left at its first chunk** — one
/// door for [`read`] and [`read_song`], so the two refuse exactly the same
/// files for exactly the same reasons.
fn header(bytes: &[u8]) -> Result<(Reader<'_>, u16, u16), SmfError> {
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
    Ok((file, format, division))
}

/// The next `MTrk` chunk's bytes, or `None` at the end of the file.
fn next_track<'a>(file: &mut Reader<'a>) -> Result<Option<&'a [u8]>, SmfError> {
    while file.left() >= 8 {
        let kind = file.take(4)?;
        let len = file.u32()? as usize;
        let chunk = file.take(len.min(file.left()))?;
        // ⚠ **An unknown chunk is skipped, not refused.** The specification
        // says so, and files in the wild carry vendor chunks.
        if kind == b"MTrk" {
            return Ok(Some(chunk));
        }
    }
    Ok(None)
}

/// One edge of a note — its on or its off — in ticks.
#[derive(Clone, Copy, Debug)]
struct Edge {
    tick: u64,
    key: u8,
    velocity: u8,
    on: bool,
    channel: u8,
}

/// ⚠ **How much of a track a walk keeps.** The preview needs notes and tempo
/// and nothing else, and collecting a song's controllers and markers for it
/// would be allocations a browser click pays for and throws away.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Detail {
    /// [`read`]: notes and tempo.
    Notes,
    /// [`read_song`]: everything a song is made of.
    Song,
}

/// What one `MTrk` contributed, in ticks. ⚠ The fields after `end_tick` stay
/// empty under [`Detail::Notes`].
#[derive(Default)]
struct Walked {
    edges: Vec<Edge>,
    tempo: Vec<(u64, u32)>,
    end_tick: u64,
    name: Option<String>,
    controllers: Vec<Controller>,
    metres: Vec<Metre>,
    markers: Vec<MarkerAt>,
    sequencer_specific: Vec<SequencerSpecific>,
}

/// Walks one `MTrk`, collecting its events **in ticks**.
///
/// ⛔ Every event it keeps is counted into `counts` as it is kept, and the walk
/// stops at the first one past [`MAX_EVENTS`].
fn read_track(chunk: &[u8], detail: Detail, counts: &mut Counts) -> Result<Walked, SmfError> {
    let song = detail == Detail::Song;
    let mut walked = Walked::default();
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
                            Counts::one_more(&mut counts.tempo)?;
                            walked.tempo.push((tick, micros));
                        }
                    }
                    // End of Track.
                    0x2F => {
                        walked.end_tick = walked.end_tick.max(tick);
                        return Ok(walked);
                    }
                    // ── What only a song reads ──────────────────────────────
                    // Track Name — the FIRST one, which is the track's; a
                    // later one is a writer's afterthought.
                    0x03 if song && walked.name.is_none() => {
                        walked.name = Some(String::from_utf8_lossy(data).into_owned());
                    }
                    // Marker.
                    0x06 if song => {
                        Counts::one_more(&mut counts.markers)?;
                        walked.markers.push(MarkerAt {
                            tick,
                            text: String::from_utf8_lossy(data).into_owned(),
                        });
                    }
                    // Time Signature — the numerator, then the denominator as
                    // a POWER OF TWO. ⚠ A zero numerator is no metre at all, and
                    // a power past 7 is not a beat a byte can hold; both are
                    // damage, skipped rather than guessed at.
                    0x58 if song && data.len() >= 2 => {
                        let (numerator, power) = (data[0], data[1]);
                        if numerator > 0 && power <= 7 {
                            Counts::one_more(&mut counts.metres)?;
                            walked.metres.push(Metre {
                                tick,
                                numerator,
                                denominator: 1 << power,
                            });
                        }
                    }
                    // Sequencer-Specific — kept whole; see the type.
                    0x7F if song => {
                        Counts::one_more(&mut counts.sequencer_specific)?;
                        walked.sequencer_specific.push(SequencerSpecific {
                            tick,
                            payload: data.to_vec(),
                        });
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
                let channel = byte & 0x0F;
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
                        Counts::one_more(&mut counts.edges)?;
                        walked.edges.push(Edge {
                            tick,
                            key: first & 0x7F,
                            velocity: second & 0x7F,
                            on: second > 0,
                            channel,
                        });
                    }
                    0x80 => {
                        Counts::one_more(&mut counts.edges)?;
                        walked.edges.push(Edge {
                            tick,
                            key: first & 0x7F,
                            velocity: 0,
                            on: false,
                            channel,
                        });
                    }
                    0xB0 if song => {
                        Counts::one_more(&mut counts.controllers)?;
                        walked.controllers.push(Controller {
                            tick,
                            channel,
                            controller: first & 0x7F,
                            value: second & 0x7F,
                        });
                    }
                    _ => {}
                }
            }
        }
    }
    walked.end_tick = walked.end_tick.max(tick);
    Ok(walked)
}

/// One note, paired, in ticks — before anybody has decided what a tick is
/// worth.
struct Paired {
    from: u64,
    to: u64,
    key: u8,
    velocity: u8,
    channel: u8,
}

/// ⛔⛔ **PAIRS NOTE-ONS WITH THEIR NOTE-OFFS — THE ONE PAIRING RULE.**
///
/// ⚠ **Both readings go through this**, the preview's seconds and the song's
/// ticks, so a dropped song cannot play different notes from the preview of
/// the same file. The pairs come back in the order they closed, dangling ones
/// last; each caller sorts on its own clock.
///
/// ⚠ **A stack per key, not one open note per key.** The same key can be struck
/// again before the first is released — a sustained pedal chord, or two merged
/// tracks playing in unison — and keeping one slot makes the second on discard
/// the first, so a note that sounded never appears.
///
/// ⛔⛔ **And a stack per CHANNEL and key** — B-9, review of 2026-10-30. ▶ A
/// note-off closed the oldest open note of its key on ANY channel, so a kick on
/// channel 10 letting go of key 36 ended the bass holding 36 on channel 2, and
/// the bass's own off then ended the kick: two notes, both the wrong length. A
/// note-off is a message to one channel, as a synthesiser hears it.
fn pair(edges: &[Edge]) -> Vec<Paired> {
    // ⛔ A queue (Gemini's review, S-20): taking the oldest from the front of a `Vec`
    // moved every other, and a file stacking one key ran in the square of its size.
    let mut open: HashMap<(u8, u8), VecDeque<(u64, u8)>> = HashMap::new();
    let mut notes: Vec<Paired> = Vec::new();

    for edge in edges {
        if edge.on {
            open.entry((edge.channel, edge.key))
                .or_default()
                .push_back((edge.tick, edge.velocity));
        } else if let Some(stack) = open.get_mut(&(edge.channel, edge.key)) {
            // ⚠ **First in, first out.** A note-off releases the OLDEST sounding
            // copy of that key on its channel, which is what a synthesiser does.
            if let Some((from, velocity)) = stack.pop_front() {
                notes.push(Paired {
                    from,
                    to: edge.tick,
                    key: edge.key,
                    velocity,
                    channel: edge.channel,
                });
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
    let last = edges.last().map_or(0, |edge| edge.tick);
    let mut dangling: Vec<(u8, u64, u8, u8)> = open
        .into_iter()
        .flat_map(|((channel, key), stack)| {
            stack
                .into_iter()
                .map(move |(tick, velocity)| (key, tick, velocity, channel))
        })
        .collect();
    dangling.sort_unstable();
    for (key, from, velocity, channel) in dangling {
        if notes.len() >= MAX_NOTES {
            break;
        }
        notes.push(Paired {
            from,
            to: last.max(from),
            key,
            velocity,
            channel,
        });
    }
    notes
}

/// ⛔ **The pairs, as notes in seconds** against the tempo map — the
/// preview's reading.
fn pair_notes(edges: &[Edge], tempo_map: &[(u64, u32)], ticks_per_quarter: f64) -> Vec<Note> {
    let before = tempo_seconds(tempo_map, ticks_per_quarter);
    let mut notes: Vec<Note> = pair(edges)
        .into_iter()
        .map(|paired| {
            note_between(
                paired.from,
                paired.to,
                paired.key,
                paired.velocity,
                tempo_map,
                &before,
                ticks_per_quarter,
            )
        })
        .collect();
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.key.cmp(&b.key)));
    notes
}

fn note_between(
    from: u64,
    to: u64,
    key: u8,
    velocity: u8,
    tempo_map: &[(u64, u32)],
    before: &[f64],
    ticks_per_quarter: f64,
) -> Note {
    let start = seconds_at_counted(from, tempo_map, before, ticks_per_quarter);
    let end = seconds_at_counted(to, tempo_map, before, ticks_per_quarter);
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

/// Each tempo change's own second, counted once, in the walk's order.
///
/// ⛔ Gemini's review (2026-12-01), S-20: each note's time walked the whole tempo map,
/// so a file with many changes cost notes × changes. Counted once here, a note's time
/// is a binary search ([`seconds_at_counted`]), summed in [`seconds_at`]'s own order, so
/// the answer is the same to the bit.
fn tempo_seconds(tempo_map: &[(u64, u32)], ticks_per_quarter: f64) -> Vec<f64> {
    let mut seconds = 0.0_f64;
    let mut at: u64 = 0;
    let mut micros = DEFAULT_MICROS_PER_QUARTER;
    tempo_map
        .iter()
        .map(|&(change_tick, next_micros)| {
            seconds += span_seconds(change_tick.saturating_sub(at), micros, ticks_per_quarter);
            at = change_tick;
            micros = next_micros;
            seconds
        })
        .collect()
}

/// [`seconds_at`], from [`tempo_seconds`]: the changes before `tick` found by binary
/// search, not walked. ⚠ `tempo_map` is sorted by tick, as [`seconds_at`] needs it.
fn seconds_at_counted(
    tick: u64,
    tempo_map: &[(u64, u32)],
    before: &[f64],
    ticks_per_quarter: f64,
) -> f64 {
    let passed = tempo_map.partition_point(|&(change_tick, _)| change_tick < tick);
    let Some(last) = passed.checked_sub(1) else {
        return span_seconds(tick, DEFAULT_MICROS_PER_QUARTER, ticks_per_quarter);
    };
    let (change_tick, micros) = tempo_map[last];
    before[last] + span_seconds(tick.saturating_sub(change_tick), micros, ticks_per_quarter)
}

fn span_seconds(ticks: u64, micros_per_quarter: u32, ticks_per_quarter: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let ticks = ticks as f64;
    ticks * (f64::from(micros_per_quarter) / 1_000_000.0) / ticks_per_quarter
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Gemini's review (2026-12-01), S-20: a crafted file made the reader's work grow
    /// with the square of its size: each note-off took its note from the front of a
    /// `Vec`, and each note's time walked the whole tempo map. 50,000 notes stacked on
    /// one key over 50,000 tempo changes took seconds (4.4 s here, debug); they take milliseconds.
    #[test]
    fn a_crafted_file_is_read_in_time_that_grows_with_its_size() {
        let n = 50_000_u64;
        let edge = |tick, on| Edge {
            tick,
            key: 60,
            velocity: 100,
            on,
            channel: 0,
        };
        let mut edges: Vec<Edge> = (0..n).map(|i| edge(i, true)).collect();
        edges.extend((0..n).map(|i| edge(n + i, false)));
        let tempo: Vec<(u64, u32)> = (0..n).map(|i| (i * 2, 400_000 + (i as u32 % 7))).collect();
        let started = std::time::Instant::now();
        let notes = pair_notes(&edges, &tempo, 480.0);
        assert_eq!(notes.len(), n as usize);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "took {:?}",
            started.elapsed()
        );
    }

    /// The counted-once tempo map gives the walk's own answer, to the bit.
    #[test]
    fn a_tick_in_seconds_is_the_same_counted_once_as_walked() {
        let tempo: Vec<(u64, u32)> = vec![
            (0, 500_000),
            (480, 250_000),
            (960, 750_000),
            (5_000, 333_333),
        ];
        let before = tempo_seconds(&tempo, 480.0);
        for tick in [
            0, 1, 479, 480, 481, 959, 960, 961, 4_999, 5_000, 5_001, 1_000_000,
        ] {
            assert_eq!(
                seconds_at_counted(tick, &tempo, &before, 480.0).to_bits(),
                seconds_at(tick, &tempo, 480.0).to_bits(),
                "{tick}"
            );
        }
    }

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
    fn a_note_off_closes_its_own_channels_note_and_not_another_channels_same_key() {
        // ⛔⛔ **Two parts on one key, on two channels.** A format-0 file — or a
        // multi-channel `MTrk` — carries every part in one stream: a bass on
        // channel 2 holding key 36 for two beats, and a kick on channel 10
        // striking key 36 under it. Paired by key alone, the kick's note-off
        // closes the OLDEST 36 sounding, which is the bass, and the bass's own
        // note-off then closes the kick: two notes, both the wrong length, and
        // the kick on the bass's track for as long as the bass should ring.
        let mut track = at(0, &[0x91, 36, 100]); // bass, channel 2
        track.extend(at(240, &[0x99, 36, 120])); // kick, channel 10, at 240
        track.extend(at(120, &[0x89, 36, 0])); // the kick's off, at 360
        track.extend(at(600, &[0x81, 36, 0])); // the bass's off, at 960
        track.extend_from_slice(&END);
        let bytes = file(480, &track);

        let song = read_song(&bytes).expect("read");
        assert_eq!(
            song.tracks[0].notes,
            vec![
                TickNote {
                    start_tick: 0,
                    length_ticks: 960,
                    key: 36,
                    velocity: 100,
                    channel: 1,
                },
                TickNote {
                    start_tick: 240,
                    length_ticks: 120,
                    key: 36,
                    velocity: 120,
                    channel: 9,
                },
            ],
            "⛔ a note-off on one channel closed another channel's note of the same key"
        );

        // ⚠ The preview pairs through the same rule, so it hears the same two:
        // the bass a whole second (960 ticks at 120 BPM), the kick an eighth.
        let preview = read(&bytes).expect("read");
        let lengths: Vec<f64> = preview.notes.iter().map(|note| note.duration).collect();
        assert_eq!(lengths.len(), 2);
        assert!((lengths[0] - 1.0).abs() < 1e-9, "the bass: {lengths:?}");
        assert!((lengths[1] - 0.125).abs() < 1e-9, "the kick: {lengths:?}");
    }

    #[test]
    fn two_channels_struck_together_on_one_key_each_keep_their_own_length() {
        // ⛔⛔ B-9: **a note-off closes ITS channel's note.** A bass on channel 2
        // and a kick on channel 10, both on key 36 at tick 0, the bass written
        // first; the kick lets go ten ticks later and the bass at 480. Paired
        // by key alone, the kick's off closed the oldest 36 — the bass.
        let mut track = at(0, &[0x91, 36, 100]); // bass, channel 2
        track.extend(at(0, &[0x99, 36, 120])); // kick, channel 10
        track.extend(at(10, &[0x89, 36, 0])); // the kick's off
        track.extend(at(470, &[0x81, 36, 0])); // the bass's off
        track.extend_from_slice(&END);

        let song = read_song(&file(480, &track)).expect("read");
        let lengths: Vec<(u8, u64)> = song.tracks[0]
            .notes
            .iter()
            .map(|note| (note.channel, note.length_ticks))
            .collect();
        let mut lengths = lengths;
        lengths.sort_unstable();
        assert_eq!(
            lengths,
            vec![(1, 480), (9, 10)],
            "⛔ the kick's note-off closed the bass's note"
        );
    }

    // ── B-3: every list the walk keeps is bounded AS it is walked ──────────

    /// A note track: one note on `key`.
    fn one_note(key: u8) -> Vec<u8> {
        let mut track = at(0, &[0x90, key, 100]);
        track.extend(at(480, &[0x80, key, 0]));
        track.extend_from_slice(&END);
        track
    }

    #[test]
    fn a_song_carrying_more_markers_metres_tempi_or_payloads_than_the_bound_is_refused() {
        // ⛔ B-3: the markers, metres, tempo events and `FF 7F` payloads were
        // never bounded at all — a String or a Vec each, as many as the file
        // held.
        for (what, kind, data) in [
            ("markers", 0x06, vec![b'M']),
            ("metres", 0x58, vec![4, 2, 24, 8]),
            ("tempo events", 0x51, vec![0x07, 0xA1, 0x20]),
            ("payloads", 0x7F, vec![0x7D]),
        ] {
            let mut conductor = Vec::new();
            for _ in 0..=MAX_NOTES * 2 {
                conductor.extend(meta(1, kind, &data));
            }
            conductor.extend_from_slice(&END);
            let bytes = type1(480, &[conductor, one_note(60), one_note(64)]);
            assert_eq!(
                read_song(&bytes).map(|song| song.tracks.len()),
                Err(SmfError::Truncated),
                "⛔ a song of {} {what} was read",
                MAX_NOTES * 2 + 1
            );
        }
    }

    #[test]
    fn a_track_of_too_many_controllers_is_refused_while_it_is_walked() {
        // ⛔ B-3: the controllers were bounded only after a whole `MTrk` had
        // been walked and kept — thirty million mod-wheel messages in one track
        // were half a gigabyte before the check. ⚠ Twice the bound here, and
        // the walk must stop one past it.
        let mut track = at(0, &[0xB0, 1, 0]);
        for n in 0..MAX_NOTES * 4 {
            #[allow(clippy::cast_possible_truncation)]
            track.extend(at(1, &[1, (n % 128) as u8])); // running status
        }
        track.extend_from_slice(&END);
        let mut counts = Counts::default();
        let walked = read_track(&track, Detail::Song, &mut counts);
        assert!(
            walked.is_err(),
            "⛔ a track past the bound was walked whole"
        );
        assert_eq!(
            counts.controllers,
            MAX_NOTES * 2 + 1,
            "⛔ the walk kept going past the bound"
        );
        assert_eq!(
            read_song(&file(480, &track)).map(|song| song.tracks.len()),
            Err(SmfError::Truncated)
        );
    }

    #[test]
    fn a_song_of_more_tracks_than_the_reader_keeps_is_refused() {
        // ⛔ A `SongTrack` per `MTrk`, empty ones included: a file of nothing
        // but empty chunks was a struct per eight bytes.
        let bytes = type1(480, &vec![END.to_vec(); MAX_TRACKS + 1]);
        assert_eq!(
            read_song(&bytes).map(|song| song.tracks.len()),
            Err(SmfError::Truncated),
            "⛔ {} tracks were kept",
            MAX_TRACKS + 1
        );
        let bytes = type1(480, &vec![END.to_vec(); MAX_TRACKS]);
        assert_eq!(
            read_song(&bytes).map(|song| song.tracks.len()),
            Ok(MAX_TRACKS)
        );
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

    // ── TASK-361C: the same file, read as a song ───────────────────────────

    /// A type-1 file of these tracks at `division` ticks per quarter.
    fn type1(division: u16, tracks: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MThd");
        out.extend_from_slice(&6_u32.to_be_bytes());
        out.extend_from_slice(&1_u16.to_be_bytes());
        out.extend_from_slice(&u16::try_from(tracks.len()).expect("fits").to_be_bytes());
        out.extend_from_slice(&division.to_be_bytes());
        for track in tracks {
            out.extend_from_slice(b"MTrk");
            out.extend_from_slice(&u32::try_from(track.len()).expect("fits").to_be_bytes());
            out.extend_from_slice(track);
        }
        out
    }

    /// `delta`, then a meta event: `FF kind len data`.
    fn meta(delta: u32, kind: u8, data: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0xFF, kind];
        bytes.extend(varint(u32::try_from(data.len()).expect("fits")));
        bytes.extend_from_slice(data);
        at(delta, &bytes)
    }

    /// `delta`, then Set Tempo at `micros` per quarter.
    fn tempo(delta: u32, micros: u32) -> Vec<u8> {
        let b = micros.to_be_bytes();
        meta(delta, 0x51, &[b[1], b[2], b[3]])
    }

    /// A conductor track: a ramp of four tempo events, two metres and three
    /// markers — the shape Song Mode's conductor has, ramp included.
    fn conductor() -> Vec<u8> {
        let mut track = meta(0, 0x03, b"Song");
        track.extend(tempo(0, 500_000)); // 120
        track.extend(meta(0, 0x58, &[4, 2, 24, 8])); // 4/4
        track.extend(meta(0, 0x06, b"INTRO"));
        // ⚠ The ramp, as MIDI writes one: consecutive tempo events.
        track.extend(tempo(480, 480_000)); // 125
        track.extend(tempo(480, 461_538)); // 130
        track.extend(tempo(480, 444_444)); // 135
        track.extend(meta(480, 0x06, b"VERSE")); // tick 1920
        track.extend(meta(1_920, 0x58, &[6, 3, 24, 8])); // 6/8 at 3840
        track.extend(meta(0, 0x06, "Pont é".as_bytes()));
        track.extend(at(960, &[0xFF, 0x2F, 0x00])); // ends at 4800
        track
    }

    /// A part track: its name, a preset payload, two notes and a mod-wheel.
    fn part(name: &[u8], channel: u8, key: u8) -> Vec<u8> {
        let mut track = meta(0, 0x03, name);
        track.extend(meta(0, 0x7F, &[0x7D, b'X', b'Y', key]));
        track.extend(at(0, &[0xB0 | channel, 1, 10]));
        track.extend(at(0, &[0x90 | channel, key, 100]));
        track.extend(at(480, &[0xB0 | channel, 1, 90]));
        track.extend(at(0, &[0x80 | channel, key, 0]));
        // ⚠ Running status on the second note, and a note-on of velocity
        // zero for its release — the two shapes most files are written in.
        track.extend(at(480, &[0x90 | channel, key + 7, 80]));
        track.extend(at(240, &[key + 7, 0]));
        track.extend_from_slice(&END);
        track
    }

    fn song_file() -> Vec<u8> {
        type1(
            480,
            &[conductor(), part(b"Bass", 1, 36), part(b"Keys", 2, 60)],
        )
    }

    #[test]
    fn a_song_keeps_every_track_apart_with_its_name() {
        let song = read_song(&song_file()).expect("read");

        assert_eq!(song.format, 1);
        assert_eq!(song.ticks_per_quarter, 480);
        assert_eq!(song.tracks.len(), 3, "the conductor is a track too");
        assert_eq!(
            song.parts().map(|(at, _)| at).collect::<Vec<_>>(),
            [1, 2],
            "each part keeps its place among the tracks"
        );
        let parts: Vec<&SongTrack> = song.parts().map(|(_, track)| track).collect();
        assert_eq!(parts.len(), 2, "⛔ the conductor was counted as a part");
        assert_eq!(parts[0].name.as_deref(), Some("Bass"));
        assert_eq!(parts[1].name.as_deref(), Some("Keys"));
        assert_eq!(
            parts[0].notes,
            vec![
                TickNote {
                    start_tick: 0,
                    length_ticks: 480,
                    key: 36,
                    velocity: 100,
                    channel: 1,
                },
                TickNote {
                    start_tick: 960,
                    length_ticks: 240,
                    key: 43,
                    velocity: 80,
                    channel: 1,
                },
            ],
            "⛔ a part's notes did not land on their own ticks"
        );
        assert_eq!(parts[1].notes[0].key, 60, "Keys took Bass's notes");
        assert_eq!(parts[1].notes[0].channel, 2);
    }

    #[test]
    fn every_tempo_event_is_kept_in_ticks_so_a_ramp_lands_as_written() {
        // ⛔ **A ramp in MIDI IS a run of tempo events.** Merging or thinning
        // them here would change the file's own timing before anybody had
        // decided to.
        let song = read_song(&song_file()).expect("read");
        assert_eq!(
            song.tempo,
            vec![
                TempoChange {
                    tick: 0,
                    micros_per_quarter: 500_000,
                },
                TempoChange {
                    tick: 480,
                    micros_per_quarter: 480_000,
                },
                TempoChange {
                    tick: 960,
                    micros_per_quarter: 461_538,
                },
                TempoChange {
                    tick: 1_440,
                    micros_per_quarter: 444_444,
                },
            ]
        );
        assert!((song.tempo[1].bpm() - 125.0).abs() < 1e-9);
    }

    #[test]
    fn a_time_signature_is_read_as_its_beat_not_its_power_of_two() {
        // ⛔ The file stores 8 as 3. Handing the 3 on is the classic error.
        let song = read_song(&song_file()).expect("read");
        assert_eq!(
            song.metres,
            vec![
                Metre {
                    tick: 0,
                    numerator: 4,
                    denominator: 4,
                },
                Metre {
                    tick: 3_840,
                    numerator: 6,
                    denominator: 8,
                },
            ]
        );
    }

    #[test]
    fn markers_come_back_at_their_ticks_with_their_text() {
        let song = read_song(&song_file()).expect("read");
        let markers: Vec<(u64, &str)> = song
            .markers
            .iter()
            .map(|marker| (marker.tick, marker.text.as_str()))
            .collect();
        assert_eq!(
            markers,
            vec![(0, "INTRO"), (1_920, "VERSE"), (3_840, "Pont é")]
        );
    }

    #[test]
    fn controllers_and_sequencer_specific_events_stay_with_their_track() {
        let song = read_song(&song_file()).expect("read");
        let parts: Vec<&SongTrack> = song.parts().map(|(_, track)| track).collect();
        assert_eq!(
            parts[0].controllers,
            vec![
                Controller {
                    tick: 0,
                    channel: 1,
                    controller: 1,
                    value: 10,
                },
                Controller {
                    tick: 480,
                    channel: 1,
                    controller: 1,
                    value: 90,
                },
            ]
        );
        assert_eq!(
            parts[1].sequencer_specific,
            vec![SequencerSpecific {
                tick: 0,
                payload: vec![0x7D, b'X', b'Y', 60],
            }],
            "⛔ Keys's payload is not Keys's"
        );
        assert!(song.tracks[0].sequencer_specific.is_empty());
    }

    #[test]
    fn the_end_of_the_song_is_its_last_event() {
        let song = read_song(&song_file()).expect("read");
        assert_eq!(song.end_tick, 4_800);
    }

    #[test]
    fn the_song_reading_and_the_preview_agree_about_the_notes() {
        // ⛔⛔ **One reader, two readings.** If these ever disagree, a dropped
        // song plays different notes from the browser's preview of the same
        // file.
        let bytes = song_file();
        let preview = read(&bytes).expect("read");
        let song = read_song(&bytes).expect("read");
        let mut from_song: Vec<u8> = song
            .parts()
            .flat_map(|(_, part)| part.notes.iter().map(|note| note.key))
            .collect();
        let mut from_preview: Vec<u8> = preview.notes.iter().map(|note| note.key).collect();
        from_song.sort_unstable();
        from_preview.sort_unstable();
        assert_eq!(from_song, from_preview);
    }

    #[test]
    fn a_song_reading_refuses_what_the_preview_refuses() {
        let mut track = at(0, &[0x90, 60, 100]);
        track.extend_from_slice(&END);
        assert_eq!(read_song(b"RIFF....WAVEfmt "), Err(SmfError::NotMidi));
        assert_eq!(read_song(&[]), Err(SmfError::Truncated));
        assert_eq!(
            read_song(&file(0xE728, &track)),
            Err(SmfError::SmpteDivision)
        );
        assert_eq!(read_song(&file(0, &track)), Err(SmfError::ZeroDivision));
        let mut two = Vec::new();
        two.extend_from_slice(b"MThd");
        two.extend_from_slice(&6_u32.to_be_bytes());
        two.extend_from_slice(&2_u16.to_be_bytes());
        two.extend_from_slice(&1_u16.to_be_bytes());
        two.extend_from_slice(&480_u16.to_be_bytes());
        assert_eq!(read_song(&two), Err(SmfError::UnsupportedFormat(2)));
        // ⚠ And every prefix of a real song, because "it does not panic" is a
        // claim about all of them.
        let whole = song_file();
        for cut in 0..whole.len() {
            let _ = read_song(&whole[..cut]);
        }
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
fn push_varlen(out: &mut Vec<u8>, value: u32) {
    // ⛔ Gemini's review, B-22: a Standard MIDI File's numbers are at most four bytes (28 bits).
    // A gap past that (some 39 hours at 960 ticks a beat and 120 BPM) is held at the most four
    // bytes say, never written as a fifth byte no reader expects.
    let mut value = value.min(0x0FFF_FFFF);
    let mut buffer = [0_u8; 4];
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

/// ⛔ **The song at a division a file can say** — Gemini's review, B-22. A division of 32,768 or
/// more sets the header's top bit, which a reader takes for SMPTE time. So a finer song is written
/// at its division divided by the smallest whole factor that fits, and every tick with it: the
/// timing holds, to the nearest tick of the coarser grid.
fn within_division(song: &OutSong) -> std::borrow::Cow<'_, OutSong> {
    const MOST: u32 = 0x7FFF;
    let ppq = u32::from(song.ppq);
    if ppq <= MOST {
        return std::borrow::Cow::Borrowed(song);
    }
    let factor = ppq.div_ceil(MOST);
    let scale = |tick: u64| tick / u64::from(factor);
    let mut fitted = song.clone();
    fitted.ppq = u16::try_from(ppq / factor).unwrap_or(0x7FFF);
    for (tick, _) in &mut fitted.tempo {
        *tick = scale(*tick);
    }
    for (tick, _, _) in &mut fitted.time_sig {
        *tick = scale(*tick);
    }
    for track in &mut fitted.tracks {
        for note in &mut track.notes {
            note.start_tick = scale(note.start_tick);
            note.length_ticks = scale(note.length_ticks).max(1);
        }
    }
    std::borrow::Cow::Owned(fitted)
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
    let song = &within_division(song);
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
        // ⛔ B-22: three bytes hold at most 0xFF_FFFF µs (about 3.58 BPM); slower is said as the
        // slowest the format can, never with its top byte dropped (which reads back faster).
        let micros = ((60_000_000.0 / safe) as u32).clamp(1, 0x00FF_FFFF);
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
        // ⛔ B-22: cut where a character ends, never inside one (a reader gets broken UTF-8).
        let mut len = name.len().min(127);
        while !track.name.is_char_boundary(len) {
            len -= 1;
        }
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

    /// ⛔ Gemini's review (2026-12-01), B-22: a slow tempo, a fine division and a long name, each
    /// written in a way another DAW would read wrongly.
    #[test]
    fn a_slow_tempo_a_fine_division_and_a_long_name_are_written_as_the_format_allows() {
        // A tempo under about 3.58 BPM is more microseconds than three bytes hold: the slowest the
        // format can say, never its top byte dropped (which reads back faster).
        let mut slow = song();
        slow.tempo = vec![(0, 2.0)];
        let read_back = read_song(&write(&slow)).expect("a slow song is a file");
        let micros = read_back.tempo.first().map_or(0, |t| t.micros_per_quarter);
        assert_eq!(
            micros, 0x00FF_FFFF,
            "the slow tempo was written as {micros} µs"
        );

        // A division of 32,768 or more sets bit 15, which a reader takes for SMPTE time.
        let mut fine = song();
        fine.ppq = 40_000;
        let bytes = write(&fine);
        let division = u16::from_be_bytes([bytes[12], bytes[13]]);
        assert_eq!(
            division & 0x8000,
            0,
            "the division {division:#06x} reads as SMPTE"
        );
        // ⚠ And the timing holds: the same notes at the same times as at 480.
        let at = |song: &OutSong| {
            read(&write(song))
                .expect("a file")
                .notes
                .iter()
                .map(|note| (note.key, (note.start * 1_000.0).round()))
                .collect::<Vec<_>>()
        };
        let mut fine = song();
        fine.ppq = 48_000;
        for note in &mut fine.tracks[0].notes {
            note.start_tick *= 100;
            note.length_ticks *= 100;
        }
        assert_eq!(at(&fine), at(&song()), "a finer division moved the notes");

        // A name over 127 bytes is cut where a character ends.
        let mut named = song();
        named.tracks[0].name = "é".repeat(100);
        let read_back = read_song(&write(&named)).expect("a long name is a file");
        let name = read_back
            .tracks
            .iter()
            .find_map(|t| t.name.clone())
            .unwrap_or_default();
        assert!(
            !name.is_empty() && name.chars().all(|c| c == 'é'),
            "the name came back as {name:?}"
        );
    }

    /// ⛔ B-22's last part: a variable-length number holds four bytes in a Standard MIDI File.
    #[test]
    fn a_gap_longer_than_four_varlen_bytes_hold_is_never_written_as_five() {
        let mut out = Vec::new();
        push_varlen(&mut out, 0x1000_0000);
        assert!(out.len() <= 4, "{out:02x?}");
    }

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
