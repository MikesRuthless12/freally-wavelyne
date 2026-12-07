//! An import (PRD FR-034, FR-035; roadmap TASK-098, TASK-099): a recording's or a `.mid`'s
//! parts as the loop on stage — its melody, chords, bass and counter-melody kept and its drums
//! dropped (the drummer's are generated, Add drums), at the file's own tempo and metre, at most
//! [`IMPORT_MAX_BARS`] (a longer file is cut, and says so), in Raw voicing: the notes as they
//! were played, every one the hands can reach on the keys.
//!
//! ⛔ **Through the Song view's own staging.** The parts become one section of a song
//! ([`crate::song::fill::place`]: each clip measured in the song's bar) and the loop on stage is
//! that song as the stage plays it ([`crate::song::SongDoc::stage_as`]): folded onto the
//! keyboard, voiced, numbered — the one way a song's parts reach the stage.

use std::collections::BTreeMap;

use engine::pattern::{Part as EnginePart, Pattern, PatternRef, Scale, Section, SectionKind, Song};
use engine::smf_read;

use crate::matching;
use crate::model::{bar_ticks, Arrangement, Origin, PartKind, Voicing, BPM_MAX, BPM_MIN, PPQ};
use crate::song::{fill, SongDoc};

/// The longest an import plays, in bars (PRD FR-034): a longer file is cut here.
pub const IMPORT_MAX_BARS: u16 = 32;
/// The latest beat one an audio import's recording may have (the reader's five minutes).
pub const MAX_OFFSET_SECONDS: f32 = 300.0;

/// An import on its way to the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// The loop, in Raw voicing, its origin the file's name.
    pub arrangement: Arrangement,
    /// The parts it holds, in the stage's order (what the page says it found).
    pub found: Vec<PartKind>,
    /// The file's own length in bars, when it was longer than [`IMPORT_MAX_BARS`] and cut.
    pub truncated_from: Option<u16>,
}

/// Why a file brought nothing to the stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// No melody, chords, bass or counter-melody in it: a drum loop, a voice alone, silence.
    Empty,
    /// What it holds cannot stand on the stage (`reason` says why).
    Refused(String),
}

/// Whether `pattern` holds a note.
fn sounds(pattern: &Pattern) -> bool {
    pattern
        .lanes
        .iter()
        .any(|lane| lane.notes.iter().any(|n| n.len_ticks > 0))
}

/// `pattern`'s length in bars of `time_sig` (a clip in another metre measured again, rounded up).
fn bars_in(pattern: &Pattern, time_sig: (u8, u8)) -> u32 {
    if (pattern.time_sig_num, pattern.time_sig_den) == time_sig {
        return u32::from(pattern.bars);
    }
    let own = u64::from(pattern.bars)
        * u64::from(bar_ticks((pattern.time_sig_num, pattern.time_sig_den)));
    u32::try_from(own.div_ceil(u64::from(bar_ticks(time_sig).max(1)))).unwrap_or(u32::MAX)
}

/// The key the parts' notes are written in when the file named none: the major key with the
/// fewest sharps or flats whose scale holds the most of their sounding time (C before a tie) —
/// the key signature a reader expects; a minor piece reads in its relative major's.
fn written_key(clips: &[(EnginePart, Pattern)]) -> u8 {
    const BY_ACCIDENTALS: [u8; 12] = [0, 7, 5, 2, 10, 9, 3, 4, 8, 11, 1, 6];
    const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
    let mut time = [0u64; 12];
    for (_, pattern) in clips {
        for note in pattern.lanes.iter().flat_map(|lane| &lane.notes) {
            time[usize::from(note.pitch % 12)] += u64::from(note.len_ticks.max(1));
        }
    }
    let held = |root: u8| -> u64 {
        MAJOR
            .iter()
            .map(|step| time[usize::from((root + step) % 12)])
            .sum()
    };
    BY_ACCIDENTALS
        .iter()
        .enumerate()
        .max_by_key(|&(at, &root)| (held(root), std::cmp::Reverse(at)))
        .map_or(0, |(_, &root)| root)
}

/// `clips` (a file's parts, as the shared reader or extractor split them) as the loop on stage:
/// the drums dropped, at `bpm` and `time_sig`, in `key` (`(root, minor)` as the file named it,
/// else the one its notes are written in), cut to [`IMPORT_MAX_BARS`], from `origin`.
pub fn from_clips(
    clips: Vec<(EnginePart, Pattern)>,
    bpm: f32,
    time_sig: (u8, u8),
    key: Option<(u8, bool)>,
    origin: Origin,
) -> Result<Imported, ImportError> {
    let clips: Vec<(EnginePart, Pattern)> = clips
        .into_iter()
        .filter(|(part, pattern)| *part != EnginePart::Drums && sounds(pattern))
        .collect();
    let longest = clips
        .iter()
        .map(|(_, pattern)| bars_in(pattern, time_sig))
        .max()
        .ok_or(ImportError::Empty)?;
    if longest == 0 {
        return Err(ImportError::Empty);
    }
    let bars = u16::try_from(longest.min(u32::from(IMPORT_MAX_BARS))).unwrap_or(IMPORT_MAX_BARS);
    let truncated_from =
        (longest > u32::from(IMPORT_MAX_BARS)).then(|| u16::try_from(longest).unwrap_or(u16::MAX));
    let (key_root, minor) = key.unwrap_or_else(|| (written_key(&clips), false));
    let song = Song {
        id: "imported".to_owned(),
        artist_id: String::new(),
        seed: 0,
        bpm: if bpm.is_finite() {
            bpm.clamp(BPM_MIN, BPM_MAX)
        } else {
            120.0
        },
        key_root: key_root % 12,
        scale: if minor {
            Scale::NaturalMinor
        } else {
            Scale::Major
        },
        sections: vec![Section {
            kind: SectionKind::Verse,
            start_bar: 0,
            bars,
            patterns: BTreeMap::<EnginePart, PatternRef>::new(),
            drop_out_beats: 0,
            decay: false,
            markers: Vec::new(),
        }],
        time_sig_num: time_sig.0,
        time_sig_den: time_sig.1,
        patterns: BTreeMap::new(),
        ppq: PPQ,
    };
    let blank = SongDoc {
        song,
        origin,
        voicing: Voicing::Raw,
        words: None,
        title: None,
        versions: None,
    };
    // A clip longer than the section is played only as far as the section runs.
    let doc = fill::place(&blank, 0, clips, "import").map_err(ImportError::Refused)?;
    let mut arrangement = doc
        .stage_as(None, Voicing::Raw)
        .ok_or_else(|| ImportError::Refused("more notes than the stage plays".into()))?;
    if arrangement.parts.is_empty() {
        return Err(ImportError::Empty);
    }
    // Checked as any song is, as it came in (owner instructions 52, 53, 56; TASK-317) — and
    // that check carried with it, so an edit never frees what it locked.
    let own = matching::check(&arrangement);
    if !own.locked.is_empty() {
        if let Origin::ImportedAudio { check, .. } | Origin::ImportedMidi { check, .. } =
            &mut arrangement.origin
        {
            *check = Some(own);
        }
    }
    Ok(Imported {
        found: arrangement.parts.iter().map(|p| p.kind).collect(),
        arrangement,
        truncated_from,
    })
}

/// A `.mid` as the loop (PRD FR-035; TASK-099), read by MIDI Master's own reader
/// (`smf_read`): at the first tempo it declares (120 when none), in the last time signature it
/// declares (4/4 when none), split into parts by its channels as the reader splits them — a
/// counter-melody kept, the drums dropped — named for the file, never its path.
pub fn from_midi(bytes: &[u8], file_name: &str) -> Result<Imported, ImportError> {
    let facts = smf_read::read_facts(bytes).map_err(|r| ImportError::Refused(r.to_string()))?;
    let parts = smf_read::split(bytes, "imported").map_err(ImportError::Refused)?;
    from_clips(
        parts
            .into_iter()
            .filter(|s| s.notes > 0)
            .map(|s| (s.part, s.pattern))
            .collect(),
        // A file keeps its tempo in microseconds a beat: 92 BPM reads back as 91.99998.
        facts
            .tempo_bpm
            .map_or(120.0, |bpm| (bpm * 100.0).round() / 100.0),
        facts.time_sig,
        None,
        Origin::ImportedMidi {
            file_name: file_name.to_owned(),
            check: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::pattern::{Lane, LaneTrack, Note};

    /// A clip of `part` on `lane`, `bars` of 4/4, a note on every beat at `pitch`.
    fn clip(part: EnginePart, lane: Lane, bars: u16, pitch: u8) -> (EnginePart, Pattern) {
        let beat = PPQ;
        let notes: Vec<Note> = (0..u32::from(bars) * 4)
            .map(|n| {
                serde_json::from_value(serde_json::json!({
                    "startTick": n * beat,
                    "lenTicks": beat / 2,
                    "pitch": pitch,
                    "vel": 90,
                }))
                .unwrap()
            })
            .collect();
        let pattern: Pattern = serde_json::from_value(serde_json::json!({
            "id": "x",
            "part": part,
            "artistId": "",
            "seed": "0",
            "songSeed": "0",
            "bars": bars,
            "bpm": 120.0,
            "timeSigNum": 4,
            "timeSigDen": 4,
            "keyRoot": 0,
            "scale": "major",
            "lanes": [LaneTrack { lane, notes }],
            "ppq": PPQ,
        }))
        .unwrap();
        (part, pattern)
    }

    fn audio() -> Origin {
        Origin::ImportedAudio {
            file_name: "tune.wav".into(),
            check: None,
        }
    }

    #[test]
    fn the_drums_are_dropped_and_the_rest_kept_in_raw_at_the_files_tempo() {
        let imported = from_clips(
            vec![
                clip(EnginePart::Melody, Lane::Melody, 4, 72),
                clip(EnginePart::Chords, Lane::Chords, 4, 60),
                clip(EnginePart::Drums, Lane::Kick, 4, 36),
            ],
            92.0,
            (4, 4),
            None,
            audio(),
        )
        .unwrap();
        assert_eq!(imported.found, vec![PartKind::Chords, PartKind::Melody]);
        let a = &imported.arrangement;
        assert_eq!(a.voicing, Voicing::Raw);
        assert_eq!(a.origin, audio());
        assert_eq!(a.bpm, 92.0);
        assert_eq!(a.bars, 4);
        assert_eq!(a.loop_ticks, 4 * bar_ticks((4, 4)));
        assert!(a.drums.is_none());
        assert_eq!(imported.truncated_from, None);
        assert!(a.parts.iter().all(|p| p.notes.len() == 16));
    }

    #[test]
    fn a_long_file_is_cut_to_32_bars_and_says_how_long_it_was() {
        let imported = from_clips(
            vec![clip(EnginePart::Melody, Lane::Melody, 40, 72)],
            120.0,
            (4, 4),
            None,
            audio(),
        )
        .unwrap();
        assert_eq!(imported.arrangement.bars, IMPORT_MAX_BARS);
        assert_eq!(imported.truncated_from, Some(40));
        assert_eq!(imported.arrangement.parts[0].notes.len(), 32 * 4);
    }

    #[test]
    fn a_tempo_out_of_range_is_held_in_it_and_a_drum_loop_alone_is_empty() {
        let fast = from_clips(
            vec![clip(EnginePart::Bass, Lane::Bass, 2, 40)],
            5000.0,
            (4, 4),
            None,
            audio(),
        )
        .unwrap();
        assert_eq!(fast.arrangement.bpm, BPM_MAX);
        assert_eq!(
            from_clips(
                vec![clip(EnginePart::Drums, Lane::Kick, 4, 36)],
                120.0,
                (4, 4),
                None,
                audio(),
            ),
            Err(ImportError::Empty)
        );
        assert_eq!(
            from_clips(Vec::new(), 120.0, (4, 4), None, audio()),
            Err(ImportError::Empty)
        );
    }

    #[test]
    fn the_key_is_the_files_or_the_one_its_notes_are_written_in() {
        let g = |key| {
            from_clips(
                vec![
                    clip(EnginePart::Melody, Lane::Melody, 2, 67),
                    clip(EnginePart::Chords, Lane::Chords, 2, 66),
                    clip(EnginePart::Bass, Lane::Bass, 2, 43),
                ],
                120.0,
                (4, 4),
                key,
                audio(),
            )
            .unwrap()
            .arrangement
        };
        // G, F♯ and G again: G major holds every one, C major not the F♯.
        let written = g(None);
        assert_eq!((written.key_root, written.scale), (7, Scale::Major));
        let named = g(Some((4, true)));
        assert_eq!((named.key_root, named.scale), (4, Scale::NaturalMinor));
    }
}
