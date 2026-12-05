//! A line's pitch over time, and the notes that come out of it (TASK-058F).
//!
//! ⛔⛔ **The bass does not need transcription and that is the whole trick.**
//! Mike asked whether the bass could come from *"splitting the audio into all
//! midi then taking the lowest part"*. The routing idea is right and the road is
//! much shorter: **low-pass at ~250 Hz and what survives IS the bassline.** It is
//! then a *monophonic* pitch-tracking problem, which is solved — and solved in
//! this repo already, by [`crate::pitch`].
//!
//! ⛔ **The kick removes itself.** It shares the band and it is a transient with
//! no stable period, so the NSDF's clarity peak never reaches its floor and the
//! frame comes back as nothing. Nothing had to be written to exclude it.
//!
//! ⛔ **The trick does not invert, and the roadmap is explicit about it:**
//! high-passing does not isolate a melody, because leads, keys, guitars, brass
//! and vocals all share that band. So the melody road is the same code pointed at
//! a wider band, it finds *the most periodic line in it*, and whether that line
//! is a sung one is [`super::vocal`]'s question rather than this module's.

use engine::pattern::{Lane, LaneTrack, Note};

use crate::pitch::detect_in;

use super::bands;
use super::grid::{division_ticks, Grid};

/// How often the pitch is measured, in seconds.
///
/// ⚠ 20 ms. Fine enough to see a vibrato at 7 Hz (seven samples a cycle) and
/// coarse enough that a four-minute file is twelve thousand frames rather than
/// fifty.
///
/// ⚠ Public because [`super::vocal`] turns a frame count into a share of the
/// file, and doing that against its own idea of the hop is how the two would
/// drift.
pub const HOP_SECONDS: f32 = 0.02;

/// How much audio each measurement looks at.
///
/// ⛔ **It has to hold at least two periods of the lowest note being looked
/// for**, or the NSDF has no lag to find — 60 ms is three cycles of a 50 Hz
/// bass. Longer would smear one note into the next.
///
/// ⚠ Crate-visible because a [`Frame`]'s `at` is its window's *start*, and
/// [`super::counter`] lines its own window-centred moments up with these.
pub(crate) const WINDOW_SECONDS: f32 = 0.06;

/// Below this the frame is not a pitch.
///
/// The same floor [`crate::pitch`] uses and for the same reason: a wrong
/// note is worse than none. Here it is also the thing that deletes the kick from
/// the bassline for free.
const MIN_CLARITY: f32 = 0.6;

/// How long a pitch must hold before it is a note.
///
/// ⚠ **Two frames, i.e. 40 ms.** One frame of a different note in the middle of a
/// held one is the tracker wobbling at a note boundary, not a grace note — and
/// writing it out would fill a bassline with 20 ms stabs nobody played.
const MIN_HOLD_FRAMES: usize = 2;

/// One measurement of where the line is.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub at: f32,
    /// The note it is nearest.
    pub note: u8,
    /// How far off that note it is, in cents. **The single strongest signal that
    /// a line was sung** — see [`super::vocal`].
    pub cents: i8,
    pub clarity: f32,
    /// The band's level over the frame's window: its RMS, linear. Where it
    /// jumps inside one held pitch, the note was struck again ([`REATTACK`],
    /// `shared-v20`).
    pub level: f32,
}

/// The band a part is tracked in, and the notes it can hold.
///
/// ⚠ **A type rather than four loose arguments**, because the two call sites
/// differ in every one of them and a transposed pair would be a bassline tracked
/// in the melody band with nothing to say so.
#[derive(Debug, Clone, Copy)]
pub struct Range {
    /// The filter band, in hertz.
    pub band: (Option<f32>, Option<f32>),
    /// The fundamentals worth looking for inside it.
    pub search: (f32, f32),
    /// What the resulting notes are.
    pub lane: Lane,
}

/// Under 250 Hz, which is the bassline and the kick, and the kick opts out.
pub const BASS: Range = Range {
    band: (None, Some(250.0)),
    search: (35.0, 250.0),
    lane: Lane::Bass,
};

/// The lead register. ⚠ Everything sings here — see the module note.
pub const MELODY: Range = Range {
    band: (Some(180.0), Some(2_500.0)),
    search: (120.0, 1_200.0),
    lane: Lane::Melody,
};

/// Measure the pitch of one band, frame by frame.
pub fn track(samples: &[f32], rate: u32, range: Range) -> Vec<Frame> {
    let (low_hz, high_hz) = range.band;
    let filtered = bands::band(samples, rate, low_hz, high_hz);

    // ⛔ **Nothing is tracked in a band the file barely uses.** Filtering always
    // returns *something*: a lead at 523 Hz is only 24 dB down after a 250 Hz
    // low-pass, and the NSDF will happily answer with one of its subharmonics —
    // so a melody-only file produced a confident bassline an octave and a fifth
    // below the tune. The band has to be present before it is read.
    if !carries(samples, &filtered) {
        return Vec::new();
    }

    // ⛔⛔ **Decimated first, and without it this is unaffordable.** The NSDF is
    // `window · lags` and both scale with the sample rate: a 60 ms bass frame at
    // 48 kHz is 2,880 samples against 1,370 lags — four million operations for
    // one twentieth of a second of one line. At 2 kHz the same frame is 120
    // against 57, and the band had nothing above 250 Hz in it to lose.
    //
    // ⚠ **Eight samples per period at the top of the search, not three.** The lag
    // is an integer index and the peak between two of them is recovered by the
    // parabola in `detect_in` — but a parabola through three points a *third of a
    // period* apart is fitting a curve to almost nothing. Eight leaves the
    // interpolation about five cents of error, which is a tenth of the fifty it
    // takes to name the wrong note.
    let (min_hz, max_hz) = range.search;
    let factor = ((rate as f32 / (max_hz * 8.0)).floor() as usize).max(1);
    let (small, small_rate) = bands::decimate(&filtered, rate, factor);

    let hop = ((small_rate as f32 * HOP_SECONDS).round() as usize).max(1);
    let window = ((small_rate as f32 * WINDOW_SECONDS).round() as usize).max(4);

    let mut out: Vec<Frame> = Vec::new();
    let mut at = 0_usize;
    while at + window <= small.len() {
        let view = &small[at..at + window];
        if let Some(root) = detect_in(view, small_rate, min_hz, max_hz) {
            if root.clarity >= MIN_CLARITY {
                out.push(Frame {
                    at: at as f32 / small_rate as f32,
                    note: root.note,
                    cents: root.cents,
                    clarity: root.clarity,
                    level: rms(view),
                });
            }
        }
        at += hop;
    }
    out
}

/// How far below the whole file a band may sit and still be read as a part.
///
/// ⚠ **−20 dB.** In any real mix the bass band is one of the loudest things
/// there is; a tenth of the file's level is far below anything a producer would
/// call "the bassline" and far above the skirt of a 4-pole filter, which is 24 dB
/// down only one octave past its corner.
const BAND_PRESENT: f32 = 0.1;

/// A buffer's RMS, linear.
fn rms(buffer: &[f32]) -> f32 {
    if buffer.is_empty() {
        return 0.0;
    }
    let sum: f64 = buffer.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / buffer.len() as f64).sqrt() as f32
}

/// Is this band actually a part of the file, or only the filter's skirt?
fn carries(samples: &[f32], filtered: &[f32]) -> bool {
    let whole = rms(samples);
    whole > 0.0 && rms(filtered) / whole >= BAND_PRESENT
}

/// The stretches of the track where one note was held.
///
/// ⚠ **Segmented by the pitch itself rather than by the drum onsets**, and that
/// is deliberate: a bassline slides into its next note as often as it restrikes,
/// and a 240-slide has no transient for an onset detector to find. Where the note
/// changes and *stays* changed is where the note changed.
///
/// ⚠ **Shared with [`super::vocal`] rather than segmented twice.** That module
/// asks how far each note's *unquantised* start sits from the grid, which is a
/// question about exactly these boundaries — and a second segmenter would answer
/// it about slightly different ones.
/// ⚠ **Index ranges rather than slices**, so a caller can also see what lies
/// *between* two runs: [`super::vocal`]'s portamento test wants exactly the
/// frames a note glided through, and given only the sub-slices it had to rescan
/// the whole track per note change — up to four and a half million frame visits
/// on a one-minute melody, for a gap that is usually one frame wide.
pub fn runs(frames: &[Frame]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut from = 0_usize;
    for at in 1..=frames.len() {
        let ended = at == frames.len()
            || frames[at].note != frames[at - 1].note
            // A gap in the track — the line stopped — ends the note.
            || frames[at].at - frames[at - 1].at > HOP_SECONDS * 2.5;
        if ended {
            if at - from >= MIN_HOLD_FRAMES {
                out.push(from..at);
            }
            from = at;
        }
    }
    out
}

/// How far a held note's measured pitch must move from where it has been
/// sitting, in semitones, for [`MIN_HOLD_FRAMES`] frames in a row, before it is
/// a new note: three quarters of one.
///
/// ⛔⛔ **Vibrato never splits a note** (`shared-v20`, Freally Flipcopy's
/// TASK-103). [`runs`] ends a note wherever the *nearest* note changes, so a
/// note held a little sharp with a vibrato crosses into the next semitone every
/// cycle and was printed as a trill of 40 ms notes (measured: a pluck bass at
/// 50% pitch modulation). A step to the next semitone moves a whole one and
/// stays; a vibrato swings round where the note sits and comes back.
const STEP: f32 = 0.75;

/// The fewest frames a held stretch must last to ride a vibrato across a
/// semitone: five, a tenth of a second.
///
/// ⚠ A vibrato needs time to be one. Under that, a stretch that flickers
/// between two notes is the tracker's flicker, not a held note — it is cut
/// where [`runs`] cuts it, and its one-frame flickers are dropped as they
/// always were (measured: riding them printed a note a held chord never had).
const RIDE_FRAMES: usize = 5;

/// A frame's measured pitch, in fractional semitones.
fn pitch_of(frame: &Frame) -> f32 {
    f32::from(frame.note) + f32::from(frame.cents) / 100.0
}

/// The stretches of the track where one note was held, as [`runs`] finds them
/// but with the note's pitch held through a vibrato ([`STEP`]).
///
/// ⚠ **For folding notes only.** [`super::vocal`] measures a vibrato's wobble
/// on [`runs`]' notes, and a synth's deliberate vibrato must not start reading
/// as a voice because its held notes grew longer.
fn steady_runs(frames: &[Frame]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut close = |range: std::ops::Range<usize>| {
        if range.len() >= MIN_HOLD_FRAMES {
            out.push(range);
        }
    };
    let Some(first) = frames.first() else {
        return out;
    };
    // the held note: where it began and where its pitch sits
    let (mut from, mut sits) = (0_usize, pitch_of(first));
    // once it has left that pitch: the first frame that left, and the first of
    // the frames that have since settled together somewhere else
    let mut left: Option<(usize, usize)> = None;
    for at in 1..frames.len() {
        let pitch = pitch_of(&frames[at]);
        if frames[at].at - frames[at - 1].at > HOP_SECONDS * 2.5 {
            // a gap in the track: the line stopped
            close(from..left.map_or(at, |(gone, _)| gone));
            (from, sits, left) = (at, pitch, None);
            continue;
        }
        if (pitch - sits).abs() < STEP {
            // still the held note (a vibrato's swing comes back)
            left = None;
            sits += (pitch - sits) / (at - from + 1) as f32;
            continue;
        }
        let (gone, settled) = match left {
            None => (at, at),
            // still moving — a glide's frames belong to neither note
            Some((gone, _)) if (pitch - pitch_of(&frames[at - 1])).abs() >= STEP => (gone, at),
            Some(kept) => kept,
        };
        left = Some((gone, settled));
        if at + 1 - settled >= MIN_HOLD_FRAMES {
            // it moved, and stayed: the new note starts where it settled
            close(from..gone);
            let new = &frames[settled..=at];
            (from, left) = (settled, None);
            sits = new.iter().map(pitch_of).sum::<f32>() / new.len() as f32;
        }
    }
    close(from..left.map_or(frames.len(), |(gone, _)| gone));
    out
}

/// The note a held stretch is: the median of its frames' measured pitches.
fn held_note(run: &[Frame]) -> u8 {
    let mut pitches: Vec<f32> = run.iter().map(pitch_of).collect();
    pitches.sort_by(f32::total_cmp);
    pitches[pitches.len() / 2].round().clamp(0.0, 127.0) as u8
}

/// How far into a held note an onset must fall to strike it again, in seconds:
/// 80 ms, and [`super::vocal_line`] reads a sung line by the same number.
/// Closer to the note's own start it *is* the note's start.
pub(crate) const REARTICULATE: f32 = 0.08;

/// How much the band's own level must rise across an onset inside a held
/// pitch for the note to be struck again: a tenth.
///
/// ⛔⛔ **A note struck twice on one pitch is two notes** (`shared-v20`, Freally
/// Flipcopy's TASK-107). The pitch alone cannot see it — the runs split only
/// where the note *changes* — so a piano's B3 B3 printed as one long B3. The
/// onset says something was struck; the band's level rising across it says it
/// was *this* line (measured: a piano restrike lifts it 15%, its decay never
/// does). A hat over a held synth note is an onset with no rise in the lead
/// band, and leaves the note whole.
const REATTACK: f32 = 1.1;

/// Fold a pitch track into notes on a grid: a new note wherever the nearest
/// note changes ([`runs`]).
///
/// ⚠ For a track whose frames are whole notes already — [`super::counter`]'s
/// two-line reading has no cents and no level. The tracker's own frames are
/// folded by [`notes_struck`], which rides a vibrato and hears a restrike.
pub fn notes(frames: &[Frame], grid: &Grid) -> Vec<Note> {
    fold(grid, runs(frames).into_iter().map(|range| &frames[range]))
}

/// Where each of `struck`'s onsets strikes `run` again — the index of the first
/// frame after it — when it falls well inside the run and the band's level
/// rises across it ([`REARTICULATE`], [`REATTACK`]).
fn restrikes(run: &[Frame], struck: &[f32]) -> Vec<usize> {
    let centre = |frame: &Frame| frame.at + WINDOW_SECONDS / 2.0;
    let (from, to) = (centre(&run[0]), centre(&run[run.len() - 1]));
    let mut cuts: Vec<usize> = Vec::new();
    for &at in struck {
        if at < from + REARTICULATE || at > to - REARTICULATE {
            continue;
        }
        let after = run.partition_point(|frame| centre(frame) < at);
        let before = run[..after]
            .iter()
            .rev()
            .find(|frame| centre(frame) < at - HOP_SECONDS)
            .map(|frame| frame.level);
        let risen = run[after..]
            .iter()
            .take_while(|frame| centre(frame) <= at + WINDOW_SECONDS)
            .map(|frame| frame.level)
            .fold(0.0_f32, f32::max);
        let far_enough = cuts
            .last()
            .is_none_or(|&last| centre(&run[after]) - centre(&run[last]) >= REARTICULATE);
        if before.is_some_and(|level| risen >= level * REATTACK) && far_enough {
            cuts.push(after);
        }
    }
    cuts
}

/// The tracker's own frames folded into notes on a grid: a held pitch ridden
/// through a vibrato ([`STEP`]), and struck again where one of `struck`'s
/// onsets (seconds) falls inside it and the band's level rises across it
/// ([`REATTACK`]).
pub fn notes_struck(frames: &[Frame], grid: &Grid, struck: &[f32]) -> Vec<Note> {
    let held = steady_runs(frames).into_iter().flat_map(|range| {
        if range.len() >= RIDE_FRAMES {
            return vec![range];
        }
        let from = range.start;
        runs(&frames[range])
            .into_iter()
            .map(|piece| from + piece.start..from + piece.end)
            .collect()
    });
    let pieces = held.flat_map(|range| {
        let run = &frames[range];
        let cuts = restrikes(run, struck);
        let bounds: Vec<usize> = std::iter::once(0)
            .chain(cuts)
            .chain(std::iter::once(run.len()))
            .collect();
        bounds
            .windows(2)
            .map(|pair| &run[pair[0]..pair[1]])
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
    });
    fold(grid, pieces)
}

/// Each held stretch of `frames` as one note on `grid`.
fn fold<'a>(grid: &Grid, held: impl Iterator<Item = &'a [Frame]>) -> Vec<Note> {
    let division = division_ticks(grid.time_sig_num, grid.time_sig_den);
    let mut out: Vec<Note> = Vec::new();
    for run in held {
        let start = grid.tick_of(run[0].at);
        let end = grid.tick_of(run[run.len() - 1].at + HOP_SECONDS);
        let clarity = run.iter().map(|frame| frame.clarity).sum::<f32>() / run.len() as f32;
        out.push(tracked(
            start,
            end.saturating_sub(start).max(division),
            held_note(run),
            clarity,
        ));
    }

    // ⛔ **Notes that landed on the same division are folded, not both kept.** A
    // wobble across a note boundary can produce two 40 ms "notes" that quantise
    // to the same tick, and a lane with two notes starting on one tick plays them
    // both — a chord in a part whose whole premise is that it is monophonic.
    out.dedup_by(|later, held| {
        let same = later.start_tick == held.start_tick;
        if same {
            held.len_ticks = held.len_ticks.max(later.len_ticks);
        }
        same
    });
    out
}

/// A note a pitch tracker found, its velocity from its clarity — the only
/// loudness-adjacent number a tracker has: a confidently-tracked note was a
/// clearly-played one. ⚠ One rule for [`fold`] and [`super::vocal_line`].
pub(crate) fn tracked(start_tick: u32, len_ticks: u32, pitch: u8, clarity: f32) -> Note {
    Note {
        start_tick,
        len_ticks,
        pitch,
        vel: (60.0 + clarity.clamp(0.0, 1.0) * 60.0).round() as u8,
        model_vel: None,
        slide_to_pitch: None,
        slide_ms: None,
        slide_overlap_ticks: None,
        timing_locked: false,
        articulation: None,
        reversed: false,
        chance: None,
        vel_range: None,
    }
}

/// One lane's worth of a pitched part, or `None` if the file has none of it.
pub fn part(samples: &[f32], rate: u32, grid: &Grid, range: Range) -> Option<LaneTrack> {
    let notes = notes(&track(samples, rate, range), grid);
    (!notes.is_empty()).then_some(LaneTrack {
        lane: range.lane,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    const GRID: Grid = Grid::at(120.0, 1, 4, 4);

    /// A buffer of `seconds`, with `notes` played in order as sines.
    fn played(midi: &[u8], seconds: f32) -> Vec<f32> {
        let total = (RATE as f32 * seconds) as usize;
        let each = total / midi.len().max(1);
        let mut out = vec![0.0_f32; total];
        for (index, note) in midi.iter().enumerate() {
            let hz = 440.0 * 2f32.powf((f32::from(*note) - 69.0) / 12.0);
            for i in 0..each {
                let t = i as f32 / RATE as f32;
                out[index * each + i] = (2.0 * std::f32::consts::PI * hz * t).sin() * 0.8;
            }
        }
        out
    }

    #[test]
    fn a_bassline_comes_back_as_the_notes_it_played() {
        let buffer = played(&[36, 41, 39, 36], 2.0);
        let notes = notes(&track(&buffer, RATE, BASS), &GRID);
        let pitches: Vec<u8> = notes.iter().map(|note| note.pitch).collect();
        assert_eq!(pitches, vec![36, 41, 39, 36], "{notes:#?}");
    }

    #[test]
    fn a_kick_in_the_bass_band_removes_itself_and_an_808_does_not() {
        // ⛔⛔ **Both halves, because they are the same band.** The roadmap's claim
        // is that the kick opts out on its own — it is a transient sweeping an
        // octave and a half, so no window of it holds a pitch. What must *not*
        // follow from that is a rule that also throws away the 808, which is a
        // held low note and is exactly what the producer wanted.
        let mut kicks = vec![0.0_f32; RATE as usize];
        super::super::onsets::fixtures::kick(&mut kicks, 0, RATE, 0.06, 0.9);
        super::super::onsets::fixtures::kick(&mut kicks, RATE as usize / 2, RATE, 0.06, 0.9);
        let found = notes(&track(&kicks, RATE, BASS), &GRID);
        assert!(found.is_empty(), "two kicks became a bassline: {found:#?}");

        let held = played(&[33, 33], 1.0);
        assert!(!notes(&track(&held, RATE, BASS), &GRID).is_empty());
    }

    #[test]
    fn a_file_with_nothing_pitched_in_it_yields_no_part() {
        // ⚠ `None` rather than an empty lane. TASK-058H switches a generator OFF
        // when the split produced nothing for it, and it cannot tell "no bass"
        // from "a bass with no notes" if this hands back a track either way.
        let mut state = 0xD1CE_u32;
        let noise: Vec<f32> = (0..RATE)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 9) as f32 / f32::from(u16::MAX) / 128.0 - 0.5
            })
            .collect();
        assert!(part(&noise, RATE, &GRID, BASS).is_none());
    }

    #[test]
    fn the_melody_band_finds_a_lead_where_the_bass_band_finds_nothing() {
        // ⛔ The trick does not invert — the bands are what separate these, not
        // the register alone.
        let lead = played(&[72, 74, 76, 74], 2.0);
        assert!(part(&lead, RATE, &GRID, MELODY).is_some());
        assert!(part(&lead, RATE, &GRID, BASS).is_none());
    }

    #[test]
    fn two_notes_that_quantise_together_are_one_note_rather_than_a_chord() {
        // ⛔ A monophonic part with two notes on the same tick plays them both.
        let frames: Vec<Frame> = (0..6)
            .map(|i| Frame {
                at: i as f32 * 0.002,
                // A wobble at the boundary: three frames of one note, three of
                // its neighbour, all inside one division.
                note: if i < 3 { 40 } else { 41 },
                cents: 0,
                clarity: 0.9,
                level: 0.5,
            })
            .collect();
        let out = notes(&frames, &GRID);
        assert_eq!(out.len(), 1, "{out:#?}");
    }

    /// A held pitch's frames: `levels` one every hop from `at`.
    fn held(at: f32, note: u8, levels: &[f32]) -> Vec<Frame> {
        levels
            .iter()
            .enumerate()
            .map(|(i, &level)| Frame {
                at: at + i as f32 * HOP_SECONDS,
                note,
                cents: 0,
                clarity: 0.99,
                level,
            })
            .collect()
    }

    /// ⛔⛔ Vibrato never splits a note (`shared-v20`, Freally Flipcopy's
    /// TASK-103): a note held a third of a semitone sharp with a ±40-cent
    /// vibrato crosses into the next semitone every cycle, and is one note —
    /// while a real step of a semitone, held, is still two.
    #[test]
    fn vibrato_never_splits_a_held_note() {
        let frames: Vec<Frame> = (0..50)
            .map(|i| {
                let pitch =
                    72.3 + 0.4 * (2.0 * std::f32::consts::PI * 6.0 * i as f32 * HOP_SECONDS).sin();
                let note = pitch.round();
                Frame {
                    at: i as f32 * HOP_SECONDS,
                    note: note as u8,
                    cents: ((pitch - note) * 100.0).round() as i8,
                    clarity: 0.9,
                    level: 0.5,
                }
            })
            .collect();
        let out = notes_struck(&frames, &GRID, &[]);
        assert_eq!(
            out.iter().map(|n| n.pitch).collect::<Vec<_>>(),
            vec![72],
            "{out:#?}"
        );

        let step: Vec<Frame> = (0..40)
            .map(|i| Frame {
                at: i as f32 * HOP_SECONDS,
                note: if i < 20 { 72 } else { 73 },
                cents: 0,
                clarity: 0.9,
                level: 0.5,
            })
            .collect();
        let pitches: Vec<u8> = notes_struck(&step, &GRID, &[])
            .iter()
            .map(|n| n.pitch)
            .collect();
        assert_eq!(pitches, vec![72, 73]);
    }

    /// ⛔⛔ A note struck twice on one pitch is two notes (`shared-v20`, Freally
    /// Flipcopy's TASK-107) — where an onset falls inside the held pitch and the
    /// band's level rises across it; and one note where the level does not rise
    /// (a hat over a held note), or there is no onset.
    #[test]
    fn a_note_struck_again_on_its_own_pitch_is_two_notes() {
        // half a second decaying, struck again at 0.5 s, decaying again
        let decay = |n: usize| {
            (0..n)
                .map(|i| 0.1 * 0.99_f32.powi(i as i32))
                .collect::<Vec<_>>()
        };
        let mut levels = decay(25);
        levels.extend(decay(25));
        let frames = held(0.0, 72, &levels);
        let onset = 0.5 + WINDOW_SECONDS / 2.0 - 0.01;
        assert_eq!(notes_struck(&frames, &GRID, &[onset]).len(), 2);
        assert_eq!(notes_struck(&frames, &GRID, &[]).len(), 1);
        // the same onset over a level that never rises: a hat, not this line
        let flat = held(0.0, 72, &[0.1; 50]);
        assert_eq!(notes_struck(&flat, &GRID, &[onset]).len(), 1);
    }
}
