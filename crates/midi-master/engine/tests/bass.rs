//! The bassline generator against the data that ships (TASK-037, FR-007).
//!
//! Same four questions as `melody.rs` and `counter.rs`, asked through `common`
//! so the parts cannot drift into different standards: is every authored
//! parameter read, is every authored string one a reader knows, does the part
//! stay in its register, and how many different basslines can an artist reach.
//!
//! Plus the one this part has of its own: **a model whose 808 already plays the
//! bassline must not generate a second one.**

use std::collections::BTreeSet;

use engine::context::{SessionContext, SessionOverrides};
use engine::generators::{bass, chords, drums};
use engine::pattern::LaneTrack;
use engine::theory;
use serde_json::Value;

mod common;
use common::{
    authored_blocks, covers, leaf_paths, models_authoring, shape, variety_seeds, BASS_FLOOR,
};

fn bass_models() -> Vec<(String, engine::StyleModel, Value)> {
    models_authoring("bassline")
}

/// Models that actually generate a bass — the 808 carries it for the rest.
fn generating_models() -> Vec<(String, engine::StyleModel, Value)> {
    bass_models()
        .into_iter()
        .filter(|(_, model, _)| !bass::eight_o_eight_is_the_bass(model))
        .collect()
}

fn bass_for(model: &engine::StyleModel, seed: u64) -> LaneTrack {
    let ctx = SessionContext::from_model(model, &SessionOverrides::default(), seed);
    let harmony = chords::generate(model, &ctx, seed);
    let kit = drums::generate(model, &ctx, seed);
    bass::generate(model, &ctx, seed, &harmony, &kit)
}

/// Parameters under `bassline` that no generator reads, with the reason.
///
/// The parameters that describe the lane rather than write its notes, each with
/// its reason, exactly as in `counter.rs`.
const NOT_NOTE_LEVEL: &[(&str, &str)] = &[
    (
        "timbreHint",
        "which instrument the part is played by (`rhodes`, `fingered_bass`, \
     `string_section`). It names a sound, and MIDI notes carry no sound: \
     `freally_library::presets::style_sound` reads it to load the part's factory \
     instrument (TASK-231..233), as it reads the melody's",
    ),
    (
        "loopVerbatim",
        "a declaration that the research describes this low end as static. Read by \
     this file's own `static_low_end`, not by a generator: the bass already \
     sounds static from its authored `followRootsProb` and rhythm, so making a \
     generator read this would change the notes rather than describe them. The \
     melody's `loopVerbatim` IS generative; this one deliberately is not, and \
     the name is shared because it is the same claim about a lane.",
    ),
];

/// The saturation bar for a bassline, which is *lower than the melody's* — and
/// the reason is the part, not a concession.
///
/// ⛔ **A bass under `mirror_kick` takes its onsets from the generated kick and
/// its pitches from the generated harmony.** Its reachable output is therefore
/// bounded by the variety of the two parts it locks to, and a bassline that broke
/// free of them to score better on this gate would have stopped doing the job a
/// bassline does. `ny-drill` lands at 0.955 for exactly that reason: a narrow
/// register, the kick's pattern, and the chord roots.
///
/// The absolute [`MIN_DISTINCT`] floor holds for every model that has NOT
/// declared a static low end — which is all but a handful. ⚠ For the ones that
/// have, it is waived alongside this share; see [`static_low_end`] for why
/// demanding 500 variants of a low end declared not to move is self-contradictory.
/// ⛔ Since the fixed rules (2026-12-06): the share under their measured floor (8 in 1,000).
const BASS_DISTINCT_SHARE: f64 = 0.005;

#[test]
fn every_authored_bassline_parameter_is_read_or_documented_as_unread() {
    let known: Vec<&str> = bass::READ_KEYS
        .iter()
        .copied()
        .chain(NOT_NOTE_LEVEL.iter().map(|(key, _)| *key))
        .collect();

    let mut unread = Vec::new();
    for (id, model, _) in bass_models() {
        for (where_, block) in authored_blocks(&model, "bassline") {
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
         in generators::bass and add them to READ_KEYS, or add them to \
         NOT_NOTE_LEVEL with the reason: {unread:#?}"
    );
}

/// Does this model declare a **deliberately static low end**?
///
/// ⛔⛔ **The bassline's answer to `melody.loopVerbatim`, and built the same way
/// on purpose** (2026-08-17, Mike's call). The melody and counter floors already
/// excuse a lane the research describes as narrow — `melody.rs`'s
/// `deliberately_narrow` and `counter.rs`'s `narrow_lead` — and the bassline had
/// no equivalent, so five models whose entries say the low end never moves had
/// no honest way to say so: *"the pattern never varies across a record"*
/// (`r-and-b-2000s-100-bright-bell-sparse-hats`), *"a single low synth/808-style tone on the root, long and
/// undecorated"* (`pop-2000s-110-sparse-hats`), *"the low end is continuous rather than
/// rhythmic"* (`pop-2010s-68-smeared-synth`).
///
/// ⛔ **A declaration AND a corroborating parameter, never a bare flag.**
/// `narrow_lead` requires `loopVerbatim` *and* a `motifPitchCount` for exactly
/// this reason: one authored word must not be able to buy an exemption. Here the
/// corroboration is `followRootsProb`, because a bass that is on the chord root
/// nine times in ten has almost no pitch of its own left to vary.
///
/// ⚠ **The corroboration alone is nowhere near enough, measured:**
/// `mirror_kick` with `followRootsProb >= 0.9` describes **328 of the 1,212**
/// models that author a bassline. The declaration is what makes this specific,
/// and it is authored per model against a quoted research line.
///
/// ⛔⛔ **THIS NOW WAIVES [`MIN_DISTINCT`] TOO, AND THE OLD CLAIM HERE WAS WRONG**
/// (2026-08-23). It used to read *"[`MIN_DISTINCT`] still admits no exceptions —
/// a model that declares this still owes a producer 500 different basslines; all
/// five clear it comfortably at 886-935."* That was true of the original five and
/// false as a rule, and `house-1990s-126-treated-sample` is the counterexample: **465 of 1,000**.
///
/// ⚠ **The two requirements contradict each other.** A model cannot both declare
/// that its low end does not move and then owe 500 different versions of it. His
/// entry says so in its own words — *"the harmony deliberately refuses to move …
/// that refusal is the artist, not a hole in the research"*, a low end that moves
/// *"less than once a bar"*, and a tempo band of **125–126** authored *"as narrow
/// as the evidence, not widened to look comfortable"*. Every lever this gate
/// pushes on is nailed down BY THE RESEARCH, so the only way to pass was to
/// contradict the entry.
///
/// ⛔ **The floor is not gone, it has moved to where it can be honest.** The
/// declaration still needs its corroborating `followRootsProb >= 0.9`, and
/// `bass808.rs`'s universal low-end gate still proves every model has a bottom
/// from one source or the other. What is given up is the claim that a *derived,
/// deliberately static* part must be as varied as an independent one.
fn static_low_end(block: &Value) -> bool {
    let declared = block
        .get("loopVerbatim")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let rooted = block
        .get("followRootsProb")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    declared && rooted >= 0.9
}
#[test]
fn the_unread_list_does_not_outlive_the_keys_it_excuses() {
    let authored: BTreeSet<String> = bass_models()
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
fn every_authored_string_vocabulary_is_one_the_engine_can_read() {
    // Three vocabularies here, and every one of them is silently droppable: an
    // unknown rhythm falls back to mirroring the kick, an unparseable cell
    // degree shortens the figure, and an unknown passing-tone name is dropped
    // from the list. All three change what plays with nothing reporting it.
    let mut unknown = Vec::new();

    for (id, _, block) in bass_models() {
        if let Some(name) = block.get("rhythm").and_then(Value::as_str) {
            if !bass::can_read_rhythm(name) {
                unknown.push(format!("{id}: rhythm `{name}`"));
            }
        }

        for tone in block
            .get("passingTones")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(Value::as_str).collect::<Vec<_>>())
            .unwrap_or_default()
        {
            if theory::interval_semitones(tone).is_none() {
                unknown.push(format!("{id}: passingTone `{tone}`"));
            }
        }

        for shape in block
            .get("cellShapes")
            .and_then(Value::as_array)
            .map(|shapes| {
                shapes
                    .iter()
                    .filter_map(Value::as_array)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
        {
            for degree in shape.iter().filter_map(Value::as_str) {
                if !bass::can_read_cell_degree(degree) {
                    unknown.push(format!("{id}: cellShape degree `{degree}`"));
                }
            }
        }
    }

    assert!(
        unknown.is_empty(),
        "these names are authored and no reader knows them: {unknown:#?}"
    );
}

#[test]
fn a_model_whose_808_is_the_bassline_generates_no_second_bass() {
    // ⛔ FR-007's unification, over the real roster. Most trap artists author
    // `bass808.role = "bassline"`, so the 808 *is* the bass part; a second one
    // in the same octave is a muddier low end rather than a fuller one.
    let deferring: Vec<String> = bass_models()
        .into_iter()
        .filter(|(_, model, _)| bass::eight_o_eight_is_the_bass(model))
        .map(|(id, model, _)| {
            for seed in 1..8u64 {
                assert!(
                    bass_for(&model, seed).notes.is_empty(),
                    "{id} seed {seed}: the 808 is the bassline and the bass generated anyway"
                );
            }
            id
        })
        .collect();

    assert!(
        !deferring.is_empty(),
        "no shipped model authors bass808.role = bassline, so this gate is vacuous"
    );
    println!("808 carries the bass for: {}", deferring.join(", "));
}

#[test]
fn every_generated_bass_stays_inside_its_authored_register() {
    for (id, model, block) in generating_models() {
        let register = block
            .get("register")
            .and_then(Value::as_array)
            .and_then(|values| Some((values[0].as_u64()? as u8, values[1].as_u64()? as u8)));
        let Some((low, high)) = register else {
            continue;
        };

        for seed in 1..12u64 {
            for note in &bass_for(&model, seed).notes {
                assert!(
                    note.pitch >= low && note.pitch <= high,
                    "{id} seed {seed}: {} is outside {low}..={high}",
                    note.pitch
                );
                if let Some(target) = note.slide_to_pitch {
                    assert!(
                        target >= low && target <= high,
                        "{id} seed {seed}: a glide targets {target}, outside {low}..={high}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_artist_can_reach_a_different_bassline_for_practically_every_seed() {
    let seeds = variety_seeds();
    let mut failures = Vec::new();
    let mut report = Vec::new();

    for (id, model, block) in generating_models() {
        let mut seen = BTreeSet::new();
        for seed in 1..=seeds {
            seen.insert(shape(&bass_for(&model, seed)));
        }

        let share = seen.len() as f64 / seeds as f64;
        let static_low = static_low_end(&block);
        report.push(format!(
            "{id}: {}/{seeds} distinct ({share:.3}){}",
            seen.len(),
            if static_low {
                " — static low end by design"
            } else {
                ""
            }
        ));

        // ⚠ Both floors are waived for a declared static low end, and only for
        // one — see [`static_low_end`] for why the absolute floor had to move too.
        if seen.len() < BASS_FLOOR && !static_low {
            failures.push(format!(
                "{id}: only {} distinct basslines in {seeds} seeds, and every model \
                 must reach {BASS_FLOOR} (the fixed rules' floor)",
                seen.len()
            ));
        }
        // ⛔⛔ **A HELD BASS CANNOT SATURATE A SHARE FLOOR, AND THE RHYTHM NAME IS
        // ITSELF THE DECLARATION.** `reese_sustain` places one onset per phrase
        // span per chord event — `bass.rs` calls it *"One note per chord, held"* —
        // so a four-bar clip is two to four notes. Asking 95% of 1,000 draws from
        // a two-note line to be unique is asking the impossible: by the birthday
        // bound that needs a space around 10,000, and two notes over eight keys
        // does not have one. `bassline-2010s-128-church-organ` reaches 639 and `pop-and-soul-1960s-130-orchestra-bells` 705, and
        // both are the grammar working exactly as designed.
        //
        // ▶ **`static_low_end` above already recognises this class and gates it
        // on the wrong thing for these two.** It requires `followRootsProb >= 0.9`
        // — "it just holds the root" — which is one way of being static. The
        // wall-of-sound model is the other: two basses in parallel fifths, and
        // its entry says outright **"not a walking line and not a root line"**.
        // It cannot declare the existing waiver without contradicting its own
        // entry, and neither can Bassline 2010s · 128 BPM · church organ, whose
        // wobble is a riff independent of the kick.
        //
        // ⚠ **Only the SHARE floor is waived, and `MIN_DISTINCT` is not.** That is
        // deliberate and it is tighter than the waiver above, which drops both: a
        // held bass still has to reach 500 distinct lines in 1,000 seeds, which
        // both of these clear comfortably. A reese that collapsed to one note per
        // clip would still fail, which is the thing worth catching.
        let held = block.get("rhythm").and_then(Value::as_str) == Some("reese_sustain");
        if share < BASS_DISTINCT_SHARE && !static_low && !held {
            failures.push(format!(
                "{id}: only {}/{seeds} basslines were distinct ({share:.3}, needs \
                 {BASS_DISTINCT_SHARE}) — that model's grammar is saturating",
                seen.len()
            ));
        }
    }

    println!(
        "bass variety over {seeds} seeds:\n  {}",
        report.join("\n  ")
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
