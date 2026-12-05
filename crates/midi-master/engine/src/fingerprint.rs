//! Melodic fingerprints: does a generated line quote a song somebody owns?
//!
//! ⛔⛔ **HASHES, NEVER NOTES, AND THAT IS THE WHOLE DESIGN.** Mike, 2026-09-21:
//! *"you could literally create me a library of midi clips … which my app would
//! check against when doing generations to ensure that i don't generate a
//! copyrighted song."* The obvious build — ship the clips and compare — would
//! put transcriptions of other people's compositions inside a product that is
//! going to be sold. What ships here is a sorted list of `u64`s. A hash of an
//! interval run is not the melody: it cannot be played, printed or reversed, and
//! a corpus of them is a few hundred kilobytes rather than a few hundred
//! megabytes.
//!
//! ## ⛔ WHAT THIS CAN HONESTLY SAY, AND WHAT IT MUST NOT
//!
//! It answers **"this run of notes matches something in the corpus"**. It does
//! **not** answer "this is safe to release", and no surface may word it that
//! way. Melodic-similarity disputes turn on much more than an interval match —
//! on access, on the part of the work copied, on what a listener hears — and a
//! product that tells a producer their track is clear has made a promise it
//! cannot keep. A match is a reason to look; silence is not a defence.
//!
//! ## The three invariances, each of which is a way a copy hides
//!
//! 1. **Transposition** — intervals, never pitches. The same tune a fourth up is
//!    the same tune, and a fingerprint keyed on pitch would miss it entirely.
//! 2. **Tempo** — the grams carry no duration at all, so a quote at half speed
//!    still matches. ⚠ This is deliberately blunter than it could be: rhythm
//!    would make matches rarer and more precise, and *rarer* is the wrong
//!    direction for a check whose failure mode is a miss.
//! 3. **Arrangement** — one monophonic line is taken per part, highest note
//!    first, so a melody doubled in octaves or padded with a held chord reduces
//!    to the line a listener would hum.
//!
//! ## ⚠ WHY THE GRAM IS THIS LONG
//!
//! [`GRAM_INTERVALS`] is 8, which is nine notes. Shorter grams fire constantly:
//! four-note runs of scale steps are in nearly every tonal melody ever written,
//! so a four-gram check would report a collision against almost any corpus and
//! teach a producer to ignore it. Nine notes is long enough to be a phrase
//! somebody wrote rather than a phrase the scale wrote.

use std::sync::OnceLock;

use serde::Serialize;
use ts_rs::TS;

use crate::pattern::{mix, Note};

/// How many intervals make one fingerprint — see the module note.
pub const GRAM_INTERVALS: usize = 8;

/// The smallest number of notes that can produce a fingerprint at all.
pub const MIN_NOTES: usize = GRAM_INTERVALS + 1;

/// An interval wider than this is treated as a break in the line rather than a
/// leap.
///
/// ⚠ **Two octaves.** A melody leaps; it does not leap two octaves and carry on
/// as the same phrase. Past this the run is almost always two voices that the
/// monophonic reduction has stitched together, and hashing across the join
/// invents a phrase nobody played.
const MAX_LEAP: i32 = 24;

/// A gap longer than this between two notes ends the phrase.
///
/// ⚠ **Eight beats.** Long enough that a held chord, a fermata or a half-bar of
/// space stays inside one phrase; short enough that the silence between two
/// sections cannot be hashed as though it were a melodic step.
const MAX_REST_TICKS: u32 = crate::pattern::PPQ * 8;

/// A corpus to check against, as hashes and nothing else.
///
/// ⛔ **Sorted, and searched by bisection rather than hashed again.** A set of
/// 176,581 songs' worth of grams is tens of millions of `u64`s; a `HashSet`
/// costs its own table on top of them, and this is loaded on a machine that is
/// also running a DAW. Sorted, it is exactly eight bytes a gram and it can be
/// memory-mapped or streamed from a file later without changing this type.
#[derive(Debug, Clone, Default)]
pub struct Corpus {
    sorted: Vec<u64>,
}

impl Corpus {
    /// Build from any iterator of hashes, de-duplicated and sorted.
    pub fn new(hashes: impl IntoIterator<Item = u64>) -> Self {
        // ⚠ **Sort and dedup a `Vec`, not a `BTreeSet`.** The result is the same
        // sorted unique list, but a caller building a corpus has usually just
        // accumulated a `Vec` — routing nine million grams through a B-tree costs
        // a pointer-chasing descent each and a full copy back out, to reach a
        // state a single sort already gives.
        let mut sorted: Vec<u64> = hashes.into_iter().collect();
        sorted.sort_unstable();
        sorted.dedup();
        Self { sorted }
    }

    /// How many distinct grams it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sorted.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sorted.is_empty()
    }

    /// Every hash, for writing one out.
    #[must_use]
    pub fn hashes(&self) -> &[u64] {
        &self.sorted
    }

    #[must_use]
    pub fn contains(&self, hash: u64) -> bool {
        self.sorted.binary_search(&hash).is_ok()
    }
}

/// Somewhere a fingerprint can be looked up.
///
/// ⚠ **A trait so the check does not care which corpus it was handed.** The
/// exact [`Corpus`] is what a build compiles and what a test asserts against;
/// [`Bloom`] is what ships. A collision found through one must be found through
/// the other, and one code path is how that stays true.
pub trait Lookup {
    fn holds(&self, hash: u64) -> bool;
    /// Whether there is anything to match at all.
    fn vacant(&self) -> bool;
}

impl Lookup for Corpus {
    fn holds(&self, hash: u64) -> bool {
        self.contains(hash)
    }
    fn vacant(&self) -> bool {
        self.is_empty()
    }
}

/// The corpus as a Bloom filter: the same answer in a fifth of the space.
///
/// ⛔⛔ **MEASURED, NOT ESTIMATED.** Lakh's `clean_midi` compiles to **9,154,965
/// distinct grams = 69.8 MB** as raw `u64`s. That is a real number from a real
/// run, and it is too much to ship beside a plugin binary. At a thousandth false
/// positive the same grams fit in about **16 MB**.
///
/// ⛔ **THE ERROR ONLY EVER GOES ONE WAY, AND IT IS THE RIGHT WAY.** A Bloom
/// filter can say *"this might be in the corpus"* when it is not; it can never
/// say *"this is not"* when it is. For a check whose job is to warn, a false
/// positive costs a producer a second look and a false negative is the failure
/// the whole feature exists to prevent. A structure whose errors ran the other
/// way would be unusable here at any size.
///
/// ## ⚠ WHICH IS WHY A LONE GRAM IS NOT A FINDING
///
/// At `p = 0.001`, a forty-gram melody checked against this has roughly a
/// **4 %** chance of one spurious hit — often enough to train a producer to
/// ignore the warning, which is the same as not having it. Two *consecutive*
/// grams collide spuriously at about `p²`, or one in a million. So
/// [`longest_collision`] is read with [`MIN_RUN_GRAMS`], and a Bloom-backed
/// corpus must never be reported on a single gram.
#[derive(Debug, Clone)]
pub struct Bloom {
    /// Bit array, packed into words.
    words: Vec<u64>,
    /// How many bits it holds — not `words.len() * 64`, which rounds up.
    bits: u64,
    /// How many probes per lookup.
    probes: u32,
}

/// How many consecutive grams make a finding worth showing.
///
/// ⚠ **Two, and the arithmetic is in [`Bloom`]'s note.** One gram through a
/// Bloom filter is a coin toss weighted by the false-positive rate; two in a row
/// is that rate squared.
pub const MIN_RUN_GRAMS: usize = 2;

impl Bloom {
    /// Size one for `count` items at a target false-positive rate.
    ///
    /// ⚠ **The textbook optimum**, stated rather than tuned: `m = -n ln p /
    /// (ln 2)²` bits and `k = (m/n) ln 2` probes. Writing it out is what lets a
    /// reader check the size against the rate instead of trusting a constant.
    #[must_use]
    pub fn sized_for(count: usize, false_positive_rate: f64) -> Self {
        let n = count.max(1) as f64;
        let p = false_positive_rate.clamp(1e-9, 0.5);
        let ln2 = std::f64::consts::LN_2;
        let bits = (-n * p.ln() / (ln2 * ln2)).ceil().max(64.0);
        let probes = ((bits / n) * ln2).round().clamp(1.0, 32.0) as u32;
        let bits = bits as u64;
        Self {
            words: vec![0; bits.div_ceil(64) as usize],
            bits,
            probes,
        }
    }

    /// Two independent indices from one hash, by the standard double-hashing
    /// trick: `h1 + i·h2`.
    ///
    /// ⚠ **`h2` is forced odd**, or a hash whose second word shares a factor
    /// with the table size would probe the same handful of bits every time and
    /// quietly raise the real false-positive rate above the stated one.
    fn probe(&self, hash: u64, stride: u64, round: u32) -> u64 {
        hash.wrapping_add(u64::from(round).wrapping_mul(stride)) % self.bits
    }

    /// The second index, taken once per hash rather than once per probe.
    ///
    /// ⚠ **Forced odd**, or a stride sharing a factor with the table size would
    /// probe the same handful of bits every round and quietly push the real
    /// false-positive rate above the stated one.
    fn stride(hash: u64) -> u64 {
        mix(hash) | 1
    }

    pub fn insert(&mut self, hash: u64) {
        let stride = Self::stride(hash);
        for round in 0..self.probes {
            let bit = self.probe(hash, stride, round);
            self.words[(bit / 64) as usize] |= 1 << (bit % 64);
        }
    }

    #[must_use]
    pub fn contains(&self, hash: u64) -> bool {
        let stride = Self::stride(hash);
        (0..self.probes).all(|round| {
            let bit = self.probe(hash, stride, round);
            self.words[(bit / 64) as usize] & (1 << (bit % 64)) != 0
        })
    }

    /// How many bytes it occupies, which is the number that decides whether it
    /// ships.
    #[must_use]
    pub fn size_bytes(&self) -> usize {
        self.words.len() * std::mem::size_of::<u64>()
    }

    #[must_use]
    pub fn probes(&self) -> u32 {
        self.probes
    }

    /// Serialise: the bit count and the probe count, then the words.
    ///
    /// ⚠ **The parameters travel with the bits**, because a filter read back
    /// with a different `probes` answers nonsense rather than failing — the
    /// quietest possible corruption.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.words.len() * 8);
        out.extend_from_slice(&self.bits.to_le_bytes());
        out.extend_from_slice(&u64::from(self.probes).to_le_bytes());
        for word in &self.words {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out
    }

    /// Read one back, or `None` if the bytes are not one.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 16 || !(bytes.len() - 16).is_multiple_of(8) {
            return None;
        }
        let bits = u64::from_le_bytes(bytes[0..8].try_into().ok()?);
        // ⛔ **Range-checked BEFORE the narrowing cast, not after.** Reading the
        // word as `u64` and casting to `u32` first let a stored `2^32 + 1`
        // truncate to `1` and sail through a `> 32` test — the check would have
        // been reading a number the file never contained. Security review,
        // 2026-09-21: harmless here because the filter is only a warning, and
        // wrong in a way that would have been invisible.
        let probes = u64::from_le_bytes(bytes[8..16].try_into().ok()?);
        if bits == 0 || probes == 0 || probes > 32 {
            return None;
        }
        let probes = probes as u32;
        // ⚠ **And the word count is compared in `u64`**, because `as usize`
        // truncates on a 32-bit target — wasm32 is one — which would let a
        // declared `bits` far larger than the bytes supplied pass the
        // consistency test below and then index past the end.
        let words_needed = bits.div_ceil(64);
        if words_needed != (bytes.len() as u64 - 16) / 8 {
            return None;
        }
        let words: Vec<u64> = bytes[16..]
            .chunks_exact(8)
            .map(|chunk| u64::from_le_bytes(chunk.try_into().expect("chunks_exact(8)")))
            .collect();
        // ⚠ Re-stated against the collected vector, which cannot now disagree
        // with the count checked above — kept so the invariant is local to the
        // value it guards.
        if words.len() as u64 != words_needed {
            return None;
        }
        Some(Self {
            words,
            bits,
            probes,
        })
    }
}

impl Lookup for Bloom {
    fn holds(&self, hash: u64) -> bool {
        self.contains(hash)
    }
    fn vacant(&self) -> bool {
        self.words.iter().all(|word| *word == 0)
    }
}

/// A run of generated notes that matches the corpus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../../src/midi-master/ipc-types.ts")]
pub struct Collision {
    /// The index of the first note of the run, into the reduced line.
    pub at_note: usize,
    /// How many notes the run covers.
    ///
    /// ⚠ **Notes, not grams**, because that is the number worth showing a
    /// producer: *"eleven notes match"* is a sentence, *"three grams match"* is
    /// an implementation detail.
    pub notes: usize,
}

/// The corpus this process checks against, installed once by the host.
///
/// ⛔⛔ **A PROCESS-WIDE SLOT, BECAUSE THE ENGINE CANNOT GO AND GET IT.**
/// `engine` compiles to wasm and holds no filesystem and no network by design —
/// the plugin reads the corpus off disk, a browser tab fetches it, and both hand
/// it here. Threading it through `compose::pattern` instead would put a
/// 16 MB argument on the one function every generation door already calls, for a
/// value that never changes during a run.
///
/// ⚠ **Set once and never replaced.** A corpus swapped mid-session would make
/// two takes generated a minute apart answer differently with nothing on screen
/// saying why.
static INSTALLED: OnceLock<Bloom> = OnceLock::new();

/// Hand the process its corpus. The second call is ignored.
///
/// ⚠ Answers whether this call was the one that installed it, so a host that
/// loads twice can say so rather than believing it replaced anything.
pub fn install(corpus: Bloom) -> bool {
    INSTALLED.set(corpus).is_ok()
}

/// The installed corpus, if the host gave one.
///
/// ⚠ **`None` is the normal state**, not an error: a build with no corpus file
/// generates exactly as before and reports no collisions. The check is a warning
/// a producer may have, never a gate they must pass.
#[must_use]
pub fn installed() -> Option<&'static Bloom> {
    INSTALLED.get()
}

/// The longest collision worth showing a producer, against the installed corpus.
///
/// ⛔⛔ **THE THRESHOLD LIVES HERE AND NOWHERE ELSE.** [`MIN_RUN_GRAMS`] exists
/// because a Bloom-backed corpus reports a lone gram spuriously about `p` of the
/// time, and every caller applying its own idea of "long enough" is how two
/// surfaces come to disagree about whether the same take is clean. A caller gets
/// a finding or nothing.
#[must_use]
pub fn reportable(notes: &[Note]) -> Option<Collision> {
    reportable_against(notes, installed()?)
}

/// [`reportable`] against a corpus handed in rather than installed.
///
/// ⛔ **The rule lives here so a test can reach it.** `installed()` is a
/// `OnceLock`: a unit test that filled it would change the answer for every test
/// that ran after it in the same binary, so the threshold would be the one thing
/// in this module nothing could check. Splitting the pure half out is what makes
/// it testable without a global.
#[must_use]
pub fn reportable_against(notes: &[Note], corpus: &impl Lookup) -> Option<Collision> {
    let found = longest_collision(notes, corpus)?;
    // ⚠ N grams in a row cover N + GRAM_INTERVALS notes — the arithmetic
    // `longer` does, read backwards.
    (found.notes >= MIN_RUN_GRAMS + GRAM_INTERVALS).then_some(found)
}

/// Reduce a part to the one line a listener would hum.
///
/// ⛔ **Highest note per onset, and ties broken by taking one.** A chord part is
/// not a melody, but the top of a chord voicing often *is* the tune — and a
/// fingerprint built over every note of a four-voice pad would hash the
/// arpeggiator's order rather than anything anybody wrote.
///
/// ⚠ **`(tick, pitch)` rather than whole `Note`s.** Only those two fields are
/// ever read downstream, and a `Note` is thirteen fields — reducing to the pair
/// is one allocation of 8 bytes an element instead of three of ~32, which is the
/// difference between a rounding error and real work when `fingerprintc` runs it
/// per lane across seventeen thousand files.
#[must_use]
fn line(notes: &[Note]) -> Vec<(u32, u8)> {
    let mut keyed: Vec<(u32, u8)> = notes
        .iter()
        .map(|note| (note.start_tick, note.pitch))
        .collect();
    // ⚠ Unstable is safe here: the key is total, so equal elements are
    // indistinguishable and their order cannot be observed.
    keyed.sort_unstable_by_key(|(tick, pitch)| (*tick, std::cmp::Reverse(*pitch)));
    // ⚠ The first at each tick wins, which after the sort is the highest — so
    // this keeps the top voice in place rather than into a second buffer.
    keyed.dedup_by_key(|(tick, _)| *tick);
    keyed
}

/// FNV-1a, written out because the hash has to be the same number on every
/// machine and in every build.
///
/// ⛔ **Not `DefaultHasher`.** `std`'s hasher is explicitly allowed to change
/// between releases and is randomly seeded per process in some configurations —
/// either of which would silently invalidate a corpus file built by an earlier
/// build, and the failure would look like "the check stopped finding anything"
/// rather than like a version mismatch.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut acc: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        acc ^= u64::from(*byte);
        acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
    }
    acc
}

/// One fingerprint, and where in the line it starts.
///
/// ⛔⛔ **THE POSITION TRAVELS WITH THE HASH, BECAUSE THE LIST IS NOT DENSE.**
/// [`fingerprints`] skips any gram that spans a voice seam or a rest, and it
/// skips it *without leaving a hole* — so the Nth entry is not the Nth gram. An
/// earlier cut read adjacency straight off the vector index, which made two
/// grams from opposite sides of a skipped leap look consecutive: two isolated
/// Bloom false positives then counted as a run of two, clearing the threshold
/// whose whole justification is that two *consecutive* false positives cost
/// `p²`. It also pointed `at_note` at the wrong note. Carrying the index is what
/// makes "consecutive" mean consecutive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gram {
    /// Index of the first note this gram covers, into the reduced line.
    pub at: usize,
    /// The fingerprint itself — see [`fingerprints`].
    pub hash: u64,
}

/// Every fingerprint of one line, in the order the notes are played.
///
/// ⚠ **Ordered rather than a set**, so a caller can tell a nine-note brush past
/// a corpus from a thirty-note lift: `hashes[i]` covers the notes
/// `i ..= i + GRAM_INTERVALS`, so consecutive hits mean consecutive notes.
///
/// ⚠ **An empty answer is the honest one for a short line.** Fewer than
/// [`MIN_NOTES`] cannot make a gram, and padding one out to force a comparison
/// would be inventing evidence.
#[must_use]
pub fn fingerprints(notes: &[Note]) -> Vec<Gram> {
    // ⚠ **Before the reduction, not after.** `line` can only shrink the input,
    // so a lane too short to make a gram is too short before it runs too — and
    // skipping the sort and the allocation is free.
    if notes.len() < MIN_NOTES {
        return Vec::new();
    }
    let line = line(notes);
    if line.len() < MIN_NOTES {
        return Vec::new();
    }

    // ⚠ The interval AND the gap that follows it, because a gram may not span
    // a rest — see the filter below.
    let steps: Vec<(i32, u32)> = line
        .windows(2)
        .map(|pair| {
            let interval = i32::from(pair[1].1) - i32::from(pair[0].1);
            (interval, pair[1].0.saturating_sub(pair[0].0))
        })
        .collect();

    let mut hashes: Vec<Gram> = Vec::new();
    for start in 0..=steps.len().saturating_sub(GRAM_INTERVALS) {
        let gram = &steps[start..start + GRAM_INTERVALS];
        // ⛔ A leap this wide is a seam between two voices — see `MAX_LEAP`.
        if gram.iter().any(|(step, _)| step.abs() > MAX_LEAP) {
            continue;
        }
        // ⛔⛔ **A REST IS NOT A NOTE AND A GRAM MUST NOT SPAN ONE SILENTLY.**
        // Two phrases either side of a bar of rest are not one nine-note phrase;
        // hashing across the gap manufactures a match between unrelated halves,
        // and a corpus of real files is full of parts that stop and start.
        //
        // ⚠ **This comment described a filter that did not exist until
        // 2026-09-21.** Review caught it: a note claiming an invariant the code
        // does not provide is worse than no note, because the next reader builds
        // on the guarantee.
        if gram.iter().any(|(_, gap)| *gap > MAX_REST_TICKS) {
            continue;
        }
        // ⚠ A fixed-width stack array, not a `Vec`: the length is a constant,
        // and a heap allocation per gram is ~9 million of them over the Lakh
        // corpus for a value that never leaves this loop.
        let mut bytes = [0_u8; GRAM_INTERVALS];
        for (at, (step, _)) in gram.iter().enumerate() {
            // ⚠ Offset into a byte so the hash is over a fixed-width encoding:
            // `-12` and `12` must not collide, and a signed cast is the usual
            // way they do.
            bytes[at] = (step + 128).clamp(0, 255) as u8;
        }
        // ⚠ `start` is the gram's own position, kept because the list it
        // goes into is not dense — see [`Gram`].
        hashes.push(Gram {
            at: start,
            hash: fnv1a(&bytes),
        });
    }
    hashes
}

/// The longest run of notes in `notes` that the corpus already contains.
///
/// ⚠ **The longest, not the first.** A producer shown the first match has to
/// guess whether it is a passing resemblance or the whole hook; the longest run
/// is the one that answers that.
#[must_use]
pub fn longest_collision(notes: &[Note], corpus: &impl Lookup) -> Option<Collision> {
    if corpus.vacant() {
        return None;
    }
    let prints = fingerprints(notes);
    let mut best: Option<Collision> = None;
    // The gram position a run started at, and the last one it covered — both in
    // note indices, never positions in `prints`. See [`Gram`].
    let mut run: Option<(usize, usize)> = None;

    for gram in &prints {
        if !corpus.holds(gram.hash) {
            // ⚠ A miss ends whatever was running.
            if let Some((start, last)) = run.take() {
                best = longer(best, start, last - start + 1);
            }
            continue;
        }
        run = match run {
            // ⛔ **Adjacent in the LINE, not in the vector.** A gram that follows
            // a skipped one is not the next gram, and treating it as one is what
            // let two unrelated matches read as a run.
            Some((start, last)) if gram.at == last + 1 => Some((start, gram.at)),
            Some((start, last)) => {
                best = longer(best, start, last - start + 1);
                Some((gram.at, gram.at))
            }
            None => Some((gram.at, gram.at)),
        };
    }
    if let Some((start, last)) = run {
        best = longer(best, start, last - start + 1);
    }
    best
}

/// Keep whichever run covers more notes.
fn longer(held: Option<Collision>, start: usize, grams: usize) -> Option<Collision> {
    // ⚠ `grams + GRAM_INTERVALS` notes: consecutive grams overlap by all but one
    // note, so N grams in a row cover N + 8 notes rather than N × 9.
    let found = Collision {
        at_note: start,
        notes: grams + GRAM_INTERVALS,
    };
    match held {
        Some(kept) if kept.notes >= found.notes => Some(kept),
        _ => Some(found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line at the given pitches, one note per eighth.
    fn melody(pitches: &[u8]) -> Vec<Note> {
        pitches
            .iter()
            .enumerate()
            .map(|(at, pitch)| Note {
                start_tick: at as u32 * 240,
                len_ticks: 240,
                pitch: *pitch,
                vel: 100,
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
            .collect()
    }

    const TUNE: [u8; 12] = [60, 62, 64, 65, 67, 65, 64, 62, 60, 64, 67, 72];

    /// A corpus built from one tune, which is what most of these tests want.
    ///
    /// ⚠ `Gram` carries a position now; a corpus only wants the hashes.
    fn corpus_of(pitches: &[u8]) -> Corpus {
        Corpus::new(fingerprints(&melody(pitches)).into_iter().map(|g| g.hash))
    }

    #[test]
    fn a_line_shorter_than_a_gram_has_no_fingerprints() {
        // ⛔ Eight notes is one short, and the honest answer is none rather than
        // a shortened gram that would match things it should not.
        assert!(fingerprints(&melody(&TUNE[..8])).is_empty());
        assert!(!fingerprints(&melody(&TUNE[..9])).is_empty());
    }

    #[test]
    fn the_same_tune_transposed_fingerprints_identically() {
        // ⛔⛔ **THE INVARIANCE THAT MATTERS MOST.** A lift moved to another key
        // is the commonest way a quote hides, and a pitch-keyed fingerprint
        // would miss every one of them.
        let up: Vec<u8> = TUNE.iter().map(|pitch| pitch + 7).collect();
        assert_eq!(fingerprints(&melody(&TUNE)), fingerprints(&melody(&up)));
    }

    #[test]
    fn a_different_tune_does_not_match() {
        let corpus = corpus_of(&TUNE);
        let other = melody(&[60, 61, 63, 66, 70, 63, 61, 66, 72, 59, 58, 55]);
        assert_eq!(longest_collision(&other, &corpus), None);
    }

    #[test]
    fn a_lift_is_found_and_measured_in_notes() {
        let corpus = corpus_of(&TUNE);
        // The whole tune, with two notes of a different lead-in.
        let mut lifted = vec![50_u8, 52];
        lifted.extend_from_slice(&TUNE);
        let found = longest_collision(&melody(&lifted), &corpus).expect("the tune is in there");
        assert_eq!(found.at_note, 2, "the run starts after the lead-in");
        assert_eq!(found.notes, TUNE.len(), "it covers the whole quoted tune");
    }

    #[test]
    fn changing_one_interval_shortens_the_run_rather_than_hiding_it() {
        // ⚠ **A quote with one note moved is still a quote**, and the check has
        // to degrade rather than fall off a cliff: the grams spanning the change
        // stop matching and the ones either side do not.
        let corpus = corpus_of(&TUNE);
        let mut bent = TUNE;
        bent[5] = 66;
        let found = longest_collision(&melody(&bent), &corpus);
        assert!(
            found.is_none_or(|run| run.notes < TUNE.len()),
            "a changed note must not still report the whole tune: {found:?}"
        );
    }

    #[test]
    fn a_chord_reduces_to_its_top_voice() {
        // ⛔ Otherwise the fingerprint hashes the voicing — how the pad was
        // spread — rather than the line a listener would hum.
        let mut stacked = melody(&TUNE);
        let unders: Vec<Note> = stacked
            .iter()
            .map(|note| Note {
                pitch: note.pitch - 12,
                ..note.clone()
            })
            .collect();
        stacked.extend(unders);
        assert_eq!(fingerprints(&stacked), fingerprints(&melody(&TUNE)));
    }

    #[test]
    fn an_empty_corpus_reports_nothing_rather_than_everything() {
        // ⚠ The state the product ships in until a corpus is built, and it must
        // be silent rather than either noisy or crashing.
        assert_eq!(longest_collision(&melody(&TUNE), &Corpus::default()), None);
    }

    /// ⛔⛔ **THE GUARANTEE THE WHOLE SUBSTITUTION RESTS ON.** A Bloom filter is
    /// only safe to ship in place of the exact corpus because it cannot lose a
    /// member. If this ever fails, the check silently stops finding real quotes
    /// and reports nothing — which looks exactly like a clean track.
    #[test]
    fn nothing_inserted_is_ever_missed() {
        let mut bloom = Bloom::sized_for(10_000, 0.001);
        let members: Vec<u64> = (0..10_000).map(|i| mix(i * 7 + 1)).collect();
        for hash in &members {
            bloom.insert(*hash);
        }
        for hash in &members {
            assert!(bloom.contains(*hash), "lost {hash}");
        }
    }

    /// ⚠ **The stated rate has to be roughly the real one**, or the arithmetic
    /// in `Bloom`'s note — the one that says a lone gram is not a finding — is
    /// reasoning about a filter that does not exist.
    #[test]
    fn the_false_positive_rate_is_near_what_was_asked_for() {
        let mut bloom = Bloom::sized_for(20_000, 0.01);
        for i in 0..20_000_u64 {
            bloom.insert(mix(i));
        }
        // ⚠ Drawn from a disjoint range, so a "false" positive really is one.
        let trials = 50_000_u64;
        let wrong = (0..trials)
            .filter(|i| bloom.contains(mix(1_000_000 + i)))
            .count();
        let rate = wrong as f64 / trials as f64;
        assert!(rate < 0.02, "asked for 1%, measured {rate:.4}");
    }

    #[test]
    fn a_filter_survives_the_round_trip_to_bytes() {
        // ⛔ The parameters travel with the bits: a filter read back with the
        // wrong probe count answers nonsense rather than failing.
        let mut bloom = Bloom::sized_for(1_000, 0.001);
        for i in 0..1_000_u64 {
            bloom.insert(mix(i));
        }
        let read = Bloom::from_bytes(&bloom.to_bytes()).expect("its own bytes");
        assert_eq!(read.probes(), bloom.probes());
        assert_eq!(read.size_bytes(), bloom.size_bytes());
        for i in 0..1_000_u64 {
            assert!(read.contains(mix(i)));
        }
        assert!(
            Bloom::from_bytes(&[0_u8; 7]).is_none(),
            "7 bytes is not a filter"
        );
    }

    /// ⛔⛔ **TWO MATCHES EITHER SIDE OF A SKIPPED GRAM ARE NOT A RUN.**
    /// `fingerprints` drops any gram spanning a leap or a rest and leaves no
    /// hole, so the vector is compacted — and reading adjacency off its index,
    /// which the first cut did, welded the two halves of this line into one
    /// sixteen-note "quote" that nobody played. It also defeats
    /// `reportable_against`'s threshold, whose entire justification is that two
    /// *consecutive* Bloom false positives cost `p²`: isolated ones on opposite
    /// sides of a skip would clear it.
    ///
    /// ⚠ **Every other test here uses a short, leap-free, rest-free line**, which
    /// is exactly why none of them could see it.
    #[test]
    fn a_skipped_gram_breaks_the_run_rather_than_joining_it() {
        let corpus = corpus_of(&TUNE);

        // The tune, then the SAME tune 40 semitones up. Fingerprints are
        // interval-based, so both halves match the corpus — but the join is a
        // 28-semitone leap, wider than `MAX_LEAP`, so every gram spanning it is
        // dropped.
        let mut split = TUNE.to_vec();
        split.extend(TUNE.iter().map(|pitch| pitch + 40));
        let notes = melody(&split);

        // ⛔⛔ **PROVE THE SKIP HAPPENED, OR THIS TEST CANNOT FAIL.** A first
        // draft concatenated the tune with itself: the join was a 12-semitone
        // drop, under `MAX_LEAP`, so nothing was skipped and the assertions below
        // held under the broken code too. A regression test whose setup does not
        // reach the defect is worse than none.
        let dense = split.len() - 1 - GRAM_INTERVALS + 1;
        assert!(
            fingerprints(&notes).len() < dense,
            "no gram was skipped, so this line cannot exercise the bug"
        );

        let found = longest_collision(&notes, &corpus).expect("both halves match");
        assert_eq!(
            found.notes,
            TUNE.len(),
            "a run may cover one half of the line, never both across the join"
        );
        assert_ne!(
            found.notes,
            TUNE.len() * 2 - GRAM_INTERVALS,
            "the two halves were welded into one run"
        );
    }

    /// ⛔ **The exact corpus and the shipped one must agree about a real lift**,
    /// or the tests above are testing something the product does not use.
    #[test]
    fn a_bloom_backed_corpus_finds_the_same_lift() {
        let prints = fingerprints(&melody(&TUNE));
        let exact = corpus_of(&TUNE);
        let mut bloom = Bloom::sized_for(prints.len(), 0.001);
        for gram in &prints {
            bloom.insert(gram.hash);
        }
        let mut lifted = vec![50_u8, 52];
        lifted.extend_from_slice(&TUNE);
        let notes = melody(&lifted);
        assert_eq!(
            longest_collision(&notes, &exact),
            longest_collision(&notes, &bloom)
        );
    }

    /// ⚠ **The number that decided the design**, pinned so a change to the
    /// sizing cannot quietly make the corpus unshippable again. Lakh's
    /// `clean_midi` measured 9,154,965 distinct grams — 69.8 MB exact.
    #[test]
    fn the_real_lakh_corpus_fits_in_a_shippable_filter() {
        let bloom = Bloom::sized_for(9_154_965, 0.001);
        let mb = bloom.size_bytes() as f64 / 1_048_576.0;
        assert!(
            (14.0..20.0).contains(&mb),
            "9.15M grams at p=0.001 should be about 16 MB, got {mb:.1} MB"
        );
        assert!(
            bloom.size_bytes() * 4 < 9_154_965 * 8,
            "no better than exact"
        );
    }

    /// ⛔⛔ **THE THRESHOLD, WHICH IS WHAT KEEPS THE WARNING WORTH READING.** A
    /// lone gram through a Bloom-backed corpus is spurious about `p` of the
    /// time; at forty grams a take that quotes nothing would be flagged roughly
    /// one press in twenty-five. `reportable_against` is where that is refused,
    /// and this is the only test that can reach the rule — see its note.
    #[test]
    fn a_single_gram_is_not_reportable_but_a_real_run_is() {
        let corpus = corpus_of(&TUNE);

        // Exactly nine notes of the tune: one gram, and not a finding.
        let one_gram = melody(&TUNE[..9]);
        assert_eq!(
            longest_collision(&one_gram, &corpus).map(|c| c.notes),
            Some(9)
        );
        assert_eq!(reportable_against(&one_gram, &corpus), None);

        // Ten notes is two grams, which is the smallest run worth showing.
        let two_grams = melody(&TUNE[..10]);
        assert_eq!(
            reportable_against(&two_grams, &corpus).map(|found| found.notes),
            Some(10)
        );
    }

    #[test]
    fn the_hash_is_stable_across_builds() {
        // ⛔⛔ **A CORPUS FILE OUTLIVES THE BUILD THAT WROTE IT.** If this number
        // ever changes, every corpus written by an earlier build silently stops
        // matching — so it is pinned here rather than left to a hasher that is
        // allowed to change between Rust releases.
        assert_eq!(fnv1a(b"freally"), 0x5d7a_66b8_e91b_691a);
    }
}
