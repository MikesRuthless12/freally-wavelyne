//! The bassist's arranger (PRD FR-058, FR-067; roadmap TASK-089, TASK-091, TASK-373): the
//! Bass part as a bass plays it — every note where it was generated while it is on the neck,
//! a phrase that reaches past it moved by octaves as one (owner instruction 124: a low 808 line
//! plays at its own pitch on the 5-string and an octave up on the 4-string). Its 808 slides
//! stay, to glide along a string.

use super::guitar::{guitar_style, GuitarStyle};
use crate::frets::bass::Reach;
use crate::model::{Arrangement, FrettedSpec, PartAssignment, PartKind, Voicing};

/// Where a bass plays a line: its lowest open string to the top fret of its highest — the
/// upright's to its thumb positions (TASK-094).
pub fn line_range(fretted: &FrettedSpec, reach: Reach) -> (u8, u8) {
    let n = fretted.tuning.len();
    (
        fretted.tuning[0],
        fretted.tuning[n - 1] + reach.top(fretted.frets),
    )
}

/// `arrangement` as the bass `assignment` puts on stage plays it: the Bass part (unless the
/// producer edited it: `keep`) moved by octaves onto the neck, a phrase at a time, never a
/// note lost. Raw voicing leaves it exactly as generated.
pub fn stage(arrangement: &mut Arrangement, assignment: &PartAssignment, keep: &[PartKind]) {
    let Some(fretted) = assignment.spec().fretted else {
        return;
    };
    if arrangement.voicing == Voicing::Raw {
        return;
    }
    let range = line_range(&fretted, Reach::of(assignment.instrument));
    let mut changed = false;
    for part in &mut arrangement.parts {
        if !assignment.plays(part.kind) || keep.contains(&part.kind) {
            continue;
        }
        let mut notes = part.notes.clone();
        notes.sort_by_key(|n| (n.start_tick, n.pitch));
        super::fold_phrases(&mut notes, range, None);
        notes.sort_by_key(|n| (n.start_tick, n.pitch));
        if notes != part.notes {
            part.notes = notes;
            changed = true;
        }
    }
    if changed {
        crate::parts::number(arrangement);
    }
}

/// The bassist a style asks for, from its genre's id: rock's and funk's closed positions, the
/// open strings everywhere else — a walking jazz line rings its open strings, where the jazz
/// guitarist's shells do not.
pub fn bass_style(genre: &str) -> GuitarStyle {
    match guitar_style(genre) {
        GuitarStyle::Jazz => GuitarStyle::Open,
        style => style,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bassist_closes_rock_and_funk_and_opens_the_rest() {
        assert_eq!(bass_style("rock"), GuitarStyle::Rock);
        assert_eq!(bass_style("funk"), GuitarStyle::Funk);
        assert_eq!(bass_style("jazz"), GuitarStyle::Open);
        assert_eq!(bass_style("trap"), GuitarStyle::Open);
    }

    /// Owner instruction 124: a low 808 phrase plays at its own pitch on the 5-string and moves
    /// up an octave as one on the 4-string, its slide's target with it; a phrase on the neck
    /// stays where it was.
    #[test]
    fn a_low_808_phrase_folds_up_on_four_strings_and_stays_on_five() {
        use crate::model::{InstrumentId, Origin, Part, PlayedNote, Scale, PPQ};
        let slid = PlayedNote {
            slide_to: Some(26),
            slide_ms: Some(80),
            ..PlayedNote::new(0, 0, PPQ, 24, 100)
        };
        let notes = vec![
            slid,
            PlayedNote::new(1, PPQ, PPQ, 31, 100),
            // A bar's rest: a phrase of its own, on the neck.
            PlayedNote::new(2, 8 * PPQ, PPQ, 33, 100),
        ];
        let song = Arrangement {
            id: 1,
            origin: Origin::Classic {
                id: "fixture".into(),
            },
            bpm: 140.0,
            time_sig: (4, 4),
            key_root: 0,
            scale: Scale::NaturalMinor,
            bars: 3,
            ppq: PPQ,
            voicing: Voicing::Playable,
            parts: vec![crate::model::Part::new(PartKind::Bass, notes)],
            loop_ticks: 12 * PPQ,
            lyrics: Vec::new(),
            drums: None,
        };
        let played = |strings: u8| {
            let assignment = PartAssignment {
                strings,
                ..PartAssignment::default_for(InstrumentId::PluckBass)
            };
            let mut a = song.clone();
            stage(&mut a, &assignment, &[]);
            let part: &Part = &a.parts[0];
            part.notes
                .iter()
                .map(|n| (n.pitch, n.slide_to))
                .collect::<Vec<_>>()
        };
        assert_eq!(played(5), [(24, Some(26)), (31, None), (33, None)]);
        assert_eq!(played(4), [(36, Some(38)), (43, None), (33, None)]);
    }
}
