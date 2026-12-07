//! MIDI Master's 808 slides (PRD FR-067; roadmap TASK-091), defined once for the sound, the
//! stage and the drag.
//!
//! A sliding note is one note in MIDI Master's pattern (`engine::pattern::Note.slide_to_pitch`):
//! it holds its own pitch to halfway ([`crossover`]), then travels to its target over
//! `slide_ms` (`None`: the rest of the note). A MIDI file has no glide, so MIDI Master writes it
//! as an overlapping pair ([`pair`]): the origin up to the crossover and a little past it, the
//! target from the crossover to the note's end — a DAW's sampler reads the overlap as
//! portamento. Handscore writes exactly that pair wherever a note cannot glide: a keyboard, the
//! drag, a hosted plugin.
//!
//! On a bass the finger plucks once and slides along the string to the target fret, crossing a
//! wire a semitone ([`glide_steps`]); the sound steps its pitch on the same ticks.

use crate::model::{ms_per_tick, PlayedNote, PPQ};

/// How far a slide's two notes overlap when the take names no overlap: a 32nd, MIDI Master's
/// writer's own (`engine::midi`).
pub const OVERLAP_TICKS: u32 = PPQ / 8;

/// Where in a sliding note the target takes over: halfway — MIDI Master's
/// `engine::midi::slide_crossover`, the one rule its file and its sampler share.
pub fn crossover(len_ticks: u32) -> u32 {
    engine::midi::slide_crossover(len_ticks)
}

/// The pitch `note` glides to, when it truly slides: a target other than its own pitch, on a
/// note long enough to hold a pair (MIDI Master's writer's own test).
pub fn target(note: &PlayedNote) -> Option<u8> {
    note.slide_to
        .filter(|&t| t != note.pitch && note.len_ticks >= 4)
}

/// The overlapping pair MIDI Master exports a sliding note as: the origin from its start to the
/// crossover and the overlap past it, the target from the crossover to the note's end — both
/// inside the note's own span. `None` for a note that does not slide. The pair keeps the note's
/// id and velocity; a caller numbering notes numbers the second.
pub fn pair(note: &PlayedNote) -> Option<[PlayedNote; 2]> {
    let to = target(note)?;
    let len = note.len_ticks;
    let half = crossover(len);
    let overlap = note
        .slide_overlap_ticks
        .map_or(OVERLAP_TICKS, u32::from)
        .clamp(1, len / 4);
    let plain = |start_tick: u32, len_ticks: u32, pitch: u8| PlayedNote {
        start_tick,
        len_ticks,
        pitch,
        ..PlayedNote::new(note.id, 0, 0, 0, note.vel)
    };
    Some([
        plain(note.start_tick, half + overlap, note.pitch),
        plain(note.start_tick + half, len - half, to),
    ])
}

/// `notes` with every sliding note as its pair (sorted, the second of each numbered after the
/// last id): what a keyboard plays, a hosted plugin hears and the drag writes.
pub fn paired(notes: &[PlayedNote]) -> Vec<PlayedNote> {
    let mut next = notes.iter().map(|n| n.id + 1).max().unwrap_or(0);
    let mut out = Vec::with_capacity(notes.len());
    for n in notes {
        match pair(n) {
            Some([origin, mut to]) => {
                to.id = next;
                next += 1;
                out.push(origin);
                out.push(to);
            }
            None => {
                let mut plain = n.clone();
                plain.slide_to = None;
                plain.slide_ms = None;
                plain.slide_overlap_ticks = None;
                out.push(plain);
            }
        }
    }
    out.sort_by_key(|n| (n.start_tick, n.pitch));
    out
}

/// How long before its note's end a glide arrives at most ([`glide_steps`]): the time the
/// hand has to leave for the next note — a fretting finger's own early let-go (TASK-079) —
/// but never more than a quarter of the note.
pub const GLIDE_LEAD_MS: f64 = 60.0;

/// The ticks a glide of `note` from `from_fret` to `to_fret` on one string crosses each fret
/// wire at `bpm`: from the crossover, evenly over the slide's time (`slide_ms`, `None` the
/// rest of the note), the last step on arrival — at least a tick, and [`GLIDE_LEAD_MS`]
/// before the note's end, so the finger is free to leave on time. A glide of no time steps
/// every fret at the crossover.
pub fn glide_steps(note: &PlayedNote, from_fret: u8, to_fret: u8, bpm: f32) -> Vec<u32> {
    let count = u32::from(from_fret.abs_diff(to_fret));
    if count == 0 {
        return Vec::new();
    }
    let per_tick = ms_per_tick(bpm);
    let half = crossover(note.len_ticks);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lead = ((GLIDE_LEAD_MS / per_tick).round() as u32).min(note.len_ticks / 4);
    let rest = note.len_ticks.saturating_sub(half + lead).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let travel = note.slide_ms.map_or(rest, |ms| {
        ((f64::from(ms) / per_tick).round() as u32).min(rest)
    });
    let at = note.start_tick + half;
    (1..=count).map(|i| at + travel * i / count).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sliding(len: u32, to: u8, ms: Option<u16>, overlap: Option<u16>) -> PlayedNote {
        PlayedNote {
            slide_to: Some(to),
            slide_ms: ms,
            slide_overlap_ticks: overlap,
            ..PlayedNote::new(7, 960, len, 36, 100)
        }
    }

    /// MIDI Master's writer (`engine::midi`): the origin to the crossover and a 32nd past it,
    /// the target from the crossover to the end.
    #[test]
    fn a_slide_is_the_pair_midi_master_writes() {
        let [origin, to] = pair(&sliding(960, 41, None, None)).unwrap();
        assert_eq!(
            (origin.start_tick, origin.len_ticks, origin.pitch),
            (960, 480 + 120, 36)
        );
        assert_eq!((to.start_tick, to.len_ticks, to.pitch), (1440, 480, 41));
        // the take's own overlap, clamped to a quarter of the note
        let [origin, _] = pair(&sliding(960, 41, None, Some(480))).unwrap();
        assert_eq!(origin.len_ticks, 480 + 240);
        // no glide to itself, nor on a note too short to hold a pair
        assert!(pair(&sliding(960, 36, None, None)).is_none());
        assert!(pair(&sliding(3, 41, None, None)).is_none());
    }

    #[test]
    fn paired_numbers_each_target_after_the_last_id() {
        let notes = vec![
            sliding(960, 41, None, None),
            PlayedNote::new(9, 0, 480, 31, 90),
        ];
        let out = paired(&notes);
        let ids: Vec<(u32, u8)> = out.iter().map(|n| (n.id, n.pitch)).collect();
        assert_eq!(ids, [(9, 31), (7, 36), (10, 41)]);
        assert!(out.iter().all(|n| n.slide_to.is_none()));
    }

    #[test]
    fn a_glide_crosses_a_wire_a_semitone_from_the_crossover() {
        // the rest of the note but 60 ms (115 ticks at 120 BPM): 365 ticks for 5 frets,
        // arriving 115 ticks before its end
        let steps = glide_steps(&sliding(960, 41, None, None), 3, 8, 120.0);
        assert_eq!(steps, [960 + 480 + 73, 1586, 1659, 1732, 1805]);
        assert_eq!(1920 - steps[4], 115);
        // 100 ms at 120 BPM is 192 ticks
        let steps = glide_steps(&sliding(960, 41, Some(100), None), 3, 8, 120.0);
        assert_eq!(steps.last(), Some(&(1440 + 192)));
        // a hard jump: every wire at the crossover
        let steps = glide_steps(&sliding(960, 33, Some(0), None), 5, 2, 120.0);
        assert_eq!(steps, [1440, 1440, 1440]);
    }
}
