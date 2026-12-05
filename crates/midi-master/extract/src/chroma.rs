//! What the harmony is doing (TASK-058F).
//!
//! ⛔⛔ **Recognition, not transcription, and the difference is the promise.**
//! The roadmap is explicit and so is Build Philosophy §7: *"Chroma/HPCP features
//! against chord templates give the progression and where it changes, which is
//! exactly what the chords generator consumes … It does not give you every
//! voice."* Note-by-note transcription of a full mix is an ML problem, ML is
//! banned here, and **a feature that claims perfect polyphonic extraction and
//! delivers approximate notes is worse than one that says what it does.**
//!
//! So this answers two questions and refuses the third:
//!
//! - **Which chord** — a root and a quality, from twenty-four templates.
//! - **When it changes** — the harmonic rhythm, which is what an arrangement is.
//! - ⛔ **Not which voice played what.** The clip that comes out is the chord
//!   spelled plainly in one octave. A producer who wanted the pianist's voicing
//!   did not get it and is not told they did.
//!
//! ## Why a Goertzel bank and not an FFT
//!
//! The same answer [`super::bands`] and [`crate::pitch`] both give: an FFT
//! is a dependency in a crate loaded into somebody else's DAW. And here it would
//! also be the wrong shape — an FFT gives linearly spaced bins and this needs
//! *semitones*, which are logarithmic, so the low octaves would land three notes
//! to a bin. Forty-eight Goertzel resonators tuned to the notes themselves is
//! both smaller and better resolved where it matters.

use engine::pattern::{Lane, LaneTrack, Note};

use super::bands;
use super::grid::{division_ticks, Grid};

/// The lowest and highest note the bank listens for.
///
/// C2 to B5. ⚠ **Not the whole keyboard**: below C2 is the bassline's register,
/// where a low-passed 808 would dominate every chroma bin with its own root, and
/// above B5 there is little but harmonics of what is already counted.
const LOW_NOTE: u8 = 36;
const HIGH_NOTE: u8 = 83;

/// The band the harmony is read from.
///
/// ⚠ Deliberately excludes the kick band and the hat band. Neither has a pitch,
/// and both are loud — a kick's energy at 55 Hz lands in the same chroma bin as
/// an A, which would make every trap loop an A minor.
const HARMONY_BAND: (Option<f32>, Option<f32>) = (Some(70.0), Some(2_500.0));

/// How long each chroma measurement is, and how far apart they are.
///
/// ⚠ A quarter of a second is about a beat at 240 BPM and half of one at 120 —
/// short enough to see a chord change on the beat, long enough that its lowest
/// note (65 Hz) has sixteen cycles in the window.
const FRAME_SECONDS: f32 = 0.25;
const HOP_SECONDS: f32 = 0.125;

/// The shortest a chord may be and still be written down.
///
/// ⛔ **Half a second.** Chord templates always answer *something*, so a
/// frame-by-frame reading flickers between relatives — C major and A minor share
/// two of three notes — and writing that out produces a progression that changes
/// eight times a bar and describes nothing. A chord a producer played is held.
const MIN_CHORD_SECONDS: f32 = 0.5;

/// The longest a held chord carries on through frames that are clearly no
/// chord, in seconds: one.
///
/// ⛔⛔ **A chord is held until a different one is** (`shared-v20`, Freally
/// Flipcopy's TASK-105). A frame whose best triad only just beats its rival
/// ([`CHORD_MARGIN`]) used to *end* the chord, and every piece shorter than
/// [`MIN_CHORD_SECONDS`] was then dropped — so a keys stem in D minor almost
/// throughout printed a scatter of half-second D minors with bars of nothing
/// between (measured: 7 of its first 16 bars). An unclear frame is not a
/// change of chord; a different chord, held, is. A second, not for ever: a
/// stretch that long with no chord clearly in it is not this chord any more.
const MAX_UNCLEAR_SECONDS: f32 = 1.0;

/// How quiet a frame may be, against the file's loudest, and still be music
/// a chord can be held through: −40 dB. Silence ends a chord at once.
const SILENT: f32 = 1e-4;

/// How much the best template must beat the runner-up by.
///
/// ⛔ **Otherwise this labels noise.** A drum fill has energy in every bin, every
/// template scores about the same, and the winner is whichever rounding error was
/// largest. A tenth of a point of separation is the difference between "this is a
/// chord" and "twenty-four numbers happened to have a maximum".
const CHORD_MARGIN: f32 = 0.06;

/// The octave chords are written in.
///
/// ⚠ C3–B3. It is a *spelling* rather than a voicing — see the module note — so
/// it sits where a keyboard part usually does and does not collide with the
/// bassline's register.
const CHORD_OCTAVE: u8 = 48;

/// The intervals of the two qualities this recognises.
///
/// ⛔ **Major and minor only, and that is a limit worth naming.** Sevenths,
/// suspensions and extensions all share these three notes plus one more, so a
/// template bank that included them would win on the extra note about as often as
/// it lost on a passing tone — and the chords generator consumes roman numerals
/// and a harmonic rhythm, which these give. A ninth chord read as its triad is
/// the right chord; read as a different root it is not.
const QUALITIES: [(&[u8], bool); 2] = [(&[0, 4, 7], true), (&[0, 3, 7], false)];

/// One chord, and how long it was held.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chord {
    /// Pitch class of the root, `0..12` with 0 as C.
    pub root: u8,
    pub major: bool,
    pub from: f32,
    pub until: f32,
}

/// The progression a file plays, or nothing if it has no harmony to read.
pub fn progression(samples: &[f32], rate: u32) -> Vec<Chord> {
    let read = frames(samples, rate);
    let loudest = read.iter().map(|frame| frame.2).fold(0.0_f32, f32::max);
    let labelled: Vec<(f32, Label)> = read
        .iter()
        .map(|(at, chroma, energy)| {
            let label = if *energy <= loudest * SILENT {
                Label::Silent
            } else {
                best_chord(chroma).map_or(Label::Unclear, |(root, major)| Label::Chord(root, major))
            };
            (*at, label)
        })
        .collect();
    segments(&labelled)
}

/// What one frame of harmony is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Label {
    /// A triad, clearly ([`best_chord`]).
    Chord(u8, bool),
    /// Music, but no triad clearly in it.
    Unclear,
    /// Nothing sounding ([`SILENT`]).
    Silent,
}

/// Every frame's time, twelve pitch-class energies (normalised to sum to one)
/// and their total, over the harmony band.
///
/// ⚠ **The one walk both readings share** (`shared-v6`): [`progression`] labels
/// each frame with a chord and [`key`] sums them into one profile. It is
/// `progression`'s own loop moved here unchanged, so the chords it reads are
/// the same bit for bit.
fn frames(samples: &[f32], rate: u32) -> Vec<(f32, [f32; 12], f32)> {
    let (low_hz, high_hz) = HARMONY_BAND;

    // ⚠ Decimated to about 6 kHz, where the highest note in the bank (988 Hz) and
    // its first harmonic still fit. The Goertzel bank is `notes · window`, and
    // both halves shrink with the rate.
    //
    // ⛔ **One walk, because the band-limited buffer had no other reader.** This
    // was `band(...)` into a full-length `Vec` and then `decimate(&that, …)`,
    // which allocated 11.5 MB on a sixty-second 48 kHz file purely to hand it to
    // the next line — on the editor thread of somebody's DAW. `band_decimate`
    // runs the same two cascades in the same order over the same samples, so it
    // is the same answer bit for bit; only the intermediate is gone.
    let factor = ((rate as f32 / 6_000.0).floor() as usize).max(1);
    let (small, small_rate) = bands::band_decimate(samples, rate, low_hz, high_hz, factor);

    let window = ((small_rate as f32 * FRAME_SECONDS).round() as usize).max(16);
    let hop = ((small_rate as f32 * HOP_SECONDS).round() as usize).max(1);
    if small.len() < window {
        return Vec::new();
    }

    // ⛔⛔ **Both tables are built ONCE, and the first cut built them per bin per
    // frame.** The window is 1,500 samples and there are 48 notes: recomputing
    // the Hann term inside `goertzel` was **34.5 million `cos` calls** over a
    // 60-second file for 1,500 distinct values, and re-deriving `440·2^((n−69)/12)`
    // and `2·cos(w)` per frame was another 23,000 `powf`s for 48 constants.
    // ⚠ The arithmetic is identical; only where it happens changed.
    let hann = hann(window);
    let coefficients: Vec<(usize, f32)> = (LOW_NOTE..=HIGH_NOTE)
        .map(|note| {
            let hz = crate::midi_hz(note);
            let w = 2.0 * std::f32::consts::PI * hz / small_rate as f32;
            (usize::from(note % 12), 2.0 * w.cos())
        })
        .collect();

    // ⚠ One scratch buffer for the windowed frame, reused, rather than a fresh
    // allocation per frame.
    let mut windowed = vec![0.0_f32; window];
    let mut out: Vec<(f32, [f32; 12], f32)> = Vec::new();
    let mut at = 0_usize;
    while at + window <= small.len() {
        for (slot, (sample, shape)) in windowed
            .iter_mut()
            .zip(small[at..at + window].iter().zip(&hann))
        {
            *slot = sample * shape;
        }
        let (chroma, energy) = chroma_of(&windowed, &coefficients);
        out.push((at as f32 / small_rate as f32, chroma, energy));
        at += hop;
    }
    out
}

/// The twelve pitch-class energies of one **already-windowed** frame,
/// normalised to sum to one, and their total before that.
fn chroma_of(windowed: &[f32], coefficients: &[(usize, f32)]) -> ([f32; 12], f32) {
    let mut out = [0.0_f32; 12];
    for (bin, coefficient) in coefficients.iter().copied() {
        out[bin] += goertzel(windowed, coefficient);
    }
    let total: f32 = out.iter().sum();
    if total > f32::MIN_POSITIVE {
        for bin in &mut out {
            *bin /= total;
        }
    }
    (out, total)
}

/// The energy of one frequency in one frame, from its Goertzel coefficient.
///
/// ⚠ **The frame arrives Hann-windowed** — see [`progression`], which applies it
/// once for all forty-eight bins. A *rectangular* window would leak a strong note
/// across five or six neighbouring bins, and five neighbouring semitones is most
/// of a chord, so an un-windowed bank finds every triad in every sustained note.
pub(crate) fn goertzel(windowed: &[f32], coefficient: f32) -> f32 {
    let (mut previous, mut older) = (0.0_f32, 0.0_f32);
    for sample in windowed {
        let value = sample + coefficient * previous - older;
        older = previous;
        previous = value;
    }
    (previous * previous + older * older - coefficient * previous * older).max(0.0)
}

/// A Hann window `window` samples long — the table every frame is multiplied
/// by (built once, never per bin: see [`progression`]).
pub(crate) fn hann(window: usize) -> Vec<f32> {
    (0..window)
        .map(|at| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * at as f32 / window as f32).cos())
        .collect()
}

/// The best-fitting triad, or `None` when nothing fits clearly enough.
fn best_chord(chroma: &[f32; 12]) -> Option<(u8, bool)> {
    let mut scored: Vec<((u8, bool), f32)> = Vec::with_capacity(24);
    for root in 0..12_u8 {
        for (intervals, major) in QUALITIES {
            let score: f32 = intervals
                .iter()
                .map(|step| chroma[usize::from((root + step) % 12)])
                .sum();
            scored.push(((root, major), score));
        }
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (best, top) = scored[0];
    // ⛔ Compared against the best chord that does not share this root, not
    // against the literal runner-up: C major and C minor differ by one note, so
    // the second place is nearly always the parallel and the margin would never
    // be met by anything.
    let rival = scored
        .iter()
        .find(|((root, _), _)| *root != best.0)
        .map(|(_, score)| *score)
        .unwrap_or(0.0);
    (top - rival >= CHORD_MARGIN).then_some(best)
}

/// Fold a frame-by-frame labelling into held chords: a chord holds through
/// unclear frames ([`MAX_UNCLEAR_SECONDS`]) until a different chord has held
/// [`MIN_CHORD_SECONDS`] itself, or the music stops.
fn segments(labelled: &[(f32, Label)]) -> Vec<Chord> {
    /// The chord held: root, quality, from, and its last clear frame.
    type Held = (u8, bool, f32, f32);
    let mut out: Vec<Chord> = Vec::new();
    let mut held: Option<Held> = None;
    // a different chord being heard, and since when
    let mut rival: Option<(u8, bool, f32)> = None;
    let close = |out: &mut Vec<Chord>, (root, major, from, _): Held, until: f32| {
        push(out, root, major, from, until);
    };

    for (at, label) in labelled.iter().copied() {
        match label {
            Label::Silent => {
                if let Some(chord) = held.take() {
                    close(&mut out, chord, chord.3 + HOP_SECONDS);
                }
                rival = None;
            }
            Label::Unclear => {
                if let Some(chord) = held {
                    if at - chord.3 > MAX_UNCLEAR_SECONDS {
                        close(&mut out, chord, chord.3 + HOP_SECONDS);
                        held = None;
                        rival = None;
                    }
                }
            }
            Label::Chord(root, major) => match held {
                Some((r, m, from, _)) if (r, m) == (root, major) => {
                    held = Some((r, m, from, at));
                    rival = None;
                }
                Some(chord) => {
                    let since = match rival {
                        Some((r, m, since)) if (r, m) == (root, major) => since,
                        _ => at,
                    };
                    rival = Some((root, major, since));
                    // the new chord has held: the change happened where it began
                    if at + HOP_SECONDS - since >= MIN_CHORD_SECONDS {
                        close(&mut out, chord, since);
                        held = Some((root, major, since, at));
                        rival = None;
                    }
                }
                None => {
                    held = Some((root, major, at, at));
                    rival = None;
                }
            },
        }
    }
    if let Some(chord) = held {
        close(&mut out, chord, chord.3 + HOP_SECONDS);
    }
    out
}

/// Keep a run if it was held long enough to be a chord.
fn push(out: &mut Vec<Chord>, root: u8, major: bool, from: f32, until: f32) {
    if until - from >= MIN_CHORD_SECONDS {
        out.push(Chord {
            root,
            major,
            from,
            until,
        });
    }
}

/// A key read off the harmony, and how clearly it was read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyReading {
    /// Pitch class of the tonic, `0..12` with 0 as C.
    pub root: u8,
    pub minor: bool,
    /// How well the file's pitch-class profile matches this key's (Pearson's
    /// r against the Krumhansl–Kessler profile, −1..1).
    pub fit: f32,
    /// How far it beats the next-best key.
    pub margin: f32,
}

/// The least a key's profile may fit and still be named.
///
/// ⛔⛔ **Never a guessed key** (Freally Flipcopy's honest copies), and the bar
/// is high because the misses are confident. **Measured on `audioTest/`
/// (2026-09-30):** the chords stem of a D-minor loop fits D minor at 0.869
/// (margin 0.163) — right; but its sung stems fit **D♯ minor at 0.80** (margin
/// 0.17) against a true F♯ minor, a brass stem fits D *major* at 0.77, and a
/// bass line holding one note fits its own **fifth** at 0.71 (its harmonics).
/// White noise reaches 0.72. Only a fit above all of those names a key; the
/// full mix that is truly F♯ minor fits it at 0.707 with a margin of 0.028 and
/// is honestly left unnamed. Clean synthetic cadences fit at 0.92.
const MIN_KEY_FIT: f32 = 0.85;

/// How far the best key must beat the next-best.
///
/// ⛔ The runner-up is usually the **relative** key (A minor and C major share
/// every note), and a reading that cannot tell them apart has not read a key:
/// it is left unnamed rather than given the likelier of the two. Every right
/// reading measured beat its rival by 0.15 or more.
const KEY_MARGIN: f32 = 0.12;

/// How far the profile must stand out from flat (its standard deviation over
/// its mean).
///
/// ⛔ **Pearson's r cannot see flatness**: a near-flat profile — noise, a
/// cymbal wash — correlates with *some* key by chance once its tiny ripples
/// are scaled up. Measured: noise 0.08–0.12, every pitched file 0.34 or more.
const MIN_KEY_CONTRAST: f32 = 0.3;

/// The key a file is in — **or `None`** when its harmony does not name one
/// clearly enough ([`MIN_KEY_FIT`], [`KEY_MARGIN`], [`MIN_KEY_CONTRAST`]).
///
/// ▶ **Why it exists: Freally Flipcopy (its TASK-038), tag `shared-v6`.** A
/// copy's file is named *Loop - Bass - 120 BPM, C# Minor* only when the key was
/// read. The pitch-class energy of every frame of the harmony band (the same
/// frames [`progression`] reads) is summed into one profile and matched to the
/// twenty-four keys; a key is named only when it fits and beats every other.
///
/// ⚠ A pure addition: nothing else calls it, and `split`'s output is unchanged.
pub fn key(samples: &[f32], rate: u32) -> Option<KeyReading> {
    let mut profile = [0.0_f32; 12];
    for (_, chroma, _) in frames(samples, rate) {
        for (sum, bin) in profile.iter_mut().zip(chroma) {
            *sum += bin;
        }
    }
    key_of(&profile)
}

/// The key a pitch-class profile names, if it names one clearly.
fn key_of(profile: &[f32; 12]) -> Option<KeyReading> {
    let mean = profile.iter().sum::<f32>() / 12.0;
    if mean <= f32::MIN_POSITIVE {
        return None;
    }
    let spread = (profile.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / 12.0).sqrt();
    if spread / mean < MIN_KEY_CONTRAST {
        return None;
    }
    let fits = key_fits(profile);
    let mut scored: Vec<(u8, bool, f32)> = (0..24)
        .map(|i| ((i / 2) as u8, i % 2 == 1, fits[i]))
        .collect();
    scored.sort_by(|a, b| b.2.total_cmp(&a.2));
    let (root, minor, fit) = scored[0];
    let margin = fit - scored[1].2;
    (fit >= MIN_KEY_FIT && margin >= KEY_MARGIN).then_some(KeyReading {
        root,
        minor,
        fit,
        margin,
    })
}

/// How well a pitch-class profile fits each of the twenty-four keys (public
/// since `shared-v22`, for Freally Takelight's Auto Key).
///
/// ⚠ **Moved into `engine::theory` and re-exported unchanged**, so a `.mid`
/// read from disk is moved into a session's key from the key its notes are in
/// (`engine::smf_read::split`) by this same reading, not a second one.
pub use engine::theory::key_fits;

/// The progression as a clip, or `None` if there was none.
pub fn part(samples: &[f32], rate: u32, grid: &Grid) -> Option<LaneTrack> {
    let chords = progression(samples, rate);
    if chords.is_empty() {
        return None;
    }
    let division = division_ticks(grid.time_sig_num, grid.time_sig_den);

    let notes: Vec<Note> = chords
        .iter()
        .flat_map(|chord| {
            let start = grid.tick_of(chord.from);
            let len = grid
                .tick_of(chord.until)
                .saturating_sub(start)
                .max(division);
            let intervals: &[u8] = if chord.major {
                QUALITIES[0].0
            } else {
                QUALITIES[1].0
            };
            intervals.iter().map(move |step| Note {
                start_tick: start,
                len_ticks: len,
                // ⚠ Stacked upward from the root rather than folded back into one
                // octave: folding turns A minor into C-E-A, which is a first
                // inversion nobody played and reads as a different chord on the
                // roll.
                pitch: CHORD_OCTAVE + chord.root + step,
                vel: 88,
                model_vel: None,
                slide_to_pitch: None,
                slide_ms: None,
                slide_overlap_ticks: None,
                timing_locked: false,
                articulation: None,
                reversed: false,
                chance: None,
                vel_range: None,
            })
        })
        .collect();

    Some(LaneTrack {
        lane: Lane::Chords,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A held triad, as three sines with a couple of harmonics each.
    fn triad(root: u8, major: bool, seconds: f32) -> Vec<f32> {
        let n = (RATE as f32 * seconds) as usize;
        let intervals: &[u8] = if major { &[0, 4, 7] } else { &[0, 3, 7] };
        let mut out = vec![0.0_f32; n];
        for step in intervals {
            let note = root + step;
            for harmonic in 1..=3_u32 {
                let hz = 440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0) * harmonic as f32;
                if hz > 2_000.0 {
                    continue;
                }
                let level = 0.4 / harmonic as f32;
                for (i, sample) in out.iter_mut().enumerate() {
                    let t = i as f32 / RATE as f32;
                    *sample += level * (2.0 * std::f32::consts::PI * hz * t).sin();
                }
            }
        }
        out
    }

    #[test]
    fn a_held_major_triad_is_read_as_that_triad() {
        // C3 major.
        let found = progression(&triad(48, true, 2.0), RATE);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].root, 0);
        assert!(found[0].major);
    }

    #[test]
    fn a_minor_triad_is_not_read_as_its_relative_major() {
        // ⛔ A minor and C major share two notes of three; a bank that scores by
        // overlap alone answers whichever it happened to try first.
        let found = progression(&triad(45, false, 2.0), RATE);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].root, 9, "A minor is root 9, got {}", found[0].root);
        assert!(!found[0].major);
    }

    #[test]
    fn a_change_is_found_where_it_happens() {
        let mut buffer = triad(48, true, 1.5);
        buffer.extend(triad(53, true, 1.5));
        let found = progression(&buffer, RATE);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert_eq!((found[0].root, found[1].root), (0, 5));
        assert!(
            (found[1].from - 1.5).abs() < 0.3,
            "the change was found at {}",
            found[1].from
        );
    }

    #[test]
    fn noise_is_not_a_chord() {
        // ⛔ Twenty-four templates always have a maximum. Without the margin, a
        // drum fill is a progression.
        let mut state = 0xC40D_u32;
        let noise: Vec<f32> = (0..RATE * 2)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 9) as f32 / f32::from(u16::MAX) / 128.0 - 0.5
            })
            .collect();
        assert!(progression(&noise, RATE).is_empty());
    }

    #[test]
    fn a_chord_that_is_not_held_is_not_written_down() {
        // ⚠ Two hundred milliseconds of something is a passing tone, not a chord.
        let mut buffer = triad(48, true, 0.3);
        buffer.extend(vec![0.0_f32; RATE as usize]);
        assert!(progression(&buffer, RATE).is_empty());
    }

    /// One note, alone: every triad that holds it ties, so no chord is clear.
    fn lone(note: u8, seconds: f32) -> Vec<f32> {
        let hz = crate::midi_hz(note);
        (0..(RATE as f32 * seconds) as usize)
            .map(|i| 0.4 * (2.0 * std::f32::consts::PI * hz * i as f32 / RATE as f32).sin())
            .collect()
    }

    /// ⛔⛔ A chord is held through a moment that is not clearly any chord
    /// (`shared-v20`, Freally Flipcopy's TASK-105): D minor, a lone A for a
    /// third of a second, D minor again is one D minor. A frame whose best triad
    /// only just beats its rival ended the chord, and each piece under half a
    /// second was then dropped — a keys stem in D minor throughout printed a
    /// scatter of half-second D minors with bars of nothing between them.
    #[test]
    fn a_chord_is_held_through_an_unclear_moment() {
        let mut buffer = triad(50, false, 1.0);
        buffer.extend(lone(57, 0.3));
        buffer.extend(triad(50, false, 1.0));
        let found = progression(&buffer, RATE);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!((found[0].root, found[0].major), (2, false));
        assert!(found[0].until - found[0].from > 2.0, "{found:#?}");
    }

    /// ⛔ …but never through silence: a chord stops where the music does.
    #[test]
    fn a_chord_is_not_held_through_silence() {
        let mut buffer = triad(50, false, 1.0);
        buffer.extend(vec![0.0_f32; RATE as usize / 2]);
        buffer.extend(triad(50, false, 1.0));
        assert_eq!(progression(&buffer, RATE).len(), 2);
    }

    /// ⛔ …and a different chord takes over only once it is held itself: a
    /// passing chord a quarter of a second long is not a change.
    #[test]
    fn a_passing_chord_is_not_a_change() {
        let mut buffer = triad(50, false, 1.0);
        buffer.extend(triad(53, true, 0.25));
        buffer.extend(triad(50, false, 1.0));
        let found = progression(&buffer, RATE);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].root, 2);
    }

    /// A cadence in a key: tonic, subdominant, dominant, tonic — the tonic held
    /// longest, as a loop in that key sounds.
    fn cadence(tonic: u8, minor: bool) -> Vec<f32> {
        let mut out = triad(tonic, !minor, 2.0);
        out.extend(triad(tonic + 5, !minor, 1.0));
        out.extend(triad(tonic + 7, true, 1.0));
        out.extend(triad(tonic, !minor, 2.0));
        out
    }

    #[test]
    fn a_cadence_names_its_key() {
        let read = key(&cadence(48, false), RATE).expect("C major is clear");
        assert_eq!((read.root, read.minor), (0, false), "{read:?}");
        let read = key(&cadence(45, true), RATE).expect("A minor is clear");
        assert_eq!((read.root, read.minor), (9, true), "{read:?}");
        let read = key(&cadence(54, true), RATE).expect("F# minor is clear");
        assert_eq!((read.root, read.minor), (6, true), "{read:?}");
    }

    /// ⛔ Never a guessed key: noise, silence and a lone note name none.
    #[test]
    fn noise_and_a_lone_note_name_no_key() {
        let mut state = 0x5EED_u32;
        let noise: Vec<f32> = (0..RATE * 4)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 9) as f32 / f32::from(u16::MAX) / 128.0 - 0.5
            })
            .collect();
        assert_eq!(key(&noise, RATE), None, "noise");
        assert_eq!(key(&vec![0.0; RATE as usize * 2], RATE), None, "silence");
        let lone: Vec<f32> = (0..RATE * 4)
            .map(|i| 0.4 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / RATE as f32).sin())
            .collect();
        assert_eq!(key(&lone, RATE), None, "one note is not a key");
    }

    /// ⛔ The chords [`progression`] reads off the shared walk are the ones
    /// played: C major, then F major, in that order.
    #[test]
    fn the_shared_walk_reads_the_chords_played() {
        let mut buffer = triad(48, true, 1.5);
        buffer.extend(triad(53, true, 1.5));
        let chords: Vec<(u8, bool)> = progression(&buffer, RATE)
            .iter()
            .map(|chord| (chord.root, chord.major))
            .collect();
        assert_eq!(chords, vec![(0, true), (5, true)]);
    }

    #[test]
    fn the_clip_spells_the_chord_rather_than_voicing_it() {
        // ⛔ The module's own promise: a root, a third and a fifth in one octave,
        // and no claim that this is what the pianist played.
        let grid = Grid::at(120.0, 2, 4, 4);
        let track = part(&triad(48, true, 2.0), RATE, &grid).expect("a chord");
        assert_eq!(track.lane, Lane::Chords);
        assert_eq!(track.notes.len(), 3);
        let pitches: Vec<u8> = track.notes.iter().map(|note| note.pitch).collect();
        assert_eq!(pitches, vec![48, 52, 55]);
    }
}
