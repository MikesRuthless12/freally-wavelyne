//! The drum core against the genres that actually ship.
//!
//! The unit tests in `engine/src/generators/drums.rs` drive hand-built models
//! so each rule can be isolated. These drive `data/` — the claim being that the
//! grammar the research encoded into trap and UK drill comes back out of the
//! generator recognisably.

mod common;
use common::shipped_models as shipped;

use std::collections::BTreeMap;

use engine::context::SessionContext;
use engine::generators::drums::{
    can_read_perc_placement, generate, is_perc_lane, SnarePlacement, PERC_LANES,
};
use engine::generators::read;

/// What a model authored in `drums.percs.lanes`.
///
/// ⛔ **Through `read::block` and `read::strings`, which is how the generator
/// itself reads this field** (`drums.rs`: `strings(block(drums, "percs"),
/// "lanes")`). Spelling the walk out by hand here looked equivalent and was not:
/// `read::block` treats an explicit `null` as *absent*, which is how a model
/// switches off something `_defaults` gave it. A hand-rolled `.get()` chain
/// reads `"percs": null` as a block that is present, so the test and the
/// generator would disagree about the one case the helper exists for.
fn authored_perc_lanes(model: &StyleModel) -> Vec<String> {
    read::strings(read::block(model.blocks.get("drums"), "percs"), "lanes")
}

/// The perc lanes spelled the way the dataset spells them.
///
/// ⛔ **Derived from `PERC_LANES`, never retyped.** `Lane` serializes by name,
/// which is exactly the string a model writes in `drums.percs.lanes` — so this
/// is the one conversion rather than a second list to keep in step.
fn perc_lane_names() -> Vec<String> {
    PERC_LANES
        .iter()
        .map(|lane| {
            serde_json::to_value(lane)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_else(|| panic!("{lane:?} has no serialized name"))
        })
        .collect()
}
use engine::generators::grid;
use engine::pattern::{Articulation, Lane, LaneTrack};
use engine::StyleModel;
use serde_json::Value;

fn model(id: &str) -> StyleModel {
    shipped()
        .remove(id)
        .unwrap_or_else(|| panic!("`{id}` must ship"))
}

/// Four bars of 4/4 at the model's own tempo. Building the context *from* the
/// model is TASK-033; the drum grammar does not read the tempo, so only the
/// bar count matters here.
fn ctx(model: &StyleModel, bars: u16) -> SessionContext {
    let bpm = model
        .session
        .as_ref()
        .and_then(|s| s.bpm.as_ref())
        .map(|b| b.nominal() as f32)
        .unwrap_or(140.0);
    SessionContext {
        bpm,
        bars,
        ..Default::default()
    }
}

fn lane(lanes: &[LaneTrack], want: Lane) -> Option<&LaneTrack> {
    lanes.iter().find(|l| l.lane == want)
}

/// Note starts in one lane, as `(bar, tick within the bar)`.
fn positions(lanes: &[LaneTrack], want: Lane, ctx: &SessionContext) -> Vec<(u32, u32)> {
    let bar = ctx.ticks_per_bar();
    lane(lanes, want)
        .map(|l| {
            l.notes
                .iter()
                .map(|n| (n.start_tick / bar, n.start_tick % bar))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn trap_puts_its_snare_on_beat_three_and_nowhere_else() {
    // The AC for this task, and the single most recognisable fact about the
    // genre: a half-time feel programmed at double-time tempo.
    let trap = model("trap");
    let context = ctx(&trap, 4);
    let beat_three = grid::ticks_per_beat(&context) * 2;

    let lanes = generate(&trap, &context, 2024);
    let snare = lane(&lanes, Lane::Snare).expect("trap has a snare");

    let mains: Vec<u32> = snare
        .notes
        .iter()
        .filter(|n| {
            !matches!(
                n.articulation,
                Some(Articulation::Ghost) | Some(Articulation::Roll)
            )
        })
        .map(|n| n.start_tick % context.ticks_per_bar())
        .collect();

    assert_eq!(mains.len(), 4, "one snare per bar");
    assert!(
        mains.iter().all(|tick| *tick == beat_three),
        "trap's snare must sit on beat 3: {mains:?}"
    );
}

#[test]
fn traps_full_time_variant_is_the_rare_exception_the_model_asks_for() {
    // `fullTimeVariantProb: 0.1` — "only for uptempo crossovers". The variant
    // has to exist, and has to stay rare; if it never fired, the parameter
    // would be decoration, and if it fired often, trap would stop sounding
    // like trap.
    let trap = model("trap");
    let context = ctx(&trap, 2);
    let beat_three = grid::ticks_per_beat(&context) * 2;

    let mut full_time = 0u32;
    let seeds = 300u32;
    for seed in 0..seeds {
        let lanes = generate(&trap, &context, u64::from(seed));
        let snare = lane(&lanes, Lane::Snare).unwrap();
        let mains: Vec<u32> = snare
            .notes
            .iter()
            .filter(|n| {
                !matches!(
                    n.articulation,
                    Some(Articulation::Ghost) | Some(Articulation::Roll)
                )
            })
            .map(|n| n.start_tick % context.ticks_per_bar())
            .collect();

        // Whichever it picks, it commits for the whole pattern. Counted by
        // *where* the snares land rather than how many there are: a fill takes
        // the run-up at the end of a bar, so the count varies while the
        // placement does not.
        if mains.iter().all(|t| *t == beat_three) {
            continue;
        }
        assert!(
            mains.iter().any(|t| *t == grid::ticks_per_beat(&context)),
            "seed {seed}: a full-time variant plays the 2 as well as the 4"
        );
        full_time += 1;
    }

    let share = f64::from(full_time) / f64::from(seeds);
    assert!(
        (0.04..=0.18).contains(&share),
        "asked for a 10% full-time variant, got {share:.3}"
    );
}

#[test]
fn the_drill_two_bar_kick_form_reproduces_exactly() {
    // Research ch. 1 §2: "beat 1; and-of-2; beat 4 | bar 2: and-of-1; beat 3".
    // The model authors it as `fourBarGrammar`, and it is the genre's
    // fingerprint — it must be identical on every seed, not merely likely.
    let drill = model("uk-drill");
    let context = ctx(&drill, 4);
    let beat = grid::ticks_per_beat(&context);
    let eighth = beat / 2;

    let bar_one = vec![0, beat + eighth, beat * 3];
    let bar_two = vec![eighth, beat * 2];

    // ⚠ **Was "this exact form, on every seed"; it is now "one of the authored
    // forms, exactly, and the described one is among them" (TASK-131C).** The
    // model gained `grammarVariants` because pinning it to a single form meant
    // uk-drill wrote **exactly one kick pattern across 200 seeds** — measured
    // after Mike reported the roster sounding the same in Ableton. What the
    // research fixes is the *vocabulary*, not that there is one sentence in it:
    // ch. 1 §2 describes the form below, and every variant is built from the
    // same tresillo (see the test after this one, which is what actually holds
    // that line).
    //
    // ⛔ The reproduction half is unchanged and is still the point: whichever
    // form a seed picks, it must come out identical every time and must repeat
    // on the two-bar cycle. A grammar that drifted within a pattern would not be
    // a grammar.
    let mut saw_described = false;
    for seed in 0..200u64 {
        let lanes = generate(&drill, &context, seed);
        let kicks = positions(&lanes, Lane::Kick, &context);
        let in_bar = |bar: u32| -> Vec<u32> {
            kicks
                .iter()
                .filter(|(b, _)| *b == bar)
                .map(|(_, tick)| *tick)
                .collect()
        };

        // ⛔ **Against the authored data, not against itself.** The first cut of
        // this asserted `in_bar(0) == in_bar(2)`, which `kick_bar` satisfies by
        // construction — it returns `grammar[bar % len].clone()`, so bar 0 and
        // bar 2 are literally the same cloned `Vec` and the assertion could not
        // fail. Weakening a gate into something that cannot fail, while fixing
        // gates that could not fail, is the exact regression this session was
        // called to end.
        //
        // Every bar must therefore match one of the forms `uk-drill.json`
        // actually authors, read from the dataset rather than restated here.
        let authored = drill
            .blocks
            .get("drums")
            .and_then(|d| d.get("kick"))
            .and_then(|k| k.get("grammarVariants"))
            .and_then(|v| v.as_array())
            .expect("uk-drill must author grammarVariants");
        let rows: Vec<Vec<u32>> = authored
            .iter()
            .flat_map(|form| form.as_array().cloned().unwrap_or_default())
            .map(|row| {
                let mut ticks: Vec<u32> = row
                    .as_array()
                    .map(|positions| {
                        positions
                            .iter()
                            .filter_map(|p| p.as_str())
                            .filter_map(|p| grid::position_ticks(p, &context))
                            .collect()
                    })
                    .unwrap_or_default();
                ticks.sort_unstable();
                ticks.dedup();
                ticks
            })
            .collect();
        for bar in 0..4u32 {
            assert!(
                rows.contains(&in_bar(bar)),
                "seed {seed} bar {bar}: {:?} is not a row uk-drill authors",
                in_bar(bar)
            );
        }

        // ...and it still repeats on the two-bar cycle the form encodes.
        assert_eq!(in_bar(0), in_bar(2), "seed {seed}: bar 3 left the form");
        assert_eq!(in_bar(1), in_bar(3), "seed {seed}: bar 4 left the form");

        // ...and generating again reproduces it, which is what "exactly" means.
        let again = positions(&generate(&drill, &context, seed), Lane::Kick, &context);
        assert_eq!(kicks, again, "seed {seed} did not reproduce");

        if in_bar(0) == bar_one && in_bar(1) == bar_two {
            saw_described = true;
        }
    }
    assert!(
        saw_described,
        "the form the research actually describes must still be reachable"
    );
}

#[test]
fn drills_kick_form_is_the_tresillo_it_is_described_as() {
    // Bar 1 of that grammar is 3-3-2 spelled in grid positions. Naming the
    // relationship keeps the two facts from drifting apart.
    // ⛔ **This is the test that actually holds the genre's line, and it got
    // stricter rather than looser when the grammar gained variants
    // (TASK-131C).** It used to check one seed against one hardcoded list; it
    // now sweeps 200 and demands that *every* form uk-drill can produce is
    // built from the tresillo. The first attempt at variants invented rows like
    // `["1","3&"]` — 16ths 0 and 10 — which is not a tresillo and therefore not
    // drill, and this is what caught it. Variety is only worth having inside
    // the style.
    let drill = model("uk-drill");
    let context = ctx(&drill, 2);

    let mut forms = std::collections::BTreeSet::new();
    for seed in 0..200u64 {
        let first_bar: Vec<u32> =
            positions(&generate(&drill, &context, seed), Lane::Kick, &context)
                .iter()
                .filter(|(bar, _)| *bar == 0)
                .map(|(_, tick)| tick / grid::SIXTEENTH)
                .collect();

        assert!(
            first_bar.iter().all(|i| grid::is_tresillo(*i)),
            "seed {seed}: {first_bar:?} leaves the tresillo, so it is not drill"
        );
        // Beat one is the anchor every form shares; a bar that does not start
        // there is a different genre's kick.
        assert_eq!(
            first_bar.first(),
            Some(&0),
            "seed {seed}: no kick on beat 1"
        );
        forms.insert(first_bar);
    }

    // The full 3-3-2 must be among them — the variants widen the vocabulary,
    // they do not replace it.
    assert!(
        forms.contains(&vec![0, 6, 12]),
        "the described 3-3-2 must still be reachable, saw {forms:?}"
    );
    assert!(
        forms.len() > 1,
        "the grammar should offer more than one form"
    );
}

#[test]
fn drill_answers_its_snare_with_a_ghost_on_the_and_of_four() {
    // The signature the research calls out, at the 40–50% velocity it states —
    // which is louder than the cross-genre ghost tier, because the model says
    // so and a specific number beats a general one.
    let drill = model("uk-drill");
    let context = ctx(&drill, 4);
    let and_of_four = grid::ticks_per_beat(&context) * 3 + grid::SIXTEENTH * 2;

    let mut bars_with_ghosts = 0;
    let mut total_bars = 0;

    for seed in 0..50u64 {
        let lanes = generate(&drill, &context, seed);
        let snare = lane(&lanes, Lane::Snare).unwrap();
        for note in &snare.notes {
            if note.articulation != Some(Articulation::Ghost) {
                continue;
            }
            // Drill nudges its snares off the grid on purpose, so the ghost is
            // near the and-of-4 rather than exactly on it.
            let within_bar = note.start_tick % context.ticks_per_bar();
            let offset = within_bar.abs_diff(and_of_four);
            assert!(
                offset < grid::SIXTEENTH,
                "seed {seed}: ghost at {within_bar} is not near the and-of-4 ({and_of_four})"
            );
            assert!(
                (50..=64).contains(&note.vel),
                "seed {seed}: ghost velocity {} is not the 40–50% the model states",
                note.vel
            );
            bars_with_ghosts += 1;
        }
        total_bars += 4;
    }

    let share = f64::from(bars_with_ghosts) / f64::from(total_bars);
    assert!(
        (0.6..=0.8).contains(&share),
        "the model asks for ghosts in 70% of bars, got {share:.3}"
    );
}

#[test]
fn drills_snare_sits_off_the_grid_on_purpose() {
    // `offGridMs: [2, 6]` — a displacement the genre is made of, applied by the
    // grammar rather than by the humanizer, so it survives hard quantization.
    let drill = model("uk-drill");
    let context = ctx(&drill, 2);
    let beat_three = grid::ticks_per_beat(&context) * 2;

    let mut displaced = 0;
    for seed in 0..40u64 {
        let lanes = generate(&drill, &context, seed);
        let snare = lane(&lanes, Lane::Snare).unwrap();
        // ⚠ `Cluster` as well as `Ghost`: `uk-drill` authors `clusterProb`, so on
        // some seeds the backbeat arrives with ornaments bunched around it and
        // the first of those is a 32nd early by design. What this measures is
        // the backbeat.
        let first = snare
            .notes
            .iter()
            .find(|n| {
                !matches!(
                    n.articulation,
                    Some(Articulation::Ghost) | Some(Articulation::Cluster)
                )
            })
            .unwrap();
        let offset = first.start_tick.abs_diff(beat_three);
        // 2–6 ms at drill tempo is 4–14 ticks: felt, not seen.
        assert!(
            offset <= 16,
            "seed {seed}: {offset} ticks is a flam, not a nudge"
        );
        if offset > 0 {
            displaced += 1;
        }
    }
    assert!(
        displaced > 30,
        "only {displaced} of 40 seeds nudged the snare — the parameter is inert"
    );
}

#[test]
fn trap_leaves_the_eighth_before_its_snare_empty() {
    // Research ch. 1 §1: avoid kicks immediately before the beat-3 snare. This
    // is the gap that makes the pattern breathe.
    let trap = model("trap");
    let context = ctx(&trap, 4);
    let eighth = grid::ticks_per_beat(&context) / 2;

    for seed in 0..80u64 {
        let lanes = generate(&trap, &context, seed);
        // Measured against the snares this pattern actually has, not against
        // beat 3: trap's full-time variant moves them, and a window nailed to
        // beat 3 would report a legal kick as a violation on those seeds.
        let snares: Vec<(u32, u32)> = lane(&lanes, Lane::Snare)
            .map(|l| {
                l.notes
                    .iter()
                    .filter(|n| {
                        !matches!(
                            n.articulation,
                            Some(Articulation::Ghost) | Some(Articulation::Roll)
                        )
                    })
                    .map(|n| {
                        (
                            n.start_tick / context.ticks_per_bar(),
                            n.start_tick % context.ticks_per_bar(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Measure the fixture before measuring against it: if `snares` came
        // back empty the loop below ran zero assertions and the rule went
        // unchecked. Mislabelling every main snare left this green.
        //
        // Per bar rather than a fixed count — trap's full-time variant plays
        // two a bar and a fill can take one, so the number varies while "every
        // bar has a snare the kick must leave room for" does not.
        for bar in 0..4u32 {
            assert!(
                snares.iter().any(|(b, _)| *b == bar),
                "seed {seed}, bar {bar}: no snare to measure the gap against"
            );
        }

        for (bar, tick) in positions(&lanes, Lane::Kick, &context) {
            for (snare_bar, snare) in &snares {
                if *snare_bar != bar {
                    continue;
                }
                assert!(
                    !(tick < *snare && snare - tick <= eighth),
                    "seed {seed}, bar {bar}: kick at {tick} is inside the 8th before the snare at {snare}"
                );
            }
        }
    }
}

#[test]
fn trap_and_drill_do_not_come_out_sounding_the_same() {
    // Both are half-time 140-zone genres; what separates their drums is where
    // the kicks land. Drill leans offbeat, trap anchors on the beat.
    let (trap, drill) = (model("trap"), model("uk-drill"));
    let context = ctx(&trap, 4);

    let offbeat_share = |m: &StyleModel| {
        let (mut offbeat, mut total) = (0.0, 0.0);
        for seed in 0..60u64 {
            for (_, tick) in positions(&generate(m, &context, seed), Lane::Kick, &context) {
                if grid::is_offbeat_eighth(tick / grid::SIXTEENTH, &context) {
                    offbeat += 1.0;
                }
                total += 1.0;
            }
        }
        offbeat / total
    };

    let trap_share = offbeat_share(&trap);
    let drill_share = offbeat_share(&drill);
    assert!(
        drill_share > trap_share + 0.1,
        "drill should lean offbeat harder than trap: {drill_share:.2} vs {trap_share:.2}"
    );
}

#[test]
fn every_shipped_model_states_a_snare_placement_the_engine_knows() {
    // A placement the parser does not recognise falls back to a backbeat, which
    // would quietly turn a half-time genre into a full-time one. Nothing else
    // in the suite would notice.
    let mut checked = 0;
    for (id, model) in shipped() {
        let Some(placement) = model
            .blocks
            .get("drums")
            .and_then(|d| d.get("snare"))
            .and_then(|s| s.get("placement"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        checked += 1;
        assert!(
            SnarePlacement::parse(placement).is_some(),
            "{id}: `{placement}` is not a placement the engine knows"
        );
    }
    assert!(
        checked > 0,
        "no model declared a placement — nothing checked"
    );
}

#[test]
fn every_shipped_model_states_a_perc_placement_the_engine_knows() {
    // ⛔ The same hole as the snare's, one block over, and it was open: this
    // was a bare `== Some("offbeat")`, so every other word — a typo, or the
    // perfectly reasonable `"downbeat"` — meant "anywhere" with nothing saying
    // so. A model asking for an accent layer would get a sprinkle.
    let mut checked = 0;
    for (id, model) in shipped() {
        let Some(placement) = model
            .blocks
            .get("drums")
            .and_then(|d| d.get("percs"))
            .and_then(|p| p.get("placement"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        checked += 1;
        assert!(
            can_read_perc_placement(placement),
            "{id}: `{placement}` is not a perc placement the engine knows"
        );
    }
    assert!(
        checked > 0,
        "no model declared a perc placement — nothing checked"
    );
}

#[test]
fn every_percussion_lane_the_engine_ships_is_reachable_from_the_dataset() {
    // ⛔⛔ **Six of these shipped with no way to reach them.** The lanes, the GM
    // notes, the humanize streams and the kit pads all landed; no model named
    // `ride`, `crash`, `tom`, `shaker` or `cowbell` in `percs.lanes`, and none
    // authored `snare.offSnare`. Every other gate stayed green because each one
    // asks "does what is authored work", and nothing asked "is what shipped
    // authored". This is that question.
    //
    // ⚠ The tambourine is reachable through its own two flags rather than
    // through `lanes` — see `percs` — so both spellings count.
    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    let mut off_snare = 0;

    for (_, model) in shipped() {
        let drums = model.blocks.get("drums");
        let percs = drums.and_then(|d| d.get("percs"));

        for lane in authored_perc_lanes(&model) {
            *named.entry(lane).or_default() += 1;
        }
        for flag in ["tambourine", "tambourineMirrorsClap"] {
            if percs.and_then(|p| p.get(flag)).and_then(Value::as_bool) == Some(true) {
                *named.entry("tambourine".into()).or_default() += 1;
            }
        }
        // ⚠ **The clap has a flag route too, and it is the older one**
        // (TASK-140, 2026-08-29). `snare.layerClapOffsetMs` displaces a copy of
        // the snare by a few milliseconds and **750 shipped models author it**,
        // so the clap is among the most reachable lanes in the kit. It joined
        // `PERC_LANES` so a model can give it a rhythm of *its own* rather than
        // only a shadow of the snare's — and this gate then read the absence of
        // the new spelling as the lane being unreachable, which it is not.
        //
        // ⛔ **This is not the gate being weakened to fit.** The question it asks
        // is "can any shipped model play this lane"; for the clap the answer is
        // 750 models, through the same kind of route the tambourine above is
        // already counted by.
        if drums
            .and_then(|d| d.get("snare"))
            .and_then(|s| s.get("layerClapOffsetMs"))
            .is_some_and(|value| !value.is_null())
        {
            *named.entry("clap".into()).or_default() += 1;
        }
        if drums
            .and_then(|d| d.get("snare"))
            .and_then(|s| s.get("offSnare"))
            .is_some()
        {
            off_snare += 1;
        }
    }

    // ⛔ **`PERC_LANES` itself, never a list retyped here.** This test exists
    // because the lane-pad guard iterated a hand-written list of eight and
    // stayed green through eight new silent lanes — so spelling the ten out
    // again would rebuild the very defect it is written against: an eleventh
    // perc lane would leave this passing.
    let missing: Vec<String> = perc_lane_names()
        .into_iter()
        .filter(|lane| !named.contains_key(lane))
        .collect();

    assert!(
        missing.is_empty(),
        "these percussion lanes ship with no model that can play them: {missing:?}"
    );
    assert!(
        off_snare > 0,
        "`Lane::OffSnare` ships with no model authoring `drums.snare.offSnare`"
    );
}

#[test]
fn every_authored_perc_lane_is_one_the_engine_writes() {
    // ⛔⛔ **THE INVERSE OF THE TEST ABOVE, AND IT WAS THE OPEN DIRECTION.**
    // `every_percussion_lane_the_engine_ships_is_reachable_from_the_dataset`
    // asks *"can every lane the engine ships be reached?"* — engine → dataset.
    // Nothing asked the other way, and the other way is where the silence is:
    // `percs()` filters `lanes` through `PERC_LANES`, so a name that is a real
    // `Lane` but not a **perc** lane is dropped between the dataset and the
    // grid with no error, no finding and no gate.
    //
    // ⛔ **That is not hypothetical — it found four shipped models.**
    // `pop-2000s-90-clean-guitar` and `pop-2000s-106-tine-e-piano` asked for `pedalHat`; `neo-soul-2000s-88-tine-e-piano-pad` and
    // `neo-soul-2000s-84-acoustic-piano-sparse-hats` asked for `rideBell`. Both lanes had a GM note, a
    // humanize stream, a kit pad and a lane bit, so every other gate was green.
    // It is the same failure the constant's own history records for
    // `woodblock`, which "vanished twice over" — arriving a second time because
    // the first fix was a lane rather than a check.
    //
    // ⚠ **A typo is caught by the same assertion, and that is the point.**
    // `"shakerr"` and `"pedalHat"` fail here identically, because from the
    // generator's side they are the same event: a name it will not write.
    //
    // ▶ **This is the SHIPPED half.** A community model gets the same check at
    // `dataset:validate` time, through the `percs` lint in
    // `engine/src/dataset/validate.rs` — which reads the same `PERC_LANES`, so
    // there is one list and no copy for anything to keep honest.
    // ⛔ **`is_perc_lane`, not a set rebuilt from `PERC_LANES` here.** This test
    // and the `dataset:validate` lint promise the same thing, and the promise is
    // only worth anything if both ask the *shipping* code rather than each
    // deriving its own answer — a second derivation agreeing today is what makes
    // it invisible when it stops.
    let mut refused: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (id, model) in shipped() {
        for lane in authored_perc_lanes(&model) {
            if !is_perc_lane(&lane) {
                refused.entry(lane).or_default().push(id.clone());
            }
        }
    }

    assert!(
        refused.is_empty(),
        "these models name a `drums.percs.lanes` entry the engine silently drops \
         — either the lane belongs in `PERC_LANES` or the model has a typo: {refused:#?}"
    );
}

#[test]
fn every_percussion_lane_the_engine_ships_is_actually_heard() {
    // ⛔⛔ **Named in the data is not the same as heard, and this project has
    // already been bitten by exactly that distinction twice** — `drums.percs`
    // was authored by 15 models with no reader, and the lane-pad guard iterated
    // a hand-written list of eight while eight new lanes stayed silent. A
    // density of `[0, 2]` can round to nothing, a `prob` can never fire, and a
    // placement can filter every candidate out; each of those leaves the
    // dataset gate above perfectly green and the lane inaudible.
    //
    // ⚠ **A sweep, not a spot check.** These layers are sampled per bar, so one
    // seed says nothing — the same trap the collision gate was rewritten for.
    let mut heard: BTreeMap<Lane, usize> = BTreeMap::new();

    for (_, model) in shipped() {
        let context = ctx(&model, 4);
        for seed in 0..40u64 {
            for track in generate(&model, &context, seed) {
                if !track.notes.is_empty() {
                    *heard.entry(track.lane).or_default() += track.notes.len();
                }
            }
        }
    }

    // ⛔ `PERC_LANES` itself, plus the off-snare — which is not a perc lane (it
    // has its own authored block under `snare`) but ships in the same batch and
    // has the same "authored, unread, silent" failure mode.
    let silent: Vec<Lane> = PERC_LANES
        .iter()
        .copied()
        .chain(std::iter::once(Lane::OffSnare))
        .filter(|lane| !heard.contains_key(lane))
        .collect();

    assert!(
        silent.is_empty(),
        "no shipped model plays a single note in {silent:?} across the whole \
         roster and 40 seeds — the lanes ship, the sound does not"
    );
}

#[test]
fn every_grid_position_in_the_dataset_resolves_to_a_tick() {
    // The same class of failure as an unknown placement: a position the parser
    // rejects is silently skipped, so the rule it belongs to stops applying
    // while the model still looks like it says something.
    let context = SessionContext::default();
    let mut checked = 0;

    /// Every string in a JSON array must be a grid position. Returns how many
    /// it looked at, so an empty array cannot pass for a checked one.
    fn check(id: &str, where_: &str, value: &Value, ctx: &SessionContext) -> u32 {
        let mut seen = 0;
        for position in value.as_array().into_iter().flatten() {
            let Some(text) = position.as_str() else {
                continue;
            };
            assert!(
                grid::position_ticks(text, ctx).is_some(),
                "{id}: `{text}` in {where_} is not a grid position"
            );
            seen += 1;
        }
        seen
    }

    for (id, model) in shipped() {
        let Some(drums) = model.blocks.get("drums") else {
            continue;
        };

        if let Some(kick) = drums.get("kick") {
            if let Some(anchors) = kick.get("anchors") {
                checked += check(&id, "kick.anchors", anchors, &context);
            }
            if let Some(secondary) = kick.get("secondaryAnchor").and_then(Value::as_str) {
                assert!(
                    grid::position_ticks(secondary, &context).is_some(),
                    "{id}: `{secondary}` in kick.secondaryAnchor is not a grid position"
                );
                checked += 1;
            }
            for row in kick
                .get("fourBarGrammar")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                checked += check(&id, "kick.fourBarGrammar", row, &context);
            }
        }

        if let Some(pos) = drums.pointer("/snare/ghost/pos") {
            checked += check(&id, "snare.ghost.pos", pos, &context);
        }

        // Open-hat positions carry one symbolic form the grid notation does not
        // express: rage's `"1_pre"` is "just before the downbeat", which lands
        // in the *previous* bar (research ch. 1 §3). The hat engine (TASK-019)
        // owns what that resolves to; what is checkable now is that the base
        // position is real, so a typo cannot hide inside the suffix.
        for position in drums
            .pointer("/hihat/openHat/pos")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let base = position.strip_suffix("_pre").unwrap_or(position);
            assert!(
                grid::position_ticks(base, &context).is_some(),
                "{id}: `{position}` in hihat.openHat.pos is not a position"
            );
            checked += 1;
        }
    }

    assert!(checked > 0, "no positions were checked");
}

#[test]
fn every_shipped_model_generates_a_playable_pattern() {
    let mut generated = 0;
    for (id, model) in shipped() {
        let context = ctx(&model, 4);
        let total = context.total_ticks();

        for seed in 0..20u64 {
            let lanes = generate(&model, &context, seed);
            assert!(
                !lanes.is_empty(),
                "{id} seed {seed}: generated nothing at all"
            );
            for track in &lanes {
                assert!(!track.notes.is_empty(), "{id}: empty {:?} lane", track.lane);
                for note in &track.notes {
                    assert!(note.start_tick < total, "{id}: note past the pattern");
                    assert!(note.vel >= 1 && note.vel <= 127, "{id}: bad velocity");
                    assert!(note.len_ticks > 0, "{id}: zero-length note");
                }
            }
            generated += 1;
        }
    }
    assert!(generated > 0, "no models were generated");
}

/// The rim ticks a model produces, and the snare backbeats they must cover.
///
/// ⚠ **Both models below also name `rim` in `drums.percs.lanes`**, so the lane
/// exists either way and "is there a rim lane" proves nothing. What the layer
/// adds is a rim on *every* backbeat, which is what these compare.
fn rim_and_backbeats(lanes: &[LaneTrack]) -> (Vec<u32>, Vec<u32>) {
    let rims = lane(lanes, Lane::Rim)
        .map(|l| l.notes.iter().map(|n| n.start_tick).collect())
        .unwrap_or_default();
    let backbeats = lane(lanes, Lane::Snare)
        .map(|l| {
            l.notes
                .iter()
                .filter(|n| n.articulation.is_none())
                .map(|n| n.start_tick)
                .collect()
        })
        .unwrap_or_default();
    (rims, backbeats)
}

#[test]
fn boom_bap_lays_a_rimshot_under_every_backbeat() {
    // `drums.snare.rimshotLayer` — authored by 231 models and read by nothing
    // until now. The claim is narrow and is the whole feature: wherever the
    // snare plays a main hit, the rim plays with it.
    let boom_bap = model("boom-bap");
    let context = ctx(&boom_bap, 4);

    for seed in 0..12u64 {
        let (rims, backbeats) = rim_and_backbeats(&generate(&boom_bap, &context, seed));
        assert!(
            !backbeats.is_empty(),
            "seed {seed}: boom bap has a backbeat"
        );
        for beat in &backbeats {
            assert!(
                rims.contains(beat),
                "seed {seed}: no rim under the backbeat at {beat}"
            );
        }
    }
}

#[test]
fn rnb_2000s_takes_its_rimshot_from_the_tempo_rather_than_from_a_flag() {
    // ⛔ `rnb-2000s` authors `rimshotBelowBpm: 80` and does **not** author
    // `rimshotLayer`, which is why the tempo key cannot be read as a gate on
    // the flag: read that way it would still be dead. Its own session runs
    // 72–95, so both sides of the boundary are inside the style.
    let rnb = model("rnb-2000s");
    let slow = SessionContext {
        bpm: 74.0,
        ..ctx(&rnb, 4)
    };
    let quick = SessionContext {
        bpm: 85.0,
        ..slow.clone()
    };

    let (rims, backbeats) = rim_and_backbeats(&generate(&rnb, &slow, 7));
    for beat in &backbeats {
        assert!(rims.contains(beat), "a slow R&B record gets the rim");
    }

    // ⚠ The percussion lane may still put a rim somewhere of its own at 85; what
    // must not survive the tempo is the rim *under the backbeat*.
    let (quick_rims, quick_backbeats) = rim_and_backbeats(&generate(&rnb, &quick, 7));
    assert!(
        quick_backbeats.iter().any(|b| !quick_rims.contains(b)),
        "the same style at 85 does not layer them"
    );
}

#[test]
fn the_rimshot_layer_moves_no_other_lane() {
    // ⛔ The rule this module's header states and that a sub-kick velocity broke
    // once: a new key draws from its own stream, so a model that authors it
    // generates every *other* lane exactly as it did before. Proved by turning
    // the key off on a model that authors it and comparing everything else.
    let mut boom_bap = model("boom-bap");
    let context = ctx(&boom_bap, 4);
    let with_rim = generate(&boom_bap, &context, 11);

    boom_bap
        .blocks
        .get_mut("drums")
        .and_then(|d| d.get_mut("snare"))
        .and_then(Value::as_object_mut)
        .expect("boom bap has a snare block")
        .remove("rimshotLayer");
    let without = generate(&boom_bap, &context, 11);

    let others: Vec<&LaneTrack> = with_rim.iter().filter(|l| l.lane != Lane::Rim).collect();
    let baseline: Vec<&LaneTrack> = without.iter().filter(|l| l.lane != Lane::Rim).collect();
    assert_eq!(others, baseline, "the rim is the only lane that differs");

    let (bare, backbeats) = rim_and_backbeats(&without);
    assert!(!backbeats.is_empty(), "boom bap has a backbeat");
    assert!(
        backbeats.iter().any(|b| !bare.contains(b)),
        "and without the key the backbeats are not doubled"
    );
}

#[test]
fn the_drum_and_bass_backbeat_is_marked_locked_and_jungles_is_not() {
    // `drums.snare.lockedBackbeat`. ⛔ **`jungle` authors it `false`**, which is
    // the genre saying the opposite out loud — its snare is chopped out of a
    // break and moves — so it is the case that proves the flag is read rather
    // than assumed.
    for id in ["liquid-dnb", "neurofunk", "jump-up-dnb", "pop-dnb"] {
        let model = model(id);
        let context = ctx(&model, 4);
        let lanes = generate(&model, &context, 3);
        let snare = lane(&lanes, Lane::Snare).unwrap_or_else(|| panic!("{id} has a snare"));
        let mains: Vec<&engine::pattern::Note> = snare
            .notes
            .iter()
            .filter(|n| n.articulation.is_none())
            .collect();
        assert!(!mains.is_empty(), "{id}: no backbeat at all");
        assert!(
            mains.iter().all(|n| n.timing_locked),
            "{id}: a backbeat that the session's jitter may still move"
        );
    }

    let jungle = model("jungle");
    let context = ctx(&jungle, 4);
    let lanes = generate(&jungle, &context, 3);
    let snare = lane(&lanes, Lane::Snare).expect("jungle has a snare");
    assert!(
        snare.notes.iter().all(|n| !n.timing_locked),
        "jungle asked for the opposite and got the lock anyway"
    );
}

/// ⛔⛔ **A CAPABILITY NO MODEL AUTHORS IS A CAPABILITY THAT DOES NOT SHIP.**
/// `drums.snare.comping` and `drums.snare.backbeatOnClap` were both built,
/// tested against hand-written models, and reachable by nobody: of the 2,414
/// models in `data/` not one authored either, so every producer got the
/// approximation the keys exist to replace. `authored_keys.rs` asks the other
/// question — *is every authored key read* — and cannot see this one.
///
/// ⚠ **Rendered, not read.** Asserting that the JSON contains the key would
/// pass over an inheritance merge that dropped it and over a generator that
/// ignored it. What is checked here is that the notes come out different.
#[test]
fn the_two_snare_capabilities_reach_a_shipped_model() {
    // ── `comping` — Jazz 1910s · 126 BPM · horn section, whose own entry names the finding: a backbeat
    // "coexisting with comping". It answers the ride, so it needs one, which is
    // what `jazz.json` gives him.
    //
    // ⛔⛔ **MEASURED AGAINST THE SAME MODEL WITHOUT THE KEY, AND THE FIRST
    // DRAFT OF THIS TEST WAS VACUOUS.** It asserted only that the snare carried
    // notes off 2 and 4 — which Blakey satisfies anyway, from the `ghost.prob`
    // of 0.5 over eight off-beat positions he inherits from `jazz.json` and from
    // his own `fills.lane: "snare"` and `snareRoll`. It went green with the
    // `comping` block deleted, which is exactly the failure its own header says
    // it exists to close. A capability is only shown to ship if removing it
    // changes the notes.
    let blakey = model("jazz-1910s-126-horn-section");
    let context = ctx(&blakey, 4);

    let mut without = blakey.clone();
    without
        .blocks
        .get_mut("drums")
        .and_then(|drums| drums.get_mut("snare"))
        .and_then(serde_json::Value::as_object_mut)
        .expect("his snare block is where `comping` is authored")
        .remove("comping")
        .expect("`jazz-1910s-126-horn-section.json` must author `drums.snare.comping`");

    // ⚠ **The same seed on both sides.** Everything else about the two renders is
    // identical, so a difference is the key and nothing else — and `comping` has
    // its own RNG stream, so removing it does not shift any other lane's draws.
    let lanes = generate(&blakey, &context, 7);
    let bare = generate(&without, &context, 7);

    let ride = positions(&lanes, Lane::Ride, &context);
    assert!(
        ride.len() >= 2,
        "no ride to answer, so the comp cannot be a comp"
    );

    let comped = positions(&lanes, Lane::Snare, &context);
    let uncomped = positions(&bare, Lane::Snare, &context);
    assert_ne!(
        comped, uncomped,
        "removing `drums.snare.comping` changed nothing, so the key is not \
         reaching the generator"
    );

    // ⛔ And what it added is off the backbeat, which is what a comp is. 2 and 4
    // are his `backbeat_24` placement; `DrumKit::hit` refuses a second note on a
    // tick they already took.
    let beat = grid::ticks_per_beat(&context);
    let added: Vec<(u32, u32)> = comped
        .iter()
        .filter(|row| !uncomped.contains(row))
        .copied()
        .collect();
    assert!(
        !added.is_empty()
            && added
                .iter()
                .all(|(_, tick)| *tick != beat && *tick != beat * 3),
        "the comp landed on the backbeat rather than between the ride's strokes: \
         {added:?}"
    );

    // ── `backbeatOnClap` — Crunk 1990s · 96 BPM · pitched vocal chop, whose entry says "the claps are on 2 and 4",
    // which is a backbeat that IS a clap rather than a snare with one beside it.
    let clap_backbeat = model("crunk-1990s-96-pitched-vocal-chop");
    let context = ctx(&clap_backbeat, 4);
    let lanes = generate(&clap_backbeat, &context, 7);
    let beat = grid::ticks_per_beat(&context);

    // ⚠ **Bar 0, because a fill runs straight through the backbeat.** The snare
    // legitimately strikes 2 and 4 inside a roll — `fills` and `snareRoll` write
    // their own notes over whatever is there — so asking the question of the
    // whole render answers it about the fill rather than about the placement.
    // The first bar is the one with no fill in it.
    let on_backbeat = |rows: &[(u32, u32)]| {
        rows.iter()
            .filter(|(bar, tick)| *bar == 0 && (*tick == beat || *tick == beat * 3))
            .count()
    };
    let clap = positions(&lanes, Lane::Clap, &context);
    let snare = positions(&lanes, Lane::Snare, &context);
    assert!(
        on_backbeat(&clap) > 0,
        "the backbeat is not on the clap lane: {clap:?}"
    );
    // ⛔ And the snare does not also play it. A clap *beside* a snare is
    // `layerClapOffsetMs`, which is the key this one replaces — if both lanes
    // strike 2 and 4 then nothing was moved and the model says one thing while
    // the generator does another.
    assert_eq!(
        on_backbeat(&snare),
        0,
        "the snare kept the backbeat the clap was supposed to take: {snare:?}"
    );
}
