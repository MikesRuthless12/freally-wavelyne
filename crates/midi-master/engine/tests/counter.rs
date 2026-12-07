//! The countermelody generator against the data that ships (TASK-036, FR-006).
//!
//! The unit tests in `engine/src/generators/counter.rs` prove each style in
//! isolation. These prove what only holds end to end: every authored style name
//! is one a reader knows, every parameter is read or excused, the gap rule holds
//! against real melodies rather than fixtures, and how many *different* counters
//! an artist can reach.
//!
//! Same four questions as `melody.rs`, asked through `common` so the parts
//! cannot drift into different standards.

use rayon::prelude::*;
use std::collections::BTreeSet;

use engine::context::{SessionContext, SessionOverrides};
use engine::generators::{chords, counter, drums, melody};
use engine::pattern::LaneTrack;
use serde_json::Value;

mod common;
use common::{
    authored_blocks, covers, leaf_paths, models_authoring, shape, variety_seeds, COUNTER_FLOOR,
};

fn counter_models() -> Vec<(String, engine::StyleModel, Value)> {
    models_authoring("countermelody")
}

/// The counter a model generates for one seed, with the parts it answers.
fn counter_for(model: &engine::StyleModel, seed: u64) -> (LaneTrack, LaneTrack) {
    let ctx = SessionContext::from_model(model, &SessionOverrides::default(), seed);
    let harmony = chords::generate(model, &ctx, seed);
    let kit = drums::generate(model, &ctx, seed);
    let lead = melody::generate(model, &ctx, seed, &harmony, &kit);
    let track = counter::generate(model, &ctx, seed, &harmony, &lead);
    (track, lead)
}

/// Parameters under `countermelody` that no generator reads, with the reason.
///
/// Only the timbre hint (Phase 6.6), which names a sound: the pair of tests
/// below is the same pair `melody.rs` and `chords.rs` carry, so a parameter with
/// no note-level meaning has its place to be said — the difference between a
/// gate and a habit.
const NOT_NOTE_LEVEL: &[(&str, &str)] = &[(
    "timbreHint",
    "which instrument the part is played by (`rhodes`, `fingered_bass`, \
     `string_section`). It names a sound, and MIDI notes carry no sound: \
     `freally_library::presets::style_sound` reads it to load the part's factory \
     instrument (TASK-231..233), as it reads the melody's",
)];

#[test]
fn every_authored_countermelody_parameter_is_read_or_documented_as_unread() {
    let known: Vec<&str> = counter::READ_KEYS
        .iter()
        .copied()
        .chain(NOT_NOTE_LEVEL.iter().map(|(key, _)| *key))
        .collect();

    // The model's own block and every mode's override of it — see
    // `authored_blocks`.
    let mut unread = Vec::new();
    for (id, model, _) in counter_models() {
        for (where_, block) in authored_blocks(&model, "countermelody") {
            for path in leaf_paths(&block, "") {
                if !known.iter().any(|prefix| covers(prefix, &path)) {
                    unread.push(format!("{id}: {where_}.{path}"));
                }
            }
        }
    }
    unread.sort();
    unread.dedup();

    assert!(
        unread.is_empty(),
        "these parameters are authored and nothing reads them. Either read them \
         in generators::counter and add them to READ_KEYS, or add them to \
         NOT_NOTE_LEVEL with the reason: {unread:#?}"
    );
}

#[test]
fn the_unread_list_does_not_outlive_the_keys_it_excuses() {
    let authored: BTreeSet<String> = counter_models()
        .iter()
        .flat_map(|(_, _, block)| leaf_paths(block, ""))
        .collect();

    let stale: Vec<&str> = NOT_NOTE_LEVEL
        .iter()
        .map(|(key, _)| *key)
        .filter(|key| !authored.iter().any(|path| covers(key, path)))
        .collect();

    assert!(
        stale.is_empty(),
        "nothing authors these any more, so the excuse should go: {stale:#?}"
    );
}

#[test]
fn every_authored_style_and_echo_offset_is_one_the_engine_can_read() {
    // An unknown style falls back to an octave echo and an unparseable
    // `echoOffset` falls back to an eighth, so in both cases the model's ask
    // silently does not happen. `"1/8"` is the case that found this: the note
    // value parser knew `"8th"` and `"16T"` and returned `None` for it.
    let mut unknown = Vec::new();
    for (id, _, block) in counter_models() {
        let names: Vec<String> = match block.get("styles") {
            Some(Value::String(one)) => vec![one.clone()],
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            // The weighted form: `{ "values": [...], "weights": [...] }`.
            Some(Value::Object(map)) => map
                .get("values")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };

        for name in names {
            if !counter::can_read_style(&name) {
                unknown.push(format!("{id}: style `{name}`"));
            }
        }

        if let Some(offset) = block.get("echoOffset").and_then(Value::as_str) {
            if engine::generators::grid::note_value_ticks(offset).is_none() {
                unknown.push(format!("{id}: echoOffset `{offset}`"));
            }
        }
    }

    assert!(
        unknown.is_empty(),
        "these names are authored and no reader knows them: {unknown:#?}"
    );
}

#[test]
fn every_shipped_counter_keeps_out_of_the_melodys_way() {
    // ⛔ FR-006's acceptance criterion against the real dataset: with
    // `fillGapsOnly`, at most 20% of the counter's onsets may coincide with the
    // melody's. Every shipped model authors it as true.
    for (id, model, block) in counter_models() {
        if !block
            .get("fillGapsOnly")
            .and_then(Value::as_bool)
            .unwrap_or(true)
        {
            continue;
        }

        for seed in 1..12u64 {
            let (track, lead) = counter_for(&model, seed);
            if track.notes.is_empty() {
                continue;
            }

            let clashing = track
                .notes
                .iter()
                .filter(|note| {
                    lead.notes
                        .iter()
                        .any(|source| source.start_tick.abs_diff(note.start_tick) < 240)
                })
                .count();
            let ratio = clashing as f64 / track.notes.len() as f64;

            assert!(
                ratio <= 0.2,
                "{id} seed {seed}: {ratio:.2} of the counter's onsets landed on the melody's"
            );
        }
    }
}

#[test]
fn a_counter_stays_inside_the_register_its_offset_puts_it_in() {
    for (id, model, block) in counter_models() {
        let offset = block
            .get("registerOffset")
            .and_then(Value::as_i64)
            .unwrap_or(12) as i32;
        let melody_register = model
            .blocks
            .get("melody")
            .and_then(|melody| melody.get("register"))
            .and_then(Value::as_array)
            .and_then(|values| Some((values[0].as_i64()? as i32, values[1].as_i64()? as i32)));

        let Some((low, high)) = melody_register else {
            continue;
        };
        let (low, high) = (
            (low + offset).clamp(0, 127) as u8,
            (high + offset).clamp(0, 127) as u8,
        );

        for seed in 1..12u64 {
            let (track, _) = counter_for(&model, seed);
            for note in &track.notes {
                assert!(
                    note.pitch >= low && note.pitch <= high,
                    "{id} seed {seed}: {} is outside {low}..={high}",
                    note.pitch
                );
            }
        }
    }
}

#[test]
fn an_artist_can_reach_a_different_counter_for_practically_every_seed() {
    // The same collision-rate gate the melody carries. A counter is derived from
    // a melody, so a narrow lead would show up here too — which is why the
    // exception is derived from the melody's grammar rather than restated.
    let seeds = variety_seeds();
    let mut failures = Vec::new();
    let mut report = Vec::new();

    // ⚠⚠ **ONE MODEL PER CORE.** This is `counter_models().len()` × `seeds`
    // generations — the largest single cost in the engine suite at over thirteen
    // minutes — and every model is independent of every other, so the work is
    // embarrassingly parallel. `modes.rs` already runs this way; this matches it.
    //
    // ⚠ **Determinism is unaffected**: every draw is seeded off `(model, seed)`,
    // so a model's result does not depend on which thread ran it or when. What
    // rayon changes is ORDER, so the rows are collected and sorted rather than
    // pushed as they land — the same reason `modes.rs` sorts.
    let mut rows: Vec<(String, String, Vec<String>)> = counter_models()
        .par_iter()
        .map(|(id, model, _)| {
            let mut seen = BTreeSet::new();
            for seed in 1..=seeds {
                seen.insert(shape(&counter_for(model, seed).0));
            }
            let share = seen.len() as f64 / seeds as f64;
            let narrow = narrow_lead(model);
            let line = format!(
                "{id}: {}/{seeds} distinct ({share:.3}){}",
                seen.len(),
                if narrow { " — narrow lead by design" } else { "" }
            );
            let mut bad = Vec::new();
            if seen.len() < COUNTER_FLOOR {
                bad.push(format!(
                    "{id}: only {} distinct counters in {seeds} seeds, and every model must reach {COUNTER_FLOOR} (the fixed rules' floor)",
                    seen.len()
                ));
            }
            #[allow(clippy::cast_precision_loss)]
            if !narrow && share < COUNTER_FLOOR as f64 / seeds as f64 {
                bad.push(format!(
                    "{id}: only {}/{seeds} counters were distinct ({share:.3}, needs {COUNTER_FLOOR}/{seeds}) — that model's grammar is saturating",
                    seen.len()
                ));
            }
            (id.clone(), line, bad)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, line, bad) in rows {
        report.push(line);
        failures.extend(bad);
    }

    println!(
        "counter variety over {seeds} seeds:\n  {}",
        report.join("\n  ")
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Does this model's *melody* have a deliberately narrow grammar?
///
/// The counter echoes and answers the lead, so a two-note hypnotic lead caps the
/// counter's reachable shapes too. Read off the melody block for the same reason
/// `melody.rs` does it: the property is what is being excused, not a model id.
///
/// ⚠ **Two shapes, and a third that was tried and rejected on measurement.** A
/// lead that repeats verbatim caps the counter; so does a harmony the riff states,
/// because the counter has one chord to answer over. A lead that is merely
/// *sparse* does not — the body records the numbers that killed it, so the
/// argument does not have to be had twice.
fn narrow_lead(model: &engine::StyleModel) -> bool {
    let melody = model.blocks.get("melody");

    // The original arm: a lead that repeats a handful of notes exactly.
    let looped = melody
        .map(|melody| {
            melody
                .get("loopVerbatim")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && melody.get("motifPitchCount").is_some()
        })
        .unwrap_or(false);

    // ⛔⛔ **THE COUNTER SITS ON THE HARMONY AS MUCH AS IT ANSWERS THE LEAD.**
    // `impliedByRiff` means the model states its harmony through the riff and has
    // ONE chord to voice — `chords.rs` puts it plainly: *"asking it for 500
    // distinct progressions is asking it to stop being that genre."* A counter
    // improvising over one unchanging chord is capped by exactly that fact, and
    // `jersey-club-2000s-150-chopped-vocal` is the proof a lead-shaped rule could never reach: its melody is
    // **dense** (`densityPerBar [8,14]`) and measures 1.000 distinct, while its
    // counter still saturates at 956/1000.
    //
    // ⚠ **This does NOT go uncovered, and that is the whole reason it is
    // allowed.** The flag's bargain in `chords.rs` is *"Its **melody** carries the
    // variety instead, and `melody.rs` measures it there"* — and `melody.rs`'s
    // `deliberately_narrow` does NOT read `impliedByRiff`. So a model excused
    // here still owes a full melody share, and both models excused today pay it
    // at **1.000**. A model that collapsed across the board would still fail the
    // melody floor; what is waived is only the third part's echo of a harmony the
    // model already declared narrow.
    //
    // ⛔ **A "mostly rest" arm was ALSO tried here and deleted — do not rebuild
    // it.** The measurement is recorded in full in `melody.rs`'s
    // `deliberately_narrow`: 121 models author a sparse lead and only three
    // saturate, so sparsity is not what causes it, and every threshold is either
    // broad enough to silence this floor for models passing today or tight enough
    // to excuse exactly one — a hand-kept list wearing a predicate.
    let one_chord = model
        .blocks
        .get("chords")
        .and_then(|chords| chords.get("impliedByRiff"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    looped || one_chord
}
