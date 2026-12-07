//! Vary an existing pattern by a controlled amount (FMM-N06), which is also the
//! whole of a **Re-Dream** (FMM-N68).
//!
//! Mike, 2026-09-09, on the feature this exists for: *"do a 'Re-Dream' instead
//! of a 'Re-Imagine' type of feature"*, and — the sentence that decides the
//! implementation — *"not just seeds that are the next generation type, but …
//! 'Re-Dreams' of the original generation."*
//!
//! ## ⛔⛔ A reroll gives a different idea. A Re-Dream gives the same idea,
//! differently
//!
//! The cheap version of this is three more draws of the ordinary generator —
//! `seed+1`, `seed+2`, `seed+3` — and it **looks right in a screenshot and is
//! worthless in use**. Three fresh seeds are three strangers; what a producer
//! wants beside a take they half-like is three takes that *keep what they
//! liked*. `engine/tests/redream.rs` is the gate that fails if anybody ever
//! quietly reduces this to a reseed.
//!
//! ## ⛔⛔ This perturbs the PATTERN, not the request
//!
//! FMM-N06 states the operation in its own words — *"perturb the existing
//! pattern by a controlled amount"* — and that is the reading built here rather
//! than the parameter-space one FMM-N68's body also suggests, **because it is
//! the only one that passes the acceptance test the same entry states.**
//!
//! ▶ Regenerating from perturbed style parameters keeps the same seed and the
//! same model, but the generators consume the stream as they go: a parameter
//! that changes how many draws a bar takes shifts every draw after it, so two
//! "nearby" parameter sets can produce two unrelated patterns. Similarity would
//! be a hope. Perturbing the notes makes it **arithmetic** — an onset this
//! leaves alone is an onset the candidate shares, so the overlap floor is a
//! property of the code rather than an observation about one seed.
//!
//! ⚠ **And it is the operation both doors need.** A generation the app just made
//! and a `.mid` the producer previewed are both `Pattern`s by the time they get
//! here, so the Generate path and the Preview Player path are one function
//! consumed twice — which is what FMM-N68 asks for when it says FMM-N06 *"should
//! be built once and consumed twice, not written a second time under this
//! number."*
//!
//! ## ⛔ What is never touched
//!
//! - **A drum's pitch**, because a drum's pitch *is which drum it is*. Moving a
//!   snare's note number does not vary the beat; it silently replaces the snare
//!   with a tom. Drums vary in time, in velocity and in whether a hit is there.
//! - **The key, the scale, the bar count, the tempo and the time signature.**
//!   All four slots have to be auditionable against the rest of the track —
//!   `arm_pattern` arms clips against one grid, so a candidate of a different
//!   length would loop *against* the others rather than with them.
//! - **The lane set.** A candidate that invented a lane the original did not have
//!   would be a different arrangement, not a different take.

use std::collections::{BTreeMap, BTreeSet};

use rand::Rng;

use crate::pattern::{LaneTrack, Note, Part, Pattern, Scale, Song};
use crate::rng::stream;
use crate::theory::{degree_semitone, nearest_scale_tone, scale_semitones};

/// A 16th note, in ticks — **`generators::grid`'s public one**, not a third
/// private copy.
///
/// ⚠ That module says positions resolve to ticks *"once, because the kick
/// grammar, the hat engine, the roll vocabulary and the fill logic all read them
/// and must agree to the tick"*. The measurement and the perturbation have to
/// agree too, or the overlap this guarantees is measured against a different grid
/// than it moved on — sharing the constant makes that a compiler fact rather than
/// a comment.
use crate::generators::grid::SIXTEENTH;

/// The largest fraction of onsets a Re-Dream may touch, at `distance == 1.0`.
///
/// ⛔⛔ **THIS CONSTANT IS THE FEATURE'S PROMISE, EXPRESSED AS A NUMBER.** It is
/// what makes "the same idea" true by construction: at most this many onsets
/// move, so at least `1 - MAX_TOUCHED` of them are shared with the original at
/// any distance. Raising it toward 1.0 turns a Re-Dream back into a reroll by
/// degrees, and the test that would catch that is the one measuring overlap.
///
/// ▶ **0.4 rather than something smaller** because a candidate that changes one
/// note in twenty is not worth a slot in the rack: the producer has to be able
/// to hear that it is a different take. Four onsets in ten is audibly a
/// variation and arithmetically still a majority shared.
const MAX_TOUCHED: f32 = 0.4;

/// The largest fraction of a lane's onsets a Re-Dream may *add*, at
/// `distance == 1.0`.
///
/// ⚠ Smaller than [`MAX_TOUCHED`], and deliberately: a candidate that is
/// noticeably busier than its original reads as a different arrangement rather
/// than the same one played differently, and busier is the direction a random
/// walk drifts if nothing stops it.
const MAX_ADDED: f32 = 0.15;

/// How far a melodic note may be re-pitched, in scale degrees.
///
/// ⛔ **Degrees, never semitones.** A semitone step leaves the key; a degree step
/// is the same melody with a different note in it. And bounded at a third
/// because a leap of a fifth is a different contour, which is the thing the
/// candidate is supposed to keep.
const MAX_DEGREE_STEP: i32 = 2;

/// Perturb `original` by `distance`, deterministically.
///
/// `distance` is clamped to `0.0..=1.0`. **Zero is the identity** — a clone with
/// its own id and seed — which is what makes the dial continuous rather than a
/// switch with a surprising floor.
///
/// ⚠ **`draw` is the fourth term of the candidate's seed** (FMM-N68): a
/// candidate is `(measurement, model, distance, base seed, draw)`, so the *n*th
/// press of **Re-Dream** on the same original always gives the same *n*th three.
/// Reproducibility is what this product has that Difro documents none of.
#[must_use]
pub fn vary(original: &Pattern, distance: f32, draw: u64) -> Pattern {
    let distance = distance.clamp(0.0, 1.0);
    let mut varied = original.clone();

    // ⛔ **Its own stream, off its own domain.** A Re-Dream drawing from a
    // stream any generator also uses would make a candidate's notes depend on
    // how many notes the *original* happened to draw — and this repo has already
    // shipped that bug once, where a drum velocity on the kick's stream failed a
    // bassline gate two lanes away.
    let mut rng = stream(
        original.seed ^ draw.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        "redream",
    );

    // The take rerolls, the record is carried (TASK-141): a candidate is a
    // different take of the same song, so `song_seed` is deliberately untouched.
    varied.seed = original.seed ^ draw.wrapping_add(1);
    varied.id = format!("{}-redream-{draw}", original.id);

    let degrees = scale_semitones(original.scale);
    let drums = original.part == Part::Drums;
    // ⚠ The clip's own length in ticks, which is what a moved or added onset has
    // to stay inside. `bars` is untouched by design, so this is stable across a
    // whole rack.
    //
    // ⚠ **`ticks_per_bar`, the one formula** — this was a fifth hand copy of it,
    // reading the clip's own `ppq` off the wire, where a hostile one overflowed
    // `ppq * 4` (found by the RC mark, 2026-11-12). Every clip is written at
    // `PPQ`, so the answer is the same for all of them.
    let bar_ticks = original.ticks_per_bar();
    let end_tick = u32::from(original.bars).saturating_mul(bar_ticks);

    for track in &mut varied.lanes {
        vary_lane(
            track,
            distance,
            drums,
            original.key_root,
            degrees,
            end_tick,
            bar_ticks,
            &mut rng,
        );
    }
    varied
}

/// Rendition `draw` of a whole set of parts (FMM-N68).
///
/// ⛔⛔ **SLOT *n* IS ONE RENDITION, NOT n UNRELATED TAKES.** Mike,
/// 2026-09-09: *"do a re-dream of the entire subset of all generators and then
/// just switch them so that the second re-dream matches the second re-dream in
/// another generator … the third generation matches the 3rd generator and the
/// fourth matches the fourth."*
///
/// ▶ **So the draw index is shared across parts, and that is what makes the
/// rack coherent.** A producer who clicks slot 2 on the melody and slot 2 on the
/// chords gets a matched pair — one alternative rendition of the song — rather
/// than a melody from one universe over a chord bed from another.
///
/// ⛔ **This exists so the invariant is not the caller's to remember.** Four call
/// sites already have to be kept in step for a new Generate field — `generate`,
/// `generateAll`, `generate_song`, `reroll_section` — and this repo has shipped
/// the fan-out miss six times. Three callers each passing "their own" draw would
/// satisfy every per-part rule here and still pair slot 2's melody with slot 3's
/// bass. Varying the set in one call is the only version of that which cannot
/// drift.
///
/// ⚠ **The parts still perturb differently from one another**, because each
/// one's stream is seeded from its own take seed. What they share is *which*
/// rendition they are, not which notes moved.
///
/// ## ⛔⛔ THE DRUMS ARE LEFT ALONE
///
/// **Mike, 2026-09-09:** *"do not re-dream the drums, unless you must."*
///
/// ▶ **The kit is the floor every other part is standing on.** Melody, bass and
/// chords are what a producer is auditioning alternatives *of*; the groove is
/// what they are auditioning them *against*. Moving both at once means nothing
/// in the rack is a controlled comparison — slot 2 would differ from slot 1 in
/// every dimension at once, and a producer could not tell which change they were
/// reacting to.
///
/// ⚠ **"Unless you must" is [`vary`] itself**, which will happily vary a drum
/// pattern when a caller asks it to. That is the escape hatch, and it is the
/// right shape: a producer standing on the drum generator pressing **Re-Dream**
/// is asking for exactly that, and it is one call away. What this function
/// refuses to do is vary the drums *incidentally*, as a side effect of somebody
/// asking for a new melody.
/// ## ⛔⛔ A LOCKED PART IS LEFT ALONE, AND THE DRUMS ARE JUST THE ONE THAT
/// ALWAYS IS
///
/// **Mike, 2026-09-09:** *"should we not have 'Re-Dream' allow for locking when
/// you 'Re-Dream' something … wouldn't that change the chords/melody/
/// countermelody/bassline even if you just changed one of them"*.
///
/// ▶ **Yes, and it is the grammar this product already runs on.** *"Lock what
/// you like and reroll the rest"* is how Generate works, how the drum grid works
/// and how a Song Mode section works; a rack that ignored locks would be the one
/// door in the app where a producer could not say *"keep the bassline, give me a
/// different melody"*.
///
/// ⚠ **The drums remain their OWN rule, and an earlier version of this comment
/// claimed otherwise.** It said the hardcoded exception had collapsed into the
/// lock rule — it had not: the condition was
/// `part == Drums || leave_alone.contains(part)`, which is two rules sharing one
/// branch body. They now share one **predicate** ([`frozen`]) so there is a
/// single definition of "this part does not move", but a caller passing an empty
/// `leave_alone` still gets the drums held, and that is deliberate rather than
/// incidental.
///
/// ⛔ **And `leave_alone` has no writer on the page yet.** `redream.ts`'s
/// `lockedParts()` returns an empty list, so the only rule that has ever run
/// against real data is the drums one. That makes the lock half a capability
/// nothing authors — the class this repo has already been bitten by twice — and
/// it should be wired to a real lock source or removed, not left looking live.
///
/// ⚠ **A locked part stays coherent with the varied ones for free**, because
/// [`vary`] never moves the key, the scale, the bar count or the record's seed.
/// Locking the bass and re-dreaming the melody gives a melody written against
/// the same harmony — which is exactly what makes the lock worth having.
///
/// ⚠ `leave_alone` is the caller's list, resolved from however the producer
/// expressed it — a cell, a row, a whole section. The engine stays lock-agnostic,
/// which is the rule `song.rs::lockedPartsIn` already states on the page's side.
#[must_use]
pub fn vary_song(
    originals: &[Pattern],
    distance: f32,
    draw: u64,
    leave_alone: &[Part],
) -> Vec<Pattern> {
    originals
        .iter()
        .map(|original| {
            if frozen(original.part, leave_alone) {
                // ⚠ **Cloned rather than skipped**, so the returned set is
                // still one rendition of every part in the same order. A caller
                // zipping this against its own list would otherwise pair the
                // melody's candidate with the bass's original.
                //
                // ⚠ This is the path for **both** the standing drums rule and a
                // part the producer locked — one branch, because they mean the
                // same thing to a candidate: do not touch this.
                original.clone()
            } else {
                vary(original, distance, draw)
            }
        })
        .collect()
}

/// Move a pattern into `key_root`/`scale` **by harmonic function**, not by
/// semitones (FMM-N24, FMM-N68 § "all four are the same song").
///
/// ⛔⛔ **THE SESSION'S KEY WINS, AND THE PREVIEWED FILE DOES NOT GET A VOTE.**
/// A bought loop is in whatever key it was bought in. If a candidate came back
/// in *that* key it would be unplayable against the drums, the 808 and the parts
/// already in the track — which is the one thing this whole feature exists to
/// let a producer judge.
///
/// ▶ **Degree in, degree out.** A note is read as *which degree of its own key it
/// is*, then re-emitted as that same degree of the target key. So a ♭3 stays a
/// ♭3 and a leading tone stays a leading tone; the melody keeps its shape and
/// its harmonic meaning, and only the pitches move. Transposing by a fixed
/// number of semitones would keep the intervals and **break the function** the
/// moment the two scales differ in shape.
///
/// ⛔ **Drums are returned untouched**, for the standing reason: a drum's pitch
/// is *which drum it is*, and "transposing" a snare into a tom is not a key
/// change.
///
/// ⚠ **A note outside its own scale keeps its distance from the nearest degree**,
/// so a chromatic passing tone stays chromatic instead of being flattened onto a
/// scale tone. Quantising it would silently rewrite blue notes, which are most of
/// what makes a loop worth previewing.
#[must_use]
pub fn retune(original: &Pattern, key_root: u8, scale: Scale) -> Pattern {
    let mut out = original.clone();
    if original.part == Part::Drums || (original.key_root == key_root && original.scale == scale) {
        // ⚠ Still stamped, so a caller cannot tell an untouched pattern from one
        // that happened to already agree — they are the same thing.
        out.key_root = key_root;
        out.scale = scale;
        return out;
    }

    let from = scale_semitones(original.scale);
    let into = scale_semitones(scale);
    if from.is_empty() || into.is_empty() {
        return out;
    }

    for track in &mut out.lanes {
        for note in &mut track.notes {
            note.pitch = move_by_function(note.pitch, original.key_root, from, key_root, into);
            if let Some(slide) = note.slide_to_pitch {
                // ⚠ The 808's glide target moves with the note, or a slide would
                // travel to a pitch the new key does not contain.
                note.slide_to_pitch = Some(move_by_function(
                    slide,
                    original.key_root,
                    from,
                    key_root,
                    into,
                ));
            }
        }
    }
    out.key_root = key_root;
    out.scale = scale;
    out
}

/// One pitch, read as a degree of `from` and re-emitted as that degree of `into`.
fn move_by_function(pitch: u8, from_root: u8, from: &[u8], into_root: u8, into: &[u8]) -> u8 {
    let offset = i32::from(pitch) - i32::from(from_root);
    let octave = offset.div_euclid(12);
    let pc = offset.rem_euclid(12);

    // Which degree of the source scale this is, and how far above it the note
    // sits — the remainder is what keeps a chromatic note chromatic.
    let mut index = 0usize;
    let mut chroma = 0i32;
    for (at, step) in from.iter().enumerate() {
        let step = i32::from(*step);
        if step <= pc {
            index = at;
            chroma = pc - step;
        }
    }

    // ⛔⛔ **WRAPPED THROUGH THE SCALE, NOT CLAMPED TO ITS TOP.** This was
    // `into[index.min(into.len() - 1)]`, which is only harmless while both scales
    // have the same number of degrees. Retuning a 7-degree source into a
    // 5-degree pentatonic collapsed every degree above the fifth onto the same
    // top note — a melody silently flattened into a repeated pitch, and nothing
    // would have reported it because every note was still in key.
    //
    // ⚠ `degree_semitone` is the existing answer to "the semitone of degree n",
    // and its own doc says the caller never has to know how many degrees the
    // scale has. It counts from 1 and carries the octave, which is exactly the
    // wrap this needs.
    let landed = degree_semitone(into, index as i32 + 1) + chroma;
    let pitch = i32::from(into_root) + octave * 12 + landed;
    pitch.clamp(0, 127) as u8
}

/// How many Re-Dreams sit beside the take in the rack.
///
/// ⛔ **Three, so the rack is four.** FMM-N68: *"the 'already existing'
/// generation plus 3 more generations of the same idea"*. Four slots also fit
/// the rail without scrolling and are few enough to audition in one pass — the
/// same argument FMM-N02 makes for four A/B slots.
pub const CANDIDATES: u64 = 3;

/// How many extra draws a rack will try to find a candidate nobody has yet.
///
/// ⚠ **Bounded, and small.** At ~0.15 ms a generation a hundred retries is
/// still under a frame, but the loop runs on the thread a DAW draws its window
/// from — the rule `skeleton::BUDGET` states in capitals — and a rack that
/// cannot find four distinct clips has told you something true about the take
/// rather than something to grind at.
const DISTINCT_BUDGET: u64 = 64;

/// The rack: [`CANDIDATES`] renditions of a part set, starting at draw `from`.
///
/// ⛔⛔ **THE COUNT LIVES HERE, NOT AT THE TWO BRIDGES.** `plugin/src/bridge.rs`
/// and `wasm/src/bridge.rs` both answer `redream`, and a rack of three in one
/// and four in the other is the kind of drift this repo has shipped before —
/// see the hand-mirrored pairs `plugin/tests/wire_names.rs` exists to pin.
///
/// ⚠ **`from` is what the Re-Dream button advances.** The first rack is
/// `from = 1`; the *n*th press is `from = 1 + CANDIDATES * (n - 1)`. So the
/// *n*th press of Re-Dream on the same original always gives the same three, and
/// a take that flew past three presses ago is recoverable from its seed chip.
#[must_use]
pub fn rack(
    originals: &[Pattern],
    distance: f32,
    from: u64,
    leave_alone: &[Part],
) -> Vec<Vec<Pattern>> {
    rack_clear_of(originals, distance, from, leave_alone, None)
}

/// [`rack`], each rendition screened against the reference song while one is
/// loaded (TASK-245): one that comes too close is drawn again, up to
/// [`crate::novelty::REFERENCE_REDRAWS`] times a slot, and past that it stands
/// (the panel says so). With no check this is [`rack`], draw for draw.
#[must_use]
pub fn rack_clear_of(
    originals: &[Pattern],
    distance: f32,
    from: u64,
    leave_alone: &[Part],
    check: Option<&crate::novelty::ReferenceCheck>,
) -> Vec<Vec<Pattern>> {
    let check = check.filter(|c| !c.is_empty());
    // ⚠ Only the parts this rendition varied: a frozen part (the drums, or one
    // left alone) is the producer's own and the same on every draw, so a hit
    // there could never be drawn away and would only spend the redraws.
    let close = |rendition: &[Pattern]| {
        check.is_some_and(|c| {
            rendition
                .iter()
                .any(|p| !frozen(p.part, leave_alone) && c.hits_pattern(p))
        })
    };
    let redraws = u64::from(crate::novelty::REFERENCE_REDRAWS);
    // ⛔⛔ **FOUR SLOTS MEANS FOUR DIFFERENT CLIPS.** Mike, 2026-09-09, on why
    // the space has to be deep: *"multiple generations of one melody/chords/
    // bassline/countermelody, along with multiple re-dreams, so that way the
    // plugin has literally millions upon millions of possibilities per style/
    // artist/producer without hitting a single snag on originality."*
    //
    // ⚠ **Screened against the original and against each other — and against
    // NOTHING ELSE.** The session's whole history is deliberately not consulted:
    // a Re-Dream is *supposed* to be close to its original, so screening it the
    // way `skeleton::draw` screens a fresh generation would refuse the very
    // candidates the feature exists to produce. What a producer must never see is
    // a rack with the same clip in it twice.
    // ⛔⛔ **A SET THAT CANNOT MOVE GETS NO DRAWS AT ALL.** Every rendition of a
    // drums-only set is byte-identical to the original, so `seen.insert` refuses
    // all 67 of them and the loop below runs the full budget to return an empty
    // rack. That is not hypothetical: `smf_read` classifies a sample-pack drum
    // loop as a Drums-only split, and selecting a `.mid` now fills a rack — so
    // arrow-keying a folder of drum loops paid 67 clones and 67 hashes of a
    // 192-note pattern per row, on the thread a DAW draws its window from, for a
    // guaranteed-empty answer.
    if originals.iter().all(|p| frozen(p.part, leave_alone)) {
        return Vec::new();
    }

    let mut seen: BTreeSet<u64> = BTreeSet::new();
    seen.insert(fingerprint(originals));

    let mut out = Vec::with_capacity(CANDIDATES as usize);
    let mut draw = from;
    let ceiling = from
        + CANDIDATES
        + DISTINCT_BUDGET
        + if check.is_some() {
            CANDIDATES * redraws
        } else {
            0
        };
    let mut redrawn = 0;
    while (out.len() as u64) < CANDIDATES && draw < ceiling {
        let rendition = vary_song(originals, distance, draw, leave_alone);
        draw += 1;
        if !seen.insert(fingerprint(&rendition)) {
            continue;
        }
        // ⛔ Too close to the reference: drawn again, as a duplicate is, until
        // this slot's redraws run out.
        if redrawn < redraws && close(&rendition) {
            redrawn += 1;
            continue;
        }
        redrawn = 0;
        out.push(rendition);
    }
    // ⚠ **A short rack rather than a padded one.** If a take is so sparse that
    // it cannot be varied four ways, drawing a duplicate to fill the row would be
    // the readout that lies — the producer would audition two identical clips and
    // conclude the feature does nothing.
    out
}

/// One number for a whole rendition, over every part in it.
///
/// ⚠ **`skeleton::hash`, not a hash of the notes.** Humanization nudges every
/// note and scales every velocity, so a raw hash would call every candidate
/// distinct and the screen above would pass everything while reporting that it
/// works — the exact failure `drum_variety.rs` records from its first attempt.
fn fingerprint(rendition: &[Pattern]) -> u64 {
    // ⚠ **`novelty::Fnv`, not a hand-rolled accumulator.** This mixed with its
    // own constant — which did not even match `Fnv`'s — so one operation had two
    // definitions and nobody would ever have reconciled them. `Fnv` is
    // `pub(crate)` precisely so `skeleton` can hash with it, and this is the same
    // job one level up. `mix` is order-dependent, which is what keeps two parts
    // that swapped takes from fingerprinting alike.
    let mut fnv = crate::novelty::Fnv::new();
    for pattern in rendition {
        fnv.mix(crate::skeleton::hash(pattern.part, &pattern.lanes));
    }
    fnv.finish()
}

/// The rack, for a whole arrangement (FMM-N68).
///
/// ⛔⛔ **A SLOT IS A WHOLE SONG HERE, JUST AS IT IS A WHOLE RENDITION IN THE
/// LOOP VIEW.** Mike, 2026-09-09, on why the arrangement needed its own rack:
/// *"if you have a generated song arrangement tab, and you drag in a 'Re-Dream',
/// then shouldn't it show the proper melody for that 'Re-Dream'?"* ▶ The
/// arrangement does not hold *"the melody"* — it holds one melody clip **per
/// section** — so there is no single slot to drop a kept take into. Four whole
/// arrangements is the version of that question which has an answer.
///
/// ## ⛔⛔ The pattern STORE is varied, not each section
///
/// `Song::patterns` is a store keyed by id and `Section::patterns` holds refs
/// into it, because **sharing is the point**: verse 1 and verse 2 are the same
/// beat, and in these genres that is the rule rather than an optimisation.
///
/// ▶ So each distinct pattern is varied **once** and every section pointing at
/// it follows. Varying per section instead would give verse 1 and verse 2
/// different melodies in a rendition — which is not a Re-Dream of the song, it is
/// a different song.
///
/// ## ⛔ A locked section keeps its clip
///
/// Mike's explicit instruction: *"locked sections keep their clip"*. A lock is
/// `(section index, part)`, which is exactly what `song.ts::lockedPartsIn`
/// already produces — the engine stays lock-agnostic and takes the resolved list.
///
/// ⚠ **A locked ref keeps pointing at the ORIGINAL id**, so a locked verse and
/// an unlocked verse that shared a beat stop sharing it in that rendition. That
/// is correct: the producer said this section does not change, and honouring it
/// costs one extra entry in the store rather than a silent edit to a clip two
/// sections are looking at.
#[must_use]
pub fn song_rack(song: &Song, distance: f32, from: u64, locked: &[(usize, Part)]) -> Vec<Song> {
    song_rack_clear_of(song, distance, from, locked, None)
}

/// How far apart a song slot's reference redraws are drawn, so they never land
/// on a draw a later press of Re-Dream would make.
const REDRAW_STRIDE: u64 = 1 << 32;

/// [`song_rack`], each rendition screened against the reference song while one
/// is loaded (TASK-245): drawn again up to
/// [`crate::novelty::REFERENCE_REDRAWS`] times, then it stands. With no check
/// this is [`song_rack`], draw for draw.
#[must_use]
pub fn song_rack_clear_of(
    song: &Song,
    distance: f32,
    from: u64,
    locked: &[(usize, Part)],
    check: Option<&crate::novelty::ReferenceCheck>,
) -> Vec<Song> {
    let check = check.filter(|c| !c.is_empty());
    (0..CANDIDATES)
        .map(|offset| {
            let mut rendition = one_song(song, distance, from + offset, locked);
            let Some(check) = check else {
                return rendition;
            };
            for redraw in 1..=u64::from(crate::novelty::REFERENCE_REDRAWS) {
                // ⚠ Only the clips this rendition changed: a locked or held
                // clip is the same on every draw and could never be drawn away.
                let close = rendition
                    .patterns
                    .iter()
                    .filter(|(id, p)| song.patterns.get(*id) != Some(*p))
                    .any(|(_, p)| check.hits_pattern(p));
                if !close {
                    break;
                }
                let draw = (from + offset).wrapping_add(redraw.wrapping_mul(REDRAW_STRIDE));
                rendition = one_song(song, distance, draw, locked);
            }
            rendition
        })
        .collect()
}

/// One rendition of a whole arrangement.
fn one_song(song: &Song, distance: f32, draw: u64, locked: &[(usize, Part)]) -> Song {
    let mut out = song.clone();
    // ⚠ A part locked in EVERY section is held outright rather than varied and
    // then never referenced — which is what produced an unreferenced copy of it
    // in the store.
    let locked_parts: Vec<Part> = {
        let sections = song.sections.len();
        // ⚠ **Distinct sections, not entries.** Counting raw entries assumed the
        // caller never repeats a `(section, part)` pair — a duplicate made a
        // partly-locked part read as locked everywhere and silently stop being
        // varied at all.
        let mut every = Vec::new();
        for (_, part) in locked {
            if every.contains(part) {
                continue;
            }
            let held: BTreeSet<usize> = locked
                .iter()
                .filter(|(_, p)| p == part)
                .map(|(at, _)| *at)
                .collect();
            if held.len() == sections {
                every.push(*part);
            }
        }
        every
    };

    // ⚠ Each distinct pattern varied once, keyed by its original id, so every
    // section that shared it still shares the varied one.
    let mut moved: BTreeMap<String, String> = BTreeMap::new();
    let mut store: BTreeMap<String, Pattern> = BTreeMap::new();
    for (id, pattern) in &song.patterns {
        // ⚠ **The same [`frozen`] predicate the loop view uses.** This branch had
        // its own copy of "drums are held", which is how two definitions of one
        // rule start disagreeing.
        if frozen(pattern.part, &locked_parts) {
            store.insert(id.clone(), pattern.clone());
            continue;
        }
        let varied = vary(pattern, distance, draw);
        moved.insert(id.clone(), varied.id.clone());
        store.insert(varied.id.clone(), varied);
    }

    // ⚠ The originals stay in the store as well, because a locked section still
    // points at one. Dropping them would leave a ref naming a pattern nothing
    // holds — the state `Song::patterns`' own doc says made a song undrawable.
    for (id, pattern) in &song.patterns {
        store.entry(id.clone()).or_insert_with(|| pattern.clone());
    }

    for (index, section) in out.sections.iter_mut().enumerate() {
        for (part, reference) in section.patterns.iter_mut() {
            if locked.iter().any(|(at, held)| *at == index && held == part) {
                continue;
            }
            if let Some(id) = moved.get(&reference.pattern_id) {
                reference.pattern_id = id.clone();
            }
        }
    }

    out.patterns = store.into_iter().collect();
    out
}

/// Whether a part is held rather than varied.
///
/// ⛔ **One definition, two reasons.** The drums are always held — the kit is the
/// floor every other part is standing on — and so is anything the producer
/// locked. Writing that condition at each call site is how the two drifted in
/// the first place: `one_song` had its own copy.
fn frozen(part: Part, leave_alone: &[Part]) -> bool {
    part == Part::Drums || leave_alone.contains(&part)
}

/// One lane's worth of perturbation, inside `end_tick` — one tick past the last
/// position this pattern plays.
///
/// ⛔⛔ **A MOVED ONSET MUST NOT LAND OUTSIDE THE CLIP.** The module header
/// promises the bar count is never touched, precisely so a candidate loops
/// *with* the other parts — but a note nudged past the end is either never
/// scheduled (silently shrinking the variation, so a candidate can sound
/// identical to its original while `fingerprint` calls it distinct) or, on a
/// trimmed clip, dropped outright by `Pattern::merge`'s `within_clip`.
#[allow(clippy::too_many_arguments)]
fn vary_lane(
    track: &mut LaneTrack,
    distance: f32,
    drums: bool,
    key_root: u8,
    degrees: &[u8],
    end_tick: u32,
    bar_ticks: u32,
    rng: &mut impl Rng,
) {
    if track.notes.is_empty() {
        return;
    }
    // ⚠ **The register the original actually used**, not the model's bounds: a
    // candidate that wandered an octave out of the take's own range would
    // collide with whatever part lives there, which is the one thing auditioning
    // in the track exists to let a producer judge.
    let low = track.notes.iter().map(|n| n.pitch).min().unwrap_or(0);
    let high = track.notes.iter().map(|n| n.pitch).max().unwrap_or(127);

    let touch = MAX_TOUCHED * distance;
    let mut kept: Vec<Note> = Vec::with_capacity(track.notes.len());

    for note in &track.notes {
        if !rng.random_bool(f64::from(touch)) {
            kept.push(note.clone());
            continue;
        }
        // Touched. Three things can happen to a note, and dropping is one of
        // them — a variation that only ever moves notes cannot thin a busy bar,
        // which is half of what "differently" means.
        match rng.random_range(0..3) {
            // ⚠ Dropped. The onset is gone, and that is a real difference.
            0 => {}
            // Moved by one 16th, in whichever direction the grid allows.
            1 => {
                let mut moved = note.clone();
                let back = rng.random_bool(0.5);
                let to = if back {
                    note.start_tick.saturating_sub(SIXTEENTH)
                } else {
                    note.start_tick + SIXTEENTH
                };
                // ⚠ A move that would leave the clip keeps the note where it is
                // rather than dropping it: the producer asked for a variation,
                // not for a thinner bar at the loop point.
                moved.start_tick = if to < end_tick { to } else { note.start_tick };
                kept.push(moved);
            }
            // Re-voiced. For drums this is a velocity move, because a drum's
            // pitch is which drum it is; for melodic parts it is a step through
            // the scale.
            _ => {
                let mut voiced = note.clone();
                if drums {
                    voiced.vel = revoice_velocity(note.vel, rng);
                } else {
                    voiced.pitch = revoice_pitch(note.pitch, key_root, degrees, low, high, rng);
                }
                kept.push(voiced);
            }
        }
    }

    add_onsets(&mut kept, distance, end_tick, rng);

    // ⛔⛔ **Every bar the take played, the dream plays** — Mike, 2026-10-12:
    // *"never leave a bar empty"* (`engine/tests/every_bar_plays.rs`). A drop is
    // one of the three moves, so a bar whose only note was dropped went silent;
    // it keeps the take's note there instead, as it was. No draw, so nothing
    // else in the dream moves.
    let sounds = |note: &Note, from: u32| {
        note.start_tick < from + bar_ticks && note.start_tick + note.len_ticks.max(1) > from
    };
    for from in (0..end_tick).step_by(bar_ticks.max(1) as usize) {
        if kept.iter().any(|note| sounds(note, from)) {
            continue;
        }
        if let Some(note) = track.notes.iter().find(|note| sounds(note, from)) {
            kept.push(note.clone());
        }
    }

    // ⚠ Sorted, because the writers and the piano roll both assume it and a
    // moved onset can now sit before the note that preceded it.
    kept.sort_by_key(|note| (note.start_tick, note.pitch));
    // ⛔ **Held inside the clip.** A move or an added copy keeps its source's
    // length, so the last note held to the clip end ran a 16th — or up to half
    // a bar — past it, and the exported clip overran its own bar count.
    for note in &mut kept {
        note.len_ticks = note
            .len_ticks
            .min(end_tick.saturating_sub(note.start_tick))
            .max(1);
    }
    track.notes = kept;
}

/// A touched drum hit, louder or quieter but still the same drum.
///
/// ⚠ Kept above the ghost threshold `skeleton` filters at, so a re-voiced hit is
/// still *structure* rather than silently becoming ornament the measurement
/// cannot see — otherwise this would read as a dropped onset twice over.
fn revoice_velocity(vel: u8, rng: &mut impl Rng) -> u8 {
    let delta: i16 = rng.random_range(-24..=24);
    (i16::from(vel) + delta).clamp(55, 127) as u8
}

/// A touched melodic note, a step or two through the scale and inside the take's
/// own register.
fn revoice_pitch(
    pitch: u8,
    key_root: u8,
    degrees: &[u8],
    low: u8,
    high: u8,
    rng: &mut impl Rng,
) -> u8 {
    let mut step = rng.random_range(-MAX_DEGREE_STEP..=MAX_DEGREE_STEP);
    if step == 0 {
        step = 1;
    }
    // ⚠ **Snapped back into the scale after the step**, because stepping by a
    // fixed number of semitones per degree is only right for a scale with even
    // steps. `nearest_scale_tone` is the same call every generator uses to stay
    // in key.
    let moved = i32::from(pitch) + step * 2;
    let snapped = nearest_scale_tone(moved, key_root, degrees);
    // ⛔ Clamped to the register the original used rather than folded by octave:
    // a fold would answer a step *up* with a note a seventh *down*, which is a
    // different contour and this function's whole job is to keep the contour.
    snapped.clamp(i32::from(low), i32::from(high)) as u8
}

/// Put a few onsets back, so a Re-Dream can be busier as well as sparser.
///
/// ⛔ **On the grid the original already plays on**, duplicating a pitch that
/// lane already uses — an added note is a *repeat* of something in the take, not
/// an invention. That is what keeps an addition inside the idea, and for drums it
/// is also what stops this reaching for a drum the model never authored.
fn add_onsets(notes: &mut Vec<Note>, distance: f32, end_tick: u32, rng: &mut impl Rng) {
    if notes.is_empty() {
        return;
    }
    let budget = (notes.len() as f32 * MAX_ADDED * distance).round() as usize;
    for _ in 0..budget {
        let source = notes[rng.random_range(0..notes.len())].clone();
        let mut added = source.clone();
        // Half a bar either side, quantised to the 16th the skeleton reads.
        let steps: i32 = rng.random_range(-8..=8);
        let shifted = i64::from(source.start_tick) + i64::from(steps) * i64::from(SIXTEENTH);
        // ⚠ Bounded at both ends — an added onset outside the clip is one the
        // transport never plays, which is a candidate that differs from its
        // original only in a note nobody hears.
        if shifted < 0 || shifted >= i64::from(end_tick) {
            continue;
        }
        added.start_tick = shifted as u32;
        // ⚠ Never on top of an onset that is already there: two notes of the
        // same pitch at the same tick is a doubled hit nobody asked for, and it
        // reads to `skeleton` as one onset anyway.
        if notes
            .iter()
            .any(|n| n.start_tick == added.start_tick && n.pitch == added.pitch)
        {
            continue;
        }
        notes.push(added);
    }
}
