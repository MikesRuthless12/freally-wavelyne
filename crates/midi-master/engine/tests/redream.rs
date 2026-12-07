//! ⛔⛔ **THE TEST THAT FAILS IF RE-DREAM IS EVER `seed+1`** (FMM-N68).
//!
//! Mike, 2026-09-09: *"there should be the original pattern, plus 3 more
//! patterns that are re-dreamed, **not just seeds that are the next generation
//! type**, but … 'Re-Dreams' of the original generation."*
//!
//! ▶ **That sentence is the whole feature and it is the one thing easy to build
//! wrong.** The cheap implementation is three more draws of the ordinary
//! generator, and it looks correct in a screenshot: four piano rolls, four
//! different patterns, a rack that fills. What it does not do is the thing a
//! producer wants, which is three takes that *keep what they liked* about the
//! one they have.
//!
//! ## What is measured, and why it is a comparison rather than a threshold
//!
//! A bare "a Re-Dream overlaps its original by at least X" passes for the wrong
//! reason on any model whose part barely varies at all — a four-on-the-floor
//! kick overlaps *everything*, including three strangers. So every assertion
//! here is **Re-Dreams against fresh seeds of the same model, on the same
//! measurement**: the claim is that a Re-Dream is closer to its original than
//! another draw is, which is exactly the claim the feature makes and the one a
//! reseed cannot satisfy no matter how the constants are tuned.
//!
//! ⚠ **Melodic parts, not drums.** The measure needs fresh seeds to actually
//! differ, or "closer than a stranger" is unfalsifiable. `melodic_variety.rs`
//! records melody as the part that varies most across seeds, and
//! `drum_variety.rs` records why a kick lane is the worst possible subject.

mod common;
use common::{data_dir, shipped_models as shipped};

use std::collections::BTreeSet;

use engine::context::{SessionContext, SessionOverrides};
use engine::dataset::modes;
use engine::pattern::{LaneTrack, Part, Pattern, Scale, PPQ};
use engine::vary::vary;
use engine::StyleModel;

/// The distance the rack is drawn at. Mid-dial: audibly a variation, and well
/// inside the bound `MAX_TOUCHED` sets.
const DISTANCE: f32 = 0.5;

/// A 16th, the grid `skeleton` and `vary` both quantise to.
const SIXTEENTH: u32 = PPQ / 4;

/// Above this, a model's own fresh seeds are too alike for "closer than a
/// stranger" to mean anything at that setting.
///
/// ⛔ **Not a pass mark for Re-Dream — a floor on the MEASUREMENT.** Three
/// different seeds of one part overlapping each other by more than this are not
/// three takes, they are one take drawn three times, and no candidate can be
/// "closer to the original" than something already almost identical to it. The
/// roster sweep never meets this because it measures one ordinary session;
/// pushing a model to Complex in 3/4 can collapse its melody space, and that is
/// a fact about the model rather than about `vary`.
const UNMEASURABLE: f64 = 0.75;

/// Wrap rendered lanes as the `Pattern` the app would hold.
///
/// ⚠ `key_root` and `scale` are the context's, because `vary` re-pitches through
/// them — handing it a pattern that disagreed with the notes in it would be
/// testing a state the app cannot produce.
fn pattern_of(ctx: &SessionContext, part: Part, seed: u64, lanes: Vec<LaneTrack>) -> Pattern {
    Pattern {
        id: format!("take-{seed}"),
        part,
        artist_id: "test".to_owned(),
        seed,
        song_seed: seed,
        bars: ctx.bars,
        bpm: ctx.bpm,
        time_sig_num: ctx.time_sig_num,
        time_sig_den: ctx.time_sig_den,
        key_root: ctx.key_root,
        scale: ctx.scale,
        lanes,
        ppq: PPQ,
        mood: None,
        loop_region: None,
        clip_region: None,
    }
}

fn take(model: &StyleModel, ctx: &SessionContext, part: Part, seed: u64) -> Pattern {
    let lanes = engine::parts::render(model, ctx, engine::parts::Seeds::shared(seed), part);
    pattern_of(ctx, part, seed, lanes)
}

/// The onset mask: every position something is struck at, on the 16th grid.
fn onsets(pattern: &Pattern) -> BTreeSet<u32> {
    pattern
        .lanes
        .iter()
        .flat_map(|lane| lane.notes.iter())
        .map(|note| (note.start_tick + SIXTEENTH / 2) / SIXTEENTH)
        .collect()
}

/// How much of two masks is shared, as a fraction of their union.
///
/// ⚠ Jaccard rather than "how many of the original's onsets survived", because
/// the second is trivially gamed by a candidate that adds a hundred notes and
/// keeps everything.
fn overlap(a: &BTreeSet<u32>, b: &BTreeSet<u32>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        return 1.0;
    }
    a.intersection(b).count() as f64 / union as f64
}

/// The pitches in time order — the take's contour.
fn contour(pattern: &Pattern) -> Vec<(u32, u8)> {
    let mut notes: Vec<(u32, u8)> = pattern
        .lanes
        .iter()
        .flat_map(|lane| lane.notes.iter())
        .map(|note| ((note.start_tick + SIXTEENTH / 2) / SIXTEENTH, note.pitch))
        .collect();
    notes.sort_unstable();
    notes.dedup();
    notes
}

/// How alike two contours are: the fraction of shared `(position, pitch)` pairs.
fn contour_match(a: &[(u32, u8)], b: &[(u32, u8)]) -> f64 {
    let left: BTreeSet<_> = a.iter().copied().collect();
    let right: BTreeSet<_> = b.iter().copied().collect();
    let union = left.union(&right).count();
    if union == 0 {
        return 1.0;
    }
    left.intersection(&right).count() as f64 / union as f64
}

/// The lowest and highest pitch a take uses.
fn register(pattern: &Pattern) -> Option<(u8, u8)> {
    let pitches: Vec<u8> = pattern
        .lanes
        .iter()
        .flat_map(|lane| lane.notes.iter())
        .map(|note| note.pitch)
        .collect();
    Some((*pitches.iter().min()?, *pitches.iter().max()?))
}

/// Models with enough melodic material to measure, and few enough to stay fast.
///
/// ⚠ Taken off the front of the resolved roster rather than named by hand: a
/// hand-picked list is one somebody can quietly narrow until the gate passes.
fn subjects() -> Vec<(String, StyleModel)> {
    let ctx = ctx();
    shipped()
        .into_iter()
        .filter(|(_, model)| {
            let take = take(model, &ctx, Part::Melody, 1);
            // At least a dozen notes, or "closer than a stranger" is measuring
            // noise between two nearly-empty bars.
            take.lanes.iter().map(|l| l.notes.len()).sum::<usize>() >= 12
        })
        .take(24)
        .collect()
}

fn ctx() -> SessionContext {
    SessionContext {
        bars: 4,
        key_root: 9,
        scale: Scale::NaturalMinor,
        ..Default::default()
    }
}

#[test]
fn a_re_dream_keeps_its_originals_dna_and_three_fresh_seeds_do_not() {
    let ctx = ctx();
    let subjects = subjects();
    assert!(
        subjects.len() >= 8,
        "too few melodic models to measure anything: {}",
        subjects.len()
    );

    let mut losers: Vec<String> = Vec::new();
    let mut dream_total = 0.0;
    let mut stranger_total = 0.0;
    let mut measured = 0.0;

    for (id, model) in &subjects {
        let original = take(model, &ctx, Part::Melody, 1);
        let mask = onsets(&original);
        let shape = contour(&original);

        // Slots 2-4: Re-Dreams **of it**.
        let dreams: Vec<Pattern> = (1..=3)
            .map(|draw| vary(&original, DISTANCE, draw))
            .collect();
        // What the cheap implementation would have produced instead.
        let strangers: Vec<Pattern> = (2..=4)
            .map(|seed| take(model, &ctx, Part::Melody, seed))
            .collect();

        let dream = mean(dreams.iter().map(|p| overlap(&mask, &onsets(p))));
        let stranger = mean(strangers.iter().map(|p| overlap(&mask, &onsets(p))));
        dream_total += dream;
        stranger_total += stranger;
        measured += 1.0;

        if dream <= stranger {
            losers.push(format!(
                "{id}: re-dream overlap {dream:.3} did not beat three fresh seeds at {stranger:.3}"
            ));
            continue;
        }

        // ⛔ **Contour, on the same comparison.** A candidate could share onsets
        // and still be a different melody by re-pitching every one of them; the
        // spec names contour correlation for that reason.
        let dream_shape = mean(dreams.iter().map(|p| contour_match(&shape, &contour(p))));
        let stranger_shape = mean(strangers.iter().map(|p| contour_match(&shape, &contour(p))));
        if dream_shape <= stranger_shape {
            losers.push(format!(
                "{id}: re-dream contour {dream_shape:.3} did not beat fresh seeds at {stranger_shape:.3}"
            ));
        }

        // ⛔ **Register span stays inside the original's.** `vary` clamps rather
        // than folds, so a candidate can never introduce a pitch the take did
        // not already reach — which is what keeps a Re-Dream from colliding with
        // whatever part lives in the octave above.
        let (low, high) = register(&original).expect("the original has notes");
        for dream in &dreams {
            if let Some((dlow, dhigh)) = register(dream) {
                assert!(
                    dlow >= low && dhigh <= high,
                    "{id}: a re-dream left the original's register: {dlow}..{dhigh} outside {low}..{high}"
                );
            }
        }
    }

    assert!(
        losers.is_empty(),
        "⛔ Re-Dreams that are no closer to their original than a fresh seed \
         — which is what implementing this as `seed+1` looks like:\n  {}",
        losers.join("\n  ")
    );

    // ▶ Reported as well as asserted, so a future change that erodes the margin
    // is visible before it crosses zero.
    println!(
        "\n  re-dream onset overlap {:.3} vs fresh seeds {:.3} over {} models",
        dream_total / measured,
        stranger_total / measured,
        measured as usize
    );
}

#[test]
fn a_re_dream_never_runs_a_note_past_the_end_of_its_clip() {
    // ⛔ A moved or added note kept its source's length, so a note held to the
    // clip end ran past it after a forward move.
    let held = engine::pattern::Note {
        model_vel: None,
        start_tick: 0,
        len_ticks: 3840,
        pitch: 48,
        vel: 100,
        slide_to_pitch: None,
        slide_ms: None,
        slide_overlap_ticks: None,
        timing_locked: false,
        articulation: None,
        reversed: false,
        chance: None,
        vel_range: None,
    };
    let notes: Vec<engine::pattern::Note> = (0..4u32)
        .map(|beat| engine::pattern::Note {
            start_tick: beat * 960,
            len_ticks: 3840 - beat * 960,
            ..held.clone()
        })
        .collect();
    let context = SessionContext { bars: 1, ..ctx() };
    let original = pattern_of(
        &context,
        Part::Bass,
        3,
        vec![LaneTrack {
            lane: engine::pattern::Lane::Bass,
            notes,
        }],
    );
    for draw in 0..64 {
        let varied = vary(&original, 1.0, draw);
        for note in varied.lanes.iter().flat_map(|l| l.notes.iter()) {
            assert!(
                note.start_tick + note.len_ticks <= 3840,
                "draw {draw}: a note at {} runs to {}",
                note.start_tick,
                note.start_tick + note.len_ticks
            );
        }
    }
}

#[test]
fn the_same_draw_re_dreams_the_same_take_every_time() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");
    let original = take(&model, &ctx, Part::Melody, 1);

    // The *n*th press of Re-Dream on the same original always gives the same
    // *n*th three (FMM-N68), which is what makes a seed chip worth showing and
    // a take that flew past three presses ago recoverable.
    for draw in 1..=3 {
        let once = vary(&original, DISTANCE, draw);
        let twice = vary(&original, DISTANCE, draw);
        assert_eq!(
            contour(&once),
            contour(&twice),
            "draw {draw} was not reproducible"
        );
    }

    // ⚠ And the draws differ from each other, or the rack is one take three
    // times — the failure that would make the feature look broken while every
    // similarity assertion above still passed.
    let shapes: BTreeSet<Vec<(u32, u8)>> = (1..=3)
        .map(|draw| contour(&vary(&original, DISTANCE, draw)))
        .collect();
    assert_eq!(shapes.len(), 3, "the three candidates are not three takes");
}

#[test]
fn slot_n_is_one_rendition_across_every_part() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");

    // What Generate All produces: one take per part, all against one record.
    const PARTS: [Part; 4] = [Part::Melody, Part::Counter, Part::Bass, Part::Chords];
    let originals: Vec<Pattern> = PARTS.iter().map(|&p| take(&model, &ctx, p, 1)).collect();

    // ⛔⛔ **Mike, 2026-09-09:** *"the second re-dream matches the second
    // re-dream in another generator … the third generation matches the 3rd
    // generator and the fourth matches the fourth."* So a producer clicking
    // slot 2 on the melody and slot 2 on the chords gets ONE rendition, not two
    // takes from different universes.
    let rendition_two = engine::vary::vary_song(&originals, DISTANCE, 2, &[]);
    assert_eq!(rendition_two.len(), originals.len(), "a part was dropped");

    for (before, after) in originals.iter().zip(&rendition_two) {
        assert_eq!(
            after.part, before.part,
            "a candidate changed which part it is"
        );
        // ⛔ **The record's seed is carried, never rerolled** (TASK-141): it is
        // the harmonic plan every part is written against, so a candidate that
        // moved it would be a part written against a progression the others have
        // never seen — which is exactly the incoherence this pairing exists to
        // prevent.
        assert_eq!(after.song_seed, before.song_seed, "the record's seed moved");
        assert_eq!(after.key_root, before.key_root, "a candidate left the key");
        assert_eq!(after.scale, before.scale, "a candidate changed the scale");
        assert_eq!(after.bars, before.bars, "a candidate changed length");
        assert_eq!(after.bpm, before.bpm, "a candidate changed tempo");
    }

    // ⚠ **And varying the set is the same as varying each part at that draw.**
    // That is what makes `vary_song` a place to put the invariant rather than a
    // second implementation of it — the equality is the point.
    for (part_wise, song_wise) in originals
        .iter()
        .map(|p| vary(p, DISTANCE, 2))
        .zip(&rendition_two)
    {
        assert_eq!(contour(&part_wise), contour(song_wise));
    }

    // ⚠ The parts still perturb *differently from one another*: they share which
    // rendition they are, not which notes moved. Identical perturbations across
    // parts would mean one stream was feeding all four.
    let three = engine::vary::vary_song(&originals, DISTANCE, 3, &[]);
    assert_ne!(
        contour(&rendition_two[0]),
        contour(&three[0]),
        "rendition 2 and 3 are the same take"
    );
}

#[test]
fn a_rendition_leaves_the_drums_exactly_as_they_were() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");

    // ⛔⛔ **Mike, 2026-09-09:** *"do not re-dream the drums, unless you must."*
    // The kit is the floor the other parts stand on: moving it too would mean
    // slot 2 differed from slot 1 in every dimension at once, and a producer
    // could not tell which change they were reacting to.
    let originals: Vec<Pattern> = [Part::Drums, Part::Melody, Part::Bass]
        .iter()
        .map(|&p| take(&model, &ctx, p, 1))
        .collect();

    let rendition = engine::vary::vary_song(&originals, DISTANCE, 2, &[]);
    assert_eq!(
        contour(&rendition[0]),
        contour(&originals[0]),
        "the drums were re-dreamed as a side effect of asking for a new melody"
    );
    assert_eq!(
        rendition[0].id, originals[0].id,
        "the drum take was replaced by a candidate of itself"
    );

    // ⚠ **And the melodic parts still moved**, or this test would pass on a
    // `vary_song` that did nothing at all — which is the shape of "a fixture that
    // passes for the wrong reason" this repo already records.
    assert_ne!(
        contour(&rendition[1]),
        contour(&originals[1]),
        "nothing was re-dreamed"
    );

    // ⚠ **"Unless you must" is still reachable**: a producer standing on the drum
    // generator and pressing Re-Dream is asking for exactly that, and `vary`
    // itself does it. Only the incidental case is refused.
    let deliberate = vary(&originals[0], DISTANCE, 2);
    assert_ne!(
        contour(&deliberate),
        contour(&originals[0]),
        "the drums cannot be re-dreamed even when asked directly"
    );
}

#[test]
fn a_locked_part_survives_a_re_dream_and_the_rest_still_move() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");

    // ⛔⛔ **Mike, 2026-09-09:** *"should we not have 'Re-Dream' allow for
    // locking … wouldn't that change the chords/melody/countermelody/bassline
    // even if you just changed one of them"*. Yes — so a producer has to be able
    // to say "keep the bassline, give me a different melody", which is the
    // lock-and-reroll grammar the rest of the product already runs on.
    const PARTS: [Part; 3] = [Part::Melody, Part::Bass, Part::Chords];
    let originals: Vec<Pattern> = PARTS.iter().map(|&p| take(&model, &ctx, p, 1)).collect();

    let rendition = engine::vary::vary_song(&originals, DISTANCE, 2, &[Part::Bass]);

    assert_eq!(
        contour(&rendition[1]),
        contour(&originals[1]),
        "a locked bassline was re-dreamed anyway"
    );
    assert_eq!(
        rendition[1].id, originals[1].id,
        "the locked take was replaced by a candidate of itself"
    );

    // ⚠ **And an unlocked part still moved**, or this passes on a `vary_song`
    // that does nothing — the shape of "a fixture that passes for the wrong
    // reason" this repo already records.
    //
    // ⚠ **"At least one", not "every one", and that is honest rather than lax.**
    // A four-note chord stab at `MAX_TOUCHED * 0.5` has an expected touch count
    // below one, so demanding that *every* unlocked part differ would fail on
    // sparse takes for a reason that has nothing to do with locking. The claim
    // under test is that a lock does not freeze the whole rendition.
    let moved = [0usize, 2]
        .iter()
        .any(|&at| contour(&rendition[at]) != contour(&originals[at]));
    assert!(moved, "locking one part froze the whole rendition");

    // ⛔ **The locked part stays coherent with the varied ones**, which is what
    // makes the lock worth having: `vary` never moves the key, the scale, the
    // bar count or the record's seed, so a melody re-dreamed against a locked
    // bassline is still written against the same harmony.
    for (before, after) in originals.iter().zip(&rendition) {
        assert_eq!(after.key_root, before.key_root);
        assert_eq!(after.scale, before.scale);
        assert_eq!(after.song_seed, before.song_seed);
        assert_eq!(after.bars, before.bars);
    }
}

#[test]
fn naming_the_drums_as_locked_changes_nothing_because_they_already_are() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");
    let originals: Vec<Pattern> = [Part::Drums, Part::Melody]
        .iter()
        .map(|&p| take(&model, &ctx, p, 1))
        .collect();

    // ⚠ **This equality is NOT evidence that the two rules collapsed into one**,
    // and an earlier name for this test claimed it was. You only need this
    // assertion *because* there are two rules: the drums are held by their own
    // condition, and a lock is held by the list. They now share one predicate
    // (`frozen`) so there is a single definition of "does not move" — which is
    // what this pins, and it is a smaller claim than the old name made.
    let implicit = engine::vary::vary_song(&originals, DISTANCE, 2, &[]);
    let explicit = engine::vary::vary_song(&originals, DISTANCE, 2, &[Part::Drums]);
    assert_eq!(contour(&implicit[0]), contour(&explicit[0]));
    assert_eq!(contour(&implicit[1]), contour(&explicit[1]));
}

#[test]
fn a_previewed_loop_is_moved_into_the_session_key_by_function() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");

    // A loop as it arrives from a producer's library: its own key, not ours.
    //
    // ⛔ **RENDERED in F minor, not relabelled as F minor.** The first cut of
    // this test took an A-minor take and rewrote `key_root` to 5, which produced
    // a pattern whose notes disagreed with its own declared key — a state the app
    // cannot produce, and `pattern_of`'s own note in this file warns against
    // exactly it. `retune` then faithfully carried those disagreements across as
    // chromatic offsets, and the test called that a bug. It was the fixture.
    let foreign_ctx = SessionContext {
        key_root: 5, // F
        ..ctx.clone()
    };
    let foreign = take(&model, &foreign_ctx, Part::Melody, 1);

    let moved = engine::vary::retune(&foreign, ctx.key_root, ctx.scale);

    assert_eq!(
        moved.key_root, ctx.key_root,
        "the candidate kept the file's key"
    );
    assert_eq!(moved.scale, ctx.scale);

    // ⛔⛔ **BY FUNCTION, NOT BY SEMITONES.** Every note has to land on a
    // degree of the session's scale, or a loop previewed against the track would
    // state a harmony nothing else in the track shares — which is the one thing
    // auditioning in the track exists to let a producer judge.
    //
    // ⚠ **A chromatic note stays chromatic** (2026-12-05): `retune` reads each note as a degree
    // of its own key and the distance above it, so a chord tone the generator wrote outside the
    // scale (a raised leading tone under the dominant) is moved by the same function and stays
    // that far outside. The check is therefore that every note keeps its function: a degree of
    // the file's key lands on a degree of the session's, and only a note that was chromatic in
    // its own key may be chromatic in ours. (It asked every note to land in the scale, which the
    // generator's own chromatic chord tones could never meet: red in MIDI Master's tree too.)
    let degrees = engine::theory::scale_semitones(ctx.scale);
    let foreign_degrees = engine::theory::scale_semitones(foreign.scale);
    for (track, original) in moved.lanes.iter().zip(&foreign.lanes) {
        for (note, before) in track.notes.iter().zip(&original.notes) {
            let was_diatonic = engine::theory::in_scale(
                i32::from(before.pitch),
                foreign.key_root,
                foreign_degrees,
            );
            let is_diatonic =
                engine::theory::in_scale(i32::from(note.pitch), ctx.key_root, degrees);
            assert_eq!(
                is_diatonic,
                was_diatonic,
                "a retuned note changed its function: {} ({}) became {} ({})",
                before.pitch,
                if was_diatonic {
                    "in its key"
                } else {
                    "chromatic"
                },
                note.pitch,
                if is_diatonic {
                    "in the session's key"
                } else {
                    "chromatic"
                }
            );
        }
    }

    // ⚠ **And it actually moved.** A `retune` that only relabelled the key would
    // pass every assertion above while leaving the loop in the wrong key — the
    // "fixture that passes for the wrong reason" shape.
    assert_ne!(
        contour(&moved),
        contour(&foreign),
        "the key was relabelled and the notes were left where they were"
    );

    // ⚠ The shape survives: same note count, same length. A transpose that
    // dropped or added notes would be a different take, not the same one moved.
    assert_eq!(
        moved.lanes.iter().map(|l| l.notes.len()).sum::<usize>(),
        foreign.lanes.iter().map(|l| l.notes.len()).sum::<usize>(),
        "retuning changed how many notes there are"
    );
}

#[test]
fn retuning_a_drum_take_leaves_every_pitch_alone() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a model");
    let mut kit = take(&model, &ctx, Part::Drums, 1);
    kit.key_root = 5;

    // ⛔ A drum's pitch is WHICH DRUM IT IS. "Transposing" a snare into a tom is
    // not a key change, and this is the same rule `vary` follows.
    let moved = engine::vary::retune(&kit, ctx.key_root, ctx.scale);
    assert_eq!(contour(&moved), contour(&kit), "a drum take was transposed");
    assert_eq!(
        moved.key_root, ctx.key_root,
        "the take still says which key it is in"
    );
}

/// A two-section arrangement that SHARES one melody clip between both sections,
/// which is the case the store exists for: verse 1 and verse 2 are the same beat.
fn two_verses(model: &StyleModel, ctx: &SessionContext) -> engine::pattern::Song {
    use engine::pattern::{PatternRef, Section, SectionKind, Song};
    use std::collections::BTreeMap;

    // ⚠ **Distinct ids, and the first cut of this got it wrong.** `take` names a
    // pattern `take-{seed}`, so building the melody and the kit at the same seed
    // gave both the id `take-1` — and `Song::patterns`, being a store keyed by
    // id, collapsed to a single entry. The test then reported that the melody
    // was never re-dreamed, which was true and had nothing to do with the code.
    let mut melody = take(model, ctx, Part::Melody, 1);
    melody.id = "melody-take".to_owned();
    let mut drums = take(model, ctx, Part::Drums, 1);
    drums.id = "drums-take".to_owned();

    let mut patterns = BTreeMap::new();
    patterns.insert(melody.id.clone(), melody.clone());
    patterns.insert(drums.id.clone(), drums.clone());

    let at = |id: &str| PatternRef {
        fade: None,
        pattern_id: id.to_owned(),
        bars: None,
    };
    let section = |start: u32| Section {
        kind: SectionKind::Verse,
        start_bar: start,
        bars: ctx.bars,
        patterns: [(Part::Melody, at(&melody.id)), (Part::Drums, at(&drums.id))]
            .into_iter()
            .collect(),
        drop_out_beats: 0,
        decay: false,
        markers: Vec::new(),
    };

    Song {
        id: "song".to_owned(),
        artist_id: "test".to_owned(),
        seed: 1,
        bpm: ctx.bpm,
        key_root: ctx.key_root,
        scale: ctx.scale,
        sections: vec![section(0), section(u32::from(ctx.bars))],
        time_sig_num: ctx.time_sig_num,
        time_sig_den: ctx.time_sig_den,
        patterns: patterns.into_iter().collect(),
        ppq: PPQ,
    }
}

#[test]
fn a_song_rendition_keeps_two_verses_sharing_one_beat() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");
    let song = two_verses(&model, &ctx);

    let rack = engine::vary::song_rack(&song, DISTANCE, 1, &[]);
    assert_eq!(rack.len(), engine::vary::CANDIDATES as usize);

    let one = &rack[0];
    let first = one.sections[0].patterns[&Part::Melody].pattern_id.clone();
    let second = one.sections[1].patterns[&Part::Melody].pattern_id.clone();

    // ⛔⛔ **SHARING IS THE POINT.** `Song::patterns` is a store because verse 1
    // and verse 2 are the same beat, and in these genres that is the rule rather
    // than an optimisation. Varying per SECTION instead of per PATTERN would give
    // the two verses different melodies — which is not a Re-Dream of the song, it
    // is a different song.
    assert_eq!(first, second, "the two verses stopped sharing a melody");
    assert_ne!(
        first,
        song.sections[0].patterns[&Part::Melody].pattern_id,
        "the melody was not re-dreamed at all"
    );

    // ⚠ Every ref names something the store holds, or the song cannot be drawn.
    for section in &one.sections {
        for reference in section.patterns.values() {
            assert!(
                one.patterns.contains_key(&reference.pattern_id),
                "a section points at a pattern nothing holds: {}",
                reference.pattern_id
            );
        }
    }
}

#[test]
fn a_locked_section_keeps_its_clip_through_a_song_rendition() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");
    let song = two_verses(&model, &ctx);
    let was = song.sections[0].patterns[&Part::Melody].pattern_id.clone();

    // Mike, 2026-09-09: "build option 2, locked sections keep their clip".
    let rack = engine::vary::song_rack(&song, DISTANCE, 1, &[(0, Part::Melody)]);
    let one = &rack[0];

    assert_eq!(
        one.sections[0].patterns[&Part::Melody].pattern_id,
        was,
        "a locked section was re-dreamed anyway"
    );
    // ⚠ And the UNLOCKED verse still moved, or this passes on a rack that does
    // nothing.
    assert_ne!(
        one.sections[1].patterns[&Part::Melody].pattern_id,
        was,
        "locking one section froze the whole song"
    );
    // ⛔ The locked ref still names something the store holds — the original has
    // to survive alongside the varied one.
    assert!(
        one.patterns.contains_key(&was),
        "the locked clip was dropped from the store"
    );
}

#[test]
fn a_song_rendition_never_re_dreams_the_drums() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");
    let song = two_verses(&model, &ctx);
    let was = song.sections[0].patterns[&Part::Drums].pattern_id.clone();

    let one = &engine::vary::song_rack(&song, DISTANCE, 1, &[])[0];
    assert_eq!(
        one.sections[0].patterns[&Part::Drums].pattern_id,
        was,
        "the kit was re-dreamed as a side effect of asking for a new melody"
    );
}

#[test]
fn retuning_into_a_shorter_scale_does_not_flatten_the_melody() {
    use engine::pattern::{Lane, LaneTrack, Note};

    // ⛔⛔ **THE BUG THIS PINS SHIPPED AND NO TEST SAW IT.** `move_by_function`
    // ended with `into[index.min(into.len() - 1)]`, which is harmless only while
    // both scales have the same number of degrees. Retuning a **7-degree** source
    // into a **5-degree** pentatonic collapsed every degree above the fifth onto
    // the same top note — a melody silently flattened into repeated pitches.
    //
    // ⚠ **And every existing assertion still passed**, because the flattened
    // notes were all still in key. "In scale" was necessary and nowhere near
    // sufficient.
    //
    // ⛔⛔ **THE FIRST VERSION OF THIS TEST COULD NOT FAIL EITHER, AND THAT IS
    // WORTH RECORDING.** It measured distinct pitches over a model's melody and
    // asserted `after * 2 >= before` — but the clamp takes 7 degrees to 5, and
    // 5 × 2 ≥ 7, so it passed against the broken code. A test written from a
    // real take could not isolate the defect; one note per degree can.
    //
    // ▶ So: **one note on each of the seven degrees**, ascending. Under a correct
    // wrap they stay seven distinct ascending pitches (the wrap carries octaves).
    // Under the clamp, degrees 5 and 6 both land on degree 4's semitone and the
    // top three notes become one.
    let degrees = engine::theory::scale_semitones(Scale::NaturalMinor);
    let root = 9u8; // A
                    // ⚠ **A real note cloned as the template**, rather than a literal listing
                    // every field. `Note` has no `Default`, and a hand-written literal here would
                    // stop compiling the next time it gains a field — which is a maintenance
                    // cost this test does not need to carry to make its point.
    let (_, source_model) = subjects().into_iter().next().expect("a melodic model");
    let template = take(&source_model, &ctx(), Part::Melody, 1)
        .lanes
        .iter()
        .flat_map(|l| l.notes.iter())
        .next()
        .expect("a melodic take has notes")
        .clone();
    let notes: Vec<Note> = degrees
        .iter()
        .enumerate()
        .map(|(at, step)| Note {
            start_tick: at as u32 * 240,
            len_ticks: 240,
            pitch: root + 48 + step,
            ..template.clone()
        })
        .collect();
    assert_eq!(notes.len(), 7, "the arrangement assumes a 7-degree source");

    let source = Pattern {
        lanes: vec![LaneTrack {
            lane: Lane::Melody,
            notes,
        }],
        key_root: root,
        scale: Scale::NaturalMinor,
        ..pattern_of(&ctx(), Part::Melody, 1, Vec::new())
    };

    let moved = engine::vary::retune(&source, root, Scale::MajorPentatonic);
    let pitches: Vec<u8> = moved.lanes[0].notes.iter().map(|n| n.pitch).collect();
    let distinct: BTreeSet<u8> = pitches.iter().copied().collect();

    assert_eq!(
        distinct.len(),
        7,
        "seven degrees collapsed to {} distinct pitches: {pitches:?}",
        distinct.len()
    );
    // ▶ And they still ascend, which is what "the melody keeps its shape" means.
    assert!(
        pitches.windows(2).all(|w| w[1] > w[0]),
        "the contour stopped ascending: {pitches:?}"
    );
}

#[test]
fn a_set_that_cannot_move_gets_no_draws_at_all() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a model");

    // ⛔⛔ **A DRUMS-ONLY SET USED TO BURN THE WHOLE BUDGET FOR AN EMPTY RACK.**
    // Every rendition of it is byte-identical to the original, so the distinctness
    // screen refused all 67 draws and the loop ran to the ceiling. `smf_read`
    // classifies a sample-pack drum loop as exactly this shape, and selecting a
    // `.mid` fills a rack — so walking a folder of drum loops paid 67 clones and
    // 67 hashes per row, on the thread a DAW draws its window from, to be told
    // "nothing".
    let drums_only = vec![take(&model, &ctx, Part::Drums, 1)];
    assert!(
        engine::vary::rack(&drums_only, DISTANCE, 1, &[]).is_empty(),
        "a drums-only set produced candidates it cannot have"
    );

    // ⚠ Same for a set every part of which the producer locked.
    let melody = vec![take(&model, &ctx, Part::Melody, 1)];
    assert!(
        engine::vary::rack(&melody, DISTANCE, 1, &[Part::Melody]).is_empty(),
        "a fully locked set produced candidates"
    );

    // ⚠ And a set with ONE movable part still fills, or the early-out is too eager.
    let mixed = vec![
        take(&model, &ctx, Part::Drums, 1),
        take(&model, &ctx, Part::Melody, 1),
    ];
    assert!(
        !engine::vary::rack(&mixed, DISTANCE, 1, &[]).is_empty(),
        "a set with a movable part came back empty"
    );
}

#[test]
fn distance_zero_is_the_take_itself() {
    let ctx = ctx();
    let (_, model) = subjects().into_iter().next().expect("a melodic model");
    let original = take(&model, &ctx, Part::Melody, 1);

    // ⚠ The dial is continuous rather than a switch with a surprising floor: at
    // zero a candidate is the take, so slot 1 and a zero-distance Re-Dream agree
    // and the rack has no discontinuity a producer can fall into.
    let same = vary(&original, 0.0, 1);
    assert_eq!(contour(&original), contour(&same));
}

/// ▶ **HOW DEEP THE SPACE ACTUALLY IS, MEASURED RATHER THAN CLAIMED.**
///
/// Mike, 2026-09-09: *"you need to have multiple generations of one melody/
/// chords/bassline/countermelody, along with multiple re-dreams, so that way the
/// plugin has literally millions upon millions of possibilities per style/artist/
/// producer without hitting a single snag on originality."*
///
/// ⚠ **This reports a FLOOR and never a total**, which is `skeleton.rs`' own
/// rule: the seen-set only grows from what was actually drawn, so *"the honest
/// readout is a floor"*. A total would be a ceiling the code cannot prove, and it
/// would reframe the product from inspiration that does not run out into a finite
/// catalogue you can exhaust.
#[test]
fn report_how_many_re_dreams_one_take_yields() {
    let ctx = ctx();
    let subjects = subjects();
    const DRAWS: u64 = 200;

    let mut worst = usize::MAX;
    let mut total = 0usize;
    let mut counted = 0usize;

    for (id, model) in &subjects {
        let original = take(model, &ctx, Part::Melody, 1);
        let distinct: BTreeSet<Vec<(u32, u8)>> = (1..=DRAWS)
            .map(|draw| contour(&vary(&original, DISTANCE, draw)))
            .collect();
        if distinct.len() < worst {
            worst = distinct.len();
            if distinct.len() < 8 {
                println!("  shallow: {id} yields only {} re-dreams", distinct.len());
            }
        }
        total += distinct.len();
        counted += 1;
    }

    let mean_dreams = total as f64 / counted as f64;
    println!(
        "
  re-dreams per take: {mean_dreams:.0} mean, {worst} worst, over {DRAWS} draws          and {counted} models"
    );
    println!(
        "  ▶ floor per model per part: {:.0} generations x {mean_dreams:.0} re-dreams",
        200.0
    );

    // ⛔ **A take that can only be varied a handful of ways is a real defect**,
    // not a curiosity: the rack asks for three distinct candidates on every
    // press, and a producer pressing Re-Dream repeatedly would start seeing
    // repeats immediately.
    assert!(
        worst >= 8,
        "some take yields only {worst} distinct re-dreams, so a rack of three          plus repeated presses would repeat almost at once"
    );
}

/// ⛔ **The rack never draws the same clip twice, and never the original.**
///
/// Four slots means four different clips. A duplicate would be the readout that
/// lies: a producer auditions two identical candidates and concludes the feature
/// does nothing.
#[test]
fn a_rack_holds_no_duplicates_and_never_the_original() {
    let ctx = ctx();
    for (id, model) in subjects() {
        let originals: Vec<Pattern> = [Part::Melody, Part::Bass, Part::Chords]
            .iter()
            .map(|&p| take(&model, &ctx, p, 1))
            .collect();

        let rack = engine::vary::rack(&originals, DISTANCE, 1, &[]);
        assert_eq!(
            rack.len(),
            engine::vary::CANDIDATES as usize,
            "{id}: the rack came back short"
        );

        let mut shapes: Vec<Vec<(u32, u8)>> =
            vec![originals.iter().flat_map(contour).collect::<Vec<_>>()];
        for rendition in &rack {
            shapes.push(rendition.iter().flat_map(contour).collect());
        }
        let distinct: BTreeSet<&Vec<(u32, u8)>> = shapes.iter().collect();
        assert_eq!(
            distinct.len(),
            shapes.len(),
            "{id}: the rack holds a duplicate, or a candidate is the original"
        );
    }
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let collected: Vec<f64> = values.collect();
    if collected.is_empty() {
        return 0.0;
    }
    collected.iter().sum::<f64>() / collected.len() as f64
}

/// Model ids by the directory they ship in, so a sweep can prove it covered
/// **both** kinds rather than twenty readings of one.
///
/// ⚠ Mike asked for "an artist/producer's generations". Those are two roster
/// directories with genuinely different grammars — a producer model is a beat
/// and a sound, an artist model is a voice — and a sweep that happened to pick
/// five of one would say nothing about the other.
fn by_kind() -> (BTreeSet<String>, BTreeSet<String>) {
    let scan = engine::dataset::files::scan(&data_dir()).expect("data/ must be readable");
    let mut artists = BTreeSet::new();
    let mut producers = BTreeSet::new();

    for (path, _) in &scan.files {
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let text = path.to_string_lossy().replace('\\', "/");
        if text.contains("/artists/") {
            artists.insert(id.to_owned());
        } else if text.contains("/producers/") {
            producers.insert(id.to_owned());
        }
    }
    (artists, producers)
}

/// The style settings a producer actually moves between generations.
///
/// ⚠ **Session settings rather than a second roster.** The key, the scale, the
/// meter, the bar count and the complexity switch are the dials on screen, and
/// each reaches a different part of the generators: complexity picks a different
/// reading of the same authored ranges, a scale changes which degrees exist at
/// all, and 3/4 moves every strong beat. A Re-Dream that holds in A minor 4/4
/// and collapses in 3/4 is a feature that works on the screenshot everyone takes
/// and nowhere else.
fn style_settings() -> Vec<(&'static str, SessionOverrides)> {
    vec![
        ("as authored", SessionOverrides::default()),
        (
            "D dorian, 8 bars",
            SessionOverrides {
                key_root: Some(2),
                scale: Some(Scale::Dorian),
                bars: Some(8),
                ..SessionOverrides::default()
            },
        ),
        (
            "complex, 3/4",
            SessionOverrides {
                complexity: Some(engine::context::Complexity::Complex),
                time_sig_num: Some(3),
                time_sig_den: Some(4),
                ..SessionOverrides::default()
            },
        ),
    ]
}

/// One generation to measure: a model, a mood or none, and a session.
struct Generation {
    label: String,
    model: StyleModel,
    ctx: SessionContext,
}

/// Twenty generations spread across both roster kinds and every style dial.
///
/// ⚠ **Picked by position, not by name.** A hand-written list of five models is
/// one somebody can quietly narrow until the gate passes — the reasoning
/// `subjects()` already gives — so this walks the melodic subjects of each kind
/// and takes them at a stride.
fn generations() -> Vec<Generation> {
    let (artists, producers) = by_kind();
    let melodic = subjects();
    assert!(
        melodic.iter().any(|(id, _)| artists.contains(id))
            && melodic.iter().any(|(id, _)| producers.contains(id)),
        "⛔ the roster kinds were read wrong — no melodic subject matched either \
         data/artists or data/producers, so this sweep would silently cover one kind"
    );

    let pick = |ids: &BTreeSet<String>, want: usize| -> Vec<(String, StyleModel)> {
        let of_kind: Vec<_> = melodic
            .iter()
            .filter(|(id, _)| ids.contains(id))
            .cloned()
            .collect();
        if of_kind.is_empty() {
            return Vec::new();
        }
        let stride = (of_kind.len() / want).max(1);
        of_kind.into_iter().step_by(stride).take(want).collect()
    };

    let mut chosen = pick(&artists, 3);
    chosen.extend(pick(&producers, 2));

    let mut out = Vec::new();
    for (id, model) in chosen {
        for (name, overrides) in style_settings() {
            out.push(Generation {
                label: format!("{id} — {name}"),
                ctx: SessionContext::from_model(&model, &overrides, 1),
                model: model.clone(),
            });
        }

        // ⚠ **A mood is a style generation too**, and it is the one dial that
        // rewrites the model rather than the session. Models offering none are
        // simply not asked — `modes::apply` refuses a mood a lineage does not
        // have, which `modes.rs` pins.
        if let Some(mood) = modes::modes_of(&model).first() {
            if let Ok(applied) = modes::apply(&model, &mood.name) {
                out.push(Generation {
                    label: format!("{id} — mood '{}'", mood.name),
                    ctx: SessionContext::from_model(&applied, &SessionOverrides::default(), 1),
                    model: applied,
                });
            }
        }
    }
    out.truncate(20);
    out
}

/// ⛔⛔ **THE SWEEP MIKE ASKED FOR: twenty style generations, both roster kinds.**
///
/// `a_re_dream_keeps_its_originals_dna_and_three_fresh_seeds_do_not` measures 24
/// models at **one** session — A minor, 4/4, four bars, as authored. That is the
/// claim proved across the roster; this is the claim proved across the
/// *product*, which is not the same axis. A producer changes key, meter, bar
/// count, complexity and mood between one generation and the next, and each of
/// those reaches different code.
///
/// ⚠ **The comparison is the same one, for the same reason**: a Re-Dream against
/// three fresh seeds of the *same* model at the *same* settings. An absolute
/// threshold would pass on any setting whose part barely varies.
#[test]
fn a_re_dream_holds_its_dna_across_twenty_style_generations() {
    let generations = generations();
    assert!(
        generations.len() >= 16,
        "⛔ only {} generations were built — a sweep that quietly narrows is the \
         failure this test exists to prevent",
        generations.len()
    );

    let mut losers: Vec<String> = Vec::new();
    let mut thin: Vec<String> = Vec::new();
    let mut dream_total = 0.0;
    let mut stranger_total = 0.0;
    let mut measured = 0.0;

    for Generation { label, model, ctx } in &generations {
        let original = take(model, ctx, Part::Melody, 1);

        // ⚠ Skipped rather than asserted: a mood or a complexity setting is
        // allowed to write a sparse part, and "closer than a stranger" over four
        // notes is measuring noise. Counted, so they cannot become all of them.
        if original.lanes.iter().map(|l| l.notes.len()).sum::<usize>() < 12 {
            thin.push(label.clone());
            continue;
        }

        let mask = onsets(&original);
        let shape = contour(&original);
        let dreams: Vec<Pattern> = (1..=3)
            .map(|draw| vary(&original, DISTANCE, draw))
            .collect();
        let strangers: Vec<Pattern> = (2..=4)
            .map(|seed| take(model, ctx, Part::Melody, seed))
            .collect();

        let dream = mean(dreams.iter().map(|p| overlap(&mask, &onsets(p))));
        let stranger = mean(strangers.iter().map(|p| overlap(&mask, &onsets(p))));
        dream_total += dream;
        stranger_total += stranger;
        measured += 1.0;

        // ⛔⛔ **A SETTING WHOSE OWN FRESH SEEDS AGREE CANNOT MEASURE THIS.**
        // The comparison is "closer to the original than a stranger is", so it
        // needs the strangers to actually be strangers. `ny-drill-2010s-147-dark-bell` at Complex 3/4
        // draws melodies that overlap *each other* at 0.873 — three seeds of one
        // near-constant part — and against that a perfectly good Re-Dream at
        // 0.800 "loses". This is the file header's own warning arriving on the
        // style axis rather than the drum one, and excluding it is the same
        // judgement `subjects()` makes about a part with four notes in it.
        //
        // ⚠ **Named in the output, never silently dropped**, and the measured
        // floor below is what stops the exclusions becoming the whole sweep.
        if stranger >= UNMEASURABLE {
            dream_total -= dream;
            stranger_total -= stranger;
            measured -= 1.0;
            thin.push(format!("{label} (seeds agree at {stranger:.3})"));
            continue;
        }

        if dream <= stranger {
            losers.push(format!(
                "{label}: onset overlap {dream:.3} did not beat three fresh seeds at {stranger:.3}"
            ));
            continue;
        }

        let dream_shape = mean(dreams.iter().map(|p| contour_match(&shape, &contour(p))));
        let stranger_shape = mean(strangers.iter().map(|p| contour_match(&shape, &contour(p))));
        if dream_shape <= stranger_shape {
            losers.push(format!(
                "{label}: contour {dream_shape:.3} did not beat fresh seeds at {stranger_shape:.3}"
            ));
        }

        // ⛔ The register bound holds at every setting, not only the one the
        // roster sweep uses — a Re-Dream that climbs an octave in 3/4 would
        // collide with whatever part lives up there.
        let (low, high) = register(&original).expect("the original has notes");
        for dream in &dreams {
            if let Some((dlow, dhigh)) = register(dream) {
                assert!(
                    dlow >= low && dhigh <= high,
                    "{label}: a re-dream left the original's register: {dlow}..{dhigh} outside {low}..{high}"
                );
            }
        }

        // ⛔ **Four different clips, at every setting.** The rack's distinctness
        // is pinned elsewhere on one session; a meter or a mood that shrinks the
        // space is exactly how a rack starts repeating.
        let mut seen: BTreeSet<Vec<(u32, u8)>> = BTreeSet::new();
        seen.insert(shape.clone());
        for dream in &dreams {
            assert!(
                seen.insert(contour(dream)),
                "{label}: the rack repeated a clip — four slots must be four takes"
            );
        }
    }

    assert!(
        losers.is_empty(),
        "⛔ Re-Dreams no closer to their original than a fresh seed, which is what \
         `seed+1` looks like:\n  {}",
        losers.join("\n  ")
    );
    assert!(
        measured >= 12.0,
        "⛔ only {measured} of {} generations had enough melody to measure; skipped: {thin:?}",
        generations.len()
    );

    println!(
        "\n  across {} style generations: re-dream overlap {:.3} vs fresh seeds {:.3}{}",
        measured as usize,
        dream_total / measured,
        stranger_total / measured,
        if thin.is_empty() {
            String::new()
        } else {
            format!("\n  (too sparse to measure: {})", thin.join(", "))
        }
    );
}

/// A melody **drawn by hand in the roll**, with no generator anywhere in it.
///
/// ⚠ **In the session's scale on purpose.** A producer may draw whatever they
/// like, but a fixture that left the key would make every "is it still in the
/// key" assertion below unfalsifiable — the lesson
/// `a_previewed_loop_is_moved_into_the_session_key_by_function` records in
/// capitals. Every degree used is in A natural minor.
///
/// ⚠ **Seed 0 and a hand-written id**, because nothing generated this: it is the
/// state the app is in after a producer clicks sixteen notes in.
fn drawn_melody(ctx: &SessionContext) -> Pattern {
    let degrees = [0u8, 3, 5, 7, 5, 3, 2, 0, 3, 7, 8, 7, 5, 3, 2, 0];
    let notes = degrees
        .iter()
        .enumerate()
        .map(|(index, degree)| engine::pattern::Note {
            start_tick: index as u32 * PPQ,
            len_ticks: PPQ - 20,
            pitch: 45 + ctx.key_root + degree,
            vel: 96,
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
        .collect();

    let mut drawn = pattern_of(
        ctx,
        Part::Melody,
        0,
        vec![LaneTrack {
            lane: engine::pattern::Lane::Melody,
            notes,
        }],
    );
    drawn.id = "drawn-by-hand".to_owned();
    drawn
}

/// ⛔⛔ **A LINE THE PRODUCER DREW, AND THE OTHER THREE GENERATORS AROUND IT.**
///
/// Mike, 2026-09-09: *"draw a melody into it without using a generation to ensure
/// that the other generator's generations follow it for the melody/bassline/
/// chords/countermelody and that the 'Re-Dream' dreams correctly."*
///
/// ## ⚠ What "follow it" means, stated plainly because it is narrower than it sounds
///
/// **Nothing in the engine reads the drawn notes.** `compose::Request` carries no
/// field for them and `parts::render` takes `(model, ctx, seeds, part)` — so the
/// bass is not written against your contour. What the siblings follow is the
/// **record**: the session's key and scale, and the one harmonic plan
/// `parts::chord_plan` answers for a song seed, which every part is written
/// against. Draw in the key and they agree with you; draw *out* of it and they
/// will not follow you there.
///
/// ▶ That is a real product answer rather than a limit of this test, and it is
/// why the assertions below are about the record and the rack rather than about
/// correlation with a hand-drawn contour.
///
/// ## What is actually proved
///
/// 1. The siblings are written against **one** record, and a different record is
///    a different plan.
/// 2. They play in the session's key — the key the drawn line is in.
/// 3. The rack moves **all four parts together**, slot by slot, drums untouched.
/// 4. ⛔ Each rendition's melody is closer to **the drawn line** than the model's
///    own melodies are. This is the assertion that cannot pass by accident: the
///    engine has never seen those notes, so a Re-Dream that quietly regenerated
///    instead of varying would lose it every time.
#[test]
fn a_drawn_melody_leads_the_record_and_the_rack_moves_every_part_with_it() {
    const RECORD: u64 = 7;
    let (id, model) = subjects().into_iter().next().expect("a melodic model");
    let ctx = ctx();
    let drawn = drawn_melody(&ctx);

    // The producer presses Generate on the other three tabs. `take` shares one
    // seed across `Seeds`, which is what "the same record" is.
    let bass = take(&model, &ctx, Part::Bass, RECORD);
    let chords = take(&model, &ctx, Part::Chords, RECORD);
    let counter = take(&model, &ctx, Part::Counter, RECORD);
    let kit = take(&model, &ctx, Part::Drums, RECORD);

    // ---- 1. One record, and a different one really is different ------------
    let plan = engine::parts::chord_plan(&model, &ctx, RECORD);
    assert!(!plan.is_empty(), "{id}: the record has no harmonic plan");
    let elsewhere = (RECORD + 1..RECORD + 4)
        .map(|seed| engine::parts::chord_plan(&model, &ctx, seed))
        .any(|other| other != plan);
    assert!(
        elsewhere,
        "{id}: three other song seeds gave the identical progression — then the \
         plan is a constant and 'they follow the record' means nothing"
    );

    // ---- 2. They play in the key the drawn line is in -----------------------
    //
    // ⚠ **A majority rather than every note.** Models author chromaticism on
    // purpose — `halfStepDissonance` is a shipped melody key — so "every note in
    // scale" would fail on a correct generation. A part in a *different key*
    // cannot reach four fifths.
    let degrees = engine::theory::scale_semitones(ctx.scale);
    for part in [&bass, &chords, &counter] {
        let pitches: Vec<u8> = part
            .lanes
            .iter()
            .flat_map(|lane| lane.notes.iter())
            .map(|note| note.pitch)
            .collect();
        if pitches.is_empty() {
            continue;
        }
        let inside = pitches
            .iter()
            .filter(|pitch| engine::theory::in_scale(i32::from(**pitch), ctx.key_root, degrees))
            .count();
        let share = inside as f64 / pitches.len() as f64;
        assert!(
            share >= 0.8,
            "{id}: {:?} put {:.0}% of its notes in the session's key — it is not \
             playing in the key the drawn melody is in",
            part.part,
            share * 100.0
        );
    }

    // ---- 3. The rack moves every part together -----------------------------
    let originals = vec![
        drawn.clone(),
        bass.clone(),
        chords.clone(),
        counter.clone(),
        kit.clone(),
    ];
    let renditions = engine::vary::rack(&originals, DISTANCE, 1, &[]);
    assert_eq!(
        renditions.len(),
        engine::vary::CANDIDATES as usize,
        "the rack is not {} deep",
        engine::vary::CANDIDATES
    );

    for (slot, rendition) in renditions.iter().enumerate() {
        assert_eq!(
            rendition.len(),
            originals.len(),
            "slot {} dropped a part — a rendition is every part or it is not one",
            slot + 2
        );
        for (was, now) in originals.iter().zip(rendition) {
            assert_eq!(was.part, now.part, "slot {} reordered the parts", slot + 2);
        }
        // ⛔ The drums are never re-dreamed, named as locked or not.
        let their_kit = rendition
            .iter()
            .find(|pattern| pattern.part == Part::Drums)
            .expect("the kit is in the rendition");
        assert_eq!(
            contour(their_kit),
            contour(&kit),
            "slot {} moved the drums",
            slot + 2
        );
    }

    // ---- 4. ⛔ The drawn line survives into every slot ----------------------
    //
    // The engine has never seen these notes. A candidate closer to them than the
    // model's own melodies are can only have been varied *from* them.
    let mask = onsets(&drawn);
    let shape = contour(&drawn);
    let strangers: Vec<Pattern> = (1..=3)
        .map(|seed| take(&model, &ctx, Part::Melody, seed))
        .collect();
    let stranger = mean(strangers.iter().map(|p| overlap(&mask, &onsets(p))));
    let stranger_shape = mean(strangers.iter().map(|p| contour_match(&shape, &contour(p))));

    let mut kept = Vec::new();
    for (slot, rendition) in renditions.iter().enumerate() {
        let melody = rendition
            .iter()
            .find(|pattern| pattern.part == Part::Melody)
            .expect("the melody is in the rendition");

        assert_ne!(
            contour(melody),
            shape,
            "slot {} handed back the drawn melody unchanged",
            slot + 2
        );

        let held = overlap(&mask, &onsets(melody));
        let held_shape = contour_match(&shape, &contour(melody));
        kept.push(held);
        assert!(
            held > stranger,
            "⛔ slot {}: the re-dream keeps {held:.3} of the drawn line while the \
             model's own melodies keep {stranger:.3} — this candidate was \
             GENERATED, not dreamed from what the producer drew",
            slot + 2
        );
        assert!(
            held_shape > stranger_shape,
            "⛔ slot {}: contour {held_shape:.3} against strangers at \
             {stranger_shape:.3} — the notes were re-pitched into a different melody",
            slot + 2
        );
    }

    println!(
        "\n  a drawn line, re-dreamed: slots keep {} of it; the model's own \
         melodies keep {stranger:.3}",
        kept.iter()
            .map(|held| format!("{held:.3}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// ⛔⛔ TASK-245: **a Re-Dream is screened against the reference too.** With a
/// model's own melody as the reference, a Re-Dream at the default distance
/// keeps enough of the line to land on it (watched red: the plain rack does),
/// and the screened rack draws those renditions again. With no reference it is
/// the plain rack, draw for draw.
///
/// ⚠ Measured over twelve models, 2026-11-02: at 0.5, 21 renditions landed and
/// 2 stayed after eight redraws; at 0.3, 30 and 10; at 0.1, 28 and 21. A near
/// Re-Dream keeps its contour by design, so the nearer it is the more often
/// the redraws run out, which the panel then says.
#[test]
fn a_re_dream_that_lands_on_the_reference_is_drawn_again() {
    use engine::novelty::ReferenceCheck;
    let ctx = ctx();
    let close = |check: &ReferenceCheck, rack: &[Vec<Pattern>]| {
        rack.iter()
            .filter(|r| {
                r.iter()
                    .any(|p| check.hits(p.part, &p.lanes, p.ticks_per_bar()))
            })
            .count()
    };
    // ⚠ Totals, not per model: some models' renditions all keep the line, and
    // eight redraws cannot get away from it. That is the case the panel
    // reports (`reference_close`); most must get clear.
    let (mut landed, mut stayed) = (0, 0);
    for (id, model) in subjects().into_iter().take(12) {
        let originals = vec![take(&model, &ctx, Part::Melody, 1)];
        let notes: Vec<&[engine::pattern::Note]> = originals[0]
            .lanes
            .iter()
            .map(|l| l.notes.as_slice())
            .collect();
        let check = ReferenceCheck::new(&notes, &[], originals[0].ticks_per_bar());

        let plain = engine::vary::rack(&originals, DISTANCE, 1, &[]);
        let screened = engine::vary::rack_clear_of(&originals, DISTANCE, 1, &[], Some(&check));
        let (before, after) = (close(&check, &plain), close(&check, &screened));
        landed += before;
        assert!(
            after <= before,
            "{id}: the screened rack is closer ({after}) than the plain one ({before})"
        );
        stayed += after;
        assert_eq!(
            engine::vary::rack_clear_of(&originals, DISTANCE, 1, &[], None),
            engine::vary::rack(&originals, DISTANCE, 1, &[]),
            "{id}: with no reference the rack must not move"
        );
    }
    println!("Re-Dreams: {landed} landed on the reference, {stayed} stayed after redraws");
    assert!(
        landed > 0,
        "no near Re-Dream landed on its own line: nothing was tested"
    );
    assert!(
        stayed * 4 <= landed,
        "the redraws cleared too few: {landed} landed and {stayed} stayed"
    );
}

/// With no reference, a whole song's Re-Dream is the plain one, draw for draw.
#[test]
fn a_song_re_dream_with_no_reference_is_unchanged() {
    let model = shipped().remove("trap").expect("trap ships");
    let song = engine::arrange::generate(&model, &SessionContext::default(), 3).expect("arranges");
    assert_eq!(
        engine::vary::song_rack_clear_of(&song, DISTANCE, 1, &[], None),
        engine::vary::song_rack(&song, DISTANCE, 1, &[])
    );
}
