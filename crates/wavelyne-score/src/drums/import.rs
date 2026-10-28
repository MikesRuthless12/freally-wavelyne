//! An imported drum part (PRD FR-152; roadmap TASK-204): a `.mid` read with every note row
//! kept as it came, and made into the Drums part through the project's Drum Map — each row on
//! its kit piece's note, the rows *not on the kit* (and an 808's sub notes) heard as they came
//! and listed, so the drummer leaves them.
//!
//! - **The drum channel first:** a file with notes on General MIDI's drum channel (10) gives
//!   those; a file with none there (a drum track written on another channel) gives every note.
//! - **Within the loop:** a hit at or past its end is left out, one running past it is cut.

use std::collections::{BTreeMap, HashSet};

use super::edit::{self, DrumEdit, StepHit, StepRef};
use crate::drummap::{DrumMap, Target};
use crate::model::{Drums, PlayedNote, MAX_DRUM_HITS, PPQ};

/// General MIDI's drum channel (10), counted from 0.
const DRUM_CHANNEL: u8 = 9;

/// Why a file was not read as drums.
pub type Refused = &'static str;

/// The note rows of `bytes` (a Standard MIDI File) as drum hits inside a loop `loop_ticks`
/// long, at Handscore's [`PPQ`], sorted by `(start_tick, pitch)`.
pub fn notes_of_smf(bytes: &[u8], loop_ticks: u32) -> Result<Vec<PlayedNote>, Refused> {
    let smf = midly::Smf::parse(bytes).map_err(|_| "not a MIDI file this can read")?;
    let midly::Timing::Metrical(per_beat) = smf.header.timing else {
        return Err("a MIDI file timed in frames, not beats");
    };
    let per_beat = u64::from(per_beat.as_int().max(1));
    let at = |tick: u64| -> u64 { tick * u64::from(PPQ) / per_beat };
    // (channel, note) → its start and velocity, while held.
    let mut held: BTreeMap<(u8, u8), (u64, u8)> = BTreeMap::new();
    let mut found: Vec<(u8, PlayedNote)> = Vec::new();
    for track in &smf.tracks {
        let mut now = 0u64;
        for event in track {
            now += u64::from(event.delta.as_int());
            let midly::TrackEventKind::Midi { channel, message } = event.kind else {
                continue;
            };
            let channel = channel.as_int();
            let (key, on, vel) = match message {
                midly::MidiMessage::NoteOn { key, vel } => {
                    (key.as_int(), vel.as_int() > 0, vel.as_int())
                }
                midly::MidiMessage::NoteOff { key, .. } => (key.as_int(), false, 0),
                _ => continue,
            };
            if on {
                // A note struck again before its end ends the first.
                if let Some((start, v)) = held.insert((channel, key), (now, vel)) {
                    found.push((channel, note(at(start), at(now), key, v)));
                }
            } else if let Some((start, v)) = held.remove(&(channel, key)) {
                found.push((channel, note(at(start), at(now), key, v)));
            }
            if found.len() > MAX_DRUM_HITS {
                return Err("more drum hits than a song holds");
            }
        }
    }
    // A note never let go is a sixteenth.
    for ((channel, key), (start, vel)) in held {
        let start = at(start);
        found.push((channel, note(start, start + u64::from(PPQ / 4), key, vel)));
    }
    let drums = found.iter().any(|(c, _)| *c == DRUM_CHANNEL);
    let mut notes: Vec<PlayedNote> = found
        .into_iter()
        .filter(|(c, _)| !drums || *c == DRUM_CHANNEL)
        .map(|(_, n)| n)
        .filter(|n| n.start_tick < loop_ticks)
        .map(|mut n| {
            n.len_ticks = n.len_ticks.min(loop_ticks - n.start_tick).max(1);
            n
        })
        .collect();
    notes.sort_by_key(|n| (n.start_tick, n.pitch));
    if notes.is_empty() {
        return Err("no notes inside the loop");
    }
    Ok(notes)
}

/// A hit from `start` to `end` (Handscore ticks), its note and velocity held to MIDI's.
fn note(start: u64, end: u64, key: u8, vel: u8) -> PlayedNote {
    let start = u32::try_from(start).unwrap_or(u32::MAX);
    let end = u32::try_from(end).unwrap_or(u32::MAX).max(start + 1);
    PlayedNote::new(0, start, end - start, key.min(127), vel.clamp(1, 127))
}

/// `raw` through `map`: the Drums part's notes (each on its piece's note, the rest as they
/// came) and the hits on no kit piece, by `(start_tick, pitch)`.
pub fn mapped(map: &DrumMap, raw: &[PlayedNote]) -> (Vec<PlayedNote>, Vec<(u32, u8)>) {
    let notes = map.apply(raw);
    let mut off: Vec<(u32, u8)> = raw
        .iter()
        .filter(|n| matches!(map.target(n.pitch), Target::NotOnKit | Target::Bassline))
        .map(|n| (n.start_tick, n.pitch))
        .collect();
    off.sort_unstable();
    off.dedup();
    (notes, off)
}

/// `drums` with its import mapped again by `map` (a row given another piece): the notes and
/// the hits off the kit made anew; generated drums (no import) as they are.
pub fn remap(drums: &mut Drums, map: &DrumMap) {
    if let Some(raw) = &drums.raw {
        let (notes, off) = mapped(map, raw);
        drums.notes = notes;
        drums.off_kit = off;
    }
}

/// A sequencer edit on `drums` (PRD FR-147): an imported part's is made on its notes as they
/// came — a grid step's hit on a note is the hit of each row `map` plays on that note — and
/// mapped again, so a row moved later keeps every edit and the hits off the kit follow them.
/// Any other part's is made on its notes.
pub fn edit(
    drums: &mut Drums,
    map: &DrumMap,
    edit: &DrumEdit,
    loop_ticks: u32,
) -> Result<(), edit::Refused> {
    let Some(raw) = &drums.raw else {
        return edit::apply(drums, edit, loop_ticks);
    };
    let rows = as_came(map, raw, edit, drums.swing, loop_ticks.div_ceil(edit::STEP))?;
    let mut came = Drums {
        notes: raw.clone(),
        swing: drums.swing,
        ..Drums::default()
    };
    edit::apply(&mut came, &rows, loop_ticks)?;
    let (notes, off_kit) = mapped(map, &came.notes);
    drums.notes = notes;
    drums.off_kit = off_kit;
    drums.raw = Some(came.notes);
    drums.swing = came.swing;
    drums.played = true;
    Ok(())
}

/// `edit`, named on the grid's notes (as the kit plays them), on the rows `raw` came in. A hit
/// set where no row has one goes on the note's own row when `map` plays it there, else on the
/// first row (of the file's, then of all) that it plays there.
fn as_came(
    map: &DrumMap,
    raw: &[PlayedNote],
    edit: &DrumEdit,
    swing: f32,
    steps: u32,
) -> Result<DrumEdit, edit::Refused> {
    let mut rows: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    for row in raw
        .iter()
        .map(|n| n.pitch)
        .collect::<std::collections::BTreeSet<u8>>()
    {
        rows.entry(map.plays(row)).or_default().push(row);
    }
    let rows_on = |note: u8| rows.get(&note).map_or(&[][..], Vec::as_slice);
    let struck: HashSet<(u8, u32)> = raw
        .iter()
        .map(|n| (n.pitch, edit::step_of(n.start_tick, swing, steps)))
        .collect();
    Ok(match edit {
        DrumEdit::Swing { .. } => edit.clone(),
        DrumEdit::Clear { hits } => DrumEdit::Clear {
            hits: hits
                .iter()
                .flat_map(|h| {
                    rows_on(h.pitch).iter().map(|&pitch| StepRef {
                        step: h.step,
                        pitch,
                    })
                })
                .collect(),
        },
        DrumEdit::Set { hits } => {
            let mut out = Vec::with_capacity(hits.len());
            for hit in hits {
                let here: Vec<u8> = rows_on(hit.pitch)
                    .iter()
                    .copied()
                    .filter(|&row| struck.contains(&(row, hit.step)))
                    .collect();
                if here.is_empty() {
                    let row = if map.plays(hit.pitch) == hit.pitch {
                        Some(hit.pitch)
                    } else {
                        rows_on(hit.pitch)
                            .first()
                            .copied()
                            .or_else(|| (0..=127).find(|&q| map.plays(q) == hit.pitch))
                    };
                    let pitch = row.ok_or("no note of the Drum Map plays that piece")?;
                    out.push(StepHit { pitch, ..*hit });
                } else {
                    out.extend(here.into_iter().map(|pitch| StepHit { pitch, ..*hit }));
                }
            }
            DrumEdit::Set { hits: out }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drummap::{KitPiece, Preset};

    /// A one-track file at 480 a beat: `(tick, channel, key)` struck for 120 ticks each.
    fn smf(hits: &[(u32, u8, u8)]) -> Vec<u8> {
        let mut events = Vec::new();
        let mut timed: Vec<(u32, midly::TrackEventKind)> = Vec::new();
        for &(tick, channel, key) in hits {
            let msg = |on: bool| midly::TrackEventKind::Midi {
                channel: channel.into(),
                message: if on {
                    midly::MidiMessage::NoteOn {
                        key: key.into(),
                        vel: 100.into(),
                    }
                } else {
                    midly::MidiMessage::NoteOff {
                        key: key.into(),
                        vel: 0.into(),
                    }
                },
            };
            timed.push((tick, msg(true)));
            timed.push((tick + 120, msg(false)));
        }
        timed.sort_by_key(|(t, _)| *t);
        let mut last = 0;
        for (tick, kind) in timed {
            events.push(midly::TrackEvent {
                delta: (tick - last).into(),
                kind,
            });
            last = tick;
        }
        events.push(midly::TrackEvent {
            delta: 0.into(),
            kind: midly::TrackEventKind::Meta(midly::MetaMessage::EndOfTrack),
        });
        let smf = midly::Smf {
            header: midly::Header::new(
                midly::Format::SingleTrack,
                midly::Timing::Metrical(480.into()),
            ),
            tracks: vec![events],
        };
        let mut out = Vec::new();
        smf.write_std(&mut out).unwrap();
        out
    }

    #[test]
    fn the_drum_channel_is_read_at_handscores_ticks() {
        // A kick on channel 10 and a bass note on channel 1: the drums only.
        let bytes = smf(&[(0, 9, 36), (480, 9, 38), (0, 0, 40)]);
        let notes = notes_of_smf(&bytes, 4 * PPQ).unwrap();
        let got: Vec<(u32, u8, u32)> = notes
            .iter()
            .map(|n| (n.start_tick, n.pitch, n.len_ticks))
            .collect();
        assert_eq!(got, vec![(0, 36, PPQ / 4), (PPQ, 38, PPQ / 4)]);
        // No drum channel: every note.
        let bytes = smf(&[(0, 2, 36), (480, 2, 38)]);
        assert_eq!(notes_of_smf(&bytes, 4 * PPQ).unwrap().len(), 2);
        // Past the loop: left out.
        let bytes = smf(&[(0, 9, 36), (4 * 480, 9, 38)]);
        assert_eq!(notes_of_smf(&bytes, 4 * PPQ).unwrap().len(), 1);
        assert!(notes_of_smf(b"not midi", PPQ).is_err());
    }

    #[test]
    fn a_row_not_on_the_kit_is_heard_and_listed_and_a_row_moved_moves_its_hits() {
        let raw = vec![
            PlayedNote::new(0, 0, 120, 36, 100),
            PlayedNote::new(1, 0, 120, 38, 100),
            PlayedNote::new(2, 960, 120, 22, 90),
        ];
        let mut map = DrumMap {
            preset: Preset::Toontrack,
            ..DrumMap::default()
        };
        let (notes, off) = mapped(&map, &raw);
        assert!(
            notes.iter().any(|n| n.pitch == 42),
            "22 a closed hat for Toontrack"
        );
        assert!(off.is_empty());
        // The snare row taken off the kit: heard as it came, listed.
        map.rows.insert(38, Target::NotOnKit);
        let (notes, off) = mapped(&map, &raw);
        assert!(notes.iter().any(|n| n.pitch == 38));
        assert_eq!(off, vec![(0, 38)]);
        // A row given another piece moves exactly its hits.
        map.rows.insert(36, Target::Piece(KitPiece::Tom4));
        let mut drums = Drums {
            raw: Some(raw),
            ..Drums::default()
        };
        remap(&mut drums, &map);
        assert!(drums
            .notes
            .iter()
            .any(|n| n.pitch == 41 && n.start_tick == 0));
        assert!(!drums.notes.iter().any(|n| n.pitch == 36));
    }
}
