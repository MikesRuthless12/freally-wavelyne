//! The melody check (owner instructions 52, 53, 56; PRD FR-073): what of an
//! arrangement may leave the app.
//!
//! All four parts are fingerprinted — the melody, counter-melody and bassline
//! as key-independent interval-and-rhythm steps (Freally MIDI Master's own
//! scheme, `engine::novelty`), the chords as their progression by scale degree
//! — and checked against the classics' own fingerprints and MIDI Master's
//! novelty table (`engine::novelty::bundled`, 834 fingerprints of 47
//! public-domain melodies).
//!
//! - **A line that matches is locked by itself**: the melody, the counter or
//!   the bass. A progression cannot be owned, so chords are locked only when
//!   they carry a line: a melody pasted onto the Chords part, alone, over the
//!   chords or under them, is still that melody. Every part is read as its
//!   onsets' top notes (MIDI Master's way) and as its highest and lowest
//!   voices ([`skyline`], [`floor`]).
//! - **Tied to a listed song** when three or more of the four parts match the
//!   same song: then every line is locked, and only the chords may leave.
//! - **A whole song never leaves** once any line matches (instruction 56).
//! - **A classic** leaves its chords only, and those only while they carry
//!   none of its lines.
//! - **An import** is checked as it came in, and carries that check (TASK-317):
//!   an edit never frees what it locked.
//!
//! ⚠ MIDI Master's table is hashes of melodies and nothing else, so a line that
//! hits it is named as *a well-known melody*, and it can never make a tie.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use engine::novelty::{self, Step};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::classics;
use crate::hands::TOGETHER_TICKS;
use crate::model::{Arrangement, Origin, Part, PartKind, PlayedNote};

/// The steps a line needs before it can match: MIDI Master's tight screen,
/// eight steps — nine notes — in a row.
pub const LINE_STEPS: usize = novelty::N_TIGHT;
/// The chord changes a progression needs before it can match.
pub const PROGRESSION_CHANGES: usize = 4;
/// Parts of one song that tie an arrangement to it.
pub const TIE: usize = 3;
/// The fingerprints a chords part must share with one song (or MIDI Master's
/// table) before it is read as carrying a line: a pasted melody shares dozens,
/// a chord figure that happens to move like one a single window or two.
pub const CHORD_LINE_HITS: usize = 3;

/// What the check found, riding on the arrangement (`arrangement_get`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MatchReport {
    /// The parts that may not leave: drag, Export and the whole song.
    pub locked: Vec<PartKind>,
    /// Whether *Drag all* and a whole-song Export are allowed.
    pub whole_song: bool,
    /// Each part that matched, and what it matched: a classic's title, or
    /// `None` for MIDI Master's table (a well-known melody).
    pub matches: Vec<PartMatch>,
    /// The song three or more parts match, by title.
    pub tied_to: Option<String>,
    /// A classic: only its chords leave.
    pub classic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartMatch {
    pub part: PartKind,
    /// The classic's title; `None` is a melody in MIDI Master's table.
    pub song: Option<String>,
}

impl MatchReport {
    /// Whether `part` may leave the app.
    pub fn may_leave(&self, part: PartKind) -> bool {
        !self.locked.contains(&part)
    }

    /// What `other` keeps in stays in: the record's own check beside its
    /// edited one — an edit never frees a part (owner instructions 53, 56;
    /// roadmap TASK-320).
    pub fn keep(&mut self, other: &MatchReport) {
        for kind in &other.locked {
            if !self.locked.contains(kind) {
                self.locked.push(*kind);
            }
        }
        self.locked.sort();
        self.whole_song &= other.whole_song;
        for hit in &other.matches {
            if !self.matches.contains(hit) {
                self.matches.push(hit.clone());
            }
        }
        if self.tied_to.is_none() {
            self.tied_to.clone_from(&other.tied_to);
        }
        self.classic |= other.classic;
    }
}

/// `notes` as the engine's notes, for its fingerprint.
fn engine_notes(notes: &[PlayedNote]) -> Vec<engine::pattern::Note> {
    notes.iter().map(PlayedNote::to_engine).collect()
}

/// A line's steps, MIDI Master's way (one note per onset, the top of a stack).
pub fn steps(notes: &[PlayedNote]) -> Vec<Step> {
    novelty::steps(&engine_notes(notes))
}

/// The fewest different keys a window must touch to be a tune: a figure on
/// one or two keys (an 808 on one note, a trill, a repeated chord's top) is
/// every song's and nobody's.
pub const TUNE_KEYS: usize = 3;

/// A line's fingerprints: every [`LINE_STEPS`]-step window that is a tune (MIDI
/// Master's hash of it), at its own speed.
fn line_prints(notes: &[PlayedNote]) -> BTreeSet<u64> {
    let steps = steps(notes);
    if steps.len() < LINE_STEPS {
        return BTreeSet::new();
    }
    let hashes = novelty::grams(&steps, LINE_STEPS);
    steps
        .windows(LINE_STEPS)
        .zip(hashes)
        .filter(|(window, _)| {
            let mut at = 0i32;
            let mut keys = BTreeSet::from([0]);
            for step in *window {
                at += i32::from(step.interval);
                keys.insert(at);
            }
            keys.len() >= TUNE_KEYS
        })
        .map(|(_, hash)| hash)
        .collect()
}

/// How long a note held over another's onset must go on sounding to hide it:
/// a sixteenth, so a legato overlap never does.
const HELD_TICKS: u32 = crate::model::PPQ / 4;

/// One voice of `notes`: at each onset the note furthest toward `outer`
/// (higher for the top voice), unless a note already sounding there lies
/// further out — the line a listener hears on the outside of the part.
fn outer_voice(notes: &[PlayedNote], outer: impl Fn(u8, u8) -> bool) -> Vec<PlayedNote> {
    let mut sorted: Vec<&PlayedNote> = notes.iter().collect();
    sorted.sort_by_key(|n| n.start_tick);
    let mut out: Vec<PlayedNote> = Vec::new();
    let mut i = 0;
    while i < sorted.len() {
        let at = sorted[i].start_tick;
        let mut best = sorted[i];
        while i < sorted.len() && sorted[i].start_tick <= at + TOGETHER_TICKS {
            if outer(sorted[i].pitch, best.pitch) {
                best = sorted[i];
            }
            i += 1;
        }
        let hidden = sorted.iter().any(|n| {
            n.start_tick < at
                && n.start_tick + n.len_ticks > at + HELD_TICKS
                && outer(n.pitch, best.pitch)
        });
        if !hidden {
            out.push(best.clone());
        }
    }
    out
}

/// The part's highest voice: a melody laid over chords.
pub fn skyline(notes: &[PlayedNote]) -> Vec<PlayedNote> {
    outer_voice(notes, |a, b| a > b)
}

/// The part's lowest voice: a melody laid under chords.
pub fn floor(notes: &[PlayedNote]) -> Vec<PlayedNote> {
    outer_voice(notes, |a, b| a < b)
}

/// The lines `part` is read as: its onsets' top notes (a line's, MIDI
/// Master's way; not a chord part's, whose top is not a tune) and its highest
/// and lowest voices.
fn voices(part: &Part) -> Vec<Vec<PlayedNote>> {
    let mut voices = vec![skyline(&part.notes), floor(&part.notes)];
    if part.kind != PartKind::Chords {
        voices.push(part.notes.clone());
    }
    voices
}

/// `notes` at `num / den` of their speed — what the same tune written in other
/// note values is.
fn scaled(notes: &[PlayedNote], num: u32, den: u32) -> Vec<PlayedNote> {
    notes
        .iter()
        .map(|n| PlayedNote {
            start_tick: n.start_tick * num / den,
            len_ticks: (n.len_ticks * num / den).max(1),
            ..n.clone()
        })
        .collect()
}

/// The root of a set of pitch classes: the one with the most of a third, a
/// fifth and a seventh above it; the lowest note's when nothing stacks.
fn root_of(pitches: &[u8]) -> Option<u8> {
    let lowest = pitches.iter().min()? % 12;
    let pcs: BTreeSet<u8> = pitches.iter().map(|p| p % 12).collect();
    let score = |r: u8| {
        let has = |i: u8| pcs.contains(&((r + i) % 12));
        u8::from(has(3) || has(4)) * 2 + u8::from(has(7)) * 2 + u8::from(has(10) || has(11))
    };
    let best = pcs
        .iter()
        .copied()
        .max_by_key(|&r| (score(r), u8::from(r == lowest)))?;
    Some(if score(best) == 0 { lowest } else { best })
}

/// A chords part's progression: the root of each struck chord as semitones
/// above the key, a repeated chord once.
pub fn progression(chords: &[PlayedNote], key_root: u8) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < chords.len() {
        let at = chords[i].start_tick;
        let mut group = Vec::new();
        while i < chords.len() && chords[i].start_tick <= at + TOGETHER_TICKS {
            group.push(chords[i].pitch);
            i += 1;
        }
        if let Some(root) = root_of(&group) {
            let degree = (root + 12 - key_root % 12) % 12;
            if out.last() != Some(&degree) {
                out.push(degree);
            }
        }
    }
    out
}

/// A progression's fingerprints: every [`PROGRESSION_CHANGES`]-change window.
fn progression_prints(degrees: &[u8]) -> BTreeSet<Vec<u8>> {
    degrees
        .windows(PROGRESSION_CHANGES)
        .map(<[u8]>::to_vec)
        .collect()
}

/// One classic's fingerprints.
struct SongPrints {
    title: String,
    /// Every line of the song, each voice of it, at half, its own and double
    /// speed.
    lines: BTreeSet<u64>,
    progression: BTreeSet<Vec<u8>>,
}

/// The classics' fingerprints, made once.
fn songs() -> &'static [SongPrints] {
    static SONGS: OnceLock<Vec<SongPrints>> = OnceLock::new();
    SONGS.get_or_init(|| {
        classics::all()
            .iter()
            .map(|classic| {
                let arrangement = classic.arrangement();
                let mut lines = BTreeSet::new();
                let mut progression = BTreeSet::new();
                for part in &arrangement.parts {
                    // A chord part is its progression; its top line is not a tune.
                    if part.kind == PartKind::Chords {
                        progression.extend(progression_prints(&self::progression(
                            &part.notes,
                            arrangement.key_root,
                        )));
                        continue;
                    }
                    for voice in voices(part) {
                        for (num, den) in [(1, 2), (1, 1), (2, 1)] {
                            lines.extend(line_prints(&scaled(&voice, num, den)));
                        }
                    }
                }
                SongPrints {
                    title: classic.title.clone(),
                    lines,
                    progression,
                }
            })
            .collect()
    })
}

/// What `part`'s lines match: every classic they quote, and whether one is in
/// MIDI Master's table.
fn line_matches(part: &Part) -> (Vec<usize>, bool) {
    let need = if part.kind == PartKind::Chords {
        CHORD_LINE_HITS
    } else {
        1
    };
    let voices = voices(part);
    let prints: BTreeSet<u64> = voices.iter().flat_map(|v| line_prints(v)).collect();
    let songs = songs()
        .iter()
        .enumerate()
        .filter(|(_, song)| song.lines.intersection(&prints).count() >= need)
        .map(|(i, _)| i)
        .collect();
    let table = novelty::bundled();
    let in_table: BTreeSet<u64> = voices
        .iter()
        .flat_map(|v| novelty::grams(&steps(v), LINE_STEPS))
        .filter(|&hash| table.contains(hash))
        .collect();
    (songs, in_table.len() >= need)
}

/// Lock `part` in `report` when one of its lines matches: what it matched is
/// named, and the songs it quotes are returned.
fn lock_line(report: &mut MatchReport, part: &Part) -> Vec<usize> {
    let (matched, table) = line_matches(part);
    for &i in &matched {
        report.matches.push(PartMatch {
            part: part.kind,
            song: Some(songs()[i].title.clone()),
        });
    }
    if table {
        report.matches.push(PartMatch {
            part: part.kind,
            song: None,
        });
    }
    if !matched.is_empty() || table {
        report.locked.push(part.kind);
    }
    matched
}

/// Check `arrangement`: what may leave, and why not.
pub fn check(arrangement: &Arrangement) -> MatchReport {
    let mut report = MatchReport {
        whole_song: true,
        ..MatchReport::default()
    };
    if let Origin::Classic { .. } = arrangement.origin {
        report.classic = true;
        report.whole_song = false;
        for part in &arrangement.parts {
            if part.kind == PartKind::Chords {
                lock_line(&mut report, part);
            } else {
                report.locked.push(part.kind);
            }
        }
        report.locked.sort_unstable();
        return report;
    }
    // Per song, the parts that match it.
    let mut by_song: BTreeMap<usize, BTreeSet<PartKind>> = BTreeMap::new();
    for part in &arrangement.parts {
        if part.kind == PartKind::Chords {
            let prints = progression_prints(&progression(&part.notes, arrangement.key_root));
            for (i, song) in songs().iter().enumerate() {
                if !song.progression.is_disjoint(&prints) {
                    by_song.entry(i).or_default().insert(PartKind::Chords);
                }
            }
        }
        for i in lock_line(&mut report, part) {
            by_song.entry(i).or_default().insert(part.kind);
        }
    }
    // Tied: three or more parts of one song, the first such song by the shelf.
    if let Some((&i, _)) = by_song.iter().find(|(_, parts)| parts.len() >= TIE) {
        report.tied_to = Some(songs()[i].title.clone());
        for part in &arrangement.parts {
            if part.kind != PartKind::Chords && !report.locked.contains(&part.kind) {
                report.locked.push(part.kind);
            }
        }
        if let Some(chords) = by_song[&i].get(&PartKind::Chords) {
            let hit = PartMatch {
                part: *chords,
                song: Some(songs()[i].title.clone()),
            };
            if !report.matches.contains(&hit) {
                report.matches.push(hit);
            }
        }
    }
    report.locked.sort_unstable();
    report.locked.dedup();
    report.whole_song = report.locked.is_empty();
    if let Origin::ImportedAudio {
        check: Some(own), ..
    }
    | Origin::ImportedMidi {
        check: Some(own), ..
    } = &arrangement.origin
    {
        report.keep(own);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_is_found_under_its_third_and_fifth_in_any_inversion() {
        assert_eq!(root_of(&[60, 64, 67]), Some(0));
        assert_eq!(root_of(&[64, 67, 72]), Some(0));
        assert_eq!(root_of(&[67, 71, 74, 77]), Some(7));
        assert_eq!(root_of(&[62]), Some(2));
    }

    #[test]
    fn a_progression_counts_a_repeated_chord_once() {
        fn chord(at: u32, ps: &[u8]) -> Vec<PlayedNote> {
            ps.iter()
                .map(|&p| PlayedNote::new(0, at, 960, p, 80))
                .collect()
        }
        let notes: Vec<PlayedNote> = [
            chord(0, &[48, 52, 55]),
            chord(960, &[48, 52, 55]),
            chord(1920, &[53, 57, 60]),
            chord(2880, &[55, 59, 62]),
        ]
        .concat();
        assert_eq!(progression(&notes, 0), vec![0, 5, 7]);
        // In G, the same chords are IV, bVII, I.
        assert_eq!(progression(&notes, 7), vec![5, 10, 0]);
    }
}
