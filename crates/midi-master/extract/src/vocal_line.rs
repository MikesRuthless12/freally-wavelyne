//! The sung line, read as one monophonic part (`shared-v8`, for Freally
//! Flipcopy's TASK-070 and its FR-013).
//!
//! ⛔⛔ **A PURE ADDITION.** [`crate::split`] still leaves a vocal alone — that is
//! [`crate::vocal`]'s whole job, and nothing here changes it. This is the other
//! road, taken only when a caller asks for it by name: a producer who drops an
//! a-cappella and says *"give me the vocal line"* wants the tune the singer
//! sang, one note at a time, and nothing else.
//!
//! ## The road
//!
//! 1. [`crate::onsets`] and [`crate::grid`] exactly as [`crate::split`] runs them,
//!    so the vocal line sits on the same grid, at the same tempo, as every other
//!    part of the same file would.
//! 2. [`crate::pitched::track`] — the shared monophonic tracker — over the whole
//!    band above the high-pass the vocal detector reads through ([`VOCAL`]),
//!    searching a voice's own range.
//! 3. **A sung line wobbles, and that is not a melody.** A voice a little sharp
//!    with a wide vibrato crosses into the next semitone every cycle, so each
//!    frame's note is the median of its neighbours ([`smooth`]) before the line
//!    is cut into notes.
//! 4. A held note an onset falls inside is **struck again** there: a singer
//!    repeating a word on one pitch is two notes, which the pitch alone cannot
//!    see ([`REARTICULATE`]).
//! 5. Quantised to the grid, one note at a time — never two starting together.
//! 6. **Cleaned** (`shared-v20`, Freally Flipcopy's TASK-106): a short note a
//!    partial over (or an octave under) the notes either side of it is the
//!    tracker's error and sings their pitch ([`partial_slips`]), and a sliver
//!    shorter than a 32nd joins the note it follows, or is dropped after a
//!    breath ([`slivers`]).
//!
//! ⚠ **What it is not, said here rather than discovered later:** it is one line.
//! A double-tracked vocal, a harmony or a choir comes back as the most periodic
//! voice in it, and the page that prints it says *monophonic* (Flipcopy's
//! `HonestNote::MonophonicLine`). Classic DSP only: no model of any kind.

use engine::pattern::{Lane, LaneTrack, Note, Part};
use engine::smf_read::{SplitPart, SplitReason};

use crate::grid::{division_ticks, Grid};
use crate::pitched::{runs, track, tracked, Frame, Range, HOP_SECONDS, REARTICULATE};
use crate::{finish, grid, onsets, DecodedAudio};

/// Where a voice is read: above the 180 Hz high-pass the vocal detector reads
/// the lead band through ([`crate::pitched::MELODY`]), with nothing taken off the
/// top — a voice's brightness is where its pitch is clearest — and searching a
/// voice's own range, a low baritone's 90 Hz to a soprano's top C.
pub const VOCAL: Range = Range {
    band: (Some(180.0), None),
    search: (90.0, 1_100.0),
    lane: Lane::Melody,
};

/// How many frames either side a frame's note is the median of: ±40 ms, a
/// vibrato's half-cycle at 6 Hz — wide enough to ride over it, short enough
/// not to swallow a sixteenth at 140.
const SMOOTH_FRAMES: usize = 2;

/// A sung line, read.
#[derive(Debug, Clone)]
pub struct VocalLine {
    /// The line as one melodic part — `None` only for a line too short to keep
    /// once it is clipped to the loop the grid found.
    pub part: Option<SplitPart>,
    /// The tempo the file was read as (the grid's, as [`crate::AudioSplit::bpm`]).
    pub bpm: f32,
    /// Whether that tempo was read off the file (as [`crate::AudioSplit::bpm_measured`]).
    pub bpm_measured: bool,
}

/// Read the sung line out of `audio`, on the grid [`crate::split`] would put it
/// on. `session_bpm` breaks the octave tie in the tempo reading and nothing else.
pub fn vocal_line(
    audio: &DecodedAudio,
    id: &str,
    session_bpm: f32,
    time_sig_num: u8,
    time_sig_den: u8,
) -> Result<VocalLine, String> {
    vocal_line_with(
        audio,
        id,
        session_bpm,
        time_sig_num,
        time_sig_den,
        crate::SplitOptions::default(),
    )
}

/// [`vocal_line`], with what a caller asks of [`crate::split_with`] — the tempo
/// read the same way (`free_tempo`).
pub fn vocal_line_with(
    audio: &DecodedAudio,
    id: &str,
    session_bpm: f32,
    time_sig_num: u8,
    time_sig_den: u8,
    options: crate::SplitOptions,
) -> Result<VocalLine, String> {
    let rate = audio.sample_rate;
    if rate == 0 || audio.samples.is_empty() {
        return Err("that file decoded to no audio at all".to_owned());
    }
    let seconds = audio.samples.len() as f32 / rate as f32;
    let hits = onsets::detect(&onsets::analyse(&audio.samples, rate));
    let grid = grid::fit_with(
        &hits,
        seconds,
        session_bpm,
        time_sig_num,
        time_sig_den,
        options.free_tempo,
    );

    let frames = smooth(&track(&audio.samples, rate, VOCAL));
    let struck: Vec<f32> = hits.iter().map(|hit| hit.at).collect();
    let notes = line(&frames, &struck, &grid);
    if notes.is_empty() {
        return Err("no sung line could be read in that file".to_owned());
    }
    let part = finish(
        id,
        Part::Melody,
        vec![LaneTrack {
            lane: VOCAL.lane,
            notes,
        }],
        &grid,
        SplitReason::MelodicBand,
    );
    Ok(VocalLine {
        part,
        bpm: grid.bpm,
        bpm_measured: grid.measured,
    })
}

/// Each frame's note as the median of the frames around it — only those of the
/// same unbroken stretch of singing, so a breath is never smoothed across.
fn smooth(frames: &[Frame]) -> Vec<Frame> {
    let joined = |a: &Frame, b: &Frame| (b.at - a.at).abs() <= HOP_SECONDS * 2.5;
    frames
        .iter()
        .enumerate()
        .map(|(at, frame)| {
            let mut near: Vec<u8> = vec![frame.note];
            // outward each way, stopping at a gap
            let mut i = at;
            while i > 0 && at - i < SMOOTH_FRAMES && joined(&frames[i - 1], &frames[i]) {
                i -= 1;
                near.push(frames[i].note);
            }
            let mut j = at;
            while j + 1 < frames.len()
                && j - at < SMOOTH_FRAMES
                && joined(&frames[j], &frames[j + 1])
            {
                j += 1;
                near.push(frames[j].note);
            }
            near.sort_unstable();
            Frame {
                note: near[near.len() / 2],
                ..*frame
            }
        })
        .collect()
}

/// The smoothed track as notes on `grid`: held pitches long enough to be sung
/// notes, each struck again where an onset falls inside it, one at a time.
fn line(frames: &[Frame], struck: &[f32], grid: &Grid) -> Vec<Note> {
    let division = division_ticks(grid.time_sig_num, grid.time_sig_den);
    let mut out: Vec<Note> = Vec::new();
    for run in runs(frames) {
        let held = &frames[run];
        let (from, to) = (held[0].at, held[held.len() - 1].at + HOP_SECONDS);
        let clarity = held.iter().map(|f| f.clarity).sum::<f32>() / held.len() as f32;
        // where it is struck again: onsets well inside it
        let mut cuts: Vec<f32> = struck
            .iter()
            .copied()
            .filter(|&at| at > from + REARTICULATE && at < to - REARTICULATE)
            .collect();
        cuts.dedup_by(|later, kept| *later - *kept < REARTICULATE);
        let mut start = from;
        for end in cuts.into_iter().chain(std::iter::once(to)) {
            let (a, b) = (grid.tick_of(start), grid.tick_of(end));
            out.push(tracked(
                a,
                b.saturating_sub(a).max(division),
                held[0].note,
                clarity,
            ));
            start = end;
        }
    }
    out.sort_by_key(|note| note.start_tick);
    // ⛔ one line: two notes quantised onto one tick are one note, and each
    // note ends where the next begins
    out.dedup_by(|later, kept| {
        let same = later.start_tick == kept.start_tick;
        if same {
            kept.len_ticks = kept.len_ticks.max(later.len_ticks);
        }
        same
    });
    for i in 1..out.len() {
        let next = out[i].start_tick;
        let held = &mut out[i - 1];
        held.len_ticks = held.len_ticks.min(next - held.start_tick).max(1);
    }
    partial_slips(&mut out);
    slivers(out)
}

/// The intervals a tracker slips by on a voice, in semitones: up to its 2nd,
/// 3rd and 4th partials, or down to the octave under it.
const SLIPS: [i16; 4] = [12, 19, 24, -12];

/// The longest a slipped note may be, in ticks: a beat. A sung leap held a
/// beat or more is the singer's.
const SLIP_TICKS: u32 = engine::pattern::PPQ;

/// The shortest a sung note may be, in ticks: a 32nd. Shorter is a sliver the
/// tracker cut off a note's edge (a 48th, the grid's own step, is 39 ms at
/// 127 BPM — not a syllable).
const SLIVER_TICKS: u32 = engine::pattern::PPQ / 8;

/// ⛔⛔ **A partial is not a note** (`shared-v20`, Freally Flipcopy's
/// TASK-106). A tracker on a voice slips, for a frame or two, to its 2nd, 3rd
/// or 4th partial or to the octave under it — measured on a sung line: an
/// A♯3 line with F5s in it (the twelfth) and B2s under it. A note shorter than a
/// beat that sits one of those [`SLIPS`] from the notes either side of it, when
/// those agree within a tone, sings their pitch instead. A leap the singer
/// took is held, or goes somewhere else next; the line's first and last notes
/// have no line on one side, and are never called slips.
fn partial_slips(notes: &mut [Note]) {
    for at in 0..notes.len() {
        if notes[at].len_ticks >= SLIP_TICKS {
            continue;
        }
        let neighbours: Vec<u8> = [at.checked_sub(1), Some(at + 1)]
            .into_iter()
            .flatten()
            .filter_map(|i| notes.get(i))
            .map(|note| note.pitch)
            .collect();
        // a slip has the line on both sides of it
        let [before, after] = neighbours[..] else {
            continue;
        };
        if before.abs_diff(after) > 2 {
            continue;
        }
        let pitch = i16::from(notes[at].pitch);
        let slipped = neighbours
            .iter()
            .all(|&n| SLIPS.iter().any(|slip| pitch - i16::from(n) == *slip));
        if slipped {
            notes[at].pitch = neighbours[0];
        }
    }
}

/// ⛔ **A sliver is not a syllable** (`shared-v20`, Freally Flipcopy's
/// TASK-106): a note shorter than [`SLIVER_TICKS`] joins the note before it
/// when that one runs into it (legato), and is dropped when a breath stands
/// before it. Each note already ends where the next begins.
fn slivers(notes: Vec<Note>) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::with_capacity(notes.len());
    for note in notes {
        if note.len_ticks >= SLIVER_TICKS {
            out.push(note);
            continue;
        }
        if let Some(held) = out
            .last_mut()
            .filter(|held| held.start_tick + held.len_ticks == note.start_tick)
        {
            held.len_ticks += note.len_ticks;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note of `len` ticks at `start`.
    fn note(start: u32, len: u32, pitch: u8) -> Note {
        tracked(start, len, pitch, 0.9)
    }

    fn pitches(notes: &[Note]) -> Vec<u8> {
        notes.iter().map(|n| n.pitch).collect()
    }

    /// ⛔⛔ A partial is not a note (`shared-v20`, TASK-106): a short F5 between
    /// two A♯3s (a twelfth up) and a short B2 between two B3s (an octave down)
    /// sing their neighbours' pitch; a sung octave held a beat stays.
    #[test]
    fn a_short_partial_slip_sings_its_neighbours_pitch() {
        let mut line = vec![
            note(0, 480, 58),
            note(480, 80, 77),
            note(560, 480, 58),
            note(1040, 240, 47),
            note(1280, 480, 59),
        ];
        partial_slips(&mut line);
        // the B2 is an octave under the B3 after it, but not under the A♯3
        // before it: not a slip of either
        assert_eq!(pitches(&line), vec![58, 58, 58, 47, 59]);
        let mut under = vec![note(0, 480, 59), note(480, 240, 47), note(720, 480, 59)];
        partial_slips(&mut under);
        assert_eq!(pitches(&under), vec![59, 59, 59]);
        let mut held = vec![note(0, 480, 60), note(480, 960, 72), note(1440, 480, 60)];
        partial_slips(&mut held);
        assert_eq!(pitches(&held), vec![60, 72, 60]);
    }

    /// ⛔ A sliver joins the note it follows, legato, and is dropped after a
    /// breath (`shared-v20`, TASK-106).
    #[test]
    fn a_sliver_joins_the_note_before_it_or_is_dropped() {
        let line = slivers(vec![
            note(0, 480, 60),
            note(480, 80, 62),
            note(560, 480, 64),
        ]);
        assert_eq!(pitches(&line), vec![60, 64]);
        assert_eq!(line[0].len_ticks, 560);
        let breath = slivers(vec![
            note(0, 400, 60),
            note(480, 80, 62),
            note(560, 480, 64),
        ]);
        assert_eq!(pitches(&breath), vec![60, 64]);
        assert_eq!(breath[0].len_ticks, 400);
    }

    const RATE: u32 = 44_100;

    /// How a fixture sings: how sharp, in cents, and how deep its vibrato is.
    #[derive(Clone, Copy)]
    struct Voice {
        sharp: f32,
        vibrato: f32,
    }

    /// A real voice: 18 cents sharp with a ±45-cent vibrato, so its peaks cross
    /// into the next semitone every cycle — what [`smooth`] is for (the tune
    /// test goes red without it).
    const REAL: Voice = Voice {
        sharp: 18.0,
        vibrato: 45.0,
    };

    /// A plainly sung line, in tune with a ±35-cent vibrato: what `split`'s
    /// vocal detector was measured against.
    const PLAIN: Voice = Voice {
        sharp: 0.0,
        vibrato: 35.0,
    };

    /// A sung note: a voice-like stack of harmonics, a soft attack, a glide up
    /// into it from a semitone below and a 5.5 Hz vibrato — everything that
    /// makes a voice a poor fit for a keyboard's tracker.
    fn sing(out: &mut [f32], at: usize, pitch: u8, seconds: f32, voice: Voice) {
        let n = (seconds * RATE as f32) as usize;
        let hz = crate::midi_hz(pitch);
        let mut phase = 0.0_f32;
        for i in 0..n {
            let Some(slot) = out.get_mut(at + i) else {
                return;
            };
            let t = i as f32 / RATE as f32;
            let glide = -100.0 * (-t / 0.04).exp();
            let vibrato =
                voice.sharp + voice.vibrato * (2.0 * std::f32::consts::PI * 5.5 * t).sin();
            let f = hz * 2f32.powf((glide + vibrato) / 1200.0);
            phase += 2.0 * std::f32::consts::PI * f / RATE as f32;
            let attack = (t / 0.05).min(1.0);
            let release = ((seconds - t) / 0.06).clamp(0.0, 1.0);
            let harmonics: f32 = (1..=6)
                .map(|h| (phase * h as f32).sin() / (h * h) as f32)
                .sum();
            *slot += 0.45 * attack * release * harmonics;
        }
    }

    /// F# minor, a note a beat at 100 BPM for four bars, each sung for most of
    /// its beat — and the sixteen pitches it sang.
    fn a_cappella(voice: Voice) -> (DecodedAudio, Vec<u8>) {
        let tune: Vec<u8> = [
            66, 69, 71, 73, 76, 74, 73, 71, 69, 71, 73, 69, 66, 64, 66, 69,
        ]
        .to_vec();
        let beat = 60.0 / 100.0;
        let mut samples = vec![0.0_f32; (beat * 16.0 * RATE as f32) as usize + RATE as usize];
        for (index, pitch) in tune.iter().enumerate() {
            let at = (index as f32 * beat * RATE as f32) as usize;
            sing(&mut samples, at, *pitch, beat * 0.85, voice);
        }
        (
            DecodedAudio {
                samples,
                sample_rate: RATE,
            },
            tune,
        )
    }

    #[test]
    fn a_sung_line_comes_back_as_the_tune_that_was_sung() {
        let (audio, tune) = a_cappella(REAL);
        let line = vocal_line(&audio, "vox", 100.0, 4, 4).expect("a sung line reads");
        let part = line.part.expect("a part");
        let notes: Vec<&Note> = part.pattern.lanes.iter().flat_map(|l| &l.notes).collect();
        let pitches: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
        assert!(notes.len() >= 12, "{pitches:?}");
        // every pitch it read is one that was sung — never the vibrato's
        // neighbours, never the scoop into a note
        assert!(
            pitches.iter().all(|p| tune.contains(p)),
            "{pitches:?} against {tune:?}"
        );
        // and in order: the tune, not a reshuffle of it
        let mut sung = tune.iter();
        assert!(
            pitches.iter().all(|p| sung.any(|t| t == p)),
            "{pitches:?} is not in the order of {tune:?}"
        );
    }

    /// ⛔ One line: never two notes at once.
    #[test]
    fn the_line_is_monophonic() {
        let (audio, _) = a_cappella(REAL);
        let part = vocal_line(&audio, "vox", 100.0, 4, 4)
            .unwrap()
            .part
            .unwrap();
        let notes = &part.pattern.lanes[0].notes;
        assert!(notes
            .windows(2)
            .all(|w| w[0].start_tick + w[0].len_ticks <= w[1].start_tick));
    }

    /// A word sung twice on one pitch is two notes: the onset strikes it again.
    #[test]
    fn a_pitch_sung_twice_in_a_row_is_two_notes() {
        let beat = 60.0 / 100.0;
        let mut samples = vec![0.0_f32; (beat * 5.0 * RATE as f32) as usize];
        for index in 0..4 {
            let at = (index as f32 * beat * RATE as f32) as usize;
            sing(&mut samples, at, 69, beat * 0.97, REAL);
        }
        let audio = DecodedAudio {
            samples,
            sample_rate: RATE,
        };
        let part = vocal_line(&audio, "vox", 100.0, 4, 4)
            .unwrap()
            .part
            .unwrap();
        let notes = &part.pattern.lanes[0].notes;
        assert!(notes.len() >= 3, "{notes:?}");
        assert!(notes.iter().all(|n| n.pitch == 69), "{notes:?}");
    }

    #[test]
    fn silence_and_nothing_are_refused_with_a_reason() {
        let silent = DecodedAudio {
            samples: vec![0.0; RATE as usize],
            sample_rate: RATE,
        };
        assert!(vocal_line(&silent, "vox", 120.0, 4, 4).is_err());
        let empty = DecodedAudio {
            samples: Vec::new(),
            sample_rate: RATE,
        };
        assert!(vocal_line(&empty, "vox", 120.0, 4, 4).is_err());
    }

    /// ⛔ A pure addition: `split` still leaves the same sung line alone.
    #[test]
    fn split_still_leaves_a_vocal_alone() {
        let (audio, _) = a_cappella(PLAIN);
        let split = crate::split(&audio, "vox", 100.0, 4, 4).expect("a sung line is not refused");
        assert!(split.vocal_left_alone, "split no longer hears the voice");
        assert!(
            split.parts.iter().all(|p| p.part != Part::Melody),
            "split kept the sung line as a melody"
        );
    }
}
