//! The guitarist's arranger and planner over every classic (roadmap TASK-074, TASK-077; PRD
//! FR-057, FR-067): each on every guitar, the Chords part voiced as the guitar plays it, and
//! the Melody on the electric —
//! - every strummed chord a shape of the table, sounding only its chord's tones, within four
//!   frets;
//! - one note a string at any moment, every note fretted, one place a finger, each note heard
//!   as long as it is fretted;
//! - a line keeps every onset and pitch class, moved by octaves only;
//! - ⛔ never a legato move inside a chord.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** Handscore swept 73 genres × 10 seeds of generated
//! loops. No generator came into Wavelyne, so the sweep is over every classic instead — its
//! chords read as the song's stage reads a chord plan (`song::chords_of`), on stage as a
//! classic is (no genre, so the default picking and strum). Every rule is the same, word for
//! word.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeSet;

use wavelyne_score::arrange::guitar::{
    genre_of, guitar_style, picking, shape_for, stage, Picking,
};
use wavelyne_score::arrange::pianist;
use wavelyne_score::arrange::shapes::{SHAPES, STANDARD};
use wavelyne_score::classics;
use wavelyne_score::hands::{plan_for, TOGETHER_TICKS};
use wavelyne_score::model::{
    chord_at, Arrangement, ChordMark, FretEvent, InstrumentId, PartAssignment, PartKind, Voicing,
};
use wavelyne_score::song::chords_of;
use wavelyne_score::strokes::performed;

/// Every classic: its id, its chord plan, and its loop in Playable voicing (as a song's stage
/// shows one: the pianist's voicing, every note numbered).
fn classics() -> Vec<(String, Vec<ChordMark>, Arrangement)> {
    classics::all()
        .iter()
        .map(|c| {
            let mut a = c.arrangement();
            let chords = a
                .parts
                .iter()
                .find(|p| p.kind == PartKind::Chords)
                .map_or_else(Vec::new, |p| chords_of(&p.notes));
            a.voicing = Voicing::Playable;
            a.parts = pianist(&a.parts, &chords, Voicing::Playable);
            wavelyne_score::parts::number(&mut a);
            (c.id.clone(), chords, a)
        })
        .collect()
}

/// The record on stage on `instrument` playing `part`.
fn on_guitar(
    shown: &Arrangement,
    chords: &[ChordMark],
    instrument: InstrumentId,
    part: PartKind,
) -> (Arrangement, PartAssignment) {
    let assignment = PartAssignment {
        plays: vec![part],
        ..PartAssignment::default_for(instrument)
    };
    let mut a = shown.clone();
    stage(&mut a, chords, &assignment, &[]);
    (a, assignment)
}

/// Where one finger is in two places at once: a finger holding a note that still sounds when
/// it frets another — at another fret, or at the same fret over an open string sounding between
/// (a barre lies over every string between its ends).
fn a_finger_twice(frets: &[FretEvent]) -> Option<String> {
    let sounding = |e: &FretEvent, t: u32| {
        e.start_tick <= t && t + TOGETHER_TICKS < e.start_tick + e.len_ticks
    };
    for f in frets {
        let t = f.start_tick;
        for e in frets
            .iter()
            .filter(|e| e.note_id != f.note_id && sounding(e, t))
        {
            if e.finger == 0
                || e.finger != f.finger
                || e.technique == "slide"
                || f.technique == "slide"
            {
                continue;
            }
            let (lo, hi) = (e.string.min(f.string), e.string.max(f.string));
            let open_between = frets.iter().any(|o| {
                o.fret == 0
                    && o.string > lo
                    && o.string < hi
                    && (o.start_tick == t || sounding(o, t))
            });
            if e.fret != f.fret || open_between {
                return Some(format!(
                    "finger {} at {}:{} still sounding when it frets {}:{} at {t}",
                    f.finger, e.string, e.fret, f.string, f.fret
                ));
            }
        }
    }
    None
}

/// Whether the frets struck at one moment are a placement of a table shape.
fn a_table_shape(struck: &[&FretEvent], frets: u8) -> bool {
    let mut want = [None; 6];
    for e in struck {
        want[usize::from(e.string)] = Some(e.fret);
    }
    SHAPES
        .iter()
        .any(|shape| (0..12).any(|root| shape.place(root, frets).is_some_and(|p| p.frets == want)))
}

#[test]
fn every_classic_is_voiced_and_fretted_as_a_guitarist_plays_it() {
    let guitars = [
        InstrumentId::Guitar,
        InstrumentId::NylonGuitar,
        InstrumentId::ElectricGuitar,
        InstrumentId::MutedGuitar,
    ];
    let mut chords_seen = 0usize;
    let mut problems: Vec<String> = Vec::new();
    for (id, chords, shown) in classics() {
        let genre = genre_of(&shown).to_owned();
        for instrument in guitars {
            let spec = instrument.spec().fretted.unwrap();
            let (a, assignment) = on_guitar(&shown, &chords, instrument, PartKind::Chords);
            let plan = plan_for(&a, &assignment);
            let tag = format!("{id} {instrument:?}");
            if !plan.unreachable.is_empty() {
                let notes = &a
                    .parts
                    .iter()
                    .find(|p| p.kind == PartKind::Chords)
                    .unwrap()
                    .notes;
                let near: Vec<_> = plan
                    .unreachable
                    .iter()
                    .flat_map(|&id| {
                        let n = notes.iter().find(|n| n.id == id).unwrap();
                        notes
                            .iter()
                            .filter(move |m| {
                                m.start_tick < n.start_tick + n.len_ticks
                                    && n.start_tick < m.start_tick + m.len_ticks
                            })
                            .map(|m| (m.id, m.start_tick, m.len_ticks, m.pitch))
                    })
                    .collect();
                problems.push(format!(
                    "{tag}: unreachable {:?} among {near:?}",
                    plan.unreachable
                ));
            }
            let Some(part) = a.parts.iter().find(|p| p.kind == PartKind::Chords) else {
                continue;
            };
            let heard = part.notes.len();
            if plan.frets.len() != heard && !part.muted {
                problems.push(format!(
                    "{tag}: {} of {heard} notes fretted",
                    plan.frets.len()
                ));
            }
            // One note a string at any moment.
            for (i, e) in plan.frets.iter().enumerate() {
                let at_once = plan.frets[i + 1..]
                    .iter()
                    .any(|f| f.string == e.string && f.start_tick.abs_diff(e.start_tick) <= 20);
                if at_once {
                    problems.push(format!(
                        "{tag}: two notes on string {} at {}",
                        e.string, e.start_tick
                    ));
                }
            }
            if let Some(twice) = a_finger_twice(&plan.frets) {
                problems.push(format!("{tag}: {twice}"));
            }
            // What is heard is what is fretted: each note ends where the plan lets it go.
            let heard = performed(&a, &plan);
            for e in &plan.frets {
                let n = heard
                    .parts
                    .iter()
                    .flat_map(|p| &p.notes)
                    .find(|n| n.id == e.note_id)
                    .unwrap();
                let end = n.start_tick + n.len_ticks;
                if end != e.start_tick + e.len_ticks && n.len_ticks > 1 {
                    problems.push(format!(
                        "{tag}: note {} heard to {end}, fretted to {}",
                        e.note_id,
                        e.start_tick + e.len_ticks
                    ));
                }
            }
            // Each moment's strum.
            let onsets: BTreeSet<u32> = plan.frets.iter().map(|e| e.start_tick).collect();
            let strum = picking(instrument, PartKind::Chords, &genre) != Picking::Fingers;
            for &t in &onsets {
                let struck: Vec<&FretEvent> =
                    plan.frets.iter().filter(|e| e.start_tick == t).collect();
                if struck.len() > 1 && struck.iter().any(|e| e.technique != "pick") {
                    problems.push(format!("{tag}: a legato move inside the chord at {t}"));
                }
                if let Some(c) = chord_at(&chords, t) {
                    for e in &struck {
                        let pc = (spec.tuning[usize::from(e.string)] + e.fret) % 12;
                        if !c.tones.iter().any(|&tone| tone % 12 == pc) {
                            problems.push(format!("{tag}: {pc} at {t} is not in {:?}", c.tones));
                        }
                    }
                }
                if strum && struck.len() >= 3 {
                    chords_seen += 1;
                    let shaped = chord_at(&chords, t).is_some_and(|c| {
                        shape_for(
                            c.root % 12,
                            &c.tones.iter().map(|x| x % 12).collect::<Vec<_>>(),
                            &spec,
                            guitar_style(&genre),
                            None,
                        )
                        .is_some()
                    });
                    if shaped && spec.tuning == STANDARD && !a_table_shape(&struck, spec.frets) {
                        let frets: Vec<_> = struck.iter().map(|e| (e.string, e.fret)).collect();
                        problems.push(format!("{tag}: no table shape at {t}: {frets:?}"));
                    }
                    let fretted: Vec<u8> =
                        struck.iter().map(|e| e.fret).filter(|&f| f > 0).collect();
                    if let (Some(lo), Some(hi)) = (fretted.iter().min(), fretted.iter().max()) {
                        if hi - lo > 4 {
                            problems.push(format!("{tag}: a span of {} at {t}", hi - lo));
                        }
                    }
                }
            }
        }
        // The Melody on the electric guitar: every onset and pitch class, on the neck.
        let (a, assignment) = on_guitar(
            &shown,
            &chords,
            InstrumentId::ElectricGuitar,
            PartKind::Melody,
        );
        let source = shown.clone();
        let line = |a: &Arrangement| {
            a.parts
                .iter()
                .find(|p| p.kind == PartKind::Melody)
                .map(|p| {
                    p.notes
                        .iter()
                        .map(|n| (n.start_tick, n.pitch % 12))
                        .collect::<Vec<_>>()
                })
        };
        if line(&a) != line(&source) {
            problems.push(format!("{id}: the melody lost a note or a pitch class"));
        }
        let plan = plan_for(&a, &assignment);
        if !plan.unreachable.is_empty() {
            let notes = &a
                .parts
                .iter()
                .find(|p| p.kind == PartKind::Melody)
                .unwrap()
                .notes;
            let near: Vec<_> = plan
                .unreachable
                .iter()
                .flat_map(|&id| {
                    let n = notes.iter().find(|n| n.id == id).unwrap();
                    notes
                        .iter()
                        .filter(move |m| {
                            m.start_tick < n.start_tick + n.len_ticks
                                && n.start_tick < m.start_tick + m.len_ticks
                        })
                        .map(|m| (m.id, m.start_tick, m.len_ticks, m.pitch))
                })
                .collect();
            problems.push(format!(
                "{id}: melody unreachable {:?} among {near:?}",
                plan.unreachable
            ));
        }
    }
    assert!(chords_seen > 1000, "only {chords_seen} strums looked at");
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        problems[..problems.len().min(40)].join("\n")
    );
}
