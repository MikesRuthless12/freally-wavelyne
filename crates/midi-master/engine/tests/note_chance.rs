//! Per-note chance and velocity range (TASK-208 / B5-2 · B5-3).
//!
//! Mike, 2026-09-16: *"B5-2 — Per-note chance/probability"*, *"B5-3 — Per-note
//! velocity deviation/range"*.
//!
//! ## ⛔⛔ THE ROADMAP LEFT THE EXPORT OPEN AND THESE TESTS CLOSE IT
//!
//! The entry named the fork: either the `.mid` bakes one roll — *"and two
//! exports of one clip differ, which breaks the golden snapshots and the
//! byte-identical `web_parity` gate"* — or the feature is preview-only, which is
//! a readout that lies about what a producer will get.
//!
//! ▶ **It bakes, and the bake is deterministic**, so neither horn applies: the
//! same clip resolves to the same notes every time, and what is heard at pass 0
//! is what lands in the file. The assertions below are what make that a fact
//! rather than an intention.

use engine::pattern::{Lane, LaneTrack, Note, Pattern, Scale, PPQ};

fn note(start: u32, pitch: u8, chance: Option<u8>, vel_range: Option<u8>) -> Note {
    Note {
        start_tick: start,
        len_ticks: PPQ,
        pitch,
        vel: 100,
        model_vel: None,
        slide_to_pitch: None,
        slide_ms: None,
        slide_overlap_ticks: None,
        timing_locked: false,
        articulation: None,
        reversed: false,
        chance,
        vel_range,
    }
}

/// Sixteen notes, so a 50% chance has something to be 50% of.
fn pattern(chance: Option<u8>, vel_range: Option<u8>) -> Pattern {
    Pattern {
        id: "p".into(),
        part: engine::pattern::Part::Drums,
        artist_id: "trap".into(),
        seed: 0x5EED,
        song_seed: 1,
        bars: 1,
        bpm: 140.0,
        time_sig_num: 4,
        time_sig_den: 4,
        key_root: 0,
        scale: Scale::NaturalMinor,
        lanes: vec![LaneTrack {
            lane: Lane::ClosedHat,
            notes: (0..16)
                .map(|step| note(step * (PPQ / 4), 42, chance, vel_range))
                .collect(),
        }],
        ppq: PPQ,
        mood: None,
        loop_region: None,
        clip_region: None,
    }
}

fn count(pattern: &Pattern) -> usize {
    pattern.lanes.iter().map(|track| track.notes.len()).sum()
}

/// ⛔⛔ **AN UNTOUCHED CLIP IS NOT COPIED AND NOT CHANGED.** This is what keeps
/// every golden snapshot in the repo byte-identical: a pattern with no chance and
/// no range never draws from the roll at all.
#[test]
fn a_clip_with_neither_field_resolves_to_itself() {
    let plain = pattern(None, None);
    assert!(!plain.has_rolls());
    let resolved = plain.resolved(0);
    assert!(
        matches!(resolved, std::borrow::Cow::Borrowed(_)),
        "an untouched pattern was cloned"
    );
    assert_eq!(*resolved, plain);
}

/// ⛔⛔ **THE SAME CLIP BAKES THE SAME WAY, EVERY TIME.** The whole reason the
/// export is allowed to bake — two exports of one clip must not differ.
#[test]
fn resolving_twice_gives_exactly_the_same_notes() {
    let rolled = pattern(Some(50), Some(20));
    assert_eq!(*rolled.resolved(0), *rolled.resolved(0));
    // And it is the pass, not the call, that changes anything.
    assert_eq!(*rolled.resolved(7), *rolled.resolved(7));
}

/// ⚠ **A different pass rolls again**, which is what makes a probability a
/// probability rather than a filter applied once.
#[test]
fn a_later_pass_rolls_differently() {
    let rolled = pattern(Some(50), None);
    let passes: Vec<usize> = (0..8).map(|pass| count(&rolled.resolved(pass))).collect();
    assert!(
        passes.iter().any(|n| *n != passes[0]),
        "eight passes all played the same notes: {passes:?}"
    );
}

/// ⚠ **100 always plays and 0 never does**, the two ends a producer will reach
/// for first.
#[test]
fn the_ends_of_the_range_are_certain() {
    assert_eq!(count(&pattern(Some(100), None).resolved(0)), 16);
    assert_eq!(count(&pattern(Some(0), None).resolved(0)), 0);
    // ⚠ Above 100 is certain rather than refused — a clip is not worth losing
    // over a number.
    assert_eq!(count(&pattern(Some(200), None).resolved(0)), 16);
}

/// ⚠ **A half chance lands near half**, over enough passes to mean something.
#[test]
fn fifty_percent_plays_about_half_the_time() {
    let rolled = pattern(Some(50), None);
    let played: usize = (0..64).map(|pass| count(&rolled.resolved(pass))).sum();
    let total = 64 * 16;
    let fraction = played as f64 / total as f64;
    assert!(
        (0.40..=0.60).contains(&fraction),
        "50% chance played {fraction:.3} of the time"
    );
}

/// ⛔ **A velocity range moves the velocity and never leaves MIDI's bounds.**
/// Velocity 0 is note-off, so a range that reached it would send a silent event
/// an instrument may hold open for ever.
#[test]
fn a_velocity_range_wanders_but_stays_legal() {
    let rolled = pattern(None, Some(60));
    let mut seen = std::collections::BTreeSet::new();
    for pass in 0..32 {
        for track in &rolled.resolved(pass).lanes {
            for note in &track.notes {
                assert!(note.vel >= 1 && note.vel <= 127, "velocity {}", note.vel);
                seen.insert(note.vel);
            }
        }
    }
    assert!(seen.len() > 1, "a range of 60 never moved the velocity");
}

/// ⚠ **A range of zero is exact**, so a producer who drags the handle back gets
/// the note they typed rather than one near it.
#[test]
fn a_zero_range_leaves_the_velocity_alone() {
    for note in pattern(None, Some(0)).resolved(0).lanes[0].notes.iter() {
        assert_eq!(note.vel, 100);
    }
}

/// ⛔⛔ **WHAT COMES OUT IS CONCRETE.** A resolved note must not carry its chance
/// forward, or a second pass over it would roll an already-rolled note and
/// compound the odds — a 50% note would play a quarter of the time.
#[test]
fn a_resolved_note_has_nothing_left_to_roll() {
    let once = pattern(Some(50), Some(20)).resolved(0).into_owned();
    assert!(!once.has_rolls());
    assert_eq!(
        *once.resolved(3),
        once,
        "resolving a resolved clip moved it"
    );
}

/// ⛔⛔ **EDITING ONE NOTE MUST NOT RESHUFFLE THE OTHERS.** The roll is a hash of
/// each note's own index rather than a walk of a shared generator — so a
/// producer who adds a hi-hat gets the pattern they had, plus a hi-hat. A
/// sequential RNG would hand back a clip they never made.
#[test]
fn adding_a_note_leaves_the_earlier_notes_where_they_were() {
    let before = pattern(Some(50), None);
    let mut after = before.clone();
    after.lanes[0].notes.push(note(PPQ * 4, 42, Some(50), None));

    let kept_before: Vec<u32> = before.resolved(0).lanes[0]
        .notes
        .iter()
        .map(|note| note.start_tick)
        .collect();
    let kept_after: Vec<u32> = after.resolved(0).lanes[0]
        .notes
        .iter()
        .map(|note| note.start_tick)
        .filter(|tick| *tick < PPQ * 4)
        .collect();
    assert_eq!(kept_before, kept_after);
}

/// ⛔⛔ **THE BAKE REACHES THE FILE, WHICH IS THE ONLY THING THAT MATTERS.**
/// A resolver nothing calls is the capability-nobody-authors failure this repo
/// has recorded twice. `pattern_to_smf` must write the resolved notes.
#[test]
fn a_chance_of_zero_writes_no_notes_into_the_midi() {
    let silent = engine::midi::pattern_to_smf(&pattern(Some(0), None));
    let certain = engine::midi::pattern_to_smf(&pattern(Some(100), None));
    assert_ne!(
        silent, certain,
        "the chance never reached the writer — nothing is baking"
    );
    // And the silent one really is shorter: sixteen notes' worth of events gone.
    assert!(
        silent.len() < certain.len(),
        "{} vs {}",
        silent.len(),
        certain.len()
    );
}

/// ⛔⛔ **TWO EXPORTS OF ONE CLIP ARE BYTE-IDENTICAL.** This is the assertion the
/// roadmap's objection to baking turns on, and the reason `EXPORT_PASS` is a
/// pinned constant rather than a clock or a counter.
#[test]
fn exporting_the_same_clip_twice_gives_the_same_bytes() {
    let rolled = pattern(Some(50), Some(30));
    assert_eq!(
        engine::midi::pattern_to_smf(&rolled),
        engine::midi::pattern_to_smf(&rolled)
    );
}

/// ⚠ **And a clip with neither field exports exactly as it always did**, which
/// is what keeps every golden snapshot in the repo valid.
#[test]
fn an_untouched_clip_exports_unchanged() {
    let plain = pattern(None, None);
    let mut stripped = plain.clone();
    for track in &mut stripped.lanes {
        for note in &mut track.notes {
            note.chance = None;
            note.vel_range = None;
        }
    }
    assert_eq!(
        engine::midi::pattern_to_smf(&plain),
        engine::midi::pattern_to_smf(&stripped)
    );
}

/// ⛔⛔ **THE ROLL SURVIVES BEING RE-ORDERED, AND THAT IS WHAT MAKES THE FOUR
/// SEAMS AGREE.**
///
/// The first version of this keyed the roll on each note's **position** in
/// `lanes`. `Song::flatten_parts` builds a fresh pattern and sorts by
/// `(start_tick, pitch)`; `merge` and the per-lane cuts re-index too. So the song
/// `.mid` (baked per clip, then tiled), the audio stems (flattened, then baked)
/// and a mixdown (merged, then baked) each saw different indices and produced
/// **three different sets of notes for one arrangement** — each internally
/// deterministic, so two exports through one door matched and nothing caught it.
///
/// ⚠ **This is the test that would have caught it**: the same notes, shuffled,
/// must resolve to the same survivors.
#[test]
fn reordering_the_notes_does_not_change_which_ones_play() {
    let straight = pattern(Some(50), None);
    let mut shuffled = straight.clone();
    shuffled.lanes[0].notes.reverse();

    let played = |p: &Pattern| {
        let mut ticks: Vec<u32> = p.resolved(0).lanes[0]
            .notes
            .iter()
            .map(|note| note.start_tick)
            .collect();
        ticks.sort_unstable();
        ticks
    };
    assert_eq!(
        played(&straight),
        played(&shuffled),
        "re-ordering the notes changed which of them played"
    );
}

/// ⚠ **And the velocities travel with the notes too**, not with their slots.
#[test]
fn reordering_the_notes_does_not_change_their_velocities() {
    let straight = pattern(None, Some(40));
    let mut shuffled = straight.clone();
    shuffled.lanes[0].notes.reverse();

    let vels = |p: &Pattern| {
        let mut pairs: Vec<(u32, u8)> = p.resolved(0).lanes[0]
            .notes
            .iter()
            .map(|note| (note.start_tick, note.vel))
            .collect();
        pairs.sort_unstable();
        pairs
    };
    assert_eq!(vels(&straight), vels(&shuffled));
}

/// ⛔ **Two lanes on the same tick must roll independently**, or a kick and a
/// snare both at 50% would always fire together — which is not a probability,
/// it is one coin flipped for the whole kit.
#[test]
fn two_lanes_on_one_tick_roll_apart() {
    let mut both = pattern(Some(50), None);
    let hats = both.lanes[0].notes.clone();
    both.lanes.push(LaneTrack {
        lane: Lane::Kick,
        notes: hats,
    });
    let resolved = both.resolved(0);
    let hat_ticks: Vec<u32> = resolved.lanes[0]
        .notes
        .iter()
        .map(|n| n.start_tick)
        .collect();
    let kick_ticks: Vec<u32> = resolved.lanes[1]
        .notes
        .iter()
        .map(|n| n.start_tick)
        .collect();
    assert_ne!(
        hat_ticks, kick_ticks,
        "both lanes played exactly the same notes — one coin was flipped for the kit"
    );
}
