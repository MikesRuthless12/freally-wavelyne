//! The take's **skeleton**, and the draw that never repeats one (TASK-131H).
//!
//! Mike, 2026-08-05: *"i only want it to produce unique variations, not any of
//! the exact same one's and i want it to stop when it literally cannot do
//! another unique variation for that artist/producer/genre"*.
//!
//! ## ⛔⛔ The fingerprint is the SKELETON, never the raw ticks
//!
//! [`crate::humanize`] nudges every note by a few ticks and scales every
//! velocity, so a hash over raw note data makes **every** take distinct and the
//! feature does nothing at all while reporting that it works. That failure has
//! already been measured in this repository: `engine/tests/drum_variety.rs`
//! records a first attempt that kept velocity and ghosts and *"reported 200
//! distinct beats out of 200 seeds for every model on the roster — a perfect
//! score, for a generator a producer had just told us writes the same beat every
//! time."*
//!
//! So the definition here is the one those two files already measure, and it is
//! deliberately the same definition rather than a third opinion:
//!
//! - **Drums** — per lane: ghosts dropped, quiet hits dropped, onsets quantised
//!   to the 16th and de-duplicated. That is the kick pattern, where the backbeat
//!   sits and how the hats subdivide — which is also exactly what the drum grid
//!   draws, and what a producer means by "a different beat".
//! - **Melodic** — the `(16th, pitch)` pairs, de-duplicated. `melodic_variety.rs`
//!   `shape` is this, and nothing else.
//!
//! ⚠ **A lane with nothing left after the filters contributes nothing**, so a
//! style that authors an empty lane hashes the same as one that omits it. The
//! alternative would make "the shaker played no notes" a different beat from
//! "there is no shaker", which is not a difference anybody can hear.
//!
//! ## ⚠ What this is NOT
//!
//! ⛔ **Not [`crate::novelty`].** That screens a take against *somebody else's*
//! hooks, by contour, so a transposed quotation is still caught. This screens a
//! take against *the producer's own* previous takes, exactly, so a melody a
//! semitone higher is a new melody — which it is, to the person pressing
//! Generate.
//!
//! ⛔ **It cannot count how many takes a style has.** The seen-set only ever
//! grows from what was actually drawn, so the honest readout is a floor —
//! `VariationNav` already shows `12 / 40`, a number that only grows — and the
//! honest failure is *"no further unique melody found after N tries"*. A total
//! would be a ceiling the code cannot prove, and it would reframe the product
//! from inspiration that does not run out into a finite catalogue you can
//! exhaust.

use std::collections::BTreeSet;

use crate::novelty::Fnv;
use crate::pattern::{Articulation, Lane, LaneTrack, Part, PPQ};
use crate::rng::derive_seed;

/// The fingerprint scheme's version, mixed into every hash.
///
/// A change to what counts as the skeleton has to invalidate every hash already
/// stored, for [`crate::novelty`]'s reason: without it the two schemes share a
/// number space and a stale seen-set goes on refusing takes it never described.
const SCHEME: u64 = 1;

/// A 16th note, in ticks.
///
/// ⚠ Derived from [`PPQ`] rather than written as 240, so a change to the tick
/// resolution moves this with it instead of silently re-tuning the grid.
const SIXTEENTH: u32 = PPQ / 4;

/// Below this, a drum hit is ornament rather than structure.
///
/// The number is `drum_variety.rs`' and is kept in step with it deliberately:
/// two files disagreeing about what a hit is would mean the collision gate and
/// the uniqueness draw measured different beats.
const MIN_VEL: u8 = 50;

/// How many takes a draw tries before it reports that it cannot find another.
///
/// ▶ **Measured rather than guessed.** `drum_variety.rs` generates 6,000 whole
/// patterns in 1.3 s in release and `melodic_variety.rs` 24,800 renders in 3.0 s
/// — roughly 0.12–0.2 ms per generation — so a full 200-attempt draw costs about
/// 40 ms, under a single frame. ⚠ Those are **release** numbers; a debug build
/// is 10–20× slower, which does not matter because no host loads one.
///
/// ⛔ **Bounded, and it stays bounded.** Generation runs on the thread a DAW
/// draws its window from — the rule `plugin/src/export.rs` and
/// `plugin/src/oneshot.rs` both state in capitals. If this is ever raised past
/// ~1,000 the loop belongs off that thread first.
pub const BUDGET: u16 = 200;

/// The domain each retry derives the next seed from.
///
/// ⚠ **A chain rather than a table of 200 domain names.** Each try's seed is
/// derived from the one before it, so the whole walk is reproducible from its
/// entry point and costs one `derive_seed` per try.
const RETRY: &str = "unique/retry";

/// Which 16th an onset lands on, with humanize's jitter rounded away.
///
/// ⚠ **Rounded, not truncated.** A hit nudged four ticks *early* off the beat
/// would truncate to the previous 16th and read as a different placement, which
/// is the jitter this exists to ignore.
fn step(tick: u32) -> u32 {
    (tick + SIXTEENTH / 2) / SIXTEENTH
}

/// Mix one drum lane's structural onsets in.
fn mix_drums(fnv: &mut Fnv, lanes: &[LaneTrack]) {
    let mut tracks: Vec<(Lane, Vec<u32>)> = lanes
        .iter()
        .map(|track| {
            let mut hits: Vec<u32> = track
                .notes
                .iter()
                // Ghosts are ornament, not structure — a beat is not a different
                // beat because a 0.35-velocity brush moved.
                .filter(|note| note.articulation != Some(Articulation::Ghost))
                .filter(|note| note.vel >= MIN_VEL)
                .map(|note| step(note.start_tick))
                .collect();
            hits.sort_unstable();
            hits.dedup();
            (track.lane, hits)
        })
        // See the header: an empty lane is the same beat as an absent one.
        .filter(|(_, hits)| !hits.is_empty())
        .collect();
    // `Lane` is `Ord`, so the order is the enum's own and needs no second list
    // to drift from `ALL_LANES`.
    tracks.sort_unstable_by_key(|(lane, _)| *lane);

    for (lane, hits) in tracks {
        // A separator, so `[kick @ 0, 4]` and `[kick @ 0][snare @ 4]` cannot
        // hash alike.
        fnv.mix(u64::MAX);
        fnv.mix(lane as u64);
        for hit in hits {
            fnv.mix(u64::from(hit));
        }
    }
}

/// Mix a melodic part's `(16th, pitch)` pairs in.
fn mix_melodic(fnv: &mut Fnv, lanes: &[LaneTrack]) {
    let mut notes: Vec<(u32, u8)> = lanes
        .iter()
        .flat_map(|track| track.notes.iter())
        .map(|note| (step(note.start_tick), note.pitch))
        .collect();
    notes.sort_unstable();
    notes.dedup();
    for (at, pitch) in notes {
        fnv.mix(u64::from(at));
        fnv.byte(pitch);
    }
}

/// This take's fingerprint.
///
/// ⚠ **The part goes in.** The drums and the melody of one record are generated
/// from the same seeds, and a seen-set that could not tell them apart would let
/// one part's take refuse the other's.
pub fn hash(part: Part, lanes: &[LaneTrack]) -> u64 {
    let mut fnv = Fnv::new();
    fnv.mix(SCHEME);
    fnv.mix(part as u64);
    match part {
        Part::Drums => mix_drums(&mut fnv, lanes),
        Part::Melody | Part::Counter | Part::Bass | Part::Chords => mix_melodic(&mut fnv, lanes),
    }
    fnv.finish()
}

/// What a draw landed on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// The seed that produced the take being reported.
    pub seed: u64,
    /// That take's [`hash`].
    pub skeleton: u64,
    /// How many takes were drawn, including this one.
    pub tries: u16,
    /// Whether this take is one the producer has not had before.
    ///
    /// ⛔ **`false` means the whole budget collided, and the caller must refuse
    /// rather than hand the take over.** Mike asked for it to *"stop when it
    /// literally cannot do another unique variation"*; returning a repeat with a
    /// note attached would be the readout that lies.
    pub fresh: bool,
}

/// Draw takes until one is not in `seen`, or until [`BUDGET`] is spent.
///
/// `render` is called with a seed and answers that seed's lanes; nothing here
/// knows what a model is. The first try uses `base` itself, so a producer whose
/// history is empty pays exactly one render.
///
/// ⚠ **Still reproducible.** The retry seeds are derived from `base`, so the
/// same entry point walks the same chain, and the seed that survived is what
/// comes back — the caller stores that, not `base`.
pub fn draw<F>(seen: &BTreeSet<u64>, part: Part, base: u64, budget: u16, mut render: F) -> Drawn
where
    F: FnMut(u64) -> Vec<LaneTrack>,
{
    let mut seed = base;
    // `budget` of 0 would still draw once: a press has to produce notes, and
    // "no budget" is a caller error rather than an instruction to return
    // nothing.
    let tries = budget.max(1);
    let mut skeleton = 0;
    for try_index in 1..=tries {
        let lanes = render(seed);
        skeleton = hash(part, &lanes);
        if !seen.contains(&skeleton) {
            return Drawn {
                seed,
                skeleton,
                tries: try_index,
                fresh: true,
            };
        }
        seed = derive_seed(seed, RETRY);
    }
    Drawn {
        seed,
        skeleton,
        tries,
        fresh: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Note;

    fn note(start: u32, pitch: u8, vel: u8) -> Note {
        Note {
            start_tick: start,
            len_ticks: SIXTEENTH,
            pitch,
            vel,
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

    fn track(lane: Lane, notes: Vec<Note>) -> LaneTrack {
        LaneTrack { lane, notes }
    }

    #[test]
    fn humanize_sized_jitter_does_not_change_the_skeleton() {
        let straight = vec![track(
            Lane::Kick,
            vec![note(0, 36, 100), note(960, 36, 100), note(1920, 36, 100)],
        )];
        // Nudged the way `humanize` nudges: a few ticks either side, and
        // velocities scaled.
        let played = vec![track(
            Lane::Kick,
            vec![note(7, 36, 92), note(954, 36, 108), note(1931, 36, 87)],
        )];
        assert_eq!(
            hash(Part::Drums, &straight),
            hash(Part::Drums, &played),
            "a humanised performance of one beat is one beat"
        );
    }

    #[test]
    fn a_moved_kick_is_a_different_beat() {
        let one = vec![track(
            Lane::Kick,
            vec![note(0, 36, 100), note(960, 36, 100)],
        )];
        let two = vec![track(
            Lane::Kick,
            vec![note(0, 36, 100), note(1200, 36, 100)],
        )];
        assert_ne!(hash(Part::Drums, &one), hash(Part::Drums, &two));
    }

    #[test]
    fn a_ghost_is_ornament_and_a_quiet_hit_is_too() {
        let plain = vec![track(Lane::Snare, vec![note(480, 38, 100)])];
        let mut ghosted = plain.clone();
        let mut ghost = note(720, 38, 100);
        ghost.articulation = Some(Articulation::Ghost);
        ghosted[0].notes.push(ghost);
        ghosted[0].notes.push(note(840, 38, MIN_VEL - 1));
        assert_eq!(hash(Part::Drums, &plain), hash(Part::Drums, &ghosted));
    }

    #[test]
    fn an_empty_lane_is_the_same_beat_as_an_absent_one() {
        let without = vec![track(Lane::Kick, vec![note(0, 36, 100)])];
        let mut with = without.clone();
        with.push(track(Lane::Shaker, Vec::new()));
        assert_eq!(hash(Part::Drums, &without), hash(Part::Drums, &with));
    }

    #[test]
    fn the_same_onsets_on_two_lanes_are_not_one_lanes_onsets() {
        // The separator's own test: without it these two hash alike.
        let split = vec![
            track(Lane::Kick, vec![note(0, 36, 100)]),
            track(Lane::Snare, vec![note(480, 38, 100)]),
        ];
        let merged = vec![track(
            Lane::Kick,
            vec![note(0, 36, 100), note(480, 36, 100)],
        )];
        assert_ne!(hash(Part::Drums, &split), hash(Part::Drums, &merged));
    }

    #[test]
    fn a_transposed_melody_is_a_new_melody() {
        // ⛔ The opposite of `novelty`, on purpose — see the header.
        let low = vec![track(
            Lane::Melody,
            vec![note(0, 60, 100), note(480, 62, 100)],
        )];
        let high = vec![track(
            Lane::Melody,
            vec![note(0, 61, 100), note(480, 63, 100)],
        )];
        assert_ne!(hash(Part::Melody, &low), hash(Part::Melody, &high));
    }

    #[test]
    fn two_parts_of_one_record_do_not_share_a_fingerprint() {
        let lanes = vec![track(Lane::Melody, vec![note(0, 60, 100)])];
        assert_ne!(hash(Part::Melody, &lanes), hash(Part::Counter, &lanes));
    }

    #[test]
    fn a_draw_with_nothing_seen_costs_one_render() {
        let mut renders = 0;
        let drawn = draw(&BTreeSet::new(), Part::Melody, 7, BUDGET, |seed| {
            renders += 1;
            vec![track(
                Lane::Melody,
                vec![note(0, (seed % 60) as u8 + 40, 100)],
            )]
        });
        assert_eq!(renders, 1);
        assert_eq!(drawn.seed, 7);
        assert_eq!(drawn.tries, 1);
        assert!(drawn.fresh);
    }

    #[test]
    fn a_seen_take_is_redrawn_and_the_surviving_seed_comes_back() {
        let first = hash(Part::Melody, &[track(Lane::Melody, vec![note(0, 60, 100)])]);
        let seen = BTreeSet::from([first]);
        let drawn = draw(&seen, Part::Melody, 7, BUDGET, |seed| {
            // The first seed writes the seen take; anything else writes a new one.
            let pitch = if seed == 7 { 60 } else { 61 };
            vec![track(Lane::Melody, vec![note(0, pitch, 100)])]
        });
        assert!(drawn.fresh);
        assert_eq!(drawn.tries, 2);
        assert_ne!(drawn.seed, 7, "the seed that survived is the one reported");
        assert_ne!(drawn.skeleton, first);
    }

    #[test]
    fn a_generator_with_one_take_in_it_spends_the_budget_and_says_so() {
        let only = hash(Part::Melody, &[track(Lane::Melody, vec![note(0, 60, 100)])]);
        let seen = BTreeSet::from([only]);
        let mut renders = 0;
        let drawn = draw(&seen, Part::Melody, 7, 8, |_| {
            renders += 1;
            vec![track(Lane::Melody, vec![note(0, 60, 100)])]
        });
        assert_eq!(renders, 8, "the budget is spent, not exceeded");
        assert_eq!(drawn.tries, 8);
        assert!(
            !drawn.fresh,
            "and the caller is told, rather than handed a repeat"
        );
    }

    #[test]
    fn the_retry_chain_is_reproducible() {
        let seen = BTreeSet::from([hash(
            Part::Melody,
            &[track(Lane::Melody, vec![note(0, 60, 100)])],
        )]);
        let walk = |seed: u64| {
            draw(&seen, Part::Melody, seed, BUDGET, |s| {
                let pitch = if s == seed { 60 } else { 61 };
                vec![track(Lane::Melody, vec![note(0, pitch, 100)])]
            })
            .seed
        };
        assert_eq!(walk(7), walk(7), "one entry point walks one chain");
        assert_ne!(walk(7), walk(8));
    }
}
