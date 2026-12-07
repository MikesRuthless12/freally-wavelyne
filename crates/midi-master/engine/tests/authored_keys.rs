//! Every key the dataset authors must be read by something.
//!
//! ⛔⛔ **This gate exists because the same defect shipped twice in one day**,
//! 2026-08-07, and neither instance was visible to any other test:
//!
//! - **`drums.percs`** — 15 of 30 models authored a percussion block, complete
//!   with `lanes`, `densityPerBar`, `placement` and `gainOffsetDb`, and **no
//!   generator read a byte of it**. `uk-drill` asked for a `woodblock`, which
//!   was not even a `Lane`, so the request vanished twice over.
//! - **`kit.preview`** — 8 models named the kit they should be heard through.
//!   `rage` asked for `rage-default` and `uk-drill` for `drill-default`; only
//!   `trap-default` existed on disk, and `preview_kit()` was hardcoded to it
//!   anyway. Both silently played trap samples.
//!
//! ▶ **Why nothing caught either.** `dataset:validate` checks the *schema*, and
//! `$defs/partBlock` is deliberately open — its own description says each
//! generator's fields are locked down "as that generator lands". So an authored
//! key that no code reads is, to every existing gate, indistinguishable from
//! one that works. The only way to see it is to compare what the data says
//! against what the source names, which is what this does.
//!
//! ## How it works, and what it cannot see
//!
//! Every key in every model is collected, then compared against every string
//! literal in the engine, the plugin and the tools. That is deliberately
//! **loose**: a key named anywhere at all counts as read. A tighter match
//! (`block(x, "key")` and friends) would be more truthful and would also fail
//! on every legitimate spelling nobody predicted, so this errs towards silence.
//!
//! ⚠ **It therefore proves the weak direction only.** A key that appears in no
//! reader is certainly dead; a key that appears somewhere might still be dead
//! if the literal it matched was a coincidence. That is the same trap the
//! shortcut catalog's guard hit, where `Ctrl+3` "passed" because the digit `3`
//! occurred elsewhere — so the weak direction is the honest claim to make.
//!
//! ⚠ **Three keys are known to be authored, unread, and invisible to this**, and
//! they are named here rather than lost: `layered`, `stack` and `build`
//! (`tritone` was a fourth until these crates came into Wavelyne without MIDI
//! Master's plugin and tools, where its coincidence lived: it is in
//! [`DEFERRED`] now, with `dissonanceBudget`). Each is an ordinary English word that occurs as an
//! unrelated identifier somewhere in the scanned trees, so the loose match
//! treats them as read. They cannot go in [`DEFERRED`] — the staleness check
//! would reject them for exactly that reason — and a second list that nothing
//! asserts on is what this file already had and deleted, because it rotted.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Keys that are authored and genuinely not read yet, with why.
///
/// ⛔ **This list is a debt register, not a permission slip.** Every entry is a
/// model asking for something the engine does not do — a producer's authored
/// intent, doing nothing. Entries come *off* this list by being implemented,
/// never by being deleted because the test was noisy.
///
/// ⚠ **Adding to it should feel wrong.** The whole point of the gate is that a
/// *new* unread key fails; an entry here is an admission that one already
/// shipped. Anything added needs a reason a reader would accept.
const DEFERRED: &[(&str, &str)] = &[
    // ⛔ **Retired by the fixed rules** (the owner's "Fixed rules, musical moods", 2026-12-06;
    // Mixed In Key US 11,640,815 B2): the melody's step, third and leap were weights for drawing
    // an interval; a pitch now moves one scale degree by rule, so no interval is drawn.
    ("leap", "the melody's leap weight, retired with drawn intervals (fixed-rule pitches, 2026-12-06)"),
    // Not a model field at all.
    (
        "$schema",
        "the JSON Schema pointer, read by editors rather than by us",
    ),
    // ⛔⛔ **A DECLARATION OF ABSENCE, WHICH IS WHY NO GENERATOR READS IT.**
    // `drums.inheritsLaneKit` says "this entry has no drum authority of its own",
    // and the entries that carry it say so in words: `country-shuffle-1990s-110-twang-guitar-twang` is *"AN
    // ENGINEER, NOT A BOARD — the entry gives BPM n/a and Keys n/a"*;
    // `neo-soul-1990s-84-clean-electric-guitar`'s *"Drums and bass are both n/a"*; `phonk-2010s-140-memphis-chop-gritty-808`'s
    // *"drums and 808 flagged ENTIRELY grammar-block default, so nothing is
    // invented"*. A generator cannot act on it because the correct behaviour IS
    // the inheritance that already happens.
    //
    // ⚠ **It is read — by the two gates it exists for.**
    // `drum_variety::no_drum_authority` and `genre_invariants::authors_playable_drums`
    // both consult it, so this is not a key nothing reads; it is a key no
    // *generator* reads, which is the distinction this list is for. Without it
    // those gates failed a capture engineer for sharing a lane kit with a string
    // arranger, and the only ways to pass were to invent a kit the research
    // denies or to delete a model whose other parts are real.
    (
        "inheritsLaneKit",
        "a declaration that the entry has no drum authority; read by          `drum_variety` and `genre_invariants`, not by a generator",
    ),
    // ── The 808's tone. Authored heavily, implemented not at all ──────────
    //
    // The generator writes notes; none of these describe notes. They describe
    // the *sound*, which the sampler would have to apply, and the preview
    // sampler has no per-lane processing at all yet.
    (
        "distortionWet",
        "808 tone: the wet/dry for the drive that does not exist",
    ),
    // ⚠ **152 models, and the `true` half of it already works.** Every shipped
    // kit gives its 808 pad `chokeGroup: 2`, so the sampler does cut the lane
    // against itself — the register said it had "no per-lane choke beyond the
    // hats" and that was read off the wrong file. What is genuinely unread is
    // the **four models that author `false`**, and honouring those means the
    // flag reaching the sampler, which today knows a `Pattern` and not a model.
    (
        "monoCutSelf",
        "808 choke. The kit already chokes it; the four models asking NOT to are unread",
    ),
    // ── The snare's tone and layering ────────────────────────────────────
    ("lowPassedClap", "a dulled clap layer"),
    (
        "lowPassed",
        "a dulled layer, the same idea as `lowPassedClap` elsewhere",
    ),
    (
        "reverb",
        "snare room. There is no effects chain to put it through",
    ),
    // ── The kick ─────────────────────────────────────────────────────────
    (
        "sidechainToKick",
        "ducking. Needs a mixer the plugin does not have",
    ),
    // ── The hats ─────────────────────────────────────────────────────────
    //
    // ⚠ **A design call, not a patch.** `trap` authors `freqPerBar: 0.8` *and*
    // `mutatedBeatsPerBar: [1, 3]`, and those are two answers to one question —
    // how much of the bar the roll engine takes. Reading the second as a cap is
    // inert under the first; reading it as the count triples trap's hat rolls
    // and every model that inherits them. Which one Mike wants is the question.
    (
        "mutatedBeatsPerBar",
        "how much of a bar is re-rolled. Conflicts with `freqPerBar`",
    ),
    // ── Melody and harmony ───────────────────────────────────────────────
    // ⚠ **A `drums.bass808` key, not a countermelody one.** It asks for an 808
    // that tracks the lead's root, and the drums have no upstream to read it
    // from. `drums::generate_in` now takes the *section*, so the signature is no
    // longer the obstacle — the harmony is: `parts::upstream` answers
    // `Upstream::None` for `Part::Drums`, and giving it one makes generating a
    // beat also build and hand back the chords, which changes what the Drums tab
    // returns over IPC. Three models, and a change to how a part is built.
    (
        "followsLeadRoot",
        "an 808 that tracks the lead's root. The drums have no upstream",
    ),
    // ⚠ **`uk-drill` alone, and the numbers are proportions of the harmony.**
    // Read at the source it caps `susOrDimProb: 0.2` and vetoes part of the
    // `["i", "bII", "i"]` family — one key overruling two the same model
    // authors. Read as a post-pass over the voiced chords it needs a definition
    // of "this chord carries a tritone" that nothing in `chords.rs` has, and a
    // rule for what to do with the ones over budget. **A question for Mike.**
    (
        "dissonanceBudget",
        "how much dissonance drill tolerates. Both readings overrule another authored key",
    ),
    // ⚠ `dissonanceBudget`'s own field, deferred with it.
    (
        "tritone",
        "dissonanceBudget's share of tritone chords, deferred with its parent",
    ),
    // ⚠ **A weight map of scale degrees, and it is authored in `_defaults.json`**
    // — so this is not "one model", it is all 590. It is not "how often chords
    // change" either; that is `harmonicRhythm`, which is read. Weighting family
    // sampling by it double-counts every model's own `progressionFamilies`
    // weights, and using it only where a family is emptied by `avoid` is inert,
    // because no shipped family contains the one numeral `_defaults` avoids.
    // **A question for Mike**, and the widest blast radius of anything here.
    (
        "chordFrequency",
        "the corpus prior over degrees, inherited by all 590. Every reading double-counts",
    ),
    // ── Arrangement and structure ────────────────────────────────────────
    // ⚠ **`drums.minimalism`, not an arrangement key** — `rage`, one model, one
    // number, 0.75. Both readings are wrong rather than merely hard: scaled
    // through the density keys it fights `percs.densityPerBar: [0, 1]` and
    // `fills`, which the same model authors explicitly, and rage at a quarter of
    // its density is not rage; applied per section it duplicates
    // `sectionRules.density`, which `_defaults` already gives every model.
    // **A question for Mike, not a patch**: what does a kit at 0.75 minimal
    // leave out that its own density parameters do not already say?
    (
        "minimalism",
        "how sparse rage's kit is. Every reading fights a key the same model authors",
    ),
    // ── Newly visible once the scanner stopped reading its own comments ──
    //
    // ⚠ These sat in a second list that nothing asserted on, on the theory that
    // the matcher could not see them because their names collide with ordinary
    // identifiers. That was wrong: they were passing because the scanner read
    // whole files *including prose*, and all three are discussed in comments
    // and used in no code at all. Stripping comments made them visible, so they
    // belong in the register that is actually checked.
    (
        "distortion",
        "808 tone: 25 models ask for it; the sampler has no drive stage",
    ),
    ("clipping", "hard clip on the 808 — the same missing stage"),
    (
        "transient",
        "snare attack shaping. There is no envelope stage",
    ),
];

fn repo_root() -> PathBuf {
    // `CARGO_MANIFEST_DIR` is `engine/`; the data and the plugin are beside it.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the engine lives inside the repo")
        .to_path_buf()
}

/// Every key name any model authors, and one example of where.
fn authored() -> BTreeMap<String, String> {
    let root = repo_root();
    let mut out: BTreeMap<String, String> = BTreeMap::new();

    let mut files: Vec<PathBuf> = Vec::new();
    for dir in ["data/artists", "data/genres"] {
        if let Ok(read) = fs::read_dir(root.join(dir)) {
            files.extend(read.flatten().map(|e| e.path()));
        }
    }
    files.push(root.join("data/_defaults.json"));

    for file in files {
        if file.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let model = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("?")
            .to_owned();
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        collect(&value, &model, String::new(), &mut out);
    }
    out
}

fn collect(value: &Value, model: &str, path: String, out: &mut BTreeMap<String, String>) {
    // ⛔ **Arrays are walked too.** This returned on anything that was not an
    // object, so every key inside an array element was invisible to the gate:
    // `arrangement.structures[]`, `chords.progressionFamilies[]` and — the
    // largest by far — `modes[]`, which carries a whole nested model per entry,
    // were never collected at all. A new unread key authored inside one of those
    // blocks could never fail this.
    // ⚠ The four names above went missing from this comment when it was written
    // and it read "`, `, and ` were never collected", which said nothing at all.
    if let Some(items) = value.as_array() {
        for item in items {
            collect(item, model, path.clone(), out);
        }
        return;
    }
    let Some(map) = value.as_object() else { return };
    for (key, child) in map {
        let at = if path.is_empty() {
            key.clone()
        } else {
            format!("{path}.{key}")
        };
        out.entry(key.clone())
            .or_insert_with(|| format!("{model}:{at}"));
        collect(child, model, at, out);
    }
}

/// Every identifier-shaped string literal in the code that reads the dataset.
fn named_in_source() -> BTreeSet<String> {
    let root = repo_root();
    let mut text = String::new();
    for dir in ["engine/src", "plugin/src", "tools"] {
        read_rust(&root.join(dir), &mut text);
    }
    // The schema names the fields it constrains, which is a reader too.
    if let Ok(schema) = fs::read_to_string(root.join("data/schema/artist-style.schema.json")) {
        text.push_str(&schema);
    }

    // ⛔ **Identifiers as well as string literals, and this was a real gap.**
    // A great many keys are read through serde's derive rather than by name:
    // `Lane::Clap` becomes `"clap"` only because of `rename_all`, and
    // `SessionDefaults.scales` is a struct field, not a literal. The first cut
    // of this gate reported `clap`, `snap` and `scales` as dead while all three
    // were read on every generation — a false alarm that would have trained
    // whoever met it to add things to `DEFERRED` to make the noise stop.
    //
    // ⚠ **Compared with case and underscores removed**, because that is exactly
    // what serde does between the two worlds: `time_sig_num` ⇄ `timeSigNum`,
    // `Clap` ⇄ `clap`.
    let mut out = BTreeSet::new();
    let mut word = String::new();
    let mut in_string = false;
    for c in text.chars() {
        if c == '"' {
            in_string = !in_string;
        }
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            out.insert(normalise(&word));
            word.clear();
        }
    }
    if !word.is_empty() {
        out.insert(normalise(&word));
    }
    out
}

/// The spelling serde would compare: no case, no underscores.
fn normalise(word: &str) -> String {
    word.chars()
        .filter(|c| *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Drop `//` comments, so prose cannot pass for a reader.
///
/// ⛔ **The gate was counting its own documentation as code.** The module claims
/// it compares against what the *source* names, and it was reading whole files
/// including every comment — so `distortion`, `clipping`, `transient` and
/// `drumLoopBars` "passed" purely because they are discussed in prose, with
/// zero code occurrences between them. In a codebase whose comments are this
/// dense that is an enormous false-pass surface.
///
/// ⚠ It also armed a landmine in the other direction: writing the word "reverb"
/// in any doc comment under the scanned trees would flip that key to "named"
/// and fail `the_deferral_list_does_not_outlive_what_it_defers`, demanding the
/// deletion of a debt entry that is still owed.
///
/// ⚠ Block comments are left alone deliberately — this codebase does not use
/// them, and a naive `/* */` strip would corrupt any string containing those
/// two characters.
fn strip_comments(text: &str) -> String {
    text.lines()
        .map(|line| match line.find("//") {
            // ⚠ Only when the `//` is not inside a string literal. Counting
            // quotes is crude but exact for this codebase, where the only `//`
            // inside a string is a URL — and a URL is not a dataset key.
            Some(at) if line[..at].matches('"').count() % 2 == 0 => &line[..at],
            _ => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn read_rust(dir: &Path, into: &mut String) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        // ⛔⛔ **THE INSTRUMENT IS A DIFFERENT VOCABULARY AND MUST NOT COUNT AS A
        // READER.** `plugin/src/synth/` is the imported synthesizer (Phase 4.7):
        // ~32k lines of DSP plus a 372,600-sound preset library, none of which
        // has ever read `data/artists/`. It happens to use many of the same
        // English words — `reverb`, `delay`, `drive`, `pan`, `tone`, `attack`,
        // `decay`, `sustain`, `release` — as *its own* field names.
        //
        // ▶ **This is the landmine `strip_comments` was written for, arriving as
        // an identifier instead.** That note says writing "reverb" in a doc
        // comment under the scanned trees would flip the key to "named" and
        // demand the deletion of a debt that is still owed. A `PartSound.reverb`
        // field does exactly the same thing — and it did:
        // `the_deferral_list_does_not_outlive_what_it_defers` failed on
        // `["reverb"]` the moment the synth landed, while the key it defers is
        // **the snare room in the drum models**, which still has no effects
        // chain to go through. Deleting that entry would have retired a real
        // debt on the strength of an unrelated word.
        if path.ends_with("synth") {
            continue;
        }
        if path.is_dir() {
            read_rust(&path, into);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            if let Ok(text) = fs::read_to_string(&path) {
                into.push_str(&strip_comments(&text));
                into.push('\n');
            }
        }
    }
}

#[test]
fn every_authored_key_is_read_by_something() {
    let authored = authored();
    let named = named_in_source();
    let deferred: BTreeSet<&str> = DEFERRED.iter().map(|(key, _)| *key).collect();

    let unread: Vec<String> = authored
        .iter()
        .filter(|(key, _)| !named.contains(&normalise(key)))
        .filter(|(key, _)| !deferred.contains(key.as_str()))
        .map(|(key, example)| format!("  {key}  (e.g. {example})"))
        .collect();

    assert!(
        unread.is_empty(),
        "these keys are authored in the dataset and read by nothing:\n{}\n\n\
         A model asking for something the engine does not do is authored intent \
         doing nothing, and no other gate can see it — `$defs/partBlock` is \
         deliberately open, so the schema cannot. Either read the key, or add it \
         to `DEFERRED` in this file with a reason.",
        unread.join("\n")
    );
}

/// Deferred keys whose *word* now appears in the source for an unrelated reason.
///
/// ⛔⛔ **THIS IS AN EXEMPTION FROM THE "IT IS READ NOW" CHECK, NOT FROM THE
/// DEBT.** The entry stays in [`DEFERRED`]; what this says is that
/// [`named_in_source`] can no longer *see* whether it is read, because something
/// else in the codebase uses the same English word as a field name.
///
/// ▶ **`reverb`, since Phase 4.7 (2026-08-23).** The deferred key is
/// `drums.snare.reverb` — a snare room amount authored in the artist models,
/// which still has no effects chain to go through, so the debt is exactly as
/// owed as it was. What changed is that the imported synthesizer arrived with
/// its own `reverb`: `PartSound::reverb` in `plugin/src/synth/part_fx.rs`, and
/// `patch.fx.reverb.mix` written from `shared.rs`. Two unrelated meanings, one
/// word, and this scanner matches on words.
///
/// ⚠ **The alternative was deleting a real to-do**, which is precisely the
/// failure this test exists to prevent — an entry claiming a debt nobody owes is
/// read as a to-do already done, and the mirror image is a debt quietly retired
/// because an unrelated feature used its name. `strip_comments` was added for
/// the same landmine arriving through prose; this is it arriving through an
/// identifier.
///
/// ⚠ **Add to this only with the same care.** An entry here is a claim that the
/// gate is blind for that key, so it has to be re-checked by a human instead.
const SHADOWED: &[&str] = &["reverb"];

#[test]
fn the_deferral_list_does_not_outlive_what_it_defers() {
    // ⛔ **The other direction, and it is what stops the list rotting.** A key
    // implemented later, or renamed, or removed from every model, leaves an
    // entry here claiming a debt that no longer exists — and the next person
    // reads it as a to-do that is already done.
    let authored = authored();
    let named = named_in_source();

    let stale: Vec<&str> = DEFERRED
        .iter()
        .filter(|(key, _)| {
            !authored.contains_key(*key)
                || (named.contains(&normalise(key)) && !SHADOWED.contains(key))
        })
        .map(|(key, _)| *key)
        .collect();

    assert!(
        stale.is_empty(),
        "these are on the deferral list but are no longer unread-and-authored: {stale:?}\n\
         Remove them — an entry that claims a debt nobody owes is read as a \
         to-do that is already done."
    );
}

#[test]
fn every_deferral_carries_a_reason() {
    // A bare key on the list is a note to nobody. The reason is what lets the
    // next person decide whether to implement it.
    for (key, why) in DEFERRED {
        assert!(
            why.len() > 12,
            "`{key}` is deferred without saying why (`{why}`)"
        );
    }
}

#[test]
fn the_two_that_started_this_are_read_now() {
    // ⛔ Regression pins for the pair that made this file necessary. Both were
    // authored across the dataset with no reader; both are wired now, and this
    // is what says so if either is ever unwired.
    let named = named_in_source();
    assert!(named.contains("percs"), "the percussion block must be read");
    assert!(
        named.contains("preview"),
        "`kit.preview` must be read — models name the kit they are heard through"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The other direction (FMM-N68 session, 2026-09-09).
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **A CAPABILITY NOTHING AUTHORS HAS NEVER RUN AGAINST REAL DATA.**
///
/// `every_authored_key_is_read_by_something` asks whether the engine reads what
/// models write. **Nothing asked the reverse** — whether anything writes what
/// the engine reads — and that is exactly how three capabilities sat unreachable
/// through a full encoding programme. Two of two broke the moment a model
/// finally used them: `comping` made note counts tempo-dependent, and
/// `answer_comp` cannot reach the variety floor at all.
///
/// ## ⚠ Why this is scoped rather than scraped
///
/// **The count was measured before the gate was written**, because a scraper
/// pointed this way matches parsing artifacts as readily as declarations — the
/// mistake `no_sample_ever_crosses.rs`' first draft was burned by. Over the
/// whole engine the naive answer is **21**; over the modules that actually
/// consume a `StyleModel` it is **9**; and of those, three are real:
/// `answer_comp`, `every_8_bars` and `pre-chorus`. The other eighteen read
/// something that is not the dataset at all:
///
/// - **`smf_read.rs`** matches **track names in a producer's imported `.mid`**.
///   No model should ever author "lead" or "pads" — that is a file's word.
/// - **`grid.rs`** matches single letters while parsing a grid.
/// - **`chord_keys.rs` / `theory.rs`** match chord qualities the producer types.
///
/// ▶ So the reader list is **named**, not globbed. A gate that reported all 21
/// would train whoever met it to add exemptions until the noise stopped, which
/// is the failure `DEFERRED`'s own header warns about one screen up.
#[test]
fn every_behaviour_the_engine_selects_is_reachable_from_the_dataset() {
    // ⛔ Only modules that read a `StyleModel`. Adding a module here is a claim
    // that its string matches are dataset values; adding one that parses user
    // input instead is how this gate starts lying.
    const READS_THE_DATASET: [&str; 4] = [
        "engine/src/generators/bass.rs",
        "engine/src/generators/rolls.rs",
        "engine/src/arrange.rs",
        "engine/src/parts.rs",
    ];

    /// Behaviours the engine can select that no model authors **yet**, each with
    /// the reason it is not a defect today.
    ///
    /// ⛔ **An entry here is a debt, not a dismissal.** `answer_comp` is on this
    /// list *because it is known broken* — it cannot reach the variety floor —
    /// and it stays until either a model authors it or the arm is deleted.
    const KNOWN_DORMANT: [(&str, &str); 2] = [
        (
            "answer_comp",
            "Measured unreachable: cannot meet the variety floor. Either fix the \
             generator or delete the arm — do not author a model into it.",
        ),
        (
            "every_8_bars",
            "A roll cadence no shipped model asks for. Harmless while dormant; \
             the first model to author it is the first run it has ever had.",
        ),
    ];

    let root = repo_root();
    let mut authored_values: BTreeSet<String> = BTreeSet::new();
    for (key, example) in authored() {
        authored_values.insert(key.clone());
        authored_values.insert(example.clone());
    }
    // ⚠ Values as well as keys: `answer_comp` is a *value* of `rhythm`, which is
    // why a key-only sweep would have reported this whole class as clean.
    for dir in ["artists", "producers", "genres"] {
        collect_strings(&root.join("data").join(dir), &mut authored_values);
    }

    let mut dormant: Vec<String> = Vec::new();
    for file in READS_THE_DATASET {
        let path = root.join(file);
        let Ok(text) = fs::read_to_string(&path) else {
            panic!("{file} is named as a dataset reader and does not exist");
        };
        // ⚠ Test modules cut off first: a fixture is not a declaration.
        let source = match text.find("#[cfg(test)]") {
            Some(at) => &text[..at],
            None => &text[..],
        };
        // ⛔⛔ **PER ARM, NOT PER LITERAL, AND THAT IS THE WHOLE ACCURACY OF
        // THIS GATE.** `"counter" | "countermelody" => Part::Counter` is one
        // behaviour with two accepted spellings; models author the long one, so
        // the arm runs on every arrangement. Reporting the short one as dormant
        // would be reporting a *synonym* as an unreachable capability — and the
        // fix a reader would reach for is an exemption, which quietly turns this
        // gate into a list of things somebody once silenced.
        //
        // ▶ An arm is reachable when **any** of its literals is authored.
        for arm in match_arm_literals(source) {
            if arm.iter().any(|lit| authored_values.contains(lit)) {
                continue;
            }
            if arm
                .iter()
                .any(|lit| KNOWN_DORMANT.iter().any(|(known, _)| known == lit))
            {
                continue;
            }
            let spelt: Vec<&str> = arm.iter().map(String::as_str).collect();
            dormant.push(format!("  {}  (matched in {file})", spelt.join(" | ")));
        }
    }

    assert!(
        dormant.is_empty(),
        "the engine can select these behaviours and NO model authors them:\n{}\n\n\
         A capability nothing authors has never run against real data — two of two \
         broke the moment a model finally used one. Either author a model into it, \
         delete the arm, or add it to `KNOWN_DORMANT` in this file with the reason \
         it is a debt rather than a defect.",
        dormant.join("\n")
    );
}

/// The string literals of each `match` arm, **grouped by arm**.
///
/// ⚠ `"a" | "b" => ...` comes back as one group, because it is one behaviour
/// with two accepted spellings — authoring either one reaches it.
fn match_arm_literals(source: &str) -> Vec<BTreeSet<String>> {
    let mut arms: Vec<BTreeSet<String>> = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        let Some(arrow) = line.find("=>") else {
            continue;
        };
        let head = &line[..arrow];
        if !head.trim_end().ends_with('"') {
            continue;
        }
        let mut arm: BTreeSet<String> = BTreeSet::new();
        let mut current = String::new();
        let mut inside = false;
        for c in head.chars() {
            if c == '"' {
                if inside {
                    if !current.is_empty() {
                        arm.insert(std::mem::take(&mut current));
                    }
                    inside = false;
                } else {
                    inside = true;
                    current.clear();
                }
                continue;
            }
            if inside {
                current.push(c);
            }
        }
        // ⚠ Single characters and pure numbers are parsing artifacts, never
        // dataset vocabulary — `grid.rs`' "a"/"e"/"t" are the measured example.
        arm.retain(|s| s.chars().count() > 2 && s.chars().any(|c| c.is_ascii_alphabetic()));
        if !arm.is_empty() {
            arms.push(arm);
        }
    }
    arms
}

/// Every string that appears anywhere in the models under `dir`.
fn collect_strings(dir: &Path, into: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        push_strings(&value, into);
    }
}

fn push_strings(value: &serde_json::Value, into: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::String(s) => {
            into.insert(s.clone());
        }
        serde_json::Value::Array(items) => {
            for item in items {
                push_strings(item, into);
            }
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                into.insert(key.clone());
                push_strings(item, into);
            }
        }
        _ => {}
    }
}
