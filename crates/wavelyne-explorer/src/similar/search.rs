//! ⛔⛔ **THE SEARCH** — a reference against the index, tier by tier, cheapest first (FR-024).
//!
//! 1. **Tier 1** — the reference's hashes looked up: *byte-identical* or *the same audio*.
//! 2. **Candidates, four lists, never one** — the landmarks' votes (at four sub-hop offsets, so
//!    a trim that cut between two hops still lines up) and the ratio hashes' votes, from the
//!    inverted lists; every sound whose envelope, lined up at its onset, is the reference's in dB
//!    (a trimmed kick has no landmarks to say where it starts); and every sound of a length a
//!    pitched or stretched copy could have whose profile, slid within ±4 semitones, is the
//!    reference's.
//! 3. **The checks**, on the candidates only and on the stored prints: the two **shapes**
//!    compared cell by cell in dB — unmoved, at the lag the shapes themselves choose; under an
//!    equaliser (each band's gain, smoothed into a curve, taken out first); and moved, from a
//!    coarse scan of pitches and stretches refined on the shapes. What the shapes call the same
//!    sound unmoved or equalised is confirmed by the **waveform check** — the two signals
//!    correlated sample by sample at 44.1 kHz, which says *polarity inverted* and gives the gain
//!    to a tenth of a dB.
//!
//! ⛔ **Every threshold below is calibrated on the corpus** (`tests/find_similar_finds_its_
//! variants.rs` prints each check's distribution for the true variants and for the unrelated
//! when `FIND_SIMILAR_CALIBRATE` is set), never guessed; a change to one is a change that test
//! must still pass at Doppel's own targets.

use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use super::audio::{
    self, AudioPrint, Landmark, ENVELOPE_STEP_DB, GATE_DB, HOP, LEVEL_STEP_DB, LONGEST_SECONDS,
    RATE, SHAPE_BANDS, SHAPE_HOP,
};
use super::midi::{self, MidiPrint};
use super::store::{Index, Postings};
use super::{Print, Unprintable};

/// ⛔ **The lowest score a sound is shown at** — the pitched-or-stretched band's floor.
pub const AUDIO_THRESHOLD: u8 = 65;

/// ⛔ **The lowest score a loop is shown at** — calibrated on the corpus's 2,000 unrelated.
pub const MIDI_THRESHOLD: u8 = 80;

/// The most rows one search answers.
pub const MAX_RESULTS: usize = 200;

/// ⛔ **The waveform check's rate**: the files' own, so a trim by an odd number of samples is a
/// whole-sample lag (at [`RATE`] it is half a sample, 40° at 5 kHz).
pub const WAVE_RATE: u32 = 44_100;

// ── The calibrated constants (see the module note) ─────────────────────────

/// Landmarks that must agree at one offset before a file is a candidate.
const MIN_LANDMARKS: u32 = 5;
/// Ratio hashes that must agree at one pitch before a file is a candidate.
const MIN_TRIPLETS: u32 = 4;
/// The share of landmarks that makes a candidate.
const CANDIDATE_LANDMARKS: f32 = 0.30;
/// The share of ratio hashes that makes a candidate.
const CANDIDATE_TRIPLETS: f32 = 0.10;
/// The most candidates each list gives the checks.
const MAX_CANDIDATES: usize = 400;
/// ⚠ A hash in more files than this tells nothing (a sine's bin, a click): skipped.
const POPULAR_FLOOR: usize = 64;
/// ⛔ Envelopes lined up at their onsets this close in dB make a candidate. ⚠ A distance, not a
/// correlation: any two exponential decays are straight lines in dB and correlate perfectly, and
/// a held note's flat envelope correlates with nothing — the distance sees both.
const ENVELOPE_DB: f32 = 1.5;
/// ⛔ Profiles this close in dB at their best shift make a pitched or stretched candidate.
const PROFILE_DB: f32 = 3.0;
/// ⚠ The lengths a pitched or stretched copy can have (pitch alone: 1; ±12 % stretched;
/// varispeed ±2 semitones: 0.89–1.12), with room.
const MOVED_LENGTHS: std::ops::RangeInclusive<f32> = 0.75..=1.33;
/// ⛔ **How far a pitch is searched**: ±4 semitones (8 quarter-tones) — NFR-005 promises ±3.
const PITCH_RANGE: i32 = 8;
/// ⛔ **How far a stretch is searched**: 0.86× to 1.16× — NFR-005 promises ±12 %.
const STRETCH_LOW: f32 = 0.86;
const STRETCH_HIGH: f32 = 1.16;

/// ⛔ **The same sound, unmoved**: shapes this close in dB …
const NEAR_SHAPE_DB: f32 = 0.5;
/// … over at least this share of the reference's loud cells …
const NEAR_COVERAGE: f32 = 0.3;
/// … and the waveforms correlating this well at their lag …
const WAVEFORM_NEAR: f32 = 0.97;
/// … or, where the waveform cannot be lined up to the sample, shapes and envelopes this close.
const SURE_SHAPE_DB: f32 = 0.3;
const SURE_ENVELOPE_DB: f32 = 1.0;
/// ⛔ … or, where a trim took most of a short sound's attack (and the shapes' 186 ms frames with
/// it), most of the landmarks agreeing, the waveforms at [`WAVEFORM_NEAR`] and the shapes this
/// close. ▶ The fourth measurement: no unrelated file had all three — its wood blocks trimmed,
/// 1–3.8 dB apart in their shapes, had every landmark and a waveform of 1.000.
const TRIMMED_LANDMARKS: f32 = 0.5;
const TRIMMED_SHAPE_DB: f32 = 4.0;
/// ⛔ … or the very same waveform — the null test: what is left of one once the other is taken
/// away 30 dB down — and the shapes this close. ▶ The fourth measurement: a trimmed kick has no
/// landmarks, and fits at 1.000; the closest unrelated kick at 0.994.
const IDENTICAL_WAVEFORM: f32 = 0.999;
const IDENTICAL_SHAPE_DB: f32 = 1.0;
/// ⛔ **A similar sound**: this share of the landmarks agreeing, the shapes this close.
const SIMILAR_LANDMARKS: f32 = 0.40;
const SIMILAR_SHAPE_DB: f32 = 1.0;
/// ⛔ **A pitched or stretched copy is looked for** only where the profiles, at their best shift,
/// are this close in dB (the true copies' 95th percentile: 2.7).
const MOVED_PROFILE_DB: f32 = 3.0;
/// ⛔ **The same sound, pitched or stretched**: its weighed distance ([`moved_distance`]) this
/// small …
const MOVED_DISTANCE: f32 = 0.62;
/// … over at least this share of the reference's loud cells.
const MOVED_COVERAGE: f32 = 0.5;
/// ⛔ **The same sound, equalised**: shapes within this many dB unmoved are weighed under an
/// equaliser at all …
const EQ_EXAMINE_DB: f32 = 1.75;
/// ⛔ The most candidates one search weighs under an equaliser, the most promising first (a
/// clap's search had 439 within [`EQ_EXAMINE_DB`]; see [`examine_candidates`]).
const MOST_EQUALISED: usize = 48;
/// … are the same sound EQ'd when that leaves them this close …
const EQ_SHAPE_DB: f32 = 0.35;
/// … the waveforms correlating this well (an EQ turns a waveform less than it turns a shape) …
const EQ_WAVEFORM: f32 = 0.9;
/// … and the curve straying no further than an EQ's ±6 dB, with room, in dB.
const EQ_CURVE_DB: f32 = 9.0;
/// ⛔ The most candidates one search looks for moved (see [`examine_candidates`]).
const MOST_MOVED: usize = 48;
/// ⛔ The most waveform checks one search makes (each decodes a file).
const MOST_WAVEFORMS: usize = 48;
/// ⛔ The widest pitch a copy is claimed at, in semitones: NFR-005 promises ±3.
const MOST_PITCH: f32 = 3.75;
/// The smallest pitch and stretch said (anything less is the same sound unmoved).
const LEAST_PITCH: f32 = 0.25;
const LEAST_STRETCH: f32 = 0.02;
/// ⛔ A copy the shapes fit this much better moved than unmoved is said moved, even where it
/// also passes as the same sound — a 7 % stretch is not "the same sound, trimmed" (FR-031).
const BETTER_MOVED_DB: f32 = 0.1;

/// ⛔ **Which tier answered.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum SimilarTier {
    /// Tier 1: the same bytes or the same decoded audio.
    Exact,
    /// The same sound, changed (gain, trim, padding, polarity, format, rate, channels).
    NearExact,
    /// A similar sound: most of its landmarks agree.
    Similar,
    /// The same sound pitched or stretched.
    Pitched,
    /// A MIDI loop: identical notes, or the same rhythm.
    Rhythm,
}

/// ⛔⛔ **A PLAIN REASON**, measured from the two files — never guessed (FR-031). ⚠ Words are
/// the page's (`similar.reason.*` in every locale); this carries what was measured.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SimilarReason {
    /// The same bytes.
    ByteIdentical,
    /// The same decoded audio in another file (re-saved, re-tagged, another bit depth).
    SameAudio,
    /// The same sound with nothing measured changed.
    SameSound,
    /// Louder or quieter, in dB.
    Gain {
        /// The candidate's level against the reference's.
        db: f32,
    },
    /// Its polarity inverted.
    Polarity,
    /// It starts earlier or later, in milliseconds (positive: later).
    Offset {
        /// The candidate's start against the reference's.
        ms: f32,
    },
    /// Shorter than the reference — this share of it is kept.
    Trimmed {
        /// 0…1.
        kept: f32,
    },
    /// Another channel count.
    Channels {
        /// The candidate's.
        count: u16,
    },
    /// Another sample rate.
    Rate {
        /// The candidate's, in Hz.
        hz: u32,
    },
    /// Another bit depth.
    Bits {
        /// The candidate's.
        bits: u16,
        /// Float samples.
        float: bool,
    },
    /// Pitched, in semitones (positive: up).
    Pitched {
        /// Semitones.
        semitones: f32,
    },
    /// Stretched, in percent of the reference's length (positive: longer).
    Stretched {
        /// Percent.
        percent: f32,
    },
    /// ⛔ Its tone changed — an equaliser — by up to this much in a band, in dB.
    Equalised {
        /// dB.
        db: f32,
    },
    /// A similar sound: this share of its landmarks agree.
    Landmarks {
        /// Percent.
        percent: f32,
    },
    /// Identical notes.
    IdenticalNotes,
    /// At another tempo.
    Tempo {
        /// The candidate's, in BPM.
        bpm: f32,
    },
    /// The same rhythm: so many of the reference's onsets agree.
    SameRhythm {
        /// Onsets that agree.
        matched: u16,
        /// The reference's onsets.
        onsets: u16,
    },
    /// Turned round the loop by so many sixteenths.
    Rotated {
        /// Sixteenths.
        steps: u16,
    },
    /// The groove at double time.
    DoubleTime,
    /// The groove at half time.
    HalfTime,
    /// Every note moved by one interval.
    Transposed {
        /// Semitones.
        semitones: i8,
    },
    /// The same rhythm on other notes.
    OtherNotes,
}

/// ⛔ **One look-alike** — an index entry, its score and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// Its place in the index.
    pub entry: usize,
    /// 0…100.
    pub score: u8,
    /// Which tier answered.
    pub tier: SimilarTier,
    /// Why, measured.
    pub reasons: Vec<SimilarReason>,
    /// ⚠ The candidate's offset against the reference in milliseconds (the A+B audition lines
    /// the two up by it).
    pub lag_ms: f32,
}

impl Found {
    /// A tier-1 find — the same bytes, audio or notes: 100, at no lag.
    fn exact(entry: usize, reasons: Vec<SimilarReason>) -> Self {
        Self {
            entry,
            score: 100,
            tier: SimilarTier::Exact,
            reasons,
            lag_ms: 0.0,
        }
    }
}

/// ⛔⛔ **A REFERENCE, READY TO SEARCH WITH** — its print, and for a sound its signal at
/// [`WAVE_RATE`] (the waveform check's) and its landmarks at four sub-hop offsets.
#[derive(Clone, Debug)]
pub struct Reference {
    /// Where it is (`None` for a reference made in memory).
    pub path: Option<PathBuf>,
    /// Its print.
    pub print: Print,
    wave: Vec<f32>,
    landmarks: Vec<Landmark>,
}

impl Reference {
    /// ⛔ **A reference from a file**: printed now, whatever the index holds.
    ///
    /// # Errors
    /// Why the file has no print.
    pub fn of(path: &Path) -> Result<Self, Unprintable> {
        // ⚠ The signal at [`RATE`] is the one the print was analysed from, kept rather than
        // decoded a second time.
        let (print, signal) = super::print_keeping_signal(path);
        let wave = match &print {
            Print::Unprinted(why) => return Err(*why),
            Print::Audio(_) => audio::decode_mono(path, WAVE_RATE, LONGEST_SECONDS)
                .map_err(|_| Unprintable::Unreadable)?,
            Print::Midi(_) => Vec::new(),
        };
        Ok(Self::from_parts(
            Some(path.to_path_buf()),
            print,
            &signal,
            wave,
        ))
    }

    /// Its own path as the index keys it — what a search never answers with.
    fn own(&self) -> Option<String> {
        self.path.as_ref().map(|p| p.to_string_lossy().into_owned())
    }

    /// A reference from a print and, for a sound, its signal at [`RATE`] (what its landmarks are
    /// taken from) and at [`WAVE_RATE`] (what the waveform check reads).
    #[must_use]
    pub fn from_parts(path: Option<PathBuf>, print: Print, signal: &[f32], wave: Vec<f32>) -> Self {
        let mut landmarks = Vec::new();
        if matches!(print, Print::Audio(_)) {
            for shift in [0, HOP / 4, HOP / 2, 3 * HOP / 4] {
                if shift < signal.len() {
                    landmarks.extend(audio::landmarks_of(&signal[shift..]));
                }
            }
            landmarks.sort_unstable();
            landmarks.dedup();
        }
        Self {
            path,
            print,
            wave,
            landmarks,
        }
    }
}

/// ⛔⛔ **SEARCH THE INDEX FOR LOOK-ALIKES OF `reference`**, best first.
///
/// ⚠ The index's inverted lists are read if built ([`Index::prepare`]) and built here for
/// this search if not.
#[must_use]
pub fn search(index: &Index, reference: &Reference) -> Vec<Found> {
    let own = reference.own();
    let mut found = with_postings(index, |postings| match &reference.print {
        Print::Audio(print) => search_audio(index, postings, reference, print, own.as_deref()),
        Print::Midi(print) => search_midi(index, postings, print, own.as_deref()),
        Print::Unprinted(_) => Vec::new(),
    });
    found.sort_by(|a, b| {
        b.score.cmp(&a.score).then(a.tier.cmp(&b.tier)).then(
            index.entries()[a.entry]
                .key
                .path
                .cmp(&index.entries()[b.entry].key.path),
        )
    });
    found.truncate(MAX_RESULTS);
    found
}

/// ⚠ **The index's inverted lists**, as [`Index::prepare`] built them — or built here, for
/// this one call, on an index that was not prepared.
fn with_postings<R>(index: &Index, read: impl FnOnce(&Postings) -> R) -> R {
    match index.built() {
        Some(built) => read(built),
        None => read(&index.build_postings()),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Sounds
// ─────────────────────────────────────────────────────────────────────────────

/// What the inverted lists said about one candidate.
#[derive(Clone, Copy, Debug, Default)]
struct Votes {
    landmarks: u32,
    lag: i32,
    triplets: u32,
}

fn search_audio(
    index: &Index,
    postings: &Postings,
    reference: &Reference,
    print: &AudioPrint,
    own: Option<&str>,
) -> Vec<Found> {
    let entries = index.entries();
    let (mut found, mut examined) = examine_candidates(index, postings, reference, print, own);
    // ⚠ The closest shapes first, so the waveform checks' budget goes where it decides most.
    examined.sort_by(|x, y| x.1.near_db.total_cmp(&y.1.near_db).then(x.0.cmp(&y.0)));
    let mut budget = MOST_WAVEFORMS;
    for (at, evidence) in examined {
        let Print::Audio(candidate) = &entries[at].print else {
            continue;
        };
        let path = Path::new(&entries[at].key.path);
        if let Some(verdict) = decide(reference, print, candidate, path, &evidence, &mut budget) {
            found.push(Found {
                entry: at,
                ..verdict
            });
        }
    }
    found.retain(|f| f.score >= AUDIO_THRESHOLD);
    found
}

/// ⛔ **Tier 1's finds, and every other candidate examined** — what [`search_audio`] decides on.
fn examine_candidates(
    index: &Index,
    postings: &Postings,
    reference: &Reference,
    print: &AudioPrint,
    own: Option<&str>,
) -> (Vec<Found>, Vec<(usize, Evidence)>) {
    let entries = index.entries();
    let is_own = |at: usize| own.is_some_and(|path| entries[at].key.path == path);
    let mut found = Vec::new();
    let mut exact = vec![false; entries.len()];

    // ── Tier 1 ──
    for (hash, reason) in [
        (&print.file_hash, SimilarReason::ByteIdentical),
        (&print.audio_hash, SimilarReason::SameAudio),
    ] {
        let lists = if matches!(reason, SimilarReason::ByteIdentical) {
            &postings.file_hash
        } else {
            &postings.audio_hash
        };
        for &at in lists.get(hash).map_or(&[][..], Vec::as_slice) {
            let at = at as usize;
            if exact[at] || is_own(at) {
                continue;
            }
            exact[at] = true;
            let Print::Audio(candidate) = &entries[at].print else {
                continue;
            };
            let mut reasons = vec![reason.clone()];
            if matches!(reason, SimilarReason::SameAudio) {
                reasons.extend(format_reasons(print, candidate));
            }
            found.push(Found::exact(at, reasons));
        }
    }

    // ── The candidates ──
    let votes = gather(postings, reference, print, entries.len());
    let a = &print.analysis;
    let allowed = |at: usize| !exact[at] && !is_own(at);
    let lengths_fit = |at: usize| match &entries[at].print {
        Print::Audio(c) => {
            let ratio = c.seconds.max(1e-3) / print.seconds.max(1e-3);
            (0.02..=50.0).contains(&ratio)
        }
        _ => false,
    };
    // ⛔ **Four lists, never one.** The ratio hashes' votes are generic — every harmonic sound
    // shares its intervals — and sorted together with the landmarks' they pushed true copies off
    // the end of one list (the first measurement: 0.41 recall on copies).
    let mut by_landmarks: Vec<(usize, f32)> = Vec::new();
    let mut by_triplets: Vec<(usize, f32)> = Vec::new();
    for (at, vote) in votes.iter().enumerate() {
        if !allowed(at) || !lengths_fit(at) {
            continue;
        }
        let Print::Audio(candidate) = &entries[at].print else {
            continue;
        };
        let (landmarks, triplets) = shares(a, &candidate.analysis, vote);
        if vote.landmarks >= MIN_LANDMARKS && landmarks >= CANDIDATE_LANDMARKS {
            by_landmarks.push((at, -landmarks));
        }
        if vote.triplets >= MIN_TRIPLETS && triplets >= CANDIDATE_TRIPLETS {
            by_triplets.push((at, -triplets));
        }
    }
    let prepared = Prepared::of(print);
    let mut by_profile = profile_scan(&prepared, print, entries, allowed);
    let mut by_envelope = envelope_scan(print, entries, allowed);
    let mut candidates: Vec<usize> = Vec::new();
    for list in [
        &mut by_landmarks,
        &mut by_triplets,
        &mut by_profile,
        &mut by_envelope,
    ] {
        // ⚠ Best first (the smallest key), then cut to the most the checks read.
        list.sort_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0)));
        list.truncate(MAX_CANDIDATES);
        candidates.extend(list.iter().map(|(at, _)| *at));
    }
    candidates.sort_unstable();
    candidates.dedup();

    // ── Each examined, unmoved ──
    let mut examined: Vec<Examined> = candidates
        .into_iter()
        .filter_map(|at| match &entries[at].print {
            Print::Audio(candidate) => {
                let (evidence, hints) = examine(&prepared, print, candidate, &votes[at]);
                Some((at, evidence, hints))
            }
            _ => None,
        })
        .collect();
    // ── And moved, the most promising [`MOST_MOVED`] ──
    // ⛔ The moved search is the costly one, and a noise burst's flat profile lets hundreds of
    // candidates through to it (the second bench: one clap, 2.6 s). ▶ Ranked by the profiles' and
    // the envelopes' distances, every true pitched and varispeed copy of the corpus sat within
    // the first 26 of its search's pool, and all but two stretched ones (found unmoved) within 48.
    let moved = most_promising(
        &examined,
        |(_, _, hints)| hints.is_some(),
        |e| e.profile_db + e.stretch_envelope_db.min(5.0),
        MOST_MOVED,
    );
    for i in moved {
        let (at, evidence, hints) = &mut examined[i];
        if let (Print::Audio(candidate), Some(hints)) = (&entries[*at].print, hints.as_ref()) {
            examine_moved(&prepared, candidate, hints, evidence);
        }
    }
    // ── And under an equaliser, the [`MOST_EQUALISED`] most promising ──
    // ▶ Ranked by the shapes' and the envelopes' distances less the landmarks' share, every EQ'd
    // copy of the corpus sat within the first four of its search (by the shapes' alone, the
    // 160th of a clap's).
    let equalised = most_promising(
        &examined,
        |(_, evidence, _)| equalisable(evidence),
        |e| e.near_db + e.envelope_db.min(5.0) - e.landmark_share.min(1.0),
        MOST_EQUALISED,
    );
    for i in equalised {
        let (at, evidence, _) = &mut examined[i];
        if let Print::Audio(candidate) = &entries[*at].print {
            examine_equalised(&prepared, candidate, evidence);
        }
    }
    (
        found,
        examined
            .into_iter()
            .map(|(at, evidence, _)| (at, evidence))
            .collect(),
    )
}

/// One examined candidate: its place in the index, what was measured, and where a moved copy
/// of it would be looked for.
type Examined = (usize, Evidence, Option<Hints>);

/// ⚠ **The `most` most promising of `examined`** that `worth` lets through, as places in it:
/// the smallest `promise` first, the index's order on a tie.
fn most_promising(
    examined: &[Examined],
    worth: impl Fn(&Examined) -> bool,
    promise: impl Fn(&Evidence) -> f32,
    most: usize,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..examined.len())
        .filter(|&i| worth(&examined[i]))
        .collect();
    order.sort_by(|&x, &y| {
        promise(&examined[x].1)
            .total_cmp(&promise(&examined[y].1))
            .then(examined[x].0.cmp(&examined[y].0))
    });
    order.truncate(most);
    order
}

/// ⛔ **A moved copy's weighed distance**, in dB: its shapes' distance, a twentieth of its
/// profiles', and a dB for every share of the reference's loud cells the placement did not see —
/// less twice what the ratio hashes corroborate (their share, counted to 0.3). ▶ Calibrated
/// on the corpus: a noise burst (a clap, a snare, a sweep) slid and stretched fits another's
/// shape almost as well as its own copy does — 23 ms frames do not resolve a clap's bursts — but
/// only by sliding part of itself off the other, and never with the other's ratio hashes.
fn moved_distance(e: &Evidence) -> f32 {
    e.moved_db + 0.05 * e.profile_db + (1.0 - e.moved_coverage) - 2.0 * e.triplet_share.min(0.3)
}

/// ⛔⛔ **THE TIERS' VERDICT** on one examined candidate: the tier, the score and the reasons,
/// or nothing. ⚠ The entry is the caller's to fill in.
fn decide(
    reference: &Reference,
    print: &AudioPrint,
    candidate: &AudioPrint,
    path: &Path,
    e: &Evidence,
    budget: &mut usize,
) -> Option<Found> {
    let found = |score, tier, reasons, lag_ms| Found {
        entry: 0,
        score,
        tier,
        reasons,
        lag_ms,
    };
    // ⚠ Each check decodes the file: a search makes at most [`MOST_WAVEFORMS`] of them.
    let mut checked = || {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        waveform_check(&reference.wave, path, e.lag)
    };
    let moved = e.pitch.abs() >= LEAST_PITCH || (e.stretch - 1.0).abs() >= LEAST_STRETCH;
    let distance = moved_distance(e);
    let moved_fits = moved
        && e.pitch.abs() <= MOST_PITCH
        && distance <= MOVED_DISTANCE
        && e.moved_coverage >= MOVED_COVERAGE;
    // ── The same sound, unmoved: its shape, confirmed on its waveform ──
    let plain = e.near_db <= NEAR_SHAPE_DB;
    let trimmed = e.landmarks >= MIN_LANDMARKS
        && e.landmark_share >= TRIMMED_LANDMARKS
        && e.near_db <= TRIMMED_SHAPE_DB;
    let better_moved = moved_fits && e.moved_db + BETTER_MOVED_DB < e.near_db;
    if (plain || trimmed || e.near_db <= IDENTICAL_SHAPE_DB)
        && e.near_coverage >= NEAR_COVERAGE
        && !better_moved
    {
        let check = checked();
        let fit = check.map_or(0.0, |c| c.fit);
        let confirmed = check.filter(|c| {
            ((plain || trimmed) && c.fit >= WAVEFORM_NEAR)
                || (e.near_db <= IDENTICAL_SHAPE_DB && fit >= IDENTICAL_WAVEFORM)
        });
        // ⚠ A copy whose waveform cannot be lined up to the sample — a noise sound's, whose
        // phases a trim scrambles — is the same sound when its shape and envelope agree closely.
        let sure = e.near_db <= SURE_SHAPE_DB && e.envelope_db <= SURE_ENVELOPE_DB;
        if confirmed.is_some() || sure {
            let lag = confirmed.map_or(e.lag, Waveform::hops);
            let mut reasons = near_reasons(print, candidate, confirmed, lag);
            if reasons.is_empty() {
                reasons.push(SimilarReason::SameSound);
            }
            let score = band(90, 99, 1.0 - e.near_db / TRIMMED_SHAPE_DB, 0.0);
            let score = if fit >= IDENTICAL_WAVEFORM {
                score.max(97)
            } else {
                score
            };
            let ms = confirmed.map_or_else(|| lag_ms(e.lag), Waveform::ms);
            return Some(found(score, SimilarTier::NearExact, reasons, ms));
        }
    }
    // ── The same sound, equalised ──
    if e.equalised_db <= EQ_SHAPE_DB
        && e.equalised_curve_db <= EQ_CURVE_DB
        && e.near_coverage >= MOVED_COVERAGE
        && !better_moved
    {
        if let Some(check) = checked().filter(|c| c.fit >= EQ_WAVEFORM) {
            let mut reasons = vec![SimilarReason::Equalised {
                db: (e.equalised_curve_db * 10.0).round() / 10.0,
            }];
            reasons.extend(near_reasons(print, candidate, Some(check), check.hops()));
            let score = band(80, 92, 1.0 - e.equalised_db / EQ_SHAPE_DB, 0.0);
            return Some(found(score, SimilarTier::NearExact, reasons, check.ms()));
        }
    }
    // ── A similar sound: most of its landmarks, and its shape ──
    if e.landmarks >= MIN_LANDMARKS
        && e.landmark_share >= SIMILAR_LANDMARKS
        && e.near_db <= SIMILAR_SHAPE_DB
        && e.near_coverage >= NEAR_COVERAGE
        && !better_moved
    {
        let reasons = vec![SimilarReason::Landmarks {
            percent: (100.0 * e.landmark_share.min(1.0)).round(),
        }];
        let score = band(70, 89, 1.0 - e.near_db / SIMILAR_SHAPE_DB, 0.0);
        return Some(found(score, SimilarTier::Similar, reasons, lag_ms(e.lag)));
    }
    // ── The same sound, pitched or stretched: its shape, moved ──
    if moved_fits {
        let mut reasons = Vec::new();
        if e.pitch.abs() >= LEAST_PITCH {
            reasons.push(SimilarReason::Pitched {
                semitones: (e.pitch * 10.0).round() / 10.0,
            });
        }
        if (e.stretch - 1.0).abs() >= LEAST_STRETCH {
            reasons.push(SimilarReason::Stretched {
                percent: (100.0 * (e.stretch - 1.0)).round(),
            });
        }
        let score = band(65, 85, 1.0 - distance / MOVED_DISTANCE, 0.0);
        #[allow(clippy::cast_precision_loss)]
        let ms = e.moved_lag * SHAPE_HOP as f32 * 1_000.0 / RATE as f32;
        return Some(found(score, SimilarTier::Pitched, reasons, ms));
    }
    None
}

/// ⛔ **The envelope scan** — every sound of a length a trimmed or padded copy could have, its
/// envelope lined up with the reference's at their onsets (± a few hops), kept when the two are
/// within [`ENVELOPE_DB`]: `(entry, distance)`.
fn envelope_scan(
    print: &AudioPrint,
    entries: &[super::store::Entry],
    allowed: impl Fn(usize) -> bool,
) -> Vec<(usize, f32)> {
    let a = &print.analysis.envelope;
    let mut out = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let Print::Audio(candidate) = &entry.print else {
            continue;
        };
        let ratio = candidate.seconds.max(1e-3) / print.seconds.max(1e-3);
        if !(0.2..=6.0).contains(&ratio) || !allowed(at) {
            continue;
        }
        if let Some((distance, _)) = onset_aligned(a, &candidate.analysis.envelope) {
            if distance <= ENVELOPE_DB {
                out.push((at, distance));
            }
        }
    }
    out
}

/// ⛔ **Two envelopes lined up at their onsets** (± six hops): `(distance, lag)` at the best.
fn onset_aligned(a: &[u8], b: &[u8]) -> Option<(f32, i32)> {
    let start_a = i32::try_from(onset(a)?).ok()?;
    let start_b = i32::try_from(onset(b)?).ok()?;
    let centre = start_b - start_a;
    (centre - 6..=centre + 6)
        .map(|lag| (envelope_distance(a, b, lag), lag))
        .min_by(|x, y| x.0.total_cmp(&y.0))
}

/// ⛔ **How far apart two envelopes are**, in dB: the mean of how far their difference strays
/// from its own mean (the gain), over the reference's loud frames (within 40 dB of its loudest)
/// that the candidate has at `lag`.
///
/// ⚠ **Infinite unless the candidate has half of those frames or more** (and four at least).
/// ▶ Chosen by the smallest distance, a lag that left a short sound four frames to compare won
/// by chance: the first measurement of the shapes put a hi-hat's gain copy 8 hops off, where its
/// shape had nothing to read, and missed it — and 72 trims, 21 padded and 70 noisy copies with it.
fn envelope_distance(a: &[u8], b: &[u8], lag: i32) -> f32 {
    let gate = below_loudest(a, 40.0);
    let pairs = || {
        a.iter()
            .enumerate()
            .filter(move |(_, x)| **x >= gate)
            .filter_map(move |(i, x)| {
                let j = i64::try_from(i).ok()? + i64::from(lag);
                let y = *b.get(usize::try_from(j).ok()?)?;
                Some(f32::from(y) - f32::from(*x))
            })
    };
    let loud = a.iter().filter(|x| **x >= gate).count();
    if pairs().count() * 2 < loud {
        return f32::INFINITY;
    }
    spread(pairs) * ENVELOPE_STEP_DB
}

/// The envelope step `db` below an envelope's loudest (0 for an empty one): the gate the
/// distances (40 dB), the onset and the gain (20 dB) read the envelope above.
fn below_loudest(envelope: &[u8], db: f32) -> u8 {
    let top = envelope.iter().copied().max().unwrap_or(0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let below = (db / ENVELOPE_STEP_DB) as u8;
    top.saturating_sub(below)
}

/// ⛔ **The mean absolute deviation** of a set of differences from their own mean — what is
/// left of two curves once a constant (a gain) is taken out. ∞ with fewer than four.
fn spread<I: Iterator<Item = f32>>(differences: impl Fn() -> I) -> f32 {
    let (mut sum, mut count) = (0.0_f32, 0.0_f32);
    for d in differences() {
        sum += d;
        count += 1.0;
    }
    if count < 4.0 {
        return f32::INFINITY;
    }
    let mean = sum / count;
    differences().map(|d| (d - mean).abs()).sum::<f32>() / count
}

/// The first hop within 20 dB of an envelope's loudest — where its sound starts.
fn onset(envelope: &[u8]) -> Option<usize> {
    let gate = below_loudest(envelope, 20.0);
    envelope.iter().position(|v| *v >= gate)
}

// ── The profile ────────────────────────────────────────────────────────────

/// ⛔ **The profile scan** — every sound whose length a pitched or stretched copy could have,
/// with its profile's best distance from the reference's over every shift within
/// [`PITCH_RANGE`], kept when it is within [`PROFILE_DB`]: `(entry, distance)`.
fn profile_scan(
    prepared: &Prepared,
    print: &AudioPrint,
    entries: &[super::store::Entry],
    allowed: impl Fn(usize) -> bool,
) -> Vec<(usize, f32)> {
    if prepared.loud_steps.len() < 4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let Print::Audio(candidate) = &entry.print else {
            continue;
        };
        let ratio = candidate.seconds.max(1e-3) / print.seconds.max(1e-3);
        if !MOVED_LENGTHS.contains(&ratio) || !allowed(at) {
            continue;
        }
        let (_, distance) = best_shift(&prepared.loud_steps, &candidate.analysis.profile);
        if distance <= PROFILE_DB {
            out.push((at, distance));
        }
    }
    out
}

/// The reference profile's loud steps (within 40 dB of its loudest), as `(step, level)`.
fn loud_steps(profile: &[u8]) -> Vec<(usize, u8)> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let gate = 255 - (40.0 / LEVEL_STEP_DB) as u8;
    profile
        .iter()
        .enumerate()
        .filter(|(_, v)| **v >= gate)
        .map(|(i, v)| (i, *v))
        .collect()
}

/// ⛔ **Two profiles' distance in dB**, the candidate's slid `shift` quarter-tones — what is
/// left once their gain is taken out ([`spread`]), over the reference's loud steps. ⚠ Infinite
/// when under four fifths of them land on the candidate's axis.
fn profile_distance(loud: &[(usize, u8)], b: &[u8], shift: i32) -> f32 {
    let pairs = || {
        loud.iter().filter_map(move |&(i, x)| {
            let j = i64::try_from(i).ok()? + i64::from(shift);
            let y = *b.get(usize::try_from(j).ok()?)?;
            Some(f32::from(y) - f32::from(x))
        })
    };
    if pairs().count() * 5 < loud.len() * 4 {
        return f32::INFINITY;
    }
    spread(pairs) * LEVEL_STEP_DB
}

/// ⛔ **The shift two profiles agree at**, in quarter-tones within [`PITCH_RANGE`], and their
/// distance there — the nearer shift on a tie.
fn best_shift(loud: &[(usize, u8)], b: &[u8]) -> (i32, f32) {
    let mut best = (0, f32::INFINITY);
    for shift in std::iter::once(0).chain((1..=PITCH_RANGE).flat_map(|s| [s, -s])) {
        let distance = profile_distance(loud, b, shift);
        if distance + 1e-4 < best.1 {
            best = (shift, distance);
        }
    }
    best
}

/// The shares of the reference's landmarks and ratio hashes a candidate's votes are.
fn shares(a: &audio::Analysis, b: &audio::Analysis, vote: &Votes) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let landmarks = vote.landmarks as f32 / a.landmarks.len().min(b.landmarks.len()).max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    let triplets = vote.triplets as f32 / a.triplets.len().min(b.triplets.len()).max(1) as f32;
    (landmarks, triplets)
}

// ── The shapes ─────────────────────────────────────────────────────────────

/// Envelope hops to a shape frame.
#[allow(clippy::cast_precision_loss)]
const HOPS_PER_FRAME: f32 = (SHAPE_HOP / HOP) as f32;

/// ⛔ **How one shape is laid on another**: the candidate's band `k + shift` (semitones) and
/// frame `scale × t + lag` against the reference's `(t, k)`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    shift: f32,
    scale: f32,
    lag: f32,
}

impl Placement {
    /// Unmoved.
    const STILL: Self = Self {
        shift: 0.0,
        scale: 1.0,
        lag: 0.0,
    };

    /// Unmoved, `lag` envelope hops later.
    fn at_lag(lag: i32) -> Self {
        #[allow(clippy::cast_precision_loss)]
        let lag = lag as f32 / HOPS_PER_FRAME;
        Self { lag, ..Self::STILL }
    }

    /// The same placement seen from the candidate's side.
    fn inverse(self) -> Self {
        Self {
            shift: -self.shift,
            scale: 1.0 / self.scale,
            lag: -self.lag / self.scale,
        }
    }
}

/// ⛔ **How well two shapes agree** at a placement.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ShapeFit {
    /// The mean dB difference left once the gain is taken out, both ways round, over the
    /// closest [`KEPT_CELLS`] of the cells (∞: too few cells to say).
    distance: f32,
    /// The same over every cell — said for calibration.
    mean: f32,
    /// The share of the reference's loud cells that were compared.
    coverage: f32,
}

impl ShapeFit {
    const NONE: Self = Self {
        distance: f32::INFINITY,
        mean: f32::INFINITY,
        coverage: 0.0,
    };

    /// What a refinement minimises: the distance, among placements that see most of the sound.
    fn cost(self) -> f32 {
        if self.coverage < NEAR_COVERAGE {
            f32::INFINITY
        } else {
            self.distance
        }
    }
}

/// ⛔ The most loud cells a shape is compared on.
const MOST_CELLS: usize = 768;

/// ⛔⛔ **A SHAPE, READY TO COMPARE** — its cells, its loud cells (within [`GATE_DB`] of its
/// loudest) and its envelope as power (what says which frames two placed sounds both saw).
struct Shaped {
    cells: std::sync::Arc<Vec<u8>>,
    frames: usize,
    /// `(frame, band, dB below the loudest)`, frame by frame.
    loud: Vec<(f32, f32, f32)>,
    /// The envelope, a hop at a time, as power.
    power: std::sync::Arc<Vec<f32>>,
    /// ⚠ Whether the envelope stops where the file does (a file longer than the envelope's
    /// bound sounds on past it).
    ends: bool,
}

impl Shaped {
    fn of(analysis: &audio::Analysis) -> Self {
        let cells = audio::shape_cells(&analysis.shape).unwrap_or_default();
        let frames = cells.len() / SHAPE_BANDS;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let gate = 255 - (GATE_DB / LEVEL_STEP_DB) as u8;
        #[allow(clippy::cast_precision_loss)]
        let loud: Vec<(f32, f32, f32)> = cells
            .iter()
            .enumerate()
            .filter(|(_, v)| **v >= gate)
            .map(|(at, v)| {
                (
                    (at / SHAPE_BANDS) as f32,
                    (at % SHAPE_BANDS) as f32,
                    (f32::from(*v) - 255.0) * LEVEL_STEP_DB,
                )
            })
            .collect();
        let power = analysis
            .envelope
            .iter()
            .map(|v| 10_f32.powf(audio::db_of(*v) / 10.0))
            .collect();
        // ⛔ At most [`MOST_CELLS`], evenly through the sound: a two-second groove has thousands,
        // and a fit's cost is its cells' (the second bench: one search of a groove, 5.2 s).
        let loud = if loud.len() > MOST_CELLS {
            let step = loud.len().div_ceil(MOST_CELLS);
            loud.into_iter().step_by(step).collect()
        } else {
            loud
        };
        Self {
            cells: std::sync::Arc::new(cells),
            frames,
            loud,
            power: std::sync::Arc::new(power),
            ends: analysis.envelope.len() < audio::MAX_ENVELOPE,
        }
    }

    /// Every `step`th loud cell — what a coarse scan compares, at a `step`th of the cost.
    fn thinned(&self, step: usize) -> Self {
        Self {
            cells: std::sync::Arc::clone(&self.cells),
            frames: self.frames,
            loud: self.loud.iter().step_by(step.max(1)).copied().collect(),
            power: std::sync::Arc::clone(&self.power),
            ends: self.ends,
        }
    }

    /// ⛔ **The level at a fractional frame and band**, in dB below the loudest cell: along the
    /// bands a cubic through the four nearest (the bank's Gaussian partial is a parabola in dB,
    /// which the cubic follows exactly), along the frames a straight line (a decay is one in dB).
    /// `None` off the shape.
    fn read(&self, frame: f32, band: f32) -> Option<f32> {
        if !(0.0..=1e6).contains(&frame) || !(0.0..=1e6).contains(&band) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (f0, b0) = (frame as usize, band as usize);
        #[allow(clippy::cast_precision_loss)]
        let (tf, tb) = (frame - f0 as f32, band - b0 as f32);
        let f1 = if tf > 1e-4 { f0 + 1 } else { f0 };
        if f1 >= self.frames || b0 >= SHAPE_BANDS || (tb > 1e-4 && b0 + 1 >= SHAPE_BANDS) {
            return None;
        }
        let row = |f: usize| {
            let level = |b: usize| {
                (f32::from(self.cells[f * SHAPE_BANDS + b.min(SHAPE_BANDS - 1)]) - 255.0)
                    * LEVEL_STEP_DB
            };
            if tb <= 1e-4 {
                return level(b0);
            }
            let (p0, p1, p2, p3) = (
                level(b0.saturating_sub(1)),
                level(b0),
                level(b0 + 1),
                level(b0 + 2),
            );
            // Catmull-Rom.
            p1 + 0.5
                * tb
                * (p2 - p0
                    + tb * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + tb * (3.0 * (p1 - p2) + p3 - p0)))
        };
        let here = row(f0);
        Some(if f1 == f0 {
            here
        } else {
            here + tf * (row(f1) - here)
        })
    }
}

/// ⛔ The half-width of a shape frame's view, in envelope hops: a 4096-point window and the
/// second hop of the pair, `(2048 + 128) / 128`.
const HALF_VIEW: f32 = 17.0;
/// ⛔ A frame is compared only while the other sound has audio for this much of what it hears.
const MOST_UNSEEN: f32 = 0.1;

/// ⛔ **Whether a frame of `a` hears audio `b` has, placed at `p`.** A frame's transform reads
/// ±99 ms around it: where `b` has nothing — a copy trimmed into its attack, or into a held
/// tail — the two frames read different audio, and the difference is the trim's, not the
/// sound's. ▶ Weighed by `a`'s own envelope under the window, so a trim into a tail already
/// quiet masks nothing: the first measurement judged by where each sound "sounded" (to −60 dB)
/// and masked every frame of a short hi-hat whose quiet tail was trimmed.
fn heard(a: &Shaped, b: &Shaped, frame: f32, p: Placement) -> bool {
    let per = HOPS_PER_FRAME;
    // ⚠ `b`'s file, in `a`'s hops (`b`'s hop `u = s·t + per·lag`).
    #[allow(clippy::cast_precision_loss)]
    let (start, end) = (
        -per * p.lag / p.scale,
        if b.ends {
            (b.power.len() as f32 - per * p.lag) / p.scale
        } else {
            f32::INFINITY
        },
    );
    let centre = per * frame + 1.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (first, last) = (
        (centre - HALF_VIEW).floor().max(0.0) as usize,
        ((centre + HALF_VIEW).ceil().max(0.0) as usize).min(a.power.len()),
    );
    let (mut all, mut unseen) = (0.0_f32, 0.0_f32);
    for (hop, power) in a.power.iter().enumerate().take(last).skip(first) {
        #[allow(clippy::cast_precision_loss)]
        let at = hop as f32 + 0.5;
        let x = (at - centre) / HALF_VIEW;
        if x.abs() >= 1.0 {
            continue;
        }
        let w = 0.5 + 0.5 * (std::f32::consts::PI * x).cos();
        let energy = w * w * power;
        all += energy;
        if at < start || at > end {
            unseen += energy;
        }
    }
    all <= 0.0 || unseen <= MOST_UNSEEN * all
}

/// ⛔ **The share of the cells a shape distance keeps**: the closest nine in ten. ▶ A
/// partial's skirts are the transform's (a fixed width in hertz), so slid along the log axis
/// they do not land on themselves — a test tone at 110 Hz 1.6 semitones up: its skirts' cells,
/// one in ten, off by 5–8 dB, the rest within 1.5 — and a distance over every cell would call
/// every pitched bass another sound. A different timbre is off in most of its cells.
const KEPT_CELLS: f32 = 0.9;

/// ⛔ **`a`'s loud cells read in `b` at `p`**, each `(its band, a's level less b's)` — only
/// the frames `b` has audio for ([`heard`]) and the cells that land on `b`'s shape. ⚠ The loud
/// cells come frame by frame: each frame's view is weighed once.
fn read_across<'s>(
    a: &'s Shaped,
    b: &'s Shaped,
    p: Placement,
) -> impl Iterator<Item = (f32, f32)> + 's {
    let mut seen = (f32::NAN, false);
    a.loud.iter().filter_map(move |&(frame, band, level)| {
        #[allow(clippy::float_cmp)]
        if seen.0 != frame {
            seen = (frame, heard(a, b, frame, p));
        }
        if !seen.1 {
            return None;
        }
        b.read(p.scale * frame + p.lag, band + p.shift)
            .map(|read| (band, level - read))
    })
}

/// One way round: `a`'s loud cells read in `b` at `p` — the deviations from their median (the
/// gain) appended to `out`; and how many of `a`'s cells were compared.
fn one_way(
    a: &Shaped,
    b: &Shaped,
    p: Placement,
    scratch: &mut Vec<f32>,
    out: &mut Vec<f32>,
) -> usize {
    scratch.clear();
    scratch.extend(read_across(a, b, p).map(|(_, difference)| difference));
    let count = scratch.len();
    if count == 0 {
        return 0;
    }
    let (_, median, _) = scratch.select_nth_unstable_by(count / 2, f32::total_cmp);
    let median = *median;
    out.extend(scratch.iter().map(|d| (d - median).abs()));
    count
}

/// ⛔ **The fit both ways' `deviations` make** — the closest [`KEPT_CELLS`] of them averaged —
/// with `seen` of the reference's `loud` cells compared. ⚠ Only for eight seen or more, so
/// `deviations` is never empty here.
fn fit_of(deviations: &mut [f32], seen: usize, loud: usize) -> ShapeFit {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let kept = ((deviations.len() as f32 * KEPT_CELLS).ceil() as usize).clamp(1, deviations.len());
    // ⚠ The closest `kept`, unordered: everything before the `kept`th is no larger than it.
    deviations.select_nth_unstable_by(kept - 1, f32::total_cmp);
    #[allow(clippy::cast_precision_loss)]
    let fit = ShapeFit {
        distance: deviations[..kept].iter().sum::<f32>() / kept as f32,
        mean: deviations.iter().sum::<f32>() / deviations.len() as f32,
        coverage: seen as f32 / loud as f32,
    };
    fit
}

/// ⛔⛔ **TWO SHAPES COMPARED** at a placement, both ways round — the reference's loud cells
/// read in the candidate, and the candidate's in the reference, so a candidate with sound the
/// reference lacks (another partial, a second hit) is as far as one lacking the reference's.
fn shape_fit(a: &Shaped, b: &Shaped, p: Placement) -> ShapeFit {
    let mut scratch = Vec::with_capacity(a.loud.len().max(b.loud.len()));
    let mut deviations = Vec::with_capacity(a.loud.len() + b.loud.len());
    let seen = one_way(a, b, p, &mut scratch, &mut deviations);
    one_way(b, a, p.inverse(), &mut scratch, &mut deviations);
    if seen < 8 || a.loud.is_empty() {
        return ShapeFit::NONE;
    }
    fit_of(&mut deviations, seen, a.loud.len())
}

/// ⛔ How many bands either side an equaliser's curve is smoothed over: an EQ's shelf or peak
/// spans an octave or more, a partial louder than its neighbour two semitones away does not.
const EQ_SMOOTH: usize = 2;

/// One way round under an equaliser: `a`'s loud cells read in `b`, each band's median
/// difference smoothed across [`EQ_SMOOTH`] bands and taken out — the deviations left appended
/// to `out`; and the curve's widest stray from its own median, in dB.
fn one_way_equalised(a: &Shaped, b: &Shaped, p: Placement, out: &mut Vec<f32>) -> f32 {
    let mut by_band: Vec<Vec<f32>> = vec![Vec::new(); SHAPE_BANDS];
    for (band, difference) in read_across(a, b, p) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        by_band[band as usize].push(difference);
    }
    let median = |values: &mut Vec<f32>| {
        let middle = values.len() / 2;
        *values.select_nth_unstable_by(middle, f32::total_cmp).1
    };
    let gains: Vec<Option<f32>> = by_band
        .iter()
        .map(|cells| (!cells.is_empty()).then(|| median(&mut cells.clone())))
        .collect();
    let curve: Vec<f32> = (0..SHAPE_BANDS)
        .map(|band| {
            let near: Vec<f32> = (band.saturating_sub(EQ_SMOOTH)
                ..=(band + EQ_SMOOTH).min(SHAPE_BANDS - 1))
                .filter_map(|other| gains[other])
                .collect();
            #[allow(clippy::cast_precision_loss)]
            let mean = if near.is_empty() {
                0.0
            } else {
                near.iter().sum::<f32>() / near.len() as f32
            };
            mean
        })
        .collect();
    let start = out.len();
    for (band, cells) in by_band.iter().enumerate() {
        out.extend(cells.iter().map(|d| d - curve[band]));
    }
    let mut residuals: Vec<f32> = out[start..].to_vec();
    if residuals.is_empty() {
        return 0.0;
    }
    let centre = median(&mut residuals);
    for value in &mut out[start..] {
        *value = (*value - centre).abs();
    }
    let mut used: Vec<f32> = (0..SHAPE_BANDS)
        .filter(|band| gains[*band].is_some())
        .map(|band| curve[band])
        .collect();
    let middle = median(&mut used);
    used.iter().map(|g| (g - middle).abs()).fold(0.0, f32::max)
}

/// ⛔⛔ **TWO SHAPES COMPARED UNDER AN EQUALISER** — [`shape_fit`] with each band's own gain,
/// smoothed into a curve, taken out first: an EQ'd copy is the same picture with its bands
/// lifted and cut by a smooth curve that holds for the whole sound, where another sound's bands
/// differ frame by frame. The fit, and the curve's widest stray (dB).
fn equalised_fit(a: &Shaped, b: &Shaped, p: Placement) -> (ShapeFit, f32) {
    let mut deviations = Vec::with_capacity(a.loud.len() + b.loud.len());
    let curve = one_way_equalised(a, b, p, &mut deviations);
    let seen = deviations.len();
    let back = one_way_equalised(b, a, p.inverse(), &mut deviations);
    if seen < 8 || a.loud.is_empty() {
        return (ShapeFit::NONE, 0.0);
    }
    (fit_of(&mut deviations, seen, a.loud.len()), curve.max(back))
}

/// ⛔ **The placement two shapes agree best at**, near `start`: the pitch (±¾ of a semitone, an
/// eighth at a time), then the stretch (±3 %), then the lag (±1 frame), then the pitch again
/// (a sixteenth either way) — each step kept only where it fits better.
fn refine(a: &Shaped, b: &Shaped, start: Placement) -> (Placement, ShapeFit) {
    let mut best = (start, shape_fit(a, b, start));
    let consider = |best: &mut (Placement, ShapeFit), p: Placement| {
        let fit = shape_fit(a, b, p);
        if fit.cost() < best.1.cost() {
            *best = (p, fit);
        }
    };
    let centre = best.0;
    for k in (-6_i8..=6).filter(|k| *k != 0) {
        consider(
            &mut best,
            Placement {
                shift: centre.shift + 0.125 * f32::from(k),
                ..centre
            },
        );
    }
    let centre = best.0;
    for k in [-3_i8, -2, -1, 1, 2, 3] {
        consider(
            &mut best,
            Placement {
                scale: centre.scale * (1.0 + 0.01 * f32::from(k)),
                ..centre
            },
        );
    }
    let centre = best.0;
    for k in [-4_i8, -3, -2, -1, 1, 2, 3, 4] {
        consider(
            &mut best,
            Placement {
                lag: centre.lag + 0.25 * f32::from(k),
                ..centre
            },
        );
    }
    let centre = best.0;
    for k in [-1_i8, 1] {
        consider(
            &mut best,
            Placement {
                shift: centre.shift + 0.0625 * f32::from(k),
                ..centre
            },
        );
    }
    best
}

/// ⛔ What the cheap descriptions say about where a moved copy might sit: the profiles' shift
/// (semitones), the envelopes' stretch and its lag (shape frames), and each sound's onset
/// (shape frames).
struct Hints {
    shift: f32,
    stretch: f32,
    stretch_lag: f32,
    onsets: (f32, f32),
}

/// ⛔⛔ **WHERE A MOVED COPY SITS** — a coarse scan of the shapes (every other loud cell) at
/// every half-semitone within ±4, each at the envelopes' stretch, at none, and at the stretch a
/// varispeed of that pitch would have; and at no pitch across ±12 % of stretch; then the two best
/// places a semitone or more apart refined ([`refine`]). ▶ One start was not enough: a profile's
/// best shift is a noise burst's or a bell's wrong half the time, and a pad's flat envelope
/// stretches to whatever fits — the first measurement's misses sat a semitone or 14 % away.
fn search_moved(
    prepared: &Prepared,
    b: &Shaped,
    thin_b: &Shaped,
    hints: &Hints,
) -> (Placement, ShapeFit) {
    let a = &prepared.shaped;
    let (thinner_a, thinner_b) = (&prepared.thinner, b.thinned(3));
    // ⚠ A stretch's lag lines the two onsets up.
    let lined = |shift: f32, scale: f32| Placement {
        shift,
        scale,
        lag: hints.onsets.1 - scale * hints.onsets.0,
    };
    let mut starts: Vec<Placement> = Vec::with_capacity(64);
    for k in -8_i8..=8 {
        let shift = 0.5 * f32::from(k);
        starts.push(Placement {
            shift,
            scale: hints.stretch,
            lag: hints.stretch_lag,
        });
        starts.push(lined(shift, 1.0));
        starts.push(lined(shift, 2_f32.powf(-shift / 12.0)));
    }
    for scale in [0.88, 0.92, 0.96, 1.04, 1.08, 1.12] {
        starts.push(lined(0.0, scale));
    }
    starts.push(Placement {
        shift: hints.shift,
        scale: hints.stretch,
        lag: hints.stretch_lag,
    });
    let mut scored: Vec<(f32, Placement)> = starts
        .into_iter()
        .map(|p| (shape_fit(thinner_a, &thinner_b, p).cost(), p))
        .filter(|(cost, _)| cost.is_finite())
        .collect();
    scored.sort_by(|x, y| x.0.total_cmp(&y.0));
    let Some(&(_, first)) = scored.first() else {
        return (Placement::STILL, ShapeFit::NONE);
    };
    let second = scored
        .iter()
        .map(|(_, p)| *p)
        .find(|p| (p.shift - first.shift).abs() >= 1.0);
    // ⚠ Refined on every other cell; the place chosen measured on all of them.
    let mut best = (first, ShapeFit::NONE);
    for start in std::iter::once(first).chain(second) {
        let (placed, _) = refine(&prepared.thin, thin_b, start);
        let fit = shape_fit(a, b, placed);
        if fit.cost() < best.1.cost() {
            best = (placed, fit);
        }
    }
    best
}

// ── The examination ────────────────────────────────────────────────────────

/// ⛔ **The reference, prepared once per search**: its shape's loud cells and its profile's
/// loud steps.
struct Prepared {
    shaped: Shaped,
    /// Every other loud cell, and every third.
    thin: Shaped,
    thinner: Shaped,
    loud_steps: Vec<(usize, u8)>,
}

impl Prepared {
    fn of(print: &AudioPrint) -> Self {
        let shaped = Shaped::of(&print.analysis);
        Self {
            thin: shaped.thinned(2),
            thinner: shaped.thinned(3),
            shaped,
            loud_steps: loud_steps(&print.analysis.profile),
        }
    }
}

/// ⛔⛔ **EVERYTHING THE CHECKS MEASURED ABOUT ONE CANDIDATE** — what [`decide`] decides on,
/// and what the corpus test prints to calibrate from ([`examined`], [`evidence`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evidence {
    /// Landmarks agreeing at one offset.
    pub landmarks: u32,
    /// Their share of the fewer of the two prints' landmarks.
    pub landmark_share: f32,
    /// Ratio hashes agreeing at one pitch.
    pub triplets: u32,
    /// Their share of the fewer of the two prints' ratio hashes.
    pub triplet_share: f32,
    /// The lag the two line up at unmoved, in envelope hops (positive: the candidate later).
    pub lag: i32,
    /// The envelopes' distance there, in dB.
    pub envelope_db: f32,
    /// ⛔ The shapes' distance unmoved at that lag, in dB.
    pub near_db: f32,
    /// The share of the reference's loud cells that comparison saw.
    pub near_coverage: f32,
    /// The same distance over every cell (calibration).
    pub near_mean_db: f32,
    /// ⛔ The shapes' distance unmoved under an equaliser ([`equalised_fit`]), in dB (∞: not
    /// measured — the shapes were too far apart for an EQ to explain).
    pub equalised_db: f32,
    /// That equaliser's widest stray, in dB.
    pub equalised_curve_db: f32,
    /// The profiles' best shift, in quarter-tones, and their distance there in dB.
    pub profile_shift: i32,
    /// The profiles' distance at that shift, in dB.
    pub profile_db: f32,
    /// The envelopes' distance at the best stretch they found, in dB.
    pub stretch_envelope_db: f32,
    /// ⛔ The moved placement: the pitch in semitones (positive: up) …
    pub pitch: f32,
    /// … the stretch (the candidate's length against the reference's) …
    pub stretch: f32,
    /// … and the lag, in shape frames.
    pub moved_lag: f32,
    /// ⛔ The shapes' distance there, in dB.
    pub moved_db: f32,
    /// The share of the reference's loud cells that comparison saw.
    pub moved_coverage: f32,
    /// The same distance over every cell (calibration).
    pub moved_mean_db: f32,
    /// ⚠ Filled only by [`examined`] and [`evidence`]: the waveform check's fit at
    /// [`Self::lag`] (0 if it was not made).
    pub waveform_fit: f32,
}

/// ⛔⛔ **EXAMINE A CANDIDATE** against the prepared reference, unmoved — and, where the
/// profiles allow a moved copy, the hints [`examine_moved`] starts from.
fn examine(
    prepared: &Prepared,
    print: &AudioPrint,
    candidate: &AudioPrint,
    vote: &Votes,
) -> (Evidence, Option<Hints>) {
    let (a, b) = (&print.analysis, &candidate.analysis);
    let (landmark_share, triplet_share) = shares(a, b, vote);
    // ── Unmoved: the lag — the landmarks', the onsets' or none, a hop either way — that the
    // SHAPES agree best at. ⚠ Never the envelopes' alone: a decay is a straight line in dB and
    // every lag along it fits (the first measurement put a wood block's gain copy 8 hops off).
    let mut lags = Vec::with_capacity(9);
    if vote.landmarks >= MIN_LANDMARKS {
        lags.push(vote.lag);
    }
    let starts = (onset(&a.envelope), onset(&b.envelope));
    let onsets = match starts {
        (Some(start_a), Some(start_b)) => {
            i32::try_from(start_b).unwrap_or(0) - i32::try_from(start_a).unwrap_or(0)
        }
        _ => 0,
    };
    lags.push(onsets);
    lags.push(0);
    let mut tried: Vec<i32> = lags
        .iter()
        .flat_map(|&around| around - 1..=around + 1)
        .collect();
    tried.sort_unstable();
    tried.dedup();
    let other = Shaped::of(b);
    let thin = other.thinned(2);
    // ⚠ The lags weighed on every other cell; the one chosen measured on all of them.
    let fit_at = |lag: i32| shape_fit(&prepared.thin, &thin, Placement::at_lag(lag));
    let (mut near, mut lag) = (ShapeFit::NONE, lags[0]);
    for &l in &tried {
        let fit = fit_at(l);
        if fit.cost() < near.cost() {
            (near, lag) = (fit, l);
        }
    }
    // ⚠ Not plainly the same sound yet: a copy trimmed into its attack starts up to four hops
    // into the sound, where neither the onsets nor (for a kick, which has none) the landmarks say.
    if near.cost() > SURE_SHAPE_DB {
        for l in onsets - 5..onsets - 1 {
            if !tried.contains(&l) {
                let fit = fit_at(l);
                if fit.cost() < near.cost() {
                    (near, lag) = (fit, l);
                }
            }
        }
    }
    if near.distance.is_finite() {
        near = shape_fit(&prepared.shaped, &other, Placement::at_lag(lag));
    }
    // ⚠ The equaliser is weighed later, for the closest few ([`examine_equalised`]).
    let (equalised_db, equalised_curve_db) = (f32::INFINITY, 0.0);
    let envelope_db = envelope_distance(&a.envelope, &b.envelope, lag);
    // ── Moved: only where the profiles allow a moved copy at all — the hints for it ──
    let (profile_shift, profile_db) = best_shift(&prepared.loud_steps, &b.profile);
    let (placed, moved) = (Placement::STILL, ShapeFit::NONE);
    let mut stretch_envelope_db = f32::INFINITY;
    let hints = (profile_db <= MOVED_PROFILE_DB).then(|| {
        let (stretch, distance, stretch_lag) = best_stretch(&a.envelope, &b.envelope);
        stretch_envelope_db = distance;
        #[allow(clippy::cast_precision_loss)]
        let hints = Hints {
            shift: profile_shift as f32 / 2.0,
            stretch,
            stretch_lag: stretch * stretch_lag as f32 / HOPS_PER_FRAME,
            onsets: (
                starts.0.unwrap_or(0) as f32 / HOPS_PER_FRAME,
                starts.1.unwrap_or(0) as f32 / HOPS_PER_FRAME,
            ),
        };
        hints
    });
    let evidence = Evidence {
        landmarks: vote.landmarks,
        landmark_share,
        triplets: vote.triplets,
        triplet_share,
        lag,
        envelope_db,
        near_db: near.distance,
        near_coverage: near.coverage,
        near_mean_db: near.mean,
        equalised_db,
        equalised_curve_db,
        profile_shift,
        profile_db,
        stretch_envelope_db,
        pitch: placed.shift,
        stretch: placed.scale,
        moved_lag: placed.lag,
        moved_db: moved.distance,
        moved_coverage: moved.coverage,
        moved_mean_db: moved.mean,
        waveform_fit: 0.0,
    };
    (evidence, hints)
}

/// Whether the shapes are near enough unmoved for an equaliser to explain them, and not so near
/// that they need none.
fn equalisable(e: &Evidence) -> bool {
    e.near_db <= EQ_EXAMINE_DB && e.near_db > NEAR_SHAPE_DB / 2.0
}

/// ⛔ **A candidate examined under an equaliser** ([`equalised_fit`], at the unmoved lag),
/// filled into what [`examine`] measured.
fn examine_equalised(prepared: &Prepared, candidate: &AudioPrint, evidence: &mut Evidence) {
    let (fit, curve) = equalised_fit(
        &prepared.shaped,
        &Shaped::of(&candidate.analysis),
        Placement::at_lag(evidence.lag),
    );
    evidence.equalised_db = fit.distance;
    evidence.equalised_curve_db = curve;
}

/// ⛔ **A candidate examined moved** — where its shape fits best pitched, stretched or both
/// ([`search_moved`]), filled into what [`examine`] measured.
fn examine_moved(
    prepared: &Prepared,
    candidate: &AudioPrint,
    hints: &Hints,
    evidence: &mut Evidence,
) {
    let other = Shaped::of(&candidate.analysis);
    let thin = other.thinned(2);
    let (placed, moved) = search_moved(prepared, &other, &thin, hints);
    evidence.pitch = placed.shift;
    evidence.stretch = placed.scale;
    evidence.moved_lag = placed.lag;
    evidence.moved_db = moved.distance;
    evidence.moved_coverage = moved.coverage;
    evidence.moved_mean_db = moved.mean;
}

/// ⛔ **Every candidate a search examines, and what was measured** — the corpus test's window
/// for calibrating the thresholds. ⚠ The waveform check is made only where the shapes come
/// within [`TRIMMED_SHAPE_DB`] (it decodes the file).
#[must_use]
pub fn examined(index: &Index, reference: &Reference) -> Vec<(usize, Evidence)> {
    let Print::Audio(print) = &reference.print else {
        return Vec::new();
    };
    let own = reference.own();
    let (_, mut examined) = with_postings(index, |postings| {
        examine_candidates(index, postings, reference, print, own.as_deref())
    });
    for (at, evidence) in &mut examined {
        if evidence.near_db <= TRIMMED_SHAPE_DB {
            let path = Path::new(&index.entries()[*at].key.path);
            evidence.waveform_fit =
                waveform_check(&reference.wave, path, evidence.lag).map_or(0.0, |w| w.fit);
        }
    }
    examined
}

/// ⛔ **The evidence for one file against a reference** — the corpus test's window into a pair
/// it wants explained (a miss, or a false look-alike). `None` when either is not a sound.
#[must_use]
pub fn evidence(index: &Index, reference: &Reference, path: &str) -> Option<Evidence> {
    let Print::Audio(print) = &reference.print else {
        return None;
    };
    let at = index.entries().iter().position(|e| e.key.path == path)?;
    let Print::Audio(candidate) = &index.entries()[at].print else {
        return None;
    };
    let votes = with_postings(index, |postings| {
        gather(postings, reference, print, index.len())
    });
    let prepared = Prepared::of(print);
    let (mut evidence, hints) = examine(&prepared, print, candidate, &votes[at]);
    if let Some(hints) = hints {
        examine_moved(&prepared, candidate, &hints, &mut evidence);
    }
    if equalisable(&evidence) {
        examine_equalised(&prepared, candidate, &mut evidence);
    }
    evidence.waveform_fit =
        waveform_check(&reference.wave, Path::new(path), evidence.lag).map_or(0.0, |w| w.fit);
    Some(evidence)
}

/// A score in `low..=high` from a strength, `floor` mapping to `low` and 1.0 to `high`.
fn band(low: u8, high: u8, strength: f32, floor: f32) -> u8 {
    let t = ((strength - floor) / (1.0 - floor)).clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lift = (t * f32::from(high - low)).round() as u8;
    low + lift
}

/// An envelope lag (in hops) in milliseconds.
fn lag_ms(lag: i32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let ms = lag as f32 * HOP as f32 * 1_000.0 / RATE as f32;
    ms
}

/// ⛔ **The votes**: per entry, the landmarks agreeing at one offset and the ratio hashes
/// agreeing at one pitch shift.
fn gather(
    postings: &Postings,
    reference: &Reference,
    print: &AudioPrint,
    count: usize,
) -> Vec<Votes> {
    let popular = POPULAR_FLOOR.max(count / 50);
    let mut votes = vec![Votes::default(); count];

    // Landmarks: (entry, offset, candidate's hop, hash) for every agreeing pair.
    let mut hits: Vec<(u32, i32, u16, u32)> = Vec::new();
    for landmark in &reference.landmarks {
        let range = Postings::range(&postings.landmark_hash, landmark.hash());
        if range.len() > popular {
            continue;
        }
        for at in range {
            let offset = i32::from(postings.landmark_at[at]) - i32::from(landmark.at());
            hits.push((
                postings.landmark_entry[at],
                offset,
                postings.landmark_at[at],
                landmark.hash(),
            ));
        }
    }
    hits.sort_unstable();
    let mut start = 0;
    while start < hits.len() {
        let entry = hits[start].0;
        let end = start + hits[start..].partition_point(|h| h.0 == entry);
        let run = &hits[start..end];
        // ⚠ The best window of three offsets, counting each of the candidate's landmarks
        // once: the reference's four sub-hop copies may all match the same one.
        let mut best = (0_u32, 0_i32);
        let mut low = 0;
        for high in 0..run.len() {
            while run[high].1 - run[low].1 > 2 {
                low += 1;
            }
            if high + 1 < run.len() && run[high + 1].1 == run[high].1 {
                continue;
            }
            let mut seen: Vec<(u16, u32)> = run[low..=high].iter().map(|h| (h.2, h.3)).collect();
            seen.sort_unstable();
            seen.dedup();
            let distinct = u32::try_from(seen.len()).unwrap_or(u32::MAX);
            if distinct > best.0 {
                let centre = run[low..=high].iter().map(|h| h.1).sum::<i32>()
                    / i32::try_from(high - low + 1).unwrap_or(1);
                best = (distinct, centre);
            }
        }
        let slot = &mut votes[entry as usize];
        slot.landmarks = best.0;
        slot.lag = best.1;
        start = end;
    }

    // Ratio hashes: a pitch histogram per entry that has any.
    let width = (2 * PITCH_RANGE + 1) as usize;
    let mut pitches: std::collections::HashMap<u32, Vec<u16>> = std::collections::HashMap::new();
    for triplet in &print.analysis.triplets {
        let range = Postings::range(&postings.triplet_hash, triplet.hash());
        if range.len() > popular {
            continue;
        }
        for at in range {
            let shift = i32::from(postings.triplet_pitch[at]) - i32::from(triplet.pitch());
            if shift.abs() > PITCH_RANGE {
                continue;
            }
            let histogram = pitches
                .entry(postings.triplet_entry[at])
                .or_insert_with(|| vec![0; width]);
            #[allow(clippy::cast_sign_loss)]
            let slot = &mut histogram[(shift + PITCH_RANGE) as usize];
            *slot = slot.saturating_add(1);
        }
    }
    for (entry, histogram) in pitches {
        // ⚠ The votes at their best pitch (with half of each neighbour's). The pitch itself is the
        // profile's to say — see `measure`.
        let best = (0..width)
            .map(|i| {
                let here = u32::from(histogram[i]);
                let side = |j: Option<usize>| {
                    j.and_then(|j| histogram.get(j))
                        .map_or(0, |v| u32::from(*v))
                };
                2 * here + side(i.checked_sub(1)) + side(Some(i + 1))
            })
            .max()
            .unwrap_or(0);
        votes[entry as usize].triplets = best / 2;
    }
    votes
}

/// ⛔ **The best stretch**: the candidate's envelope read at `s×` speed for every `s` from
/// [`STRETCH_LOW`] to [`STRETCH_HIGH`] in 1 % steps, the two lined up at their onsets ± three
/// hops: `(stretch, distance in dB, lag)`. ⚠ `s` is the candidate's length against the
/// reference's: the candidate's hop `(i + lag) × s` is read against the reference's `i`, and a
/// hop past either end of the candidate reads as silence.
///
/// ⛔ **Chosen by the dB distance**: any two exponential decays correlate perfectly in dB, so
/// a correlation cannot say WHICH stretch fits — every one does; the distance sees the slope.
fn best_stretch(a: &[u8], b: &[u8]) -> (f32, f32, i32) {
    if a.is_empty() || b.is_empty() {
        return (1.0, f32::INFINITY, 0);
    }
    #[allow(clippy::cast_precision_loss)]
    let (start_a, start_b) = (onset(a).unwrap_or(0) as f32, onset(b).unwrap_or(0) as f32);
    let gate = below_loudest(a, 40.0);
    let mut best = (1.0, f32::INFINITY, 0);
    #[allow(clippy::cast_possible_truncation)]
    let steps = ((STRETCH_HIGH / STRETCH_LOW).ln() / 0.01_f32.ln_1p()).round() as i32;
    for step in 0..=steps {
        #[allow(clippy::cast_precision_loss)]
        let s = STRETCH_LOW * (0.01_f32.ln_1p() * step as f32).exp();
        #[allow(clippy::cast_possible_truncation)]
        let centre = (start_b / s - start_a).round() as i32;
        for lag in centre - 3..=centre + 3 {
            let read = |i: usize| -> f32 {
                #[allow(clippy::cast_precision_loss)]
                let at = (i as f32 + lag as f32) * s;
                if at < 0.0 {
                    return 0.0;
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let low = at as usize;
                #[allow(clippy::cast_precision_loss)]
                let frac = at - low as f32;
                let x = f32::from(b.get(low).copied().unwrap_or(0));
                let y = f32::from(b.get(low + 1).copied().unwrap_or(0));
                x + (y - x) * frac
            };
            let differences = || {
                a.iter()
                    .enumerate()
                    .filter(|(_, x)| **x >= gate)
                    .map(|(i, x)| read(i) - f32::from(*x))
            };
            let distance = spread(differences) * ENVELOPE_STEP_DB;
            if distance < best.1 {
                best = (s, distance, lag);
            }
        }
    }
    best
}

/// ⛔ **What differs in format** — bits, rate, channels — from the two prints.
fn format_reasons(reference: &AudioPrint, candidate: &AudioPrint) -> Vec<SimilarReason> {
    let mut reasons = Vec::new();
    if candidate.channels != reference.channels {
        reasons.push(SimilarReason::Channels {
            count: candidate.channels,
        });
    }
    if candidate.rate != reference.rate {
        reasons.push(SimilarReason::Rate { hz: candidate.rate });
    }
    if candidate.bits != reference.bits || candidate.float != reference.float {
        reasons.push(SimilarReason::Bits {
            bits: candidate.bits,
            float: candidate.float,
        });
    }
    reasons
}

/// ⛔⛔ **WHAT CHANGED, MEASURED** — for the same sound changed: the waveform check (gain,
/// polarity), the lag, the trim and the format.
fn near_reasons(
    print: &AudioPrint,
    candidate: &AudioPrint,
    check: Option<Waveform>,
    lag: i32,
) -> Vec<SimilarReason> {
    let mut reasons = Vec::new();
    let gain = check.map_or_else(
        || envelope_gain(&print.analysis.envelope, &candidate.analysis.envelope, lag),
        |c| c.gain_db,
    );
    if gain.abs() >= 0.5 {
        reasons.push(SimilarReason::Gain {
            db: (gain * 10.0).round() / 10.0,
        });
    }
    if check.is_some_and(|c| c.inverted) {
        reasons.push(SimilarReason::Polarity);
    }
    let ms = lag_ms(lag);
    if ms.abs() >= 10.0 {
        reasons.push(SimilarReason::Offset { ms: ms.round() });
    }
    // ⚠ The kept share is of the audio, not the file: a padded copy is longer, not trimmed.
    let kept = (candidate.seconds - (ms / 1_000.0).max(0.0)) / print.seconds.max(1e-3);
    if kept < 0.97 {
        reasons.push(SimilarReason::Trimmed {
            kept: (kept.max(0.0) * 100.0).round() / 100.0,
        });
    }
    reasons.extend(format_reasons(print, candidate));
    reasons
}

/// The gain the envelopes measure: the mean difference over the reference's loudest 20 dB.
fn envelope_gain(a: &[u8], b: &[u8], lag: i32) -> f32 {
    let gate = below_loudest(a, 20.0);
    let (mut sum, mut count) = (0.0_f32, 0.0_f32);
    for (i, &x) in a.iter().enumerate() {
        let Some(j) = i64::try_from(i).ok().map(|i| i + i64::from(lag)) else {
            continue;
        };
        if let Some(&y) = usize::try_from(j).ok().and_then(|j| b.get(j)) {
            if x >= gate {
                sum += audio::db_of(y) - audio::db_of(x);
                count += 1.0;
            }
        }
    }
    if count == 0.0 {
        0.0
    } else {
        sum / count
    }
}

/// What the waveform check measured.
#[derive(Clone, Copy, Debug)]
struct Waveform {
    gain_db: f32,
    inverted: bool,
    /// How well the two correlate at their best lag, 0…1 (either polarity).
    fit: f32,
    /// That lag, in samples at [`WAVE_RATE`] (positive: the candidate later).
    lag: i64,
}

impl Waveform {
    /// The lag in milliseconds.
    fn ms(self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let ms = self.lag as f32 * 1_000.0 / WAVE_RATE as f32;
        ms
    }

    /// The lag in envelope hops, to the nearest.
    fn hops(self) -> i32 {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let hops =
            (self.lag as f64 * f64::from(RATE) / f64::from(WAVE_RATE) / HOP as f64).round() as i32;
        hops
    }
}

/// ⛔ The least share of the waveform window's energy a lag's overlap must hold.
const LEAST_OVERLAP: f64 = 0.25;

/// ⛔ How far either side of the shapes' lag the waveform check looks, in envelope hops (35 ms):
/// a trim of the attack moves a sound by up to its own length's worth of hops, and the shapes'
/// 23 ms frames place it to a hop or two.
const WAVE_REACH: i64 = 6;

/// ⛔⛔ **THE WAVEFORM CHECK** — the reference and the candidate at [`WAVE_RATE`] correlated
/// sample by sample within [`WAVE_REACH`] hops of the lag, over 186 ms around the reference's
/// loudest sample, every lag at once (by the transform). ⚠ Only for what the shapes already call
/// the same sound unmoved, so a search decodes a handful of files at most.
fn waveform_check(reference: &[f32], path: &Path, lag: i32) -> Option<Waveform> {
    const WINDOW: usize = 8_192;
    if reference.len() < 64 {
        return None;
    }
    // The reference's loudest stretch: where its loudest sample is, backed off a little.
    let loudest = reference
        .iter()
        .enumerate()
        .max_by(|x, y| x.1.abs().total_cmp(&y.1.abs()))
        .map_or(0, |(at, _)| at);
    let lead = loudest.saturating_sub(WINDOW / 4);
    #[allow(clippy::cast_possible_truncation)]
    let per_hop = (HOP as u64 * u64::from(WAVE_RATE) / u64::from(RATE)) as i64;
    let centre = i64::from(lag) * per_hop;
    let reach = WAVE_REACH * per_hop;
    // ⚠ The candidate read only as far as the window can reach — a 30 s loop is not decoded
    // whole to compare 186 ms of it.
    #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
    let needed = (lead.max(usize::try_from(reach - centre).unwrap_or(0)) + WINDOW) as i64
        + centre
        + reach
        + 1_024;
    #[allow(clippy::cast_precision_loss)]
    let longest = (needed.max(0) as f64 / f64::from(WAVE_RATE)).min(LONGEST_SECONDS);
    let candidate = audio::decode_mono(path, WAVE_RATE, longest).ok()?;
    // ⛔ **Each lag judged on the overlap it has**: the correlation, and both energies, over only
    // the samples where the candidate has audio at that lag — never a window the candidate does
    // not reach, which made the two disagree however alike they were. ▶ A trimmed copy has no
    // attack (a kick compared with nothing there: 0.24); a copy trimmed at its tail stops early
    // (a chord stab: 0.92); and a 50 ms hi-hat had no room for a window and the reach both, so
    // the reach shrank and missed its lag (0.13–0.62, for copies identical to the sample).
    // ⚠ Where there is room, the window starts past the head a copy may lack at every lag, and
    // ends before the tail it may lack (a groove's loudest hit can sit past a trimmed copy's end).
    let first = usize::try_from(reach - centre).unwrap_or(0);
    #[allow(clippy::cast_possible_wrap)]
    let last = usize::try_from(candidate.len() as i64 - (centre + reach))
        .unwrap_or(0)
        .min(reference.len());
    let start = if last >= first + WINDOW {
        lead.clamp(first, last - WINDOW)
    } else {
        lead.max(first).min(reference.len().saturating_sub(WINDOW))
    };
    let end = (start + WINDOW).min(reference.len());
    let window = &reference[start..end];
    // The candidate's samples for every lag tried, silence where it has none.
    #[allow(clippy::cast_possible_wrap)]
    let from = start as i64 + centre - reach;
    let span = window.len() + usize::try_from(2 * reach).unwrap_or(0);
    let segment: Vec<f32> = (0..span)
        .map(|n| {
            #[allow(clippy::cast_possible_wrap)]
            let at = from + n as i64;
            usize::try_from(at)
                .ok()
                .and_then(|at| candidate.get(at))
                .copied()
                .unwrap_or(0.0)
        })
        .collect();
    let products = correlate(window, &segment);
    // ⚠ Running sums of both signals' energy, so each lag's overlap is two subtractions.
    let sums = |x: &[f32]| {
        let mut running = Vec::with_capacity(x.len() + 1);
        running.push(0.0_f64);
        for v in x {
            let last = running[running.len() - 1];
            running.push(last + f64::from(*v) * f64::from(*v));
        }
        running
    };
    let (energy_a, energy_b) = (sums(window), sums(&segment));
    let whole = energy_a[window.len()];
    // ⚠ The candidate's energy anywhere in the lags tried.
    let heard = energy_b[segment.len()];
    #[allow(clippy::cast_possible_wrap)]
    let (length, width) = (candidate.len() as i64, window.len() as i64);
    // ⚠ The best lag by the normalised correlation, not the raw product, among lags whose
    // overlap holds a quarter of the window's energy or more —
    let mut best: Option<(f64, f64, f64, i64)> = None;
    for (k, ab) in products.iter().enumerate() {
        #[allow(clippy::cast_possible_wrap)]
        let first = from + k as i64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (low, high) = (
            (-first).clamp(0, width) as usize,
            (length - first).clamp(0, width) as usize,
        );
        let aa = energy_a[high.max(low)] - energy_a[low];
        let bb = energy_b[k + window.len()] - energy_b[k];
        // ⚠ Or half the candidate's own: a copy trimmed into a short sound's attack has lost most
        // of the window's energy and still sits wholly in the overlap.
        if (aa < LEAST_OVERLAP * whole && bb < 2.0 * LEAST_OVERLAP * heard)
            || aa <= 0.0
            || bb <= 1e-12
        {
            continue;
        }
        let r = ab / (aa * bb).sqrt();
        if best.is_none_or(|(r0, ..)| r.abs() > r0.abs()) {
            #[allow(clippy::cast_possible_wrap)]
            let at = centre - reach + k as i64;
            best = Some((r, aa, bb, at));
        }
    }
    let (r, aa, bb, at) = best?;
    #[allow(clippy::cast_possible_truncation)]
    let gain_db = (10.0 * (bb / aa).log10()) as f32;
    // ⚠ Polarity is said only when the two are plainly the same waveform turned over.
    #[allow(clippy::cast_possible_truncation)]
    Some(Waveform {
        gain_db,
        inverted: r < -0.5,
        fit: r.abs().min(1.0) as f32,
        lag: at,
    })
}

/// ⛔ **`Σ a[n]·b[n + k]` for every `k` from 0 to `b.len() − a.len()`**, by the transform: the
/// conjugate of `a`'s spectrum times `b`'s, transformed back (the inverse as the forward
/// transform of the conjugate).
fn correlate(a: &[f32], b: &[f32]) -> Vec<f64> {
    use super::fft::{transform, Complex};
    if b.len() < a.len() || a.is_empty() {
        return Vec::new();
    }
    let size = (a.len() + b.len()).next_power_of_two();
    let spectrum = |x: &[f32]| {
        let mut data: Vec<Complex> = x.iter().map(|&re| Complex { re, im: 0.0 }).collect();
        data.resize(size, Complex::default());
        transform(&mut data);
        data
    };
    let (fa, fb) = (spectrum(a), spectrum(b));
    // conj(conj(A)·B), so that the forward transform of it is the inverse of conj(A)·B, conjugated.
    let mut product: Vec<Complex> = fa
        .iter()
        .zip(&fb)
        .map(|(x, y)| Complex {
            re: x.re * y.re + x.im * y.im,
            im: -(x.re * y.im - x.im * y.re),
        })
        .collect();
    transform(&mut product);
    #[allow(clippy::cast_precision_loss)]
    let scale = 1.0 / size as f64;
    product[..=b.len() - a.len()]
        .iter()
        .map(|c| f64::from(c.re) * scale)
        .collect()
}

// ─────────────────────────────────────────────────────────────────────────────
// MIDI loops
// ─────────────────────────────────────────────────────────────────────────────

fn search_midi(
    index: &Index,
    postings: &Postings,
    print: &MidiPrint,
    own: Option<&str>,
) -> Vec<Found> {
    let entries = index.entries();
    let is_own = |at: usize| own.is_some_and(|path| entries[at].key.path == path);
    let mut found = Vec::new();
    let mut exact = vec![false; entries.len()];
    for &at in postings
        .file_hash
        .get(&print.file_hash)
        .map_or(&[][..], Vec::as_slice)
    {
        let at = at as usize;
        if !is_own(at) && matches!(entries[at].print, Print::Midi(_)) {
            exact[at] = true;
            found.push(Found::exact(at, vec![SimilarReason::ByteIdentical]));
        }
    }
    for &at in postings
        .notes_hash
        .get(&print.notes_hash)
        .map_or(&[][..], Vec::as_slice)
    {
        let at = at as usize;
        let Print::Midi(candidate) = &entries[at].print else {
            continue;
        };
        if exact[at] || is_own(at) {
            continue;
        }
        exact[at] = true;
        let mut reasons = vec![SimilarReason::IdenticalNotes];
        if (candidate.bpm - print.bpm).abs() >= 0.5 {
            reasons.push(SimilarReason::Tempo {
                bpm: candidate.bpm.round(),
            });
        }
        found.push(Found::exact(at, reasons));
    }
    let onsets = print.merged.count_ones().max(1);
    for (at, entry) in entries.iter().enumerate() {
        let Print::Midi(candidate) = &entry.print else {
            continue;
        };
        if exact[at] || is_own(at) {
            continue;
        }
        // ⚠ Tier 0 for a loop: a groove with under half or over twice the onsets is not it.
        let theirs = candidate.merged.count_ones().max(1);
        if theirs * 5 < onsets * 2 || theirs * 2 > onsets * 5 {
            continue;
        }
        let rhythm = midi::compare(print, candidate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let score = (100.0 * rhythm.score).round().clamp(0.0, 99.0) as u8;
        if score < MIDI_THRESHOLD {
            continue;
        }
        let mut reasons = vec![SimilarReason::SameRhythm {
            matched: rhythm.matched,
            onsets: rhythm.onsets,
        }];
        if rhythm.rotated != 0 {
            reasons.push(SimilarReason::Rotated {
                steps: rhythm.rotated,
            });
        }
        match rhythm.scale {
            2 => reasons.push(SimilarReason::DoubleTime),
            -2 => reasons.push(SimilarReason::HalfTime),
            _ => {}
        }
        match rhythm.transposed {
            Some(0) => {}
            Some(semitones) => reasons.push(SimilarReason::Transposed { semitones }),
            None => reasons.push(SimilarReason::OtherNotes),
        }
        found.push(Found {
            entry: at,
            score,
            tier: SimilarTier::Rhythm,
            reasons,
            lag_ms: 0.0,
        });
    }
    found
}

// ─────────────────────────────────────────────────────────────────────────────
// The seam
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **One row of the panel's table** — a look-alike, its score and its reasons.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SimilarRow {
    /// Where it is (what the audition is asked for).
    pub path: String,
    /// Its file name.
    pub name: String,
    /// The folder it is in, by name.
    pub folder: String,
    /// A MIDI loop (`false`: a sound).
    pub midi: bool,
    /// 0…100.
    pub score: u8,
    /// Which tier answered.
    pub tier: SimilarTier,
    /// Why, measured.
    pub reasons: Vec<SimilarReason>,
    /// Its offset against the reference, in ms (what A+B lines the two up by).
    pub lag_ms: f32,
}

/// ⛔ **Why there are no rows** — said in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum SimilarRefusal {
    /// The reference is not in a folder the explorer knows.
    NotKnown,
    /// It could not be read.
    Unreadable,
    /// A sound that is silent all through.
    Silent,
    /// A loop with no notes.
    Empty,
}

impl From<Unprintable> for SimilarRefusal {
    fn from(why: Unprintable) -> Self {
        match why {
            Unprintable::Unreadable => Self::Unreadable,
            Unprintable::Silent => Self::Silent,
            Unprintable::Empty => Self::Empty,
        }
    }
}

/// ⛔⛔ **WHAT A SEARCH ANSWERS.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SimilarResults {
    /// The look-alikes, best first.
    pub rows: Vec<SimilarRow>,
    /// Why there are none, when the reference itself was refused.
    pub refused: Option<SimilarRefusal>,
    /// How many files the index held when it was searched.
    pub indexed: u32,
    /// How long the search took, in ms.
    pub took_ms: u32,
}

/// ⛔ **The rows for what a search found.**
#[must_use]
pub fn rows_of(index: &Index, found: &[Found]) -> Vec<SimilarRow> {
    found
        .iter()
        .filter_map(|f| {
            let entry = index.entries().get(f.entry)?;
            let path = Path::new(&entry.key.path);
            let name_of = |p: Option<&std::ffi::OsStr>| {
                p.map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            Some(SimilarRow {
                path: entry.key.path.clone(),
                name: name_of(path.file_name()),
                folder: name_of(path.parent().and_then(Path::file_name)),
                midi: matches!(entry.print, Print::Midi(_)),
                score: f.score,
                tier: f.tier,
                reasons: f.reasons.clone(),
                lag_ms: f.lag_ms,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_maps_its_floor_and_its_top() {
        assert_eq!(band(90, 99, 0.75, 0.75), 90);
        assert_eq!(band(90, 99, 1.0, 0.75), 99);
        assert_eq!(band(90, 99, 0.2, 0.75), 90, "below the floor is the floor");
    }

    #[test]
    fn the_spread_takes_the_gain_out() {
        let lifted = [3.0_f32, 3.0, 3.0, 3.0, 3.0];
        assert!(
            spread(|| lifted.iter().copied()) < 1e-6,
            "a constant is a gain"
        );
        let wobbly = [1.0_f32, -1.0, 1.0, -1.0];
        assert!((spread(|| wobbly.iter().copied()) - 1.0).abs() < 1e-6);
        assert!(
            spread(|| [1.0_f32, 2.0].iter().copied()).is_infinite(),
            "too few"
        );
    }

    /// An attack and a curved decay, in envelope steps.
    fn decay(frames: u16, tau: f32) -> Vec<u8> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        (0..frames)
            .map(|i| {
                if i < 3 {
                    150 + 30 * i as u8
                } else {
                    (230.0 * (-f32::from(i) / tau).exp()) as u8 + 20
                }
            })
            .collect()
    }

    #[test]
    fn a_gain_change_and_a_pad_are_invisible_to_the_envelope_distance() {
        let a = decay(80, 25.0);
        let quieter: Vec<u8> = a.iter().map(|v| v.saturating_sub(12)).collect();
        assert!(envelope_distance(&a, &quieter, 0) < 0.01);
        let later: Vec<u8> = std::iter::repeat_n(0, 10)
            .chain(a.iter().copied())
            .collect();
        assert_eq!(onset_aligned(&a, &later).map(|(_, lag)| lag), Some(10));
        assert!(
            envelope_distance(&a, &decay(80, 15.0), 0) > 3.0,
            "a faster decay is another sound"
        );
    }

    #[test]
    fn the_transformed_correlation_is_the_direct_one() {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let wave = |n: usize, k: f32| -> Vec<f32> {
            (0..n)
                .map(|i| (i as f32 * k).sin() + 0.3 * (i as f32 * 0.37).cos())
                .collect()
        };
        let (a, b) = (wave(100, 0.21), wave(160, 0.21));
        let fast = correlate(&a, &b);
        assert_eq!(fast.len(), 61);
        for (k, value) in fast.iter().enumerate() {
            let direct: f64 = a
                .iter()
                .enumerate()
                .map(|(n, x)| f64::from(*x) * f64::from(b[n + k]))
                .sum();
            assert!(
                (value - direct).abs() < 1e-3 * direct.abs().max(1.0),
                "lag {k}: {value} vs {direct}"
            );
        }
    }

    #[test]
    fn a_stretched_envelope_is_found_at_its_stretch() {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let a: Vec<u8> = (0..100_u16)
            .map(|i| (230.0 * (-f32::from(i) / 30.0).exp()) as u8)
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longer: Vec<u8> = (0..110_u16)
            .map(|i| (230.0 * (-f32::from(i) / 33.0).exp()) as u8)
            .collect();
        let (stretch, distance, _) = best_stretch(&a, &longer);
        assert!((stretch - 1.1).abs() < 0.03, "{stretch}");
        assert!(distance < 0.5, "{distance}");
    }

    /// A harmonic tone with its own partial levels, decaying.
    fn tone(hz: f64, seconds: f64, partials: &[f64]) -> audio::Analysis {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * f64::from(RATE)) as usize;
        let signal: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / f64::from(RATE);
                let mut s = 0.0;
                for (k, amp) in partials.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let k = (k + 1) as f64;
                    s += amp * (std::f64::consts::TAU * hz * k * t + 0.7 * k).sin();
                }
                #[allow(clippy::cast_possible_truncation)]
                let out = (0.2 * s * (-t / 0.3).exp()) as f32;
                out
            })
            .collect();
        audio::analyse(&signal).expect("a tone")
    }

    #[test]
    fn a_pitched_shape_is_found_slid_and_another_timbre_is_not() {
        // ⛔ 1.6 semitones up — a fraction of a band — is found within a sixteenth of it, close.
        let partials = [1.0, 0.5, 0.7, 0.2, 0.4, 0.1];
        let a = tone(110.0, 0.8, &partials);
        let up = tone(110.0 * 2_f64.powf(1.6 / 12.0), 0.8, &partials);
        let (a_shaped, up_shaped) = (Shaped::of(&a), Shaped::of(&up));
        let start = Placement {
            shift: 1.5,
            scale: 1.0,
            lag: 0.0,
        };
        let (placed, fit) = refine(&a_shaped, &up_shaped, start);
        assert!((placed.shift - 1.6).abs() <= 0.07, "{placed:?}");
        assert!(fit.distance < 1.0 && fit.coverage > 0.8, "{fit:?}");
        // ⛔ Unmoved, the very same sound is closer still; another timbre at that pitch is not.
        let same = shape_fit(&a_shaped, &a_shaped, Placement::STILL);
        assert!(same.distance < 0.01, "{same:?}");
        let other = tone(110.0, 0.8, &[1.0, 0.1, 0.2, 0.6, 0.05, 0.3]);
        let apart = shape_fit(&a_shaped, &Shaped::of(&other), Placement::STILL);
        assert!(apart.distance > 2.0, "{apart:?}");
    }
}
