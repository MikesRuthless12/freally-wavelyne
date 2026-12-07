//! The bassist's plucking hand (PRD FR-059; roadmap TASK-090): every stroke for the notes the
//! fretting hand holds, one note at a time, as a bass teacher teaches it.
//!
//! - **Fingerstyle** (the Pluck Bass): the index and the middle take turns, never one finger
//!   twice running, each a rest stroke that comes to rest on the next lower string — so where
//!   the line steps down to that string, the finger already resting on it plays it (a rake).
//! - **Slap** (the Slap Bass): the thumb slaps the low strings (the E and the A, and the low B
//!   on a 5-string); the index pops the top two, the middle taking turns with it on pops a
//!   sixteenth apart. A ghost note — the fretting hand only touching the string — is struck as
//!   the same hand strikes its string, and sounds a dead thud.
//! - **Pizzicato** (the upright): the side of the index pulls each string across, a free
//!   stroke; the middle takes turns only where notes come faster than eighths.

use super::Marked;
use crate::arrange::guitar::Picking;
use crate::model::{FretEvent, StrokeEvent, PPQ};

/// Two pops this close take turns, index then middle: a sixteenth.
const POPS_APART: u32 = PPQ / 4;
/// Two pizzicato plucks closer than this take turns: faster than eighths.
const PLUCKS_APART: u32 = PPQ / 2;

/// The other of the two plucking fingers.
fn other(finger: &str) -> &'static str {
    if finger == "i" {
        "m"
    } else {
        "i"
    }
}

/// The strokes for a bass's `frets` (sorted by start), played as `picking` on a neck of
/// `strings` strings, with what a lesson writes (`marked`) played as written.
pub(super) fn plucks(
    frets: &[FretEvent],
    vel: &dyn Fn(u32) -> u8,
    picking: Picking,
    strings: usize,
    marked: &Marked,
) -> Vec<StrokeEvent> {
    let mut notes: Vec<&FretEvent> = frets
        .iter()
        .filter(|e| e.technique == "pick" || e.technique == "ghost")
        .collect();
    notes.sort_by_key(|e| (e.start_tick, e.string));
    // The thumb slaps every string below the top two.
    let popped_from = u8::try_from(strings.saturating_sub(2)).unwrap_or(u8::MAX);
    let mut out = Vec::with_capacity(notes.len());
    // The note before: its string, its tick and the finger that struck it.
    let mut last: Option<(u8, u32, &'static str)> = None;
    // The pop before: its tick and its finger.
    let mut last_pop: Option<(u32, &'static str)> = None;
    for e in notes {
        let ghost = e.technique == "ghost";
        let tick = e.start_tick;
        let written = marked.by.get(&e.note_id).copied();
        let (by, stroke) = match picking {
            Picking::Slap => {
                let thumb = written.map_or(e.string < popped_from, |by| by == "p");
                if thumb {
                    ("p", "slap")
                } else {
                    let finger = written.unwrap_or_else(|| match last_pop {
                        Some((at, f)) if tick - at <= POPS_APART => other(f),
                        _ => "i",
                    });
                    last_pop = Some((tick, finger));
                    (finger, "pop")
                }
            }
            Picking::Pizzicato => {
                let finger = written.unwrap_or_else(|| match last {
                    Some((_, at, f)) if tick - at < PLUCKS_APART => other(f),
                    _ => "i",
                });
                (finger, "free")
            }
            _ => match (written, last) {
                (Some(by), _) => (by, "rest"),
                (None, None) => ("i", "rest"),
                // The finger resting on the next lower string plays it.
                (None, Some((string, _, f))) if e.string + 1 == string => (f, "rake"),
                (None, Some((_, _, f))) => (other(f), "rest"),
            },
        };
        let direction =
            marked
                .stroke
                .get(&e.note_id)
                .copied()
                .unwrap_or(if ghost { "ghost" } else { stroke });
        last = Some((e.string, tick, by));
        out.push(StrokeEvent {
            tick,
            strings: vec![e.string],
            direction: direction.into(),
            by: by.into(),
            vel: vel(e.note_id),
            notes: vec![e.note_id],
            offsets: Vec::new(),
        });
    }
    out
}
