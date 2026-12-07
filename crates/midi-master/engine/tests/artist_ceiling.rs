//! **How many different generations does ONE artist actually produce?** (TASK-177)
//!
//! ⛔⛔ **This is the gate the roster expansion waits on, and it is a
//! measurement rather than a formality.** Mike stopped a fifteen-artist
//! expansion himself to keep the ordering: *"first we were supposed to see if
//! Trap 2000s · 140 BPM · soft keys added generations with variation before doing any other
//! artists/producers"*. His own estimate is 50,000–100,000 unique generations
//! per artist — plausible on combinatorics and, before this file, unmeasured.
//!
//! ## ⛔ What makes this different from the variety gates already here
//!
//! `drum_variety.rs` and `melodic_variety.rs` ask *"has this model collapsed to
//! one beat?"* and answer over 200 seeds against a floor. That is a **collapse
//! detector**, and a count can never exceed the seeds tried — so neither of them
//! can answer "how many". This walks seeds in blocks until the model **stops
//! producing new patterns**, so the number is a ceiling rather than a sample.
//!
//! ## ⛔⛔ THE TWO-SEED STRUCTURE IS THE WHOLE ANSWER, AND IT IS NOT OPTIONAL
//!
//! `parts::Seeds` splits a generation into **the record** (`song` — key, scale,
//! tempo and the harmonic plan every part is written against) and **the take**
//! (`part` — this part's own variation within that record). Pressing Generate on
//! one tab rerolls that tab's take and leaves the record alone; `bridge.rs:816`
//! builds the session from the *record* seed, and its comment records what
//! getting that backwards cost.
//!
//! ▶ So the count a producer experiences is **not** one number over one seed
//! axis. It is `records × Π(takes per part)`, and that product is where a
//! five-figure answer comes from. Measuring one shared seed — which is what
//! every existing variety test does, via `Seeds::shared` — collapses the two
//! axes into one and **understates the real ceiling by orders of magnitude**.
//!
//! ## ⚠ Ghosts, velocity and ticks — the measure, and why it is not raw
//!
//! ⛔ **Never raw ticks.** `humanize` nudges every note off the grid by a few
//! ticks, so a raw hash makes every generation unique and the number silently
//! becomes "however many seeds you asked for". `drum_variety.rs` made exactly
//! that mistake on its first attempt and reported a perfect 200/200 for a
//! generator a producer had just said writes the same beat every time. Timing is
//! quantised to the 16th and drum ghosts are dropped, which is the measure both
//! shipped variety files already settled on — see `drum_variety::shape`.
//!
//! ⚠ **And the quantisation is checked rather than assumed.** Humanising can
//! push a note across a 16th boundary, which would inflate this the same way raw
//! ticks do. [`humanize_does_not_inflate_the_count`] measures the same seeds
//! through the raw generator and through the real render path and reports the
//! gap, so the headline number is known not to be jitter.
//!
//! ## ⛔ MORE UNIQUE IS NOT MORE GOOD
//!
//! Uniqueness is countable and quality is not. 100,000 unique generations can
//! all be mediocre, and this file cannot tell you which you have. A rise here is
//! necessary and not sufficient — **the listen is still the gate.**

mod common;
use common::data_dir;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use engine::context::{SessionContext, SessionOverrides};
use engine::dataset::Registry;
use engine::parts::{self, Seeds};
use engine::pattern::{Articulation, Lane, LaneTrack, Part};
use engine::StyleModel;
use serde_json::Value;

/// The artist this file is about.
///
/// ⚠ **Trap 2000s · 140 BPM · soft keys by name, because the task is about Trap 2000s · 140 BPM · soft keys** — TASK-177 is the gate
/// on TASK-180's roster expansion, not a general-purpose sweep. The env var
/// exists so the *next* artist can be measured without editing a test.
fn subject() -> String {
    std::env::var("FREALLY_CEILING_MODEL").unwrap_or_else(|_| "trap-2000s-140-soft-keys".to_owned())
}

/// How many empty blocks in a row mean "exhausted".
const PATIENCE: u32 = 4;

/// Seeds per block.
///
/// ⛔⛔ **DERIVED FROM THE CAP, AND A FIXED 250 WAS A BUG THAT REPORTED NOTHING.**
/// With `BLOCK = 250` and a cap of 1,000 there are only **four** blocks, and the
/// first can never be quiet — it fills an empty set. So four consecutive quiet
/// blocks were unreachable and [`walk_to_exhaustion`] returned `done = false` for
/// every lane on the roster at that width. The sweep printed *"0 of 3,954 lanes
/// actually saturated"*, and that was an artifact of this constant rather than a
/// finding: lanes that genuinely reached ONE pattern in a thousand seeds were
/// still labelled "still climbing".
///
/// ⚠ **The counts were always right; only the labels lied** — which is the worse
/// failure of the two, because a count carrying a confident wrong label reads as
/// measured.
///
/// ▶ Sized so the patience window always fits with a block to spare, whatever the
/// cap: 333 at the 2,000 default, 16,666 at 100,000.
fn block(cap: u64) -> u64 {
    (cap / u64::from(PATIENCE + 2)).max(1)
}

/// The seed cap.
///
/// ⛔ **Small by default and that is deliberate.** The engine suite already runs
/// for about fifty minutes; a walk to genuine exhaustion is not a per-push cost.
/// `FREALLY_CEILING_SEEDS` is the deep run, for the same reason
/// `FREALLY_DEEP_SWAP` and `FREALLY_VARIETY_SEEDS` are env vars rather than
/// second tests.
fn max_seeds() -> u64 {
    std::env::var("FREALLY_CEILING_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2_000)
}

fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let scan = engine::dataset::files::scan(&data_dir()).expect("data/ must be readable");
        engine::dataset::registry_from(scan.files)
    })
}

/// The genres this artist generates in, as the **producer** is offered them.
///
/// ⛔ **`relatedGenres`, because that is what the base chip offers and what
/// `cross-filter.ts` filters the rail on.** Building this list off `genres`
/// instead would measure a claim the product does not make: `genres` is a
/// display and search tag — `ArtistPane.tsx:125` renders it and `fuzzy.ts:196`
/// weights it — and its values are broad words like `rap` and `rnb` that are not
/// genre model ids at all. `SessionChips.tsx:400` is the authority.
///
/// The authored parent comes first: it is the lane the artist ships in.
fn lanes(id: &str) -> Vec<Option<String>> {
    let raw = registry()
        .raw(id)
        .expect("the subject must be in the roster");
    let extends: Vec<&str> = raw
        .get("extends")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    // `None` is the artist's authored parent — `resolve_over(id, None)` is what
    // an ordinary Generate does, and asking for the genre they already extend is
    // the same thing by a longer road.
    let mut out = vec![None];
    for genre in raw
        .get("relatedGenres")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(Value::as_str).collect::<Vec<_>>())
        .unwrap_or_default()
    {
        if extends.contains(&genre) || registry().raw(genre).is_none() {
            continue;
        }
        out.push(Some(genre.to_owned()));
    }
    out
}

fn resolved(id: &str, base: Option<&str>) -> StyleModel {
    registry()
        .resolve_over(id, base)
        .expect("the subject must resolve over every lane it claims")
}

/// The beat's **skeleton**: which 16ths carry a real hit, per lane.
///
/// Byte-for-byte the measure `drum_variety::shape` settled on, and its doc
/// carries the argument for throwing velocity and ghosts away: what a producer
/// means by "a different beat" is a different skeleton, which is also exactly
/// what the drum grid draws.
fn drum_skeleton(tracks: &[LaneTrack]) -> Vec<(Lane, Vec<u32>)> {
    let mut out: Vec<(Lane, Vec<u32>)> = tracks
        .iter()
        .map(|track| {
            let mut hits: Vec<u32> = track
                .notes
                .iter()
                .filter(|n| n.articulation != Some(Articulation::Ghost))
                // ⛔⛔ **`model_vel`, not `vel`, and this is a correction to the
                // measure `drum_variety::shape` uses.** That one thresholds the
                // *humanised* velocity — and `humanize` varies velocity by ±12%
                // by default, so a hit the model authored anywhere near 50 flips
                // in and out of the skeleton depending on the draw. Measured on
                // Trap 2000s · 140 BPM · soft keys: the skeleton changed in **22% of seeds** purely from
                // that, which is variety credited to jitter rather than to the
                // grammar. `humanize` stamps `model_vel` with the model's own
                // value *before* applying the spread (`humanize.rs:331`), so
                // this reads what the model actually asked for.
                //
                // ⚠ `None` on a pattern that never went through `humanize`,
                // where `vel` is already the model's own value — so the fallback
                // is exact rather than approximate.
                .filter(|n| n.model_vel.unwrap_or(n.vel) >= 50)
                .map(|n| (n.start_tick + 120) / 240)
                .collect();
            hits.sort_unstable();
            hits.dedup();
            (track.lane, hits)
        })
        .collect();
    out.sort_by_key(|(lane, _)| format!("{lane:?}"));
    out
}

/// A melodic part as a listener hears it: pitch and onset, quantised to the
/// 16th. The measure `melodic_variety::shape` uses.
fn melodic_skeleton(tracks: &[LaneTrack]) -> Vec<(u32, u8)> {
    let mut out: Vec<(u32, u8)> = tracks
        .iter()
        .flat_map(|t| t.notes.iter())
        .map(|n| ((n.start_tick + 120) / 240, n.pitch))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// One comparable key per part, so the exhaustion walk is generic over both
/// measures without either of them being weakened to fit.
fn skeleton(part: Part, tracks: &[LaneTrack]) -> Vec<u8> {
    match part {
        Part::Drums => format!("{:?}", drum_skeleton(tracks)).into_bytes(),
        _ => format!("{:?}", melodic_skeleton(tracks)).into_bytes(),
    }
}

fn context(model: &StyleModel, record: u64) -> SessionContext {
    // ⛔ **From the model at the RECORD seed, which is what the plugin does** —
    // `host.rs:172` via `bridge.rs:816`. A fixed `SessionContext::default()`,
    // which is what the shipped variety tests use, throws away the key and scale
    // draw and so measures a narrower instrument than the one that ships.
    let mut ctx = SessionContext::from_model(model, &SessionOverrides::default(), record);
    ctx.bars = 4;
    ctx
}

/// Walk seeds in blocks until `PATIENCE` blocks in a row add nothing new.
///
/// Returns the count, the seeds walked, and whether it actually exhausted
/// rather than hitting the cap. ⚠ **The third value is the honest half**: a run
/// that stopped at the cap has found a floor, not a ceiling, and reporting it as
/// a ceiling would be the same overstatement this file exists to avoid.
fn walk_to_exhaustion(mut draw: impl FnMut(u64) -> Vec<u8>) -> (usize, u64, bool) {
    let cap = max_seeds();
    let block = block(cap);
    let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut quiet = 0;
    let mut seed = 0u64;

    while seed < cap {
        let before = seen.len();
        for _ in 0..block {
            let key = draw(seed);
            if !key.is_empty() {
                seen.insert(key);
            }
            seed += 1;
        }
        if seen.len() == before {
            quiet += 1;
            if quiet >= PATIENCE {
                return (seen.len(), seed, true);
            }
        } else {
            quiet = 0;
        }
    }
    (seen.len(), seed, false)
}

const PARTS: [(Part, &str); 5] = [
    (Part::Drums, "drums"),
    (Part::Chords, "chords"),
    (Part::Melody, "melody"),
    (Part::Counter, "counter"),
    (Part::Bass, "bass"),
];

/// What a part's take count actually *means*, because "1" has three causes and
/// only one of them is a collapse.
///
/// ⛔⛔ **Reporting the raw number was misleading and this enum is the fix.**
/// The first run of this file printed `chords 1` and `bass 1` for Trap 2000s · 140 BPM · soft keys beside
/// `drums 100000`, which reads as two parts that have collapsed. Neither has:
///
/// - **`Silent`** — Trap 2000s · 140 BPM · soft keys authors `drums.bass808.role = "bassline"`, and
///   `bass.rs:3` says what that means in as many words: *"when the 808 is the
///   bassline, this generates nothing, and that is the feature."* His low end is
///   the 808 inside the drum part, so the Bass tab is *supposed* to be empty and
///   its variety is already counted in the drum column.
/// - **`RecordOwned`** — a part the take cannot move and the record can. That
///   was the chords, generated at the **song** seed, until Mike's pick of
///   2026-11-15 gave them a take of their own like the drums.
/// - **`Takes(1)`** — the real collapse, and the only one worth alarm.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Behaviour {
    Silent,
    RecordOwned,
    Takes(usize),
}

impl Behaviour {
    /// What this part multiplies the ceiling by.
    ///
    /// A silent part and a record-owned part both contribute **1**, and for
    /// different reasons: one has nothing to vary, the other varies on the axis
    /// the record count already covers. Counting either twice would inflate.
    fn factor(self) -> f64 {
        match self {
            Behaviour::Takes(n) => n as f64,
            _ => 1.0,
        }
    }

    fn describe(self) -> String {
        match self {
            Behaviour::Silent => "— silent by design (the 808 is the bassline)".to_owned(),
            Behaviour::RecordOwned => "— owned by the record, not the take".to_owned(),
            Behaviour::Takes(n) => format!("{n}"),
        }
    }
}

/// ▶ **The lane inventory, and for Trap 2000s · 140 BPM · soft keys it is a finding rather than a preamble.**
#[test]
fn report_which_lanes_this_artist_actually_generates_in() {
    let id = subject();
    let raw = registry()
        .raw(&id)
        .expect("the subject must be in the roster");
    let tags: Vec<&str> = raw
        .get("genres")
        .and_then(Value::as_array)
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    println!("\n  {id}");
    println!("  genres (display and search tags only): {tags:?}");
    println!("  generation lanes actually offered:");
    for lane in lanes(&id) {
        match &lane {
            None => println!("    - the authored parent (an ordinary Generate)"),
            Some(genre) => println!("    - {genre} (via the base chip)"),
        }
    }

    // Every lane must resolve and generate, or the chip offering it lies.
    for lane in lanes(&id) {
        let model = resolved(&id, lane.as_deref());
        let ctx = context(&model, 1);
        for (part, name) in PARTS {
            let out = parts::render(&model, &ctx, Seeds::shared(1), part);
            assert!(
                !out.is_empty(),
                "{id} over {lane:?} generated no {name} at all"
            );
        }
    }
}

/// ⛔⛔ **THE HEADLINE MEASUREMENT.**
#[test]
fn report_the_generation_ceiling_per_lane() {
    let id = subject();
    let cap = max_seeds();

    for lane in lanes(&id) {
        let model = resolved(&id, lane.as_deref());
        let label = lane.clone().unwrap_or_else(|| "authored parent".to_owned());

        // ── the record axis ────────────────────────────────────────────────
        // A record is what every part is written against: the key, the scale
        // and the harmonic plan. Two records that produce the same chords in
        // the same key are one record wearing two seeds.
        let (records, record_seeds, records_done) = walk_to_exhaustion(|seed| {
            let ctx = context(&model, seed);
            let chords = parts::render(&model, &ctx, Seeds::shared(seed), Part::Chords);
            format!(
                "{}/{:?}|{:?}",
                ctx.key_root,
                ctx.scale,
                melodic_skeleton(&chords)
            )
            .into_bytes()
        });

        // ── the take axis, per part, WITHIN one record ─────────────────────
        // ⛔ The record is pinned so this counts what pressing Generate on one
        // tab actually gives: a new take of that part against the *same* song.
        const RECORD: u64 = 1;
        let ctx = context(&model, RECORD);
        let mut takes: Vec<(&str, Behaviour, u64, bool)> = Vec::new();
        for (part, name) in PARTS {
            let render_take = |take: u64| {
                let seeds = Seeds {
                    song: RECORD,
                    part: take,
                    drums: None,
                    chords: None,
                };
                parts::render(&model, &ctx, seeds, part)
            };
            let (count, walked, done) =
                walk_to_exhaustion(|take| skeleton(part, &render_take(take)));

            // ⛔ **A count of 1 is classified rather than reported**, because
            // three different things produce it and only one is a fault. See
            // [`Behaviour`] — this is where Trap 2000s · 140 BPM · soft keys's `chords 1` and `bass 1` stop
            // reading as collapses and start reading as what they are.
            let behaviour = if count == 1 {
                if parts::is_silent(&render_take(0)) {
                    Behaviour::Silent
                } else {
                    // Not silent and unmoved by any take seed: either the record
                    // owns it, or it has genuinely collapsed. Moving the record
                    // is what tells the two apart.
                    let across_records: BTreeSet<Vec<u8>> = (0..32u64)
                        .map(|record| {
                            let ctx = context(&model, record);
                            let seeds = Seeds {
                                song: record,
                                part: record,
                                drums: None,
                                chords: None,
                            };
                            skeleton(part, &parts::render(&model, &ctx, seeds, part))
                        })
                        .collect();
                    if across_records.len() > 1 {
                        Behaviour::RecordOwned
                    } else {
                        Behaviour::Takes(1)
                    }
                }
            } else {
                Behaviour::Takes(count)
            };
            takes.push((name, behaviour, walked, done));
        }

        let block = block(cap);
        println!("\n  ═══ {id} — lane: {label} ═══");
        println!("  cap {cap} seeds, blocks of {block}, 4 bars\n");
        println!(
            "  records (key + scale + progression): {records}{} over {record_seeds} seeds",
            if records_done {
                " — EXHAUSTED"
            } else {
                " — still climbing at the cap"
            }
        );
        println!("\n  takes within one record:");
        println!("  {:>9}  {:>8}  {:>8}", "part", "distinct", "seeds");
        for (name, behaviour, walked, done) in &takes {
            let note = match behaviour {
                // ⚠ "EXHAUSTED" is only meaningful for a part the take can move.
                // Saying it of a silent bass would dress a design decision up as
                // a measurement.
                Behaviour::Takes(_) if *done => "EXHAUSTED",
                Behaviour::Takes(_) => "still climbing",
                _ => "",
            };
            println!(
                "  {name:>9}  {:>8}  {walked:>8}  {note}",
                behaviour.describe()
            );
        }

        // ⚠ **A product, and it is an upper bound rather than a count.** The
        // five parts take independent take seeds, so the arithmetic is right —
        // but it assumes each part's spread is the same in every record, which
        // is measured in one record here. Report it as the order of magnitude
        // it is, not as a number that has been counted one by one.
        let product: f64 = takes.iter().map(|(_, b, _, _)| b.factor()).product();
        let moving: Vec<&str> = takes
            .iter()
            .filter(|(_, b, _, _)| matches!(b, Behaviour::Takes(n) if *n > 1))
            .map(|(name, _, _, _)| *name)
            .collect();
        println!(
            "\n  ▶ the parts a producer can re-roll within one record: {}",
            moving.join(", ")
        );
        println!("  ▶ their distinct takes multiplied: {product:.3e}");
        println!(
            "  ▶ times {records} records: {:.3e} distinct full generations",
            product * records as f64
        );
        let unsaturated = !records_done
            || takes
                .iter()
                .any(|(_, b, _, done)| matches!(b, Behaviour::Takes(_)) && !done);
        if unsaturated {
            println!("  ⚠ AT LEAST this — something above had not saturated at the cap.");
        }
    }
}

/// ▶ **WHICH MODELS ARE ACTUALLY NARROW?** The roster-wide sweep.
///
/// ⛔⛔ **Built to replace an assumption with a measurement.** Mike, 2026-08-23:
/// *"instead of having 100,000 unique generations, they will have like 500-2,000
/// because there is nothing we can do to increase that number if we don't have
/// the [corpus] to inherit"*. That is a reasonable expectation and the Trap 2000s · 140 BPM · soft keys
/// measurement contradicts it: he inherits **nothing** from any corpus — PDMX has
/// no hiphop and no trap row at all — and still reaches 100,000/100,000 on drums
/// and 99,990/100,000 on melody from hand-authored parameters alone.
///
/// ▶ So the question worth answering is not "how much would the corpus add" but
/// **"which models are genuinely narrow, and what is pinning each one?"** A lane
/// caps because of what its own block authors — Trap 2000s · 140 BPM · soft keys's countermelody stops at
/// 3,673 because that block names two styles, one density ratio and one register
/// offset — not because of any missing corpus.
///
/// ⚠ **Env-gated, because it is a 1,250-model walk** and not a per-push cost.
/// `FREALLY_CEILING_SWEEP=1 cargo test -p engine --test artist_ceiling -- --nocapture sweep`
///
/// ⚠ **Only the parts a take can move.** A bassline-808 model has no bass part,
/// so including it would report a design decision as a narrow lane — the
/// mistake this file's [`Behaviour`] enum exists to stop. The chords are one
/// since 2026-11-15, when they got a take of their own.
#[test]
fn sweep_the_roster_for_the_narrowest_lanes() {
    if std::env::var("FREALLY_CEILING_SWEEP").as_deref() != Ok("1") {
        println!("\n  skipped — set FREALLY_CEILING_SWEEP=1 to walk all 1,250 models");
        return;
    }

    let scan = engine::dataset::files::scan(&data_dir()).expect("data/ must be readable");
    let (models, errors) = engine::dataset::registry_from(scan.files).resolve_all();
    assert!(errors.is_empty(), "the dataset must resolve: {errors:#?}");

    const MOVING: [(Part, &str); 4] = [
        (Part::Drums, "drums"),
        (Part::Chords, "chords"),
        (Part::Melody, "melody"),
        (Part::Counter, "counter"),
    ];
    const RECORD: u64 = 1;

    // (narrowest count, model, which part, whether it actually exhausted)
    let mut rows: Vec<(usize, String, &str, bool)> = Vec::new();

    for (id, model) in &models {
        let ctx = context(model, RECORD);
        for (part, name) in MOVING {
            let (count, _, done) = walk_to_exhaustion(|take| {
                let seeds = Seeds {
                    song: RECORD,
                    part: take,
                    drums: None,
                    chords: None,
                };
                let out = parts::render(model, &ctx, seeds, part);
                // A silent part is a design decision, not a narrow one.
                if parts::is_silent(&out) {
                    Vec::new()
                } else {
                    skeleton(part, &out)
                }
            });
            if count > 0 {
                rows.push((count, id.clone(), name, done));
            }
        }
    }

    rows.sort();
    let cap = max_seeds();
    println!(
        "\n  {} lanes measured over {} models, cap {cap} seeds, 4 bars",
        rows.len(),
        models.len()
    );
    println!("\n  THE FIFTY NARROWEST LANES ON THE ROSTER:");
    println!("  {:>28}  {:>8}  {:>8}", "model", "part", "distinct");
    for (count, id, part, done) in rows.iter().take(50) {
        println!(
            "  {id:>28}  {part:>8}  {count:>8}  {}",
            if *done { "EXHAUSTED" } else { "still climbing" }
        );
    }

    let exhausted = rows.iter().filter(|(_, _, _, done)| *done).count();
    println!(
        "\n  {exhausted} of {} lanes actually saturated inside the cap; the rest were \
         still producing new patterns when it ran out.",
        rows.len()
    );
    // ⚠ Reported, not asserted. `drum_variety.rs` and `melodic_variety.rs` already
    // own the collapse floors; a second threshold here would be a second place to
    // disagree about what "too narrow" means.
}

/// ⚠ **Is the headline number jitter?** Measured, not assumed.
///
/// The drum skeleton is computed over the same seeds twice: once from
/// `drums::generate`, which is on the grid because `parts::render` is what
/// applies `humanize` (`parts.rs:150`), and once through the real render path.
/// If quantising to the 16th does its job the two agree; a large gap would mean
/// humanising is pushing notes across 16th boundaries and inflating the count.
#[test]
fn humanize_does_not_inflate_the_count() {
    let id = subject();
    let model = resolved(&id, None);
    const SEEDS: u64 = 400;

    // ⛔⛔ **Per seed, not per set, and the first version of this test got that
    // wrong.** It compared how many distinct skeletons each side reached over
    // 400 seeds, got 400 and 400, and passed — proving nothing whatsoever,
    // because Trap 2000s · 140 BPM · soft keys's drums never collide at that scale so neither side had any
    // room to differ. Comparing the two skeletons **built from the same seed**
    // is the sharp question: they either match or they do not.
    //
    // ⚠ **Sound only because drums are not novelty-screened.**
    // `novelty::screens` returns `false` for `Part::Drums`, so the sole
    // difference between these two calls is `humanize`. For melody or counter
    // this comparison would be measuring the screen's redraws instead, and the
    // assertion below would be meaningless.
    let mut moved = 0usize;
    for seed in 0..SEEDS {
        let ctx = context(&model, seed);
        let on_grid = drum_skeleton(&engine::generators::drums::generate(&model, &ctx, seed));
        let rendered = drum_skeleton(&parts::render(
            &model,
            &ctx,
            Seeds::shared(seed),
            Part::Drums,
        ));
        if on_grid != rendered {
            moved += 1;
        }
    }

    let share = moved as f64 / SEEDS as f64;
    println!(
        "\n  {id}: humanize moved a hit across a 16th boundary in {moved}/{SEEDS} seeds \
         ({:.1}%)",
        share * 100.0
    );

    // ⚠ **A ceiling, not zero.** `quantize_strength` is 0.92 rather than 1.0, so
    // a hit already sitting on a boundary can legitimately land the other side
    // of it now and then. What this refuses is the failure mode the whole file
    // is built to avoid: humanising making every seed look distinct, which would
    // turn the ceiling above into a count of seeds asked for.
    assert!(
        share < 0.10,
        "{id}: humanize changed the quantised skeleton in {:.1}% of seeds — the 16th \
         grid is not absorbing the jitter, so the ceiling above is measuring feel \
         rather than pattern",
        share * 100.0
    );
}
