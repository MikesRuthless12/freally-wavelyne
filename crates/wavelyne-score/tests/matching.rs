//! The melody check (roadmap TASK-309; owner instructions 52, 53, 56): every
//! classic is caught in any key and at other speeds, generated records are not
//! mistaken for one, three parts of one song tie a record to it, and what is
//! locked is what the rules say.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** `no_generated_record_matches_a_song` (73 genres ×
//! 10 seeds of generated loops, raw and voiced, never mistaken for a song) left with the
//! generator whose records it swept: none is made in Wavelyne. A song from the bundled MIDI
//! Master arrives as notes, and its own check is MIDI Master's. Every other test is unchanged.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::classics;
use wavelyne_score::matching::{check, MatchReport};
use wavelyne_score::model::{
    Arrangement, Origin, Part, PartKind, PlayedNote, PIANO_HIGH, PIANO_LOW,
};

/// A classic's arrangement passed off as a generated one, moved `shift`
/// semitones and played at `num / den` of its speed.
fn disguised(classic: &classics::Classic, shift: i32, num: u32, den: u32) -> Arrangement {
    let mut a = classic.arrangement();
    a.origin = Origin::Generated {
        style_id: "trap".into(),
        base: None,
        song_seed: 1,
    };
    a.key_root = ((i32::from(a.key_root) + shift).rem_euclid(12)) as u8;
    for part in &mut a.parts {
        for n in &mut part.notes {
            let mut p = i32::from(n.pitch) + shift;
            while p > i32::from(PIANO_HIGH) {
                p -= 12;
            }
            while p < i32::from(PIANO_LOW) {
                p += 12;
            }
            n.pitch = p as u8;
            n.start_tick = n.start_tick * num / den;
            n.len_ticks = (n.len_ticks * num / den).max(1);
        }
    }
    a
}

fn names(report: &MatchReport, part: PartKind, title: &str) -> bool {
    report
        .matches
        .iter()
        .any(|m| m.part == part && m.song.as_deref() == Some(title))
}

/// ⛔ Every classic's melody is caught as itself, transposed into every key and
/// written at half and double speed — and its melody is then locked.
#[test]
fn every_classic_matches_itself_in_every_key_and_at_other_speeds() {
    for classic in classics::all() {
        for shift in -6..=5 {
            for (num, den) in [(1, 1), (1, 2), (2, 1)] {
                let a = disguised(classic, shift, num, den);
                let report = check(&a);
                assert!(
                    names(&report, PartKind::Melody, &classic.title),
                    "{} moved {shift} at {num}/{den}: {:?}",
                    classic.id,
                    report.matches
                );
                assert!(report.locked.contains(&PartKind::Melody), "{}", classic.id);
                assert!(
                    !report.locked.contains(&PartKind::Chords),
                    "{} moved {shift} at {num}/{den}: its own chords locked: {:?}",
                    classic.id,
                    report.matches
                );
                assert!(
                    !report.whole_song,
                    "{}: a matched song never leaves whole",
                    classic.id
                );
            }
        }
    }
}

/// ⛔ A classic leaves its chords only, whatever its notes.
#[test]
fn a_classic_leaves_its_chords_only() {
    for classic in classics::all() {
        let report = check(&classic.arrangement());
        assert!(report.classic);
        assert!(!report.whole_song);
        assert!(report.may_leave(PartKind::Chords));
        for part in classic.part_kinds() {
            assert_eq!(
                report.may_leave(part),
                part == PartKind::Chords,
                "{}",
                classic.id
            );
        }
    }
}

/// A line that matches is locked by itself; the record's other lines and its
/// chords may still leave, one at a time — never the whole song.
#[test]
fn one_matching_line_is_locked_by_itself() {
    let classic = classics::by_id("ode-to-joy").expect("Ode to Joy is on the shelf");
    let tune = classic
        .arrangement()
        .parts
        .into_iter()
        .find(|p| p.kind == PartKind::Melody)
        .unwrap();
    let mut a = disguised(classic, 0, 1, 1);
    a.parts.retain(|p| p.kind == PartKind::Chords);
    a.parts
        .push(Part::new(PartKind::Counter, tune.notes.clone()));
    a.parts.push(Part::new(
        PartKind::Melody,
        (0..16)
            .map(|i| {
                PlayedNote::new(
                    0,
                    i * 480,
                    480,
                    [72u8, 79, 76, 84][i as usize % 4] + (i % 3) as u8,
                    90,
                )
            })
            .collect(),
    ));
    a.parts.sort_by_key(|p| p.kind);
    let report = check(&a);
    assert_eq!(
        report.locked,
        vec![PartKind::Counter],
        "{:?}",
        report.matches
    );
    assert!(report.may_leave(PartKind::Melody));
    assert!(report.may_leave(PartKind::Chords));
    assert!(!report.whole_song);
    assert_eq!(report.tied_to, None);
}

/// ⛔ Three parts of one song tie the record to it: every line is locked, even
/// one that matched nothing, and the song is named.
#[test]
fn three_parts_of_one_song_tie_the_record_to_it() {
    let classic = classics::by_id("ode-to-joy").unwrap();
    let melody = classic
        .arrangement()
        .parts
        .into_iter()
        .find(|p| p.kind == PartKind::Melody)
        .unwrap();
    let mut a = disguised(classic, 0, 1, 1);
    // Its tune as the melody and, an octave down, the counter; its chords; and a
    // bass that is nobody's.
    let lower: Vec<PlayedNote> = melody
        .notes
        .iter()
        .map(|n| PlayedNote {
            pitch: n.pitch - 12,
            ..n.clone()
        })
        .collect();
    a.parts.push(Part::new(PartKind::Counter, lower));
    a.parts.push(Part::new(
        PartKind::Bass,
        (0..8)
            .map(|i| PlayedNote::new(0, i * 960, 960, 36 + [0u8, 7, 5, 3][i as usize % 4], 90))
            .collect(),
    ));
    a.parts.sort_by_key(|p| p.kind);
    let report = check(&a);
    assert_eq!(
        report.tied_to.as_deref(),
        Some(classic.title.as_str()),
        "{:?}",
        report.matches
    );
    assert_eq!(
        report.locked,
        vec![PartKind::Melody, PartKind::Counter, PartKind::Bass]
    );
    assert!(report.may_leave(PartKind::Chords));
    assert!(!report.whole_song);
}

/// ⛔ An edit never frees a part (TASK-320; owner instructions 53, 56): a
/// matched melody edited out of recognition is still kept in by the record's
/// own check.
#[test]
fn an_edit_never_frees_a_matched_part() {
    let classic = classics::by_id("ode-to-joy").unwrap();
    let made = disguised(classic, 2, 1, 1);
    let own = check(&made);
    assert!(!own.may_leave(PartKind::Melody), "{:?}", own.matches);
    let mut edited = made.clone();
    for part in edited
        .parts
        .iter_mut()
        .filter(|p| p.kind != PartKind::Chords)
    {
        for (i, n) in part.notes.iter_mut().enumerate() {
            n.pitch = [60u8, 67, 62, 71, 65][i % 5];
            n.len_ticks = 120 + (i as u32 % 3) * 120;
        }
    }
    let mut report = check(&edited);
    assert!(
        report.may_leave(PartKind::Melody),
        "edited out of recognition"
    );
    report.keep(&own);
    assert!(!report.may_leave(PartKind::Melody));
    assert!(!report.whole_song);
    assert!(report.may_leave(PartKind::Chords) || !own.may_leave(PartKind::Chords));
}

/// `line` moved by octaves until it sits wholly above (`up`) or below the
/// `chords`, on the piano; `None` when it cannot.
fn beside(line: &[PlayedNote], chords: &[PlayedNote], up: bool) -> Option<Vec<PlayedNote>> {
    let (lo, hi) = (
        chords.iter().map(|n| n.pitch).min()?,
        chords.iter().map(|n| n.pitch).max()?,
    );
    for octaves in 0..8i32 {
        let shift = if up { octaves * 12 } else { -octaves * 12 };
        let moved: Vec<i32> = line.iter().map(|n| i32::from(n.pitch) + shift).collect();
        let fits = moved
            .iter()
            .all(|&p| (i32::from(PIANO_LOW)..=i32::from(PIANO_HIGH)).contains(&p));
        let clear = if up {
            moved.iter().all(|&p| p > i32::from(hi))
        } else {
            moved.iter().all(|&p| p < i32::from(lo))
        };
        if fits && clear {
            return Some(
                line.iter()
                    .zip(moved)
                    .map(|(n, p)| PlayedNote {
                        pitch: p as u8,
                        ..n.clone()
                    })
                    .collect(),
            );
        }
    }
    None
}

/// ⛔ A line pasted into the Chords part is still a line (the security review
/// of 2026-10-15): a classic's melody copied onto its Chords tab — alone, laid
/// over its chords or under them — locks the Chords, on the classic and on a
/// record passed off as generated; the classic's own chords still leave.
#[test]
fn a_line_pasted_into_the_chords_is_locked() {
    let mut over = 0;
    let mut under = 0;
    for classic in classics::all() {
        let own = classic.arrangement();
        let part = |kind| own.parts.iter().find(|p| p.kind == kind);
        let (Some(melody), Some(chords)) = (part(PartKind::Melody), part(PartKind::Chords)) else {
            continue;
        };
        let mut pastes = vec![("alone", melody.notes.clone())];
        if let Some(line) = beside(&melody.notes, &chords.notes, true) {
            over += 1;
            pastes.push(("over the chords", [chords.notes.clone(), line].concat()));
        }
        if let Some(line) = beside(&melody.notes, &chords.notes, false) {
            under += 1;
            pastes.push(("under the chords", [chords.notes.clone(), line].concat()));
        }
        for (how, notes) in pastes {
            for generated in [false, true] {
                let mut a = own.clone();
                if generated {
                    a.origin = Origin::Generated {
                        style_id: "trap".into(),
                        base: None,
                        song_seed: 1,
                    };
                }
                let chords = a
                    .parts
                    .iter_mut()
                    .find(|p| p.kind == PartKind::Chords)
                    .unwrap();
                chords.notes = notes.clone();
                chords.notes.sort_by_key(|n| (n.start_tick, n.pitch));
                let report = check(&a);
                assert!(
                    !report.may_leave(PartKind::Chords),
                    "{} melody pasted {how} (generated: {generated}): {:?}",
                    classic.id,
                    report.matches
                );
                assert!(!report.whole_song);
            }
        }
    }
    assert!(over > 40 && under > 40, "over {over}, under {under}");
}
