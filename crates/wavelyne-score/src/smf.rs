//! Standard MIDI files of a Handscore arrangement (PRD FR-031; owner
//! instruction 55): what the drag carries and *Export* saves — nothing else
//! writes MIDI (`scripts/check-no-export.mjs` holds it to the plugin's two
//! doors, both behind the edition and melody guards).
//!
//! - [`part_to_smf`]: one part, type 0, PPQ 960 — the tempo, the time and key
//!   signatures, the track's name, the part's mix (CC 7 its fader, CC 10 its
//!   pan, CC 11 at 127: PRD FR-110), its words as lyric events where it has any
//!   (owner instruction 92), then its notes, velocities and all.
//! - [`song_to_smf`]: every part, type 1 — a conductor track (tempo, metre,
//!   key, the song's name), then a track per part, each on its own channel and
//!   named, with its mix, words and notes.
//!
//! Each file also carries the parts' faders and pans in a session blob (one
//! `FF 7F` event, [`SESSION_TAG`]), so a file dragged back can restore them.
//!
//! Written by hand, byte for byte: the format is small and fixed, and a file
//! the same arrangement makes is always the same bytes.

use serde::{Deserialize, Serialize};

use crate::lyrics::{self, Placed};
use crate::model::{Arrangement, Part, PartKind, PlayedNote, Scale, LEVEL_MIN, PPQ};

/// A part's fader as CC 7: `round(127 · 10^(dB/40))` (the mixer's law, PRD
/// FR-110) — above 0 dB cannot travel, so it stops at 127, and −∞ is 0.
pub fn level_cc(db: f32) -> u8 {
    if db <= LEVEL_MIN || db.is_nan() {
        return 0;
    }
    let value = (127.0 * 10f32.powf(db / 40.0)).round().clamp(0.0, 127.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = value as u8;
    value
}

/// A part's pan knob (−1 left … 1 right) as CC 10: 0, centre 64, 127.
pub fn pan_cc(pan: f32) -> u8 {
    let pan = pan.clamp(-1.0, 1.0);
    let value = if pan < 0.0 {
        64.0 + pan * 64.0
    } else {
        64.0 + pan * 63.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = value.round() as u8;
    value
}

/// The four bytes Handscore's session blob starts with: MIDI's non-commercial
/// ID (`0x7D`, nobody's), then `FHS` — MIDI Master's container
/// (`engine::midi::SESSION_TAG` is its `FMM`), so a blob that is not ours is
/// skipped rather than read.
pub const SESSION_TAG: [u8; 4] = [0x7D, b'F', b'H', b'S'];

/// The blob's version, after the tag; then the document's length (4 bytes,
/// big-endian), then the document (JSON).
pub const SESSION_VERSION: u8 = 1;

/// The mix a file carries (PRD FR-110): each part's fader and pan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarriedMix {
    pub parts: Vec<CarriedPart>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarriedPart {
    pub kind: PartKind,
    /// dB.
    pub level: f32,
    /// −1 left … 1 right.
    pub pan: f32,
}

/// What a track holds before it is written: events at ticks, in order.
struct Track {
    events: Vec<(u32, u8, Vec<u8>)>,
}

/// Events at the same tick go in this order: names and signatures, then
/// controllers, then lyrics, then notes ending before notes starting.
mod rank {
    pub const META: u8 = 0;
    pub const CONTROL: u8 = 1;
    pub const LYRIC: u8 = 2;
    pub const OFF: u8 = 3;
    pub const ON: u8 = 4;
    pub const END: u8 = 5;
}

impl Track {
    fn new() -> Self {
        Self { events: Vec::new() }
    }

    fn meta(&mut self, tick: u32, kind: u8, data: &[u8], rank: u8) {
        let mut bytes = vec![0xFF, kind];
        bytes.extend(vlq(data.len() as u32));
        bytes.extend_from_slice(data);
        self.events.push((tick, rank, bytes));
    }

    fn bytes(mut self, end: u32) -> Vec<u8> {
        self.meta(end, 0x2F, &[], rank::END);
        // Stable: same tick and rank keep the order they were added in.
        self.events.sort_by_key(|(tick, rank, _)| (*tick, *rank));
        let mut body = Vec::new();
        let mut at = 0;
        for (tick, _, event) in self.events {
            body.extend(vlq(tick - at));
            body.extend(event);
            at = tick;
        }
        let mut chunk = b"MTrk".to_vec();
        chunk.extend((body.len() as u32).to_be_bytes());
        chunk.extend(body);
        chunk
    }
}

/// A variable-length quantity, as SMF counts its delta times and lengths.
fn vlq(mut value: u32) -> Vec<u8> {
    let mut out = vec![(value & 0x7F) as u8];
    value >>= 7;
    while value > 0 {
        out.push((value & 0x7F) as u8 | 0x80);
        value >>= 7;
    }
    out.reverse();
    out
}

fn header(format: u16, tracks: u16) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(format.to_be_bytes());
    out.extend(tracks.to_be_bytes());
    out.extend((PPQ as u16).to_be_bytes());
    out
}

/// Sharps (positive) or flats in the key signature of `root` in `scale`, and whether it is minor.
fn key_signature(root: u8, scale: Scale) -> (i8, bool) {
    let minor = crate::model::is_minor(scale);
    // The relative major's pitch class, its signature from the circle of fifths.
    let major = if minor { (root + 3) % 12 } else { root % 12 };
    const SIGNATURES: [i8; 12] = [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5];
    (SIGNATURES[major as usize], minor)
}

/// The tempo, metre and key at the top of a track, and its name.
fn conductor(track: &mut Track, a: &Arrangement, name: &str) {
    let micros = (60_000_000.0 / f64::from(engine::midi::usable_tempo(a.bpm))).round() as u32;
    track.meta(0, 0x51, &micros.to_be_bytes()[1..], rank::META);
    let (num, den) = a.time_sig;
    track.meta(
        0,
        0x58,
        &[num, den.max(1).trailing_zeros() as u8, 24, 8],
        rank::META,
    );
    let (sharps, minor) = key_signature(a.key_root, a.scale);
    track.meta(0, 0x59, &[sharps as u8, u8::from(minor)], rank::META);
    track.meta(0, 0x03, name.as_bytes(), rank::META);
}

/// The parts' faders and pans as the session blob, at the top of `track`.
// ⚠ A mix is plain data: writing it as JSON cannot fail.
#[allow(clippy::expect_used)]
fn carry(track: &mut Track, parts: &[&Part]) {
    let mix = CarriedMix {
        parts: parts
            .iter()
            .map(|p| CarriedPart {
                kind: p.kind,
                level: p.level,
                pan: p.pan,
            })
            .collect(),
    };
    let document = serde_json::to_vec(&mix).expect("a mix is plain data");
    let mut payload = SESSION_TAG.to_vec();
    payload.push(SESSION_VERSION);
    payload.extend((document.len() as u32).to_be_bytes());
    payload.extend(document);
    track.meta(0, 0x7F, &payload, rank::META);
}

/// A part's mix, words and notes on `channel`.
fn part_events(track: &mut Track, a: &Arrangement, part: &Part, channel: u8) {
    note_events(track, a, channel, (part.level, part.pan), &part.notes);
    for syllable in words(a, part.kind) {
        track.meta(
            syllable.tick,
            0x05,
            lyric_text(&syllable).as_bytes(),
            rank::LYRIC,
        );
    }
}

/// A strip's prelude on `channel` — CC 7 from its fader, CC 10 from its pan, and expression
/// (CC 11) at full, so an instrument starts from a known level (PRD FR-110) — then its notes,
/// each held to the song's end, an 808 slide as the overlapping pair MIDI Master writes
/// (`crate::slides`, PRD FR-067).
fn note_events(
    track: &mut Track,
    a: &Arrangement,
    channel: u8,
    (level, pan): (f32, f32),
    notes: &[PlayedNote],
) {
    for (cc, value) in [(7, level_cc(level)), (10, pan_cc(pan)), (11, 127)] {
        track
            .events
            .push((0, rank::CONTROL, vec![0xB0 | channel, cc, value]));
    }
    let paired;
    let notes = if notes.iter().any(|n| crate::slides::target(n).is_some()) {
        paired = crate::slides::paired(notes);
        &paired
    } else {
        notes
    };
    for n in notes {
        let end = (n.start_tick + n.len_ticks.max(1)).min(a.loop_ticks.max(n.start_tick + 1));
        let pitch = n.pitch.min(127);
        track.events.push((
            n.start_tick,
            rank::ON,
            vec![0x90 | channel, pitch, n.vel.clamp(1, 127)],
        ));
        track
            .events
            .push((end, rank::OFF, vec![0x80 | channel, pitch, 64]));
    }
}

/// The part's words placed on its notes, if it has any.
fn words(a: &Arrangement, kind: PartKind) -> Vec<Placed> {
    let Some(text) = a.lyrics.iter().find(|w| w.part == kind) else {
        return Vec::new();
    };
    let Some(part) = a.parts.iter().find(|p| p.kind == kind) else {
        return Vec::new();
    };
    lyrics::fit(&text.text, &part.notes, a.time_sig, a.bars).placed
}

/// A syllable as karaoke files write it: a hyphen after one its word goes on from.
fn lyric_text(p: &Placed) -> String {
    if p.hyphen {
        format!("{}-", p.text)
    } else {
        format!("{} ", p.text)
    }
}

/// One part as a type-0 file named `name`, or `None` if the arrangement has no such part.
pub fn part_to_smf(a: &Arrangement, kind: PartKind, name: &str) -> Option<Vec<u8>> {
    let part = a.parts.iter().find(|p| p.kind == kind)?;
    let mut track = Track::new();
    conductor(&mut track, a, name);
    carry(&mut track, &[part]);
    part_events(&mut track, a, part, 0);
    let mut out = header(0, 1);
    out.extend(track.bytes(a.loop_ticks));
    Some(out)
}

/// General MIDI's drum channel (channel 10, counted from 0).
pub const DRUM_CHANNEL: u8 = 9;

/// A song's drums (PRD FR-119) as a type-0 file named `name` on General MIDI's drum channel —
/// the strip's fader and pan as CC 7 and CC 10, each hit its drum note — or `None` with no
/// drums.
pub fn drums_to_smf(a: &Arrangement, name: &str) -> Option<Vec<u8>> {
    let drums = a.drums.as_ref().filter(|d| !d.notes.is_empty())?;
    let mut track = Track::new();
    conductor(&mut track, a, name);
    drum_events(&mut track, a, drums);
    let mut out = header(0, 1);
    out.extend(track.bytes(a.loop_ticks));
    Some(out)
}

/// The drums' strip prelude (CC 7, 10, 11) and every hit, on the drum channel.
fn drum_events(track: &mut Track, a: &Arrangement, drums: &crate::model::Drums) {
    note_events(
        track,
        a,
        DRUM_CHANNEL,
        (drums.level, drums.pan),
        &drums.notes,
    );
}

/// The channel each part plays on in the whole song's file.
pub fn channel(kind: PartKind) -> u8 {
    engine::midi::live_channel(crate::parts::engine_part(kind), crate::parts::lane(kind))
}

/// Every part as a type-1 file: the song named `name`, each part's track `part_name(kind)`.
pub fn song_to_smf(a: &Arrangement, name: &str, part_name: impl Fn(PartKind) -> String) -> Vec<u8> {
    song_to_smf_marked(a, name, part_name, &[])
}

/// [`song_to_smf`] with `markers` — `(tick, name)`, a song's sections (PRD FR-118) — on the
/// conductor track, where a DAW shows them along its timeline.
pub fn song_to_smf_marked(
    a: &Arrangement,
    name: &str,
    part_name: impl Fn(PartKind) -> String,
    markers: &[(u32, String)],
) -> Vec<u8> {
    let mut tracks = Vec::new();
    let mut first = Track::new();
    conductor(&mut first, a, name);
    for (tick, marker) in markers {
        first.meta(*tick, 0x06, marker.as_bytes(), rank::META);
    }
    carry(&mut first, &a.parts.iter().collect::<Vec<_>>());
    tracks.push(first.bytes(a.loop_ticks));
    for part in &a.parts {
        let mut track = Track::new();
        track.meta(0, 0x03, part_name(part.kind).as_bytes(), rank::META);
        part_events(&mut track, a, part, channel(part.kind));
        tracks.push(track.bytes(a.loop_ticks));
    }
    // The song's drums (PRD FR-119), their own track on the drum channel.
    if let Some(drums) = a.drums.as_ref().filter(|d| !d.notes.is_empty()) {
        let mut track = Track::new();
        track.meta(0, 0x03, b"Drums", rank::META);
        drum_events(&mut track, a, drums);
        tracks.push(track.bytes(a.loop_ticks));
    }
    let mut out = header(1, tracks.len() as u16);
    for track in tracks {
        out.extend(track);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_length_quantity_is_written_as_the_format_says() {
        assert_eq!(vlq(0), [0x00]);
        assert_eq!(vlq(0x7F), [0x7F]);
        assert_eq!(vlq(0x80), [0x81, 0x00]);
        assert_eq!(vlq(0x0FFF_FFFF), [0xFF, 0xFF, 0xFF, 0x7F]);
    }

    #[test]
    fn key_signatures_follow_the_circle_of_fifths() {
        assert_eq!(key_signature(0, Scale::Major), (0, false));
        assert_eq!(key_signature(7, Scale::Major), (1, false));
        assert_eq!(key_signature(5, Scale::Major), (-1, false));
        assert_eq!(key_signature(9, Scale::NaturalMinor), (0, true));
        assert_eq!(key_signature(2, Scale::NaturalMinor), (-1, true));
    }
}
