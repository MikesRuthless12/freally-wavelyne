//! The five macro knobs (FMM-M07).
//!
//! ⛔⛔ **THE CLAIM THIS FILE EXISTS TO HOLD IS THE SAME NEGATIVE ONE
//! `complexity.rs` HOLDS**, and it is stronger here because there are five knobs
//! rather than one switch: *the knobs scale within what a model authored and
//! never override it.* FMM-M07 states the promise as *"centre = exactly what
//! this artist does, and turning it is an explicit, visible departure."*
//!
//! ⛔ **Centre must be BYTE-IDENTICAL, not approximately identical.** Every
//! saved seed in every producer's project was generated with no knobs at all, so
//! the day this ships a centred knob has to consume the rng exactly as the code
//! before it did — or every one of those seeds reproduces a different beat.
//! `a_centred_knob_draws_the_same_number` is that, at the arithmetic; the rest of
//! the suite is that at the whole-pattern level, because every other test builds
//! a `SessionContext::default()`.

use engine::context::{
    draw_leaning, draws_for, Complexity, Humanize, Knob, Macros, SessionContext,
};
use engine::generators::read;
use engine::rng;
use serde_json::json;

/// ⛔ **The property everything else rests on.** At centre the draw is one
/// `random_range` off the stream, which is what the code before macros existed
/// did — so a producer's saved seed reproduces its own beat.
#[test]
fn a_centred_knob_draws_the_same_number() {
    for seed in 0..64u64 {
        let mut plain = rng::root_stream(seed);
        let expected: f64 = rand::Rng::random_range(&mut plain, 2.0..=6.0);

        let mut through = rng::root_stream(seed);
        let got = draw_leaning(0.0, 2.0, 6.0, &mut through);
        assert_eq!(got, expected, "seed {seed}");
    }
}

/// ⚠ And it consumes exactly one number, so everything drawn *after* it on the
/// same stream is unmoved too. A draw that returned the right value from the
/// wrong position would pass the test above and still move every later note.
#[test]
fn a_centred_knob_leaves_the_stream_where_it_found_it() {
    let mut plain = rng::root_stream(9);
    let _: f64 = rand::Rng::random_range(&mut plain, 2.0..=6.0);
    let after_plain: f64 = rand::Rng::random_range(&mut plain, 0.0..=1.0);

    let mut through = rng::root_stream(9);
    let _ = draw_leaning(0.0, 2.0, 6.0, &mut through);
    let after_macro: f64 = rand::Rng::random_range(&mut through, 0.0..=1.0);

    assert_eq!(after_plain, after_macro);
}

#[test]
fn the_number_of_draws_grows_with_the_knob_and_is_one_at_centre() {
    assert_eq!(draws_for(0.0), 1);
    assert_eq!(draws_for(-0.0), 1);
    assert!(draws_for(0.5) > 1);
    assert!(draws_for(1.0) > draws_for(0.5));
    // Symmetric: turning down is as strong as turning up.
    assert_eq!(draws_for(-1.0), draws_for(1.0));
}

/// ⛔ A knob turned up must raise the average without making the top the only
/// answer — `Complexity::draw`'s rule inherited: *"the range is the model's
/// statement about its own spread, and collapsing it would turn a switch into a
/// different model."*
#[test]
fn turning_a_knob_up_raises_the_average_and_keeps_every_value_reachable() {
    let mut low = 0.0;
    let mut high = 0.0;
    let mut saw_small = false;
    for seed in 0..400u64 {
        low += draw_leaning(0.0, 0.0, 1.0, &mut rng::root_stream(seed));
        let busy = draw_leaning(1.0, 0.0, 1.0, &mut rng::root_stream(seed));
        high += busy;
        if busy < 0.25 {
            saw_small = true;
        }
    }
    assert!(high > low, "turning it up should raise the average");
    assert!(saw_small, "the low end must stay reachable");
}

/// ⛔⛔ **The rule the whole feature must not break.** An exact number is the
/// model being specific; a knob that moved it would be overriding the artist
/// rather than scaling within them.
#[test]
fn a_knob_cannot_move_a_value_the_model_stated_exactly() {
    let block = json!({ "densityPerBar": 4.0 });
    for amount in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
        let macros = Macros {
            density: amount,
            ..Macros::default()
        };
        let got = read::number_leaning(
            "melody",
            Some(&block),
            "densityPerBar",
            0.0,
            Complexity::Authored,
            macros,
            &mut rng::root_stream(3),
        );
        assert_eq!(got, 4.0, "the knob moved an exact value at {amount}");
    }
}

/// ⚠ A parameter absent from `LEANING` is untouched by every knob, by
/// construction — so a knob cannot reach a parameter nobody declared it may.
#[test]
fn a_knob_only_reaches_the_parameters_its_table_declares() {
    let block = json!({ "somethingNobodyDeclared": [1.0, 9.0] });
    let busy = Macros {
        density: 1.0,
        complexity: 1.0,
        syncopation: 1.0,
        ..Macros::default()
    };
    let plain = read::number_leaning(
        "melody",
        Some(&block),
        "somethingNobodyDeclared",
        0.0,
        Complexity::Authored,
        Macros::default(),
        &mut rng::root_stream(11),
    );
    let leaned = read::number_leaning(
        "melody",
        Some(&block),
        "somethingNobodyDeclared",
        0.0,
        Complexity::Authored,
        busy,
        &mut rng::root_stream(11),
    );
    assert_eq!(plain, leaned);
}

/// ⛔ One knob is one knob. Turning Density must not move what Syncopation
/// owns, or the five controls are one control with five labels.
#[test]
fn one_knob_does_not_move_another_knobs_parameter() {
    let block = json!({ "syncopation": [0.0, 1.0] });
    let base = read::number_leaning(
        "drums",
        Some(&block),
        "syncopation",
        0.0,
        Complexity::Authored,
        Macros::default(),
        &mut rng::root_stream(5),
    );
    let density_up = read::number_leaning(
        "drums",
        Some(&block),
        "syncopation",
        0.0,
        Complexity::Authored,
        Macros {
            density: 1.0,
            ..Macros::default()
        },
        &mut rng::root_stream(5),
    );
    assert_eq!(base, density_up, "the density knob moved syncopation");
}

/// ⛔⛔ **Looser means LESS snapping.** `Humanize::quantize_strength`'s own doc:
/// *"1.0 snaps hard to the grid; 0.0 leaves the raw performance offset."* A
/// version that scaled all three fields together made "loose" quantise harder.
#[test]
fn the_humanize_knob_moves_quantise_the_opposite_way_to_the_others() {
    let held = Humanize {
        quantize_strength: 0.8,
        velocity_var: 0.1,
        timing_jitter_ms: Default::default(),
        ..Humanize::default()
    };
    let loose = Macros {
        humanize: 1.0,
        ..Macros::default()
    }
    .humanized(&held);
    assert!(loose.quantize_strength < held.quantize_strength);
    assert!(loose.velocity_var > held.velocity_var);

    let tight = Macros {
        humanize: -1.0,
        ..Macros::default()
    }
    .humanized(&held);
    assert!(tight.quantize_strength > held.quantize_strength);
    assert!(tight.velocity_var < held.velocity_var);
}

#[test]
fn a_centred_humanize_knob_changes_nothing() {
    let held = Humanize {
        quantize_strength: 0.8,
        velocity_var: 0.1,
        timing_jitter_ms: Default::default(),
        ..Humanize::default()
    };
    assert_eq!(Macros::default().humanized(&held), held);
}

/// ⛔ **Whole octaves, never a free offset.** Seven semitones would change the
/// part's key against everything else in the record; an octave leaves every
/// pitch class where it was.
#[test]
fn the_register_knob_moves_in_octaves_or_not_at_all() {
    for amount in [-1.0f32, -0.6, -0.4, 0.0, 0.4, 0.6, 1.0] {
        let shift = Macros {
            register: amount,
            ..Macros::default()
        }
        .register_shift();
        assert_eq!(shift % 12, 0, "not a whole octave at {amount}");
    }
    assert_eq!(Macros::default().register_shift(), 0);
    assert!(
        Macros {
            register: 1.0,
            ..Macros::default()
        }
        .register_shift()
            > 0
    );
}

/// ⚠ Every one of these arrives from a webview, where `NaN` is a
/// `JSON.stringify` away. The safe answer is always "what the artist does".
#[test]
fn a_nan_knob_reads_as_centred() {
    let broken = Macros {
        density: f32::NAN,
        register: f32::INFINITY,
        humanize: f32::NAN,
        ..Macros::default()
    };
    assert_eq!(broken.amount(Knob::Density), 0.0);
    assert_eq!(broken.register_shift(), 0);
    let held = Humanize::default();
    assert_eq!(broken.humanized(&held), held);
}

/// ⚠ A payload can hold anything; the knob's own range is 1.0 either way.
#[test]
fn a_knob_past_its_ends_is_clamped_rather_than_believed() {
    let wild = Macros {
        density: 50.0,
        ..Macros::default()
    };
    assert_eq!(wild.amount(Knob::Density), 1.0);
    assert_eq!(draws_for(wild.amount(Knob::Density)), draws_for(1.0));
}

/// ⚠ A project written before the knobs existed has no `macros` key at all, and
/// absent has to mean every knob centred rather than a parse error.
///
/// ⛔ **Built by REMOVING the key from a real context**, not by hand-writing
/// JSON. A literal would be this test's own opinion about the session schema —
/// it needed three corrections before it parsed at all — and would go stale the
/// next time a field is added, failing for a reason that has nothing to do with
/// macros.
#[test]
fn a_session_written_before_the_knobs_existed_reads_as_centred() {
    let mut older = serde_json::to_value(SessionContext::default()).expect("a context");
    older
        .as_object_mut()
        .expect("an object")
        .remove("macros")
        .expect("the key this test is about");

    let parsed: SessionContext = serde_json::from_value(older).expect("an older session");
    assert!(parsed.macros.is_empty());
    // ⚠ **Absence is asserted through the reader, not only on the field.** An
    // empty map is only correct because `macros_for` turns a missing part into
    // centre, which is the promise a project written before the knobs existed
    // depends on.
    for part in engine::pattern::PART_ORDER {
        assert_eq!(parsed.macros_for(part), Macros::default());
    }
}

/// ⛔⛔ **THE KNOBS ARE PER GENERATOR, AND THAT HAS TO BE TRUE OF THE NOTES
/// RATHER THAN ONLY OF THE MAP** (TASK-209).
///
/// `SessionContext::macros` was one `Macros` for the whole session until Song
/// Mode needed them: `compose::song` builds all five parts from a single
/// context, so a bare set of knobs could only have reached it by picking one
/// part's and applying it to the other four. The map fixes that — but a map
/// whose entries every generator read would be the same defect with more
/// bookkeeping.
///
/// So: the same knob, at the same value, under two different parts. The kick
/// answers the one filed under `Drums` and ignores the one filed under
/// `Melody`. ⚠ **The second half is the one that matters** — without it this
/// passes on a `macros_for` that ignores its argument.
#[test]
fn a_knob_reaches_the_generator_it_is_filed_under_and_no_other() {
    use engine::pattern::Part;
    use engine::{parts, StyleModel};
    use std::collections::BTreeMap;

    // A kick whose density is a *range*, because only a range leans — an exact
    // number is the model being specific and `number_macro` returns it whole.
    let model: StyleModel = serde_json::from_value(json!({
        "id": "knobbed",
        "type": "genre",
        "name": "Knobbed",
        "session": { "keys": { "values": ["Cm"] }, "scales": { "values": ["natural_minor"] } },
        "drums": { "kick": { "densityPerBar": [2, 8], "syncopation": [0.0, 1.0] } }
    }))
    .expect("the model must parse");

    let turned = Macros {
        density: 1.0,
        ..Macros::default()
    };
    let kicks = |macros: BTreeMap<Part, Macros>| -> usize {
        let ctx = SessionContext {
            bars: 4,
            macros,
            ..SessionContext::default()
        };
        // ⚠ Summed over seeds for `complexity.rs`' stated reason: a knob leans
        // the draw rather than clamping it, so any single seed may go either
        // way and a per-seed assertion would be asking for a different feature.
        (0..60u64)
            .map(|seed| {
                parts::render(&model, &ctx, parts::Seeds::shared(seed), Part::Drums)
                    .iter()
                    .filter(|lane| lane.lane == engine::pattern::Lane::Kick)
                    .map(|lane| lane.notes.len())
                    .sum::<usize>()
            })
            .sum()
    };

    let centred = kicks(BTreeMap::new());
    let on_drums = kicks(BTreeMap::from([(Part::Drums, turned)]));
    let on_melody = kicks(BTreeMap::from([(Part::Melody, turned)]));

    assert!(
        on_drums > centred,
        "the Density knob filed under Drums wrote {on_drums} kicks against a centred {centred}"
    );
    assert_eq!(
        on_melody, centred,
        "a knob filed under Melody moved the kick: {on_melody} against a centred {centred}"
    );
}

// ── All five knobs reach a generator, not two of them reaching the kick ──────
//
// ⛔⛔ **THE DEFECT THESE CLOSE, MEASURED BEFORE THEY WERE WRITTEN** (TASK-220).
// `read::lean_amount` was the only router from a knob to a parameter and its
// only caller was `number_macro`, called twice — both on `"drums.kick"`. So
// Density and Syncopation moved the kick, and Complexity, Humanize and Register
// moved nothing at all.
//
// The `LEANING` rows for `bassline.rhythm`, `chords.harmonicRhythm`,
// `chords.chordDurationBeats`, `melody.densityPerBar` and
// `countermelody.densityRatio` were all read through
// `read::leaning(ctx.complexity, …)` — the Simple/Complex **switch** — so a row
// could be live for the switch and dead for the knob, and five of seven were.
//
// ⚠ **The thirteen tests above could not have caught it.** Every one of them
// tests the arithmetic — `draw_leaning`, `lean_amount`, `humanized`,
// `register_shift` — and none asks whether a generator honours a knob. These do.

use std::collections::BTreeMap;

use engine::pattern::Part;

/// A model that authors a RANGE for every key a knob may lean.
///
/// ⚠ Only a range leans — an exact number is the model being specific — so a
/// fixture of scalars would measure nothing whatever the knobs did.
fn macro_model() -> engine::StyleModel {
    serde_json::from_value(json!({
        "id": "knobbed",
        "type": "genre",
        "name": "Knobbed",
        "session": { "keys": { "values": ["Cm"] }, "scales": { "values": ["natural_minor"] } },
        "chords": {
            "progressionFamilies": [{ "roman": ["i", "VI", "III", "VII"], "weight": 1 }],
            "harmonicRhythm": "1_per_bar",
            "chordDurationBeats": [2, 8],
            "voicing": { "register": [48, 72] }
        },
        "melody": { "register": [60, 84], "densityPerBar": [2, 8] },
        "countermelody": { "densityRatio": [0.2, 0.9], "styles": "answer_lick" },
        "bassline": { "rhythm": "mirror_kick", "register": [36, 55] }
    }))
    .expect("the fixture model must parse")
}

/// One knob, turned on one part.
fn turned(part: Part, macros: Macros) -> BTreeMap<Part, Macros> {
    BTreeMap::from([(part, macros)])
}

/// Notes the melody writes, over enough seeds for an average to mean something.
fn melody_notes(macros: BTreeMap<Part, Macros>) -> usize {
    let model = macro_model();
    let ctx = SessionContext {
        bars: 4,
        macros,
        ..SessionContext::default()
    };
    // ⚠ Summed over seeds, for `complexity.rs`' stated reason: a knob leans the
    // draw rather than clamping it, so any single seed may go either way.
    (0..60u64)
        .map(|seed| {
            engine::parts::render(
                &model,
                &ctx,
                engine::parts::Seeds::shared(seed),
                Part::Melody,
            )
            .iter()
            .map(|lane| lane.notes.len())
            .sum::<usize>()
        })
        .sum()
}

#[test]
fn the_density_knob_reaches_the_melody_and_not_only_the_kick() {
    let centred = melody_notes(BTreeMap::new());
    let busy = melody_notes(turned(
        Part::Melody,
        Macros {
            density: 1.0,
            ..Macros::default()
        },
    ));
    assert!(
        busy > centred,
        "Density wrote {busy} melody notes against a centred {centred} — \
         `melody.densityPerBar` is a `Knob::Density` row and must answer it"
    );
}

#[test]
fn a_knob_on_another_part_leaves_this_one_alone() {
    // ⛔ **The half that makes the one above mean something.** Per-generator is
    // the whole promise of the five knobs; a Density turned on the drums that
    // moved the melody would be one control with five labels.
    let centred = melody_notes(BTreeMap::new());
    let elsewhere = melody_notes(turned(
        Part::Drums,
        Macros {
            density: 1.0,
            ..Macros::default()
        },
    ));
    assert_eq!(elsewhere, centred, "a Drums knob moved the melody");
}

#[test]
fn the_register_knob_moves_the_notes_it_used_to_move_nothing_at_all() {
    let pitches = |macros: BTreeMap<Part, Macros>| -> Vec<u8> {
        let model = macro_model();
        let ctx = SessionContext {
            bars: 4,
            macros,
            ..SessionContext::default()
        };
        engine::parts::render(&model, &ctx, engine::parts::Seeds::shared(11), Part::Melody)
            .iter()
            .flat_map(|lane| lane.notes.iter().map(|note| note.pitch))
            .collect()
    };

    let centred = pitches(BTreeMap::new());
    assert!(!centred.is_empty(), "the fixture must write notes");
    let down = pitches(turned(
        Part::Melody,
        Macros {
            register: -1.0,
            ..Macros::default()
        },
    ));

    // ⚠ **An octave exactly**, which is `register_shift`'s own promise: a free
    // offset would change the part's key against everything else in the record.
    let lowest = |v: &[u8]| v.iter().copied().min().unwrap_or(0);
    assert_eq!(
        i32::from(lowest(&centred)) - i32::from(lowest(&down)),
        12,
        "Register -1 did not move the melody down one octave"
    );
}

#[test]
fn the_humanize_knob_reaches_a_rendered_part() {
    // ⛔ `Macros::humanized` had no caller outside this file, so the Tight/Loose
    // knob moved no note in the product. `humanize` reads it per part now.
    let velocities = |macros: BTreeMap<Part, Macros>| -> Vec<u8> {
        let model = macro_model();
        let mut ctx = SessionContext {
            bars: 4,
            macros,
            ..SessionContext::default()
        };
        // ⚠ The model's own feel is what the knob SCALES, so a fixture with no
        // velocity spread would be unmoved however far the knob went.
        ctx.humanize.velocity_var = 0.3;
        engine::parts::render(&model, &ctx, engine::parts::Seeds::shared(5), Part::Melody)
            .iter()
            .flat_map(|lane| lane.notes.iter().map(|note| note.vel))
            .collect()
    };

    let centred = velocities(BTreeMap::new());
    let loose = velocities(turned(
        Part::Melody,
        Macros {
            humanize: 1.0,
            ..Macros::default()
        },
    ));
    assert_eq!(
        centred.len(),
        loose.len(),
        "the knob must not add or drop notes"
    );
    assert_ne!(centred, loose, "the Humanize knob changed no velocity");
}

/// ⛔ **Feel turned loose moves a melodic part in time** (Mike, 2026-11-15).
/// No style authors a timing spread for the melody, the counter, the bass or
/// the chords, and the knob scales the spread a style authors, so Feel moved
/// their velocities alone. ⚠ Tight and centred stay on the grid, so no default
/// beat moves; ⚠ a chord moves as one, never rolled apart.
#[test]
fn the_humanize_knob_loosens_a_melodic_parts_timing() {
    let onsets = |part: Part, humanize: f32, seed: u64| -> Vec<Vec<u32>> {
        let ctx = SessionContext {
            bars: 4,
            macros: turned(
                part,
                Macros {
                    humanize,
                    ..Macros::default()
                },
            ),
            ..SessionContext::default()
        };
        engine::parts::render(
            &macro_model(),
            &ctx,
            engine::parts::Seeds::shared(seed),
            part,
        )
        .iter()
        .map(|lane| lane.notes.iter().map(|note| note.start_tick).collect())
        .collect()
    };
    let distinct = |lanes: &[Vec<u32>]| -> usize {
        lanes
            .iter()
            .map(|ticks| {
                ticks
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            })
            .sum()
    };
    for part in [Part::Melody, Part::Chords, Part::Counter, Part::Bass] {
        for seed in 0..8u64 {
            let centred = onsets(part, 0.0, seed);
            if centred.iter().all(Vec::is_empty) {
                continue;
            }
            assert_eq!(
                onsets(part, -1.0, seed),
                centred,
                "{part:?} {seed}: tight moved a note"
            );
            let loose = onsets(part, 1.0, seed);
            assert_ne!(
                loose, centred,
                "{part:?} {seed}: loose moved no note in time"
            );
            assert_eq!(
                distinct(&loose),
                distinct(&centred),
                "{part:?} {seed}: loose split notes that start together"
            );
        }
    }
}

#[test]
fn the_complexity_knob_reaches_a_categorical_the_switch_already_reached() {
    // ⛔ `bassline.rhythm` and `chords.harmonicRhythm` are `Knob::Complexity`
    // rows read through `string_spec_leaning`, which tested
    // `complexity == Authored` and so answered the switch and never the knob.
    let block =
        json!({ "rhythm": { "values": ["mirror_kick", "boom_chick", "independent_riff"] } });
    const BUSYNESS: &[&str] = &["mirror_kick", "boom_chick", "independent_riff"];

    let pick = |macros: Macros, seed: u64| {
        read::string_spec_leaning(
            "bassline",
            Some(&block),
            "rhythm",
            Complexity::Authored,
            macros,
            BUSYNESS,
            &mut rng::root_stream(seed),
        )
    };

    // Over enough seeds the busiest choice must become commoner.
    let busiest = |macros: Macros| {
        (0..200u64)
            .filter(|seed| pick(macros, *seed).as_deref() == Some("independent_riff"))
            .count()
    };
    let plain = busiest(Macros::default());
    let busy = busiest(Macros {
        complexity: 1.0,
        ..Macros::default()
    });
    assert!(
        busy > plain,
        "the Complexity knob picked the busiest rhythm {busy} times against {plain}"
    );
    // ⚠ **And the plainest is still reachable**, which is the rule the whole
    // feature rests on: a knob must scale within the model, never replace it.
    assert!(
        (0..200u64).any(|seed| {
            pick(
                Macros {
                    complexity: 1.0,
                    ..Macros::default()
                },
                seed,
            )
            .as_deref()
                == Some("mirror_kick")
        }),
        "a value the model authored became unreachable"
    );
}
