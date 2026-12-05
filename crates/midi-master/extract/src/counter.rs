//! Two lines in the lead register — the melody and a countermelody (Freally
//! Flipcopy's TASK-038A, tag `shared-v6`).
//!
//! ⛔⛔ **This revises the crate's "no counter-melody" note, and the revision is
//! narrow on purpose.** Separating *any* second voice out of a mix is source
//! separation, and that still needs the ML this project bans. What classic DSP
//! can do is **multi-pitch estimation in one register**: when two pitched lines
//! sound **at the same time** in the lead band, the stronger one's harmonics can
//! be cancelled out of the spectrum and the next-strongest pitch read from what
//! is left (a harmonic-sum estimate, the textbook iterative method — no model,
//! nothing learned). The owner chose exactly this, *"Classic DSP, strict"*
//! (2026-09-30).
//!
//! ⛔⛔ **Both lines come from this one reading, never the melody from
//! [`super::pitched`] and the counter from here.** Measured on a two-voice
//! fixture (2026-09-30): the lead band's NSDF tracker follows *whichever* line is
//! most periodic in each frame and falls to sub-octaves between them — it printed
//! the lower line's notes, and a 51 and a 49 nobody played, as "the melody". So
//! when a second line is confirmed the upper line is the Melody page and the
//! lower the Countermelody, both read here; when none is, nothing changes and
//! `split`'s melody is the tracker's, as it always was.
//!
//! ⛔ **Strict means the second line must prove it is a line of its own** before
//! either is used, or neither is:
//! - enough notes, covering enough of the loop ([`MIN_NOTES`], [`MIN_COVER`]);
//! - **its own onsets** — not struck with the melody ([`MIN_OWN_ONSETS`]); a
//!   line that moves in step with the melody is its harmony, not a counter;
//! - **not parallel** — not stepping with the melody by the melody's own
//!   intervals ([`MAX_PARALLEL`]), which is how a doubling a third or a sixth
//!   below moves;
//! - **not an octave doubling** ([`MAX_OCTAVES`]);
//! - **it moves** — a pad holding chord tones for bars is the chords, not a
//!   line ([`MAX_MEDIAN_BARS`]);
//! - **not one note's partials** — not, most of the time, the octave, twelfth,
//!   double octave or major seventeenth over the note the melody band's tracker
//!   hears sounding ([`MAX_PARTIALS`], `shared-v20`, Freally Flipcopy's
//!   TASK-107A).
//!
//! ⚠ **What it cannot see, said here:** a line that only plays in the melody's
//! rests (call and response) never sounds beside it, so there is nothing to
//! cancel — it is read as part of the melody, on the melody's page, where it is
//! still playable. A third simultaneous line is never read.

use engine::pattern::{Lane, LaneTrack, Note};

use super::bands;
use super::grid::Grid;
use super::pitched::{self, Frame};

/// The register both lines are read in: G3 to C6, the lead band's.
const LOW_NOTE: u8 = 55;
const HIGH_NOTE: u8 = 84;

/// The harmonics a candidate's salience sums, as semitones above it and weight:
/// the fundamental, the octave, and the twelfth.
///
/// ⚠ Three, because the band is cut at 2.5 kHz: the fourth harmonic of the top
/// of the register is past it, and summing a harmonic that was filtered away
/// favours the low candidates for nothing.
const HARMONICS: [(u8, f32); 3] = [(0, 1.0), (12, 0.6), (19, 0.4)];

/// How much audio each measurement looks at.
///
/// ⚠ **A tenth of a second, to tell semitones apart at the bottom of the
/// register**: G3 and G♯3 are 12 Hz apart, and a window resolves about one over
/// its own length.
const WINDOW_SECONDS: f32 = 0.1;

/// The quietest a frame's strongest pitch may be, against the file's loudest,
/// and still be a pitch rather than a tail: −13 dB (salience is a power — a
/// sum of Goertzel energies — so 0.05 is 10·log₁₀ 0.05).
const MIN_FIRST: f32 = 0.05;

/// The second pitch's salience, as a share of the first's, below which there is
/// no second line at that moment — only the first one's leftovers.
const MIN_SECOND: f32 = 0.3;

/// How long ago a line's last pitch may be and still claim a lone pitch that
/// continues it.
const CONTINUES_SECONDS: f32 = 0.3;

/// The fewest frames in a row a second pitch must hold to be a second line:
/// 120 ms.
///
/// ⛔ **A note change is two notes for a moment** — the one ending and the one
/// starting share a window — and read as a pair it seeded the "lower line" with
/// the melody's own next note, which then carried the rest of the melody off
/// into the countermelody (measured on a lone melody, 2026-09-30). The overlap
/// lasts at most the window (100 ms); a countermelody's note lasts longer. A line
/// of sixteenths faster than 125 BPM is not read — strict, as asked.
const MIN_PAIR_FRAMES: usize = 6;

/// The fewest notes a countermelody may have.
const MIN_NOTES: usize = 4;

/// The least share of the loop its notes must cover.
const MIN_COVER: f32 = 0.2;

/// The least share of its onsets that must not coincide with the melody's
/// (within one sixteenth).
const MIN_OWN_ONSETS: f32 = 0.3;

/// The most of the counter's steps that may mirror the melody's — struck with
/// it (within a sixteenth) and moving by the same interval (± a semitone).
///
/// ⚠ **Motion, not distance.** The first cut asked how steady the *interval*
/// between the lines was, and two independent lines that happen to stay a ninth
/// apart read as parallel by coincidence (measured on the fixture: 85% of the
/// time within a semitone of 14–15). Parallel motion is two lines stepping
/// together by the same amount, and that is what is counted.
const MAX_PARALLEL: f32 = 0.5;

/// The most of that time the two may be a whole number of octaves apart.
const MAX_OCTAVES: f32 = 0.5;

/// The longest its notes may be held, as a median, in bars: a line moves.
const MAX_MEDIAN_BARS: f32 = 1.0;

/// The most of the moments with two pitches that may be one note's own
/// partials — both pitches the sounding note or a partial over it
/// ([`PARTIALS`]).
///
/// ⛔⛔ **A partial an octave or a twelfth over a sounding note is that note's,
/// not a voice of its own** (`shared-v20`, Freally Flipcopy's TASK-107A). A
/// piano's F♯3 sits under this register (G3 up), so its 2nd and 3rd partials —
/// F♯4 and C♯5 — were the two strongest pitches left in the band, read as two
/// lines, and printed as a melody and a countermelody; the melody band's tracker
/// had the line right all along (measured: 12 of 12 notes, and 0.105 read back
/// through the two-line reading). The tracker's note is the referee because it
/// reads periodicity, which a note's partials share and a second voice does not.
const MAX_PARTIALS: f32 = 0.5;

/// How clearly the melody band's tracker must hear a note for it to referee
/// [`MAX_PARTIALS`]: its NSDF clarity.
///
/// ⛔ **Only one clear periodicity is a note with partials.** A chord's tones
/// are a low root's harmonics too — C, E and G are C2's 4th, 5th and 6th — and
/// under one the tracker answers with that root at a clarity of 0.6–0.7
/// (measured on a vibrato-modulated chord, 2026-10-23), which would make every
/// pair of chord tones "partials". A single tone reads 0.95 and over (the
/// piano's line: 0.99).
const CLEAR: f32 = 0.9;

/// The partials a note's own energy lands on, in semitones over it: the 2nd,
/// 3rd, 4th and 5th harmonics (the 5th is 27.9 semitones up, read as 28).
const PARTIALS: [u8; 4] = [12, 19, 24, 28];

/// The melody and its countermelody, read together.
#[derive(Debug, Clone)]
pub struct TwoLines {
    pub melody: LaneTrack,
    pub counter: LaneTrack,
}

/// The lead register's two lines — **or `None`** when it does not hold a
/// second line that is a line of its own (see the module note). `lead` is the
/// melody band's own track ([`pitched::track`] over [`pitched::MELODY`]): the
/// referee for which pitches are one note's partials ([`MAX_PARTIALS`]).
pub fn lines(samples: &[f32], rate: u32, grid: &Grid, lead: &[Frame]) -> Option<TwoLines> {
    let moments = moments(samples, rate);
    if partials_of_one_note(&moments, lead) {
        return None;
    }
    let (upper, lower) = assign(&moments);
    let melody = pitched::notes(&upper, grid);
    let counter = pitched::notes(&lower, grid);
    independent(&counter, &melody, &moments, grid).then_some(TwoLines {
        melody: LaneTrack {
            lane: pitched::MELODY.lane,
            notes: melody,
        },
        counter: LaneTrack {
            lane: Lane::Counter,
            notes: counter,
        },
    })
}

/// One frame's reading: the strongest pitch, and a second one sounding beside
/// it, if any.
#[derive(Debug, Clone, Copy)]
struct Moment {
    at: f32,
    first: u8,
    second: Option<(u8, f32)>,
}

/// Every frame's pitches in the lead register, at the melody tracker's hop.
fn moments(samples: &[f32], rate: u32) -> Vec<Moment> {
    let (low_hz, high_hz) = pitched::MELODY.band;
    // ⚠ Decimated to about 8 kHz: the twelfth of C6 is 3.1 kHz and still fits.
    let factor = ((rate as f32 / 8_000.0).floor() as usize).max(1);
    let (small, small_rate) = bands::band_decimate(samples, rate, low_hz, high_hz, factor);
    let window = ((small_rate as f32 * WINDOW_SECONDS).round() as usize).max(16);
    let hop = ((small_rate as f32 * pitched::HOP_SECONDS).round() as usize).max(1);
    if small.len() < window {
        return Vec::new();
    }

    let top = HIGH_NOTE + HARMONICS[HARMONICS.len() - 1].0;
    let coefficients: Vec<f32> = (LOW_NOTE..=top)
        .map(|note| {
            2.0 * (2.0 * std::f32::consts::PI * crate::midi_hz(note) / small_rate as f32).cos()
        })
        .collect();
    let hann = crate::chroma::hann(window);
    let mut windowed = vec![0.0_f32; window];
    let mut energy = vec![0.0_f32; coefficients.len()];

    let mut read: Vec<(Moment, f32)> = Vec::new();
    let mut at = 0_usize;
    while at + window <= small.len() {
        for (slot, (sample, shape)) in windowed
            .iter_mut()
            .zip(small[at..at + window].iter().zip(&hann))
        {
            *slot = sample * shape;
        }
        for (e, c) in energy.iter_mut().zip(&coefficients) {
            *e = crate::chroma::goertzel(&windowed, *c);
        }
        if let Some((first, salience, second)) = two_pitches(&mut energy) {
            let centre = (at + window / 2) as f32 / small_rate as f32;
            read.push((
                Moment {
                    at: centre,
                    first,
                    second,
                },
                salience,
            ));
        }
        at += hop;
    }
    let loudest = read.iter().map(|(_, s)| *s).fold(0.0_f32, f32::max);
    let mut moments: Vec<Moment> = read
        .into_iter()
        .filter(|(_, salience)| *salience >= loudest * MIN_FIRST)
        .map(|(moment, _)| moment)
        .collect();
    held_pairs_only(&mut moments);
    moments
}

/// Forget every second pitch that did not hold for [`MIN_PAIR_FRAMES`] frames in
/// a row — a note change, not a second line.
fn held_pairs_only(moments: &mut [Moment]) {
    let mut from = 0_usize;
    for at in 1..=moments.len() {
        let pitch = |i: usize| moments[i].second.map(|(note, _)| note);
        if at == moments.len() || pitch(at) != pitch(from) {
            if at - from < MIN_PAIR_FRAMES {
                for moment in &mut moments[from..at] {
                    moment.second = None;
                }
            }
            from = at;
        }
    }
}

/// Is `over` the sounding note `under` itself, or one of its [`PARTIALS`]?
fn of_the_note(over: u8, under: u8) -> bool {
    over == under
        || over
            .checked_sub(under)
            .is_some_and(|up| PARTIALS.contains(&up))
}

/// The note the melody band's tracker hears clearly at `at` (a moment's window
/// centre) — its nearest frame, by that frame's own centre, within a hop and a
/// half, at a clarity of [`CLEAR`] or more — if it hears one.
fn sounding(lead: &[Frame], at: f32) -> Option<u8> {
    let centre = |frame: &Frame| frame.at + pitched::WINDOW_SECONDS / 2.0;
    let after = lead.partition_point(|frame| centre(frame) < at);
    [after.checked_sub(1), Some(after)]
        .into_iter()
        .flatten()
        .filter_map(|i| lead.get(i))
        .filter(|frame| frame.clarity >= CLEAR)
        .map(|frame| ((centre(frame) - at).abs(), frame.note))
        .filter(|(off, _)| *off <= pitched::HOP_SECONDS * 1.5)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, note)| note)
}

/// Are the two-pitch moments, mostly, one clearly heard note and its partials?
/// See [`MAX_PARTIALS`].
///
/// ⚠ **A share of every two-pitch moment, not of the ones the tracker heard
/// clearly.** Judged on those alone, four clear moments out of a full mix's 151
/// pairs refused its two-line reading on its MP3 and not on its WAV (measured,
/// 2026-10-23): a moment with no clear note is not evidence of partials.
fn partials_of_one_note(moments: &[Moment], lead: &[Frame]) -> bool {
    let (mut pairs, mut partials) = (0_usize, 0_usize);
    for moment in moments {
        let Some((second, _)) = moment.second else {
            continue;
        };
        pairs += 1;
        if sounding(lead, moment.at)
            .is_some_and(|note| of_the_note(moment.first, note) && of_the_note(second, note))
        {
            partials += 1;
        }
    }
    pairs > 0 && partials as f32 / pairs as f32 > MAX_PARTIALS
}

/// A frame's strongest pitch, its salience, and a second pitch with its share
/// of the first's salience, if one sounds.
type Pitches = (u8, f32, Option<(u8, f32)>);

/// The strongest pitch in one frame's semitone energies and its salience, and
/// the next-strongest with its salience as a share of the first's — read after
/// the first's harmonics are cancelled out of `energy` (which this consumes).
fn two_pitches(energy: &mut [f32]) -> Option<Pitches> {
    let salience = |energy: &[f32], note: u8| -> f32 {
        HARMONICS
            .iter()
            .map(|(up, weight)| weight * energy[usize::from(note - LOW_NOTE + up)])
            .sum()
    };
    let strongest = |energy: &[f32]| {
        (LOW_NOTE..=HIGH_NOTE)
            .map(|note| (note, salience(energy, note)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    };
    let (first, first_salience) = strongest(energy)?;
    if first_salience <= f32::MIN_POSITIVE {
        return None;
    }
    // Cancel the first line: its fundamental and harmonics, a semitone either
    // side for a detuned or gliding note.
    for (up, _) in HARMONICS {
        let centre = i32::from(first - LOW_NOTE + up);
        for at in centre - 1..=centre + 1 {
            if let Some(e) = usize::try_from(at).ok().and_then(|at| energy.get_mut(at)) {
                *e = 0.0;
            }
        }
    }
    let second = strongest(energy)
        .map(|(note, s)| (note, s / first_salience))
        .filter(|(_, share)| *share >= MIN_SECOND);
    Some((first, first_salience, second))
}

/// Sort each moment's pitches into the upper line and the lower: two at once
/// are the upper and the lower; one alone continues whichever line it is
/// nearer, and is the upper's (the melody's) when neither has just sounded.
fn assign(moments: &[Moment]) -> (Vec<Frame>, Vec<Frame>) {
    let frame = |at: f32, note: u8| Frame {
        at,
        note,
        cents: 0,
        clarity: 1.0,
        // a reading of two lines has no level of its own: never struck again
        level: 1.0,
    };
    let (mut upper, mut lower): (Vec<Frame>, Vec<Frame>) = (Vec::new(), Vec::new());
    for moment in moments {
        match moment.second {
            Some((second, _)) => {
                upper.push(frame(moment.at, moment.first.max(second)));
                lower.push(frame(moment.at, moment.first.min(second)));
            }
            None => {
                let recent = |line: &[Frame]| {
                    line.last()
                        .filter(|f| moment.at - f.at <= CONTINUES_SECONDS)
                        .map(|f| f.note.abs_diff(moment.first))
                };
                match (recent(&upper), recent(&lower)) {
                    (Some(up), Some(down)) if down < up => {
                        lower.push(frame(moment.at, moment.first))
                    }
                    (None, Some(_)) => lower.push(frame(moment.at, moment.first)),
                    _ => upper.push(frame(moment.at, moment.first)),
                }
            }
        }
    }
    (upper, lower)
}

/// A sixteenth note, in ticks — the window an onset is "the same onset" in:
/// a quarter of a beat, whatever the meter (a ninety-sixth of a bar times six
/// is a sixteenth only in 4/4).
const SIXTEENTH: u32 = engine::pattern::PPQ / 4;

/// Is `counter` a line of its own beside `melody`? See the module note.
fn independent(counter: &[Note], melody: &[Note], moments: &[Moment], grid: &Grid) -> bool {
    if counter.len() < MIN_NOTES || melody.is_empty() {
        return false;
    }
    let total = grid.total_ticks().max(1);
    let covered: u32 = counter.iter().map(|n| n.len_ticks).sum();
    if (covered as f32 / total as f32) < MIN_COVER {
        return false;
    }

    let sixteenth = SIXTEENTH;
    let own = counter
        .iter()
        .filter(|n| {
            !melody
                .iter()
                .any(|m| m.start_tick.abs_diff(n.start_tick) < sixteenth)
        })
        .count();
    if (own as f32 / counter.len() as f32) < MIN_OWN_ONSETS {
        return false;
    }

    // An octave doubling: wherever both sound, a whole number of octaves apart.
    let intervals: Vec<u8> = moments
        .iter()
        .filter_map(|m| m.second.map(|(second, _)| m.first.abs_diff(second)))
        .collect();
    if !intervals.is_empty() {
        let octaves = intervals.iter().filter(|i| *i % 12 == 0).count() as f32;
        if octaves / intervals.len() as f32 > MAX_OCTAVES {
            return false;
        }
    }

    // Parallel motion: the counter's steps that mirror one of the melody's.
    let step = |pair: &[Note]| i32::from(pair[1].pitch) - i32::from(pair[0].pitch);
    let mirrored = counter
        .windows(2)
        .filter(|ours| {
            melody.windows(2).any(|theirs| {
                theirs[1].start_tick.abs_diff(ours[1].start_tick) < sixteenth
                    && step(theirs).abs_diff(step(ours)) <= 1
            })
        })
        .count();
    if mirrored as f32 / (counter.len() - 1) as f32 > MAX_PARALLEL {
        return false;
    }

    let mut lengths: Vec<u32> = counter.iter().map(|n| n.len_ticks).collect();
    lengths.sort_unstable();
    let median = lengths[lengths.len() / 2];
    let bar = engine::pattern::ticks_per_bar_of(grid.time_sig_num, grid.time_sig_den).max(1);
    (median as f32 / bar as f32) <= MAX_MEDIAN_BARS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sixteenth is a sixteenth in every meter (code review, 2026-10-01): a
    /// ninety-sixth of a bar times six is one only in 4/4.
    #[test]
    fn a_sixteenth_is_a_quarter_of_a_beat_in_every_meter() {
        for (num, den) in [(4u8, 4u8), (3, 4), (6, 8), (7, 8)] {
            let sixteenths = u32::from(num) * 16 / u32::from(den);
            let bar = engine::pattern::ticks_per_bar_of(num, den);
            assert_eq!(SIXTEENTH * sixteenths, bar, "{num}/{den}");
        }
    }

    const RATE: u32 = 48_000;
    const BPM: f32 = 120.0;

    /// A plucked, harmonic tone: notes as (start beat, length in beats, MIDI).
    fn line(notes: &[(f32, f32, u8)], beats: f32, level: f32) -> Vec<f32> {
        let beat = 60.0 / BPM;
        let mut out = vec![0.0_f32; (beats * beat * RATE as f32) as usize];
        for &(start, len, pitch) in notes {
            let hz = crate::midi_hz(pitch);
            let from = (start * beat * RATE as f32) as usize;
            let n = (len * beat * RATE as f32) as usize;
            for i in 0..n {
                let Some(sample) = out.get_mut(from + i) else {
                    break;
                };
                let t = i as f32 / RATE as f32;
                // a quick attack, a slight decay, a release in the last 20 ms
                let envelope = (t / 0.005).min(1.0)
                    * (0.6 + 0.4 * (-t * 6.0).exp())
                    * ((n - i) as f32 / (RATE as f32 * 0.02)).min(1.0);
                let mut value = 0.0;
                for h in 1..=4_u32 {
                    value += (2.0 * std::f32::consts::PI * hz * h as f32 * t).sin() / h as f32;
                }
                *sample += level * envelope * value;
            }
        }
        out
    }

    fn mix(a: &[f32], b: &[f32]) -> Vec<f32> {
        a.iter().zip(b).map(|(x, y)| x + y).collect()
    }

    /// Two bars of a melody in quarter notes, high in the register.
    fn melody() -> Vec<(f32, f32, u8)> {
        [76, 79, 81, 79, 77, 76, 74, 72]
            .iter()
            .enumerate()
            .map(|(i, &p)| (i as f32, 1.0, p))
            .collect()
    }

    /// A line under it with its own rhythm and its own contour, a sixth lower.
    fn answer() -> Vec<(f32, f32, u8)> {
        vec![
            (0.5, 1.5, 64),
            (2.0, 1.0, 67),
            (3.0, 1.5, 65),
            (4.5, 1.0, 62),
            (5.5, 1.0, 64),
            (6.5, 1.5, 60),
        ]
    }

    fn read(samples: &[f32]) -> Option<TwoLines> {
        let lead = pitched::track(samples, RATE, pitched::MELODY);
        lines(samples, RATE, &Grid::at(BPM, 2, 4, 4), &lead)
    }

    /// The share of `found`'s notes that are among `wanted`'s pitches.
    fn right(found: &LaneTrack, wanted: &[(f32, f32, u8)]) -> f32 {
        let pitches: Vec<u8> = wanted.iter().map(|n| n.2).collect();
        let hits = found
            .notes
            .iter()
            .filter(|n| pitches.contains(&n.pitch))
            .count();
        hits as f32 / found.notes.len().max(1) as f32
    }

    /// ▶ The case it exists for: a second line with its own rhythm and its own
    /// contour, sounding under the melody — both lines found, each with its own
    /// notes.
    #[test]
    fn an_independent_line_under_the_melody_is_found_and_both_lines_are_right() {
        let samples = mix(&line(&melody(), 8.0, 0.35), &line(&answer(), 8.0, 0.25));
        let two = read(&samples).expect("an independent line is a countermelody");
        assert_eq!(two.counter.lane, Lane::Counter);
        assert_eq!(two.melody.lane, Lane::Melody);
        let (melody_right, counter_right) = (
            right(&two.melody, &melody()),
            right(&two.counter, &answer()),
        );
        assert!(
            melody_right >= 0.75 && counter_right >= 0.75,
            "melody {melody_right} {:?}, counter {counter_right} {:?}",
            two.melody.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(),
            two.counter
                .notes
                .iter()
                .map(|n| n.pitch)
                .collect::<Vec<_>>()
        );
    }

    /// ⛔ No second line, no page — and never the melody's own leftovers.
    #[test]
    fn a_melody_alone_has_no_countermelody() {
        assert!(read(&line(&melody(), 8.0, 0.4)).is_none());
    }

    /// ⛔ A melody doubled at the octave is one line.
    #[test]
    fn an_octave_doubling_is_not_a_countermelody() {
        let below: Vec<(f32, f32, u8)> = melody().iter().map(|&(s, l, p)| (s, l, p - 12)).collect();
        let samples = mix(&line(&melody(), 8.0, 0.35), &line(&below, 8.0, 0.25));
        assert!(read(&samples).is_none());
    }

    /// ⛔ The same rhythm a third below is the melody's harmony, not a line.
    #[test]
    fn a_parallel_harmony_is_not_a_countermelody() {
        let third: Vec<(f32, f32, u8)> = melody().iter().map(|&(s, l, p)| (s, l, p - 4)).collect();
        let samples = mix(&line(&melody(), 8.0, 0.35), &line(&third, 8.0, 0.25));
        assert!(read(&samples).is_none());
    }

    /// ⛔⛔ One low note's partials are not two lines (`shared-v20`, Freally
    /// Flipcopy's TASK-107A): a line whose notes sit under the register, with
    /// strong 2nd and 3rd partials (a piano's), is the tracker's one melody —
    /// never its partials printed as a melody and a countermelody.
    #[test]
    fn a_low_line_s_partials_are_not_a_countermelody() {
        // F#3 B3 F#3 D4 … — the F#3 under G3, its octave and twelfth in it
        let low: Vec<(f32, f32, u8)> = [54, 59, 54, 62, 54, 59, 54, 62]
            .iter()
            .enumerate()
            .map(|(i, &p)| (i as f32, 1.0, p))
            .collect();
        let samples = partials_heavy(&low, 8.0, 0.5);
        let lead = pitched::track(&samples, RATE, pitched::MELODY);
        assert!(
            partials_of_one_note(&moments(&samples, RATE), &lead),
            "the two pitches must be the low note's partials for this to test anything"
        );
        assert!(read(&samples).is_none());
    }

    /// ⛔ The referee never swallows a real second line: the countermelody
    /// fixture's pairs are rarely one note's partials.
    #[test]
    fn an_independent_line_is_not_taken_for_partials() {
        let samples = mix(&line(&melody(), 8.0, 0.35), &line(&answer(), 8.0, 0.25));
        let lead = pitched::track(&samples, RATE, pitched::MELODY);
        assert!(!partials_of_one_note(&moments(&samples, RATE), &lead));
    }

    /// A tone whose 2nd and 3rd harmonics outweigh its fundamental, as a
    /// piano's do in the middle of the keyboard.
    fn partials_heavy(notes: &[(f32, f32, u8)], beats: f32, level: f32) -> Vec<f32> {
        let beat = 60.0 / BPM;
        let mut out = vec![0.0_f32; (beats * beat * RATE as f32) as usize];
        for &(start, len, pitch) in notes {
            let hz = crate::midi_hz(pitch);
            let from = (start * beat * RATE as f32) as usize;
            let n = (len * beat * RATE as f32) as usize;
            for i in 0..n {
                let Some(sample) = out.get_mut(from + i) else {
                    break;
                };
                let t = i as f32 / RATE as f32;
                let envelope = (t / 0.003).min(1.0) * (-t * 2.5).exp();
                let mut value = 0.0;
                for (h, weight) in [(1.0, 0.5), (2.0, 1.0), (3.0, 0.8), (4.0, 0.3)] {
                    value += weight * (2.0 * std::f32::consts::PI * hz * h * t).sin();
                }
                *sample += level * envelope * value;
            }
        }
        out
    }

    /// ⛔ A pad holding a note under the melody — loud enough to be read as a
    /// second line, and held for the whole loop — is the chords, not a line.
    #[test]
    fn a_held_pad_is_not_a_countermelody() {
        let pad: Vec<(f32, f32, u8)> = vec![(0.0, 8.0, 64)];
        let samples = mix(&line(&melody(), 8.0, 0.35), &line(&pad, 8.0, 0.3));
        let grid = Grid::at(BPM, 2, 4, 4);
        let (_, lower) = assign(&moments(&samples, RATE));
        assert!(
            !pitched::notes(&lower, &grid).is_empty(),
            "the pad must be read as a second line for this to test anything"
        );
        assert!(read(&samples).is_none());
    }
}
