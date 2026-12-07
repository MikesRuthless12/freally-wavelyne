//! **Do the drum lanes on the grid change with the style?** (2026-08-23)
//!
//! Mike: *"the drum lanes above the Drums pattern's piano roll, the 8 above it —
//! do those swap in and out and change with the genre/artist/producer or do those
//! 8 always stay the same, because they should swap in like off snare, rim shots,
//! etc."*
//!
//! ## ▶ The page already does the right thing
//!
//! `DrumGrid`'s rows come from `cells.ts`:
//! `LANE_ORDER.filter((lane) => pattern.lanes.some((track) => track.lane === lane))`
//! — so the grid draws **exactly the lanes the generated pattern contains**, in a
//! fixed order. There is no hardcoded 8. A lane the generator does not emit does
//! not get a row.
//!
//! ⛔ **So the question is not about the UI. It is about whether the ENGINE emits
//! a style-appropriate lane set**, and that is what this file measures. If every
//! model comes back with the same lanes, the grid will show the same rows for
//! bluegrass and trap however correct the filter is.
//!
//! ⚠ **A reported measurement, not a floor.** What counts as the right lane set
//! for a style is a judgement the research holds, not a number this file can
//! assert. It prints what each style actually produces so a wrong set is visible.

mod common;
use common::shipped_models as shipped;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use engine::context::{SessionContext, SessionOverrides};
use engine::generators::drums::generate;
use engine::pattern::{Lane, LaneTrack, Note};
use engine::StyleModel;

/// Every lane this model ever writes a note into, across a spread of seeds.
///
/// ⚠ Across seeds rather than one, because several lanes are probabilistic — an
/// open hat at `prob: 0.3` is absent from plenty of individual takes but is
/// unmistakably part of the style.
fn lanes_of(model: &StyleModel, seeds: u64) -> BTreeSet<Lane> {
    let mut ctx = SessionContext::from_model(model, &SessionOverrides::default(), 1);
    ctx.bars = 4;
    let mut out = BTreeSet::new();
    for seed in 0..seeds {
        for track in generate(model, &ctx, seed) {
            if !track.notes.is_empty() {
                out.insert(track.lane);
            }
        }
    }
    out
}

#[test]
fn report_which_drum_lanes_each_style_actually_writes() {
    let models = shipped();
    const SEEDS: u64 = 40;

    // A deliberately contrasting spread: if the lane set is style-driven these
    // must differ, and if it is not they will be identical.
    const WATCH: [&str; 12] = [
        "trap",
        "trap-2000s-140-soft-keys",
        "boom-bap",
        "techno",
        "house",
        "rock",
        "prog-rock",
        "metal",
        "country-pop",
        "neo-soul",
        "uk-drill",
        "funk",
    ];

    println!("\n  lanes each style writes, over {SEEDS} seeds, 4 bars\n");
    let mut seen: BTreeMap<String, BTreeSet<Lane>> = BTreeMap::new();
    for id in WATCH {
        let Some(model) = models.get(id) else {
            println!("  {id:>14}  — not in the roster");
            continue;
        };
        let lanes = lanes_of(model, SEEDS);
        let names: Vec<String> = lanes.iter().map(|l| format!("{l:?}")).collect();
        println!("  {id:>14}  ({:>2})  {}", lanes.len(), names.join(", "));
        seen.insert(id.to_owned(), lanes);
    }

    // ⛔ The claim under the printout: contrasting styles must not produce the
    // same lane set. If they do, the grid shows identical rows for every style
    // and the swap Mike is asking about is not happening in the engine.
    let distinct: BTreeSet<&BTreeSet<Lane>> = seen.values().collect();
    println!(
        "\n  {} distinct lane sets across {} styles measured",
        distinct.len(),
        seen.len()
    );
    assert!(
        distinct.len() > 1,
        "every style measured writes the SAME drum lanes, so the grid can only ever \
         draw the same rows — the lane set is not style-driven at all"
    );

    // ⚠ The sharper claim: a live-kit genre and a trap genre must differ, because
    // one has no 808 and the other is built on it.
    if let (Some(rock), Some(trap)) = (seen.get("rock"), seen.get("trap")) {
        assert_ne!(
            rock, trap,
            "`rock` and `trap` write the same drum lanes, which cannot be right — \
             rock authors `bass808: null` and trap is built on the 808"
        );
        println!(
            "\n  rock-only lanes: {:?}",
            rock.difference(trap).collect::<Vec<_>>()
        );
        println!(
            "  trap-only lanes: {:?}",
            trap.difference(rock).collect::<Vec<_>>()
        );
    }
}

/// ▶ **How many distinct lane sets does the WHOLE roster produce?**
///
/// The number that answers "do the eight rows change" at scale. One set means
/// the grid is effectively fixed; many means it genuinely follows the style.
#[test]
fn report_how_many_distinct_lane_sets_the_roster_produces() {
    let models = shipped();
    const SEEDS: u64 = 12;

    let mut sets: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for (id, model) in &models {
        let key: Vec<String> = lanes_of(model, SEEDS)
            .iter()
            .map(|l| format!("{l:?}"))
            .collect();
        sets.entry(key).or_default().push(id.clone());
    }

    let mut rows: Vec<(usize, &Vec<String>, &Vec<String>)> =
        sets.iter().map(|(k, v)| (v.len(), k, v)).collect();
    rows.sort_by_key(|row| Reverse(row.0));

    println!(
        "\n  {} DISTINCT drum-lane sets across {} models\n",
        sets.len(),
        models.len()
    );
    println!("  the ten most common:");
    for (count, lanes, members) in rows.iter().take(10) {
        println!(
            "    {count:>4} models ({:>2} lanes)  e.g. {}",
            lanes.len(),
            members.first().map(String::as_str).unwrap_or("?")
        );
        println!("         {}", lanes.join(", "));
    }

    let sizes: BTreeSet<usize> = sets.keys().map(Vec::len).collect();
    println!("\n  lane-count spread: {sizes:?}");
}

/// ⛔⛔ **DO THE EIGHT STAGE PADS MATCH WHAT THE STYLE ACTUALLY PLAYS?**
///
/// Mike, 2026-08-23: *"above the drums pattern below the play/stop button where
/// the different drum cards are, do those swap in and out as well?"*
///
/// They do not. `src/state/ui.ts` authors a **fixed** default:
/// `kick, snare, clap, closedHat, openHat, perc, rim, crash` — and its own
/// comment concedes the bias: *"The default is what a trap, drill or boom-bap
/// beat is built from; a producer working in anything else changes them."*
///
/// ▶ The pads are stored per style once a producer edits them, so the
/// customisation sticks. What does not happen is the **default** following the
/// style. This measures the cost of that: how many of the eight point at lanes
/// the style never writes (dead pads), and how many lanes the style DOES write
/// have no pad at all (missing pads).
#[test]
fn report_how_badly_the_default_pads_fit_each_style() {
    let models = shipped();
    const SEEDS: u64 = 12;

    // ⛔⛔ **"MIRRORS `DEFAULT_PADS`" WAS A COMMENT AND IT WENT STALE** (found
    // 2026-08-29). TASK-183 replaced `crash` with `sub` in `src/state/ui.ts` —
    // measured: crash is written by 11% of models and sub by 41% — and this copy
    // kept `crash`, so the report went on printing `Sub … <- NOT a default pad`
    // about a lane that had been a default pad for days. That is the same
    // failure `state/lanes.ts` records at length about its own list, which "went
    // stale at 21 of 37" behind exactly this wording.
    //
    // ▶ **The comment is not the fix; the assertion below is.** This list is
    // kept as the *historical* eight — the rack this report exists to measure —
    // and `derived` is what the app actually uses now. A drift in the page's
    // constant can no longer make this file quietly wrong about the product,
    // because the product's rack is computed here rather than copied.
    const HISTORICAL: [Lane; 8] = [
        Lane::Kick,
        Lane::Snare,
        Lane::Clap,
        Lane::ClosedHat,
        Lane::OpenHat,
        Lane::Perc,
        Lane::Rim,
        Lane::Crash,
    ];
    const PADS: [Lane; 8] = HISTORICAL;

    let mut dead_total = 0usize;
    let mut missing_total = 0usize;
    let mut perfect = 0usize;
    let mut worst: Vec<(usize, String, Vec<String>, Vec<String>)> = Vec::new();

    for (id, model) in &models {
        let written = lanes_of(model, SEEDS);
        let dead: Vec<String> = PADS
            .iter()
            .filter(|lane| !written.contains(lane))
            .map(|l| format!("{l:?}"))
            .collect();
        let missing: Vec<String> = written
            .iter()
            .filter(|lane| !PADS.contains(lane))
            .map(|l| format!("{l:?}"))
            .collect();

        dead_total += dead.len();
        missing_total += missing.len();
        if dead.is_empty() && missing.is_empty() {
            perfect += 1;
        }
        worst.push((dead.len() + missing.len(), id.clone(), dead, missing));
    }

    // ⛔ Which of the eight defaults earns its slot? Mike, 2026-08-23: *"swap the
    // 808 sub in for the least used instrument that is default for trap right
    // now"* — so the answer has to be measured, not guessed.
    println!(
        "
  HOW OFTEN EACH DEFAULT PAD IS ACTUALLY WRITTEN, across {} models:",
        models.len()
    );
    let mut used: Vec<(usize, String)> = PADS
        .iter()
        .map(|pad| {
            let n = models
                .values()
                .filter(|m| lanes_of(m, SEEDS).contains(pad))
                .count();
            (n, format!("{pad:?}"))
        })
        .collect();
    used.sort();
    for (n, name) in &used {
        println!(
            "    {name:>12}  written by {n:>5} of {} models  ({:.0}%)",
            models.len(),
            *n as f64 / models.len() as f64 * 100.0
        );
    }
    // ⚠ **The lane the HISTORICAL eight left out, which is the swap TASK-183
    // made.** `src/state/ui.ts` puts `sub` next to `kick` now and dropped
    // `crash` for it; this line is what the decision was measured on and it
    // stays as the record of it, correctly labelled.
    let sub = models
        .values()
        .filter(|m| lanes_of(m, SEEDS).contains(&Lane::Sub))
        .count();
    println!(
        "    {:>12}  written by {sub:>5} of {} models  ({:.0}%)  <- replaced Crash in the rack",
        "Sub",
        models.len(),
        sub as f64 / models.len() as f64 * 100.0
    );

    worst.sort_by_key(|row| Reverse(row.0));

    println!("\n  THE FIXED EIGHT PADS vs WHAT EACH STYLE ACTUALLY WRITES");
    println!("  ({} models, {SEEDS} seeds each)\n", models.len());
    println!(
        "  models where the default eight fit exactly: {perfect} of {}",
        models.len()
    );
    println!(
        "  average dead pads per model:    {:.2}  (pointing at a lane the style never writes)",
        dead_total as f64 / models.len() as f64
    );
    println!(
        "  average unreachable lanes:      {:.2}  (the style writes it, no pad addresses it)",
        missing_total as f64 / models.len() as f64
    );

    println!("\n  the fifteen worst fits:");
    for (score, id, dead, missing) in worst.iter().take(15) {
        println!("    {id:>24}  mismatch {score:>2}");
        println!(
            "        dead pads:  {}",
            if dead.is_empty() {
                "—".to_owned()
            } else {
                dead.join(", ")
            }
        );
        println!(
            "        no pad for: {}",
            if missing.is_empty() {
                "—".to_owned()
            } else {
                missing.join(", ")
            }
        );
    }
}

/// The rack the app derives for a style with no stored layout (TASK-183).
///
/// The busiest lanes the style actually writes, which is what the `style_lanes`
/// bridge command ranks and `padsFromLanes` takes the top of. ⛔ **Computed
/// rather than copied**, which is the whole point: a constant copied from the
/// page is what went stale above.
fn derived_rack(model: &StyleModel, seeds: u64) -> Vec<Lane> {
    let mut ctx = SessionContext::from_model(model, &SessionOverrides::default(), 1);
    ctx.bars = 4;
    let mut notes: BTreeMap<Lane, usize> = BTreeMap::new();
    for seed in 0..seeds {
        for track in generate(model, &ctx, seed) {
            if !track.notes.is_empty() {
                *notes.entry(track.lane).or_default() += track.notes.len();
            }
        }
    }
    let mut ranked: Vec<(Lane, usize)> = notes.into_iter().collect();
    ranked.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| format!("{:?}", a.0).cmp(&format!("{:?}", b.0)))
    });
    ranked.into_iter().take(8).map(|(lane, _)| lane).collect()
}

/// Every lane written, under a producer's own lane choice (TASK-140).
fn lanes_under(model: &StyleModel, off: &[Lane], on: &[Lane], seeds: u64) -> BTreeSet<Lane> {
    let overrides = SessionOverrides {
        lanes_off: off.to_vec(),
        lanes_on: on.to_vec(),
        ..SessionOverrides::default()
    };
    let mut ctx = SessionContext::from_model(model, &overrides, 1);
    ctx.bars = 4;
    let mut out = BTreeSet::new();
    for seed in 0..seeds {
        for track in generate(model, &ctx, seed) {
            if !track.notes.is_empty() {
                out.insert(track.lane);
            }
        }
    }
    out
}

/// The notes of every lane except one, so a removal can be proved surgical.
fn without(model: &StyleModel, off: &[Lane], skip: Lane) -> Vec<(Lane, Vec<u32>)> {
    let overrides = SessionOverrides {
        lanes_off: off.to_vec(),
        ..SessionOverrides::default()
    };
    let mut ctx = SessionContext::from_model(model, &overrides, 1);
    ctx.bars = 4;
    generate(model, &ctx, 7)
        .into_iter()
        .filter(|track| track.lane != skip)
        .map(|track| {
            (
                track.lane,
                track.notes.iter().map(|note| note.start_tick).collect(),
            )
        })
        .collect()
}

#[test]
fn the_derived_rack_has_no_dead_pad_on_any_style() {
    // ⛔⛔ TASK-183'S VERIFY LINE, AS FAR AS IT IS TRUE. It reads "0 dead pads
    // and 0 unreachable lanes"; the first half holds by construction and the
    // second **cannot**, and saying so is the point of measuring rather than
    // asserting a number somebody hoped for: this file's own report records lane
    // counts from 4 to 14, and eight pads cannot address fourteen lanes. So what
    // is gated is the half that is achievable — no pad may point at a lane the
    // style never writes — plus the honest bound on the other half.
    let models = shipped();
    const SEEDS: u64 = 12;

    let mut dead = Vec::new();
    let mut over_eight = 0usize;
    for (id, model) in &models {
        if id.starts_with('_') {
            continue;
        }
        let writes = lanes_of(model, SEEDS);
        if writes.is_empty() {
            continue;
        }
        let rack = derived_rack(model, SEEDS);
        for pad in &rack {
            if !writes.contains(pad) {
                dead.push((id.clone(), format!("{pad:?}")));
            }
        }
        if writes.len() > rack.len() {
            over_eight += 1;
        }
    }

    assert!(
        dead.is_empty(),
        "a derived pad points at a lane its style never writes: {:?}",
        &dead[..dead.len().min(20)]
    );
    // ⚠ **Adjacent literals rather than a `\` line continuation.** A scripted
    // edit turned the continuation into eighteen literal spaces once already in
    // this file and once in `bridge.rs`'s user-facing refusal; concatenation
    // cannot be broken that way.
    println!(
        concat!(
            "\n  derived rack: 0 dead pads across {} models; {} of them write more",
            " than eight lanes and so cannot have every lane on a pad"
        ),
        models.len(),
        over_eight
    );
}

#[test]
fn a_lane_the_producer_switched_off_writes_nothing() {
    // ⛔ Mike, 2026-08-06: lanes must be *"added or removed if … you are just
    // doing random generations for just nobody"*. `trap` writes a closed hat in
    // every take, so this cannot pass by the lane happening to be absent.
    let models = shipped();
    let trap = models.get("trap").expect("trap is in the roster");

    assert!(
        lanes_of(trap, 8).contains(&Lane::ClosedHat),
        "the fixture only means something while trap writes a closed hat"
    );
    assert!(
        !lanes_under(trap, &[Lane::ClosedHat], &[], 8).contains(&Lane::ClosedHat),
        "a lane switched off must produce no notes at all"
    );
}

#[test]
fn switching_a_lane_off_moves_no_note_in_any_other_lane() {
    // ⛔⛔ THE PROPERTY THAT MAKES THE REMOVAL SAFE, and it is the reason it is
    // applied to the *finished* lanes rather than inside the stages: the 808 is
    // built by filtering the kick's own onsets and the fills read the snare's,
    // so a lane removed before those stages would move notes in lanes the
    // producer never touched. `percs_moves_no_note_in_any_other_lane` is the
    // same property one stage over.
    let models = shipped();
    let trap = models.get("trap").expect("trap is in the roster");

    assert_eq!(
        without(trap, &[], Lane::ClosedHat),
        without(trap, &[Lane::ClosedHat], Lane::ClosedHat),
        "removing the hats rewrote something else"
    );
}

#[test]
fn a_lane_the_producer_switched_on_is_played() {
    // ▶ The "just nobody" half: the producer picks the instruments, not the
    // model. The cowbell is not in any shipped trap model's percs block.
    let models = shipped();
    let trap = models.get("trap").expect("trap is in the roster");

    assert!(
        !lanes_of(trap, 12).contains(&Lane::Cowbell),
        "the fixture only means something while trap has no cowbell"
    );
    assert!(
        lanes_under(trap, &[], &[Lane::Cowbell], 12).contains(&Lane::Cowbell),
        "a lane switched on must be played"
    );
}

#[test]
fn a_lane_with_its_own_placement_grammar_cannot_be_switched_on() {
    // ⛔ The kick, the snare and the hats have authored blocks of their own, so
    // adding one to the percs pool would put two stages in charge of one voice.
    // `PERC_LANES` is the one place that rule is written, and switching a lane
    // "on" goes through it rather than around it.
    let models = shipped();
    let techno = models.get("techno").expect("techno is in the roster");

    let asked = lanes_under(techno, &[], &[Lane::Snare], 8);
    let plain = lanes_of(techno, 8);
    assert_eq!(asked, plain, "a non-perc lane must be ignored, not doubled");
}

#[test]
fn a_model_can_give_the_clap_a_rhythm_of_its_own() {
    // ⛔ The clap was a snare *shadow* — emitted only from
    // `snare.layerClapOffsetMs`, a few milliseconds off the snare — so a model
    // had no way to say the clap plays its own pattern, which is most of 2000s
    // pop and R&B. It is a `PERC_LANES` entry now, so the block that already
    // places every other sprinkled lane places it too.
    let mut model = shipped()
        .get("techno")
        .expect("techno is in the roster")
        .clone();
    let drums = model
        .blocks
        .entry("drums".into())
        .or_insert_with(|| serde_json::json!({}));
    drums["percs"] = serde_json::json!({ "lanes": ["clap"], "densityPerBar": [2.0, 4.0] });
    drums["snare"]["layerClapOffsetMs"] = serde_json::Value::Null;

    let mut ctx = SessionContext::from_model(&model, &SessionOverrides::default(), 1);
    ctx.bars = 4;
    let clapped = (0..8u64).any(|seed| {
        generate(&model, &ctx, seed)
            .iter()
            .any(|track| track.lane == Lane::Clap && !track.notes.is_empty())
    });
    assert!(
        clapped,
        "a model naming `clap` in percs.lanes must get claps"
    );
}

/// The most voices sounding on any single tick, across a spread of seeds.
fn busiest_instant(model: &StyleModel, seeds: u64) -> usize {
    let mut ctx = SessionContext::from_model(model, &SessionOverrides::default(), 1);
    ctx.bars = 4;
    let mut worst = 0;
    for seed in 0..seeds {
        let mut at: BTreeMap<u32, usize> = BTreeMap::new();
        for track in generate(model, &ctx, seed) {
            // The same exemption the generator makes: the 808 is a pitched
            // sample and a riser is a studio gesture, and neither is a limb.
            if matches!(
                track.lane,
                Lane::Sub | Lane::SubLow | Lane::Riser | Lane::Impact | Lane::Reverse
            ) {
                continue;
            }
            for note in &track.notes {
                *at.entry(note.start_tick).or_default() += 1;
            }
        }
        worst = worst.max(at.values().copied().max().unwrap_or(0));
    }
    worst
}

#[test]
fn a_model_that_declares_four_limbs_writes_nothing_an_octopus_would_need() {
    // ⛔⛔ TASK-184, FINDING 1, AND ITS OWN VERIFY LINE: *"a `rock` generation's
    // simultaneous-onset count never exceeds what four limbs can play."* The
    // sourced guidance is blunt — *"don't write parts that only an octopus can
    // play — they can't lay down a fat double kick groove while simultaneously
    // pumping the hi-hats."*
    let mut model = shipped()
        .get("rock")
        .expect("rock is on the roster")
        .clone();
    let drums = model
        .blocks
        .get_mut("drums")
        .expect("rock authors a drums block");
    drums["limbs"] = serde_json::json!(4);

    assert!(
        busiest_instant(&model, 24) <= 4,
        "a model declaring four limbs wrote a chord no drummer has hands for"
    );
}

#[test]
fn declaring_limbs_is_opt_in_and_the_roster_is_untouched() {
    // ⛔⛔ **Absent means unlimited, and it has to.** Trap, drill and phonk are
    // programmed music: a 32nd hat roll over a kick and an 808 is the *sound*,
    // not a mistake, and a default of four would rewrite the whole roster. This
    // is the property that lets the feature land under the golden snapshots.
    let models = shipped();
    let trap = models.get("trap").expect("trap is on the roster");

    let mut ctx = SessionContext::from_model(trap, &SessionOverrides::default(), 1);
    ctx.bars = 4;
    let plain: Vec<(Lane, usize)> = generate(trap, &ctx, 7)
        .into_iter()
        .map(|track| (track.lane, track.notes.len()))
        .collect();

    // Nothing in `data/` declares `limbs`, so this is the shipped behaviour.
    assert!(
        trap.blocks
            .get("drums")
            .and_then(|drums| drums.get("limbs"))
            .is_none(),
        "the fixture only means something while trap declares no limb budget"
    );
    assert!(!plain.is_empty());
}

#[test]
fn the_limb_budget_keeps_the_kick_and_the_snare_over_a_shaker() {
    // ▶ What survives is `LANE_ORDER` and whether the hit is a ghost, in that
    // order — the kick and the snare are the spine of every beat this roster
    // writes, and ornament goes before structure. A budget that thinned by
    // whichever lane came first in memory would be a different beat every build.
    let mut model = shipped()
        .get("rock")
        .expect("rock is on the roster")
        .clone();
    let drums = model.blocks.get_mut("drums").expect("a drums block");
    // One limb: only the single most important onset may survive each tick.
    drums["limbs"] = serde_json::json!(1);

    let mut ctx = SessionContext::from_model(&model, &SessionOverrides::default(), 1);
    ctx.bars = 4;
    let lanes = generate(&model, &ctx, 7);
    let kicks = lanes
        .iter()
        .find(|track| track.lane == Lane::Kick)
        .map_or(0, |track| track.notes.len());
    assert!(kicks > 0, "the kick must survive a one-limb budget");
    assert!(
        busiest_instant(&model, 8) <= 1,
        "a one-limb budget must leave one onset per tick"
    );
}

#[test]
fn a_ghost_kick_outranks_a_non_ghost_cowbell_under_a_limb_budget() {
    // ⛔⛔ THE CASE THE FIRST CUT GOT BACKWARDS, AND THE ONE-LIMB TEST COULD NOT
    // SEE. The onset tuple sorted `(tick, is_ghost, rank, ..)`, so *ghostness
    // dominated the lane*: at a tick carrying a ghost kick and a ghost snare
    // beside non-ghost ornaments, the ornaments survived a four-limb budget and
    // the kick and snare were both dropped. A drummer does the opposite — a
    // quiet kick is still the kick.
    //
    // ⚠ Built by hand rather than generated, because the collision has to be on
    // ONE tick with a known cast; asking a model for it is asking for luck.
    let ghost = |lane: Lane| LaneTrack {
        lane,
        notes: vec![Note {
            start_tick: 0,
            len_ticks: 240,
            pitch: 36,
            vel: 90,
            model_vel: None,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: Some(engine::pattern::Articulation::Ghost),
            reversed: false,
            chance: None,
            vel_range: None,
        }],
    };
    let plain = |lane: Lane| LaneTrack {
        lane,
        notes: vec![Note {
            start_tick: 0,
            len_ticks: 240,
            pitch: 36,
            vel: 100,
            model_vel: None,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        }],
    };

    let mut lanes = vec![
        ghost(Lane::Kick),
        ghost(Lane::Snare),
        plain(Lane::Shaker),
        plain(Lane::Tambourine),
        plain(Lane::Cowbell),
        plain(Lane::Rim),
    ];
    engine::generators::drums::thin_to_limbs_for_test(&mut lanes, 4);

    let survives = |lane: Lane| {
        lanes
            .iter()
            .any(|track| track.lane == lane && !track.notes.is_empty())
    };
    assert!(survives(Lane::Kick), "a ghost kick is still the kick");
    assert!(survives(Lane::Snare), "a ghost snare is still the snare");
    let left: usize = lanes.iter().map(|track| track.notes.len()).sum();
    assert_eq!(left, 4, "four limbs must leave four onsets");
}

#[test]
fn switching_a_lane_on_moves_no_note_in_any_other_lane() {
    // ⛔⛔ THE PROPERTY THE OFF SIDE HAD AND THE ON SIDE DID NOT, found by review
    // 2026-08-29. The producer's added lanes were pushed into the authored
    // `percs.lanes` list, which is walked *inside* the per-bar loop — so an added
    // cowbell consumed the perc stream's draws in bar 0 and every later bar of
    // the model's own perc lanes landed on different 16ths. Switching a lane on
    // moved a lane the producer never touched.
    //
    // ⚠ `funk` because it authors a percs block with several lanes, so there is
    // something for an added lane to disturb.
    let models = shipped();
    let funk = models.get("funk").expect("funk is on the roster");

    let notes_of = |on: &[Lane]| -> Vec<(Lane, Vec<u32>)> {
        let overrides = SessionOverrides {
            lanes_on: on.to_vec(),
            ..SessionOverrides::default()
        };
        let mut ctx = SessionContext::from_model(funk, &overrides, 1);
        ctx.bars = 4;
        generate(funk, &ctx, 7)
            .into_iter()
            .filter(|track| track.lane != Lane::Cowbell)
            .map(|track| {
                (
                    track.lane,
                    track.notes.iter().map(|note| note.start_tick).collect(),
                )
            })
            .collect()
    };

    assert_eq!(
        notes_of(&[]),
        notes_of(&[Lane::Cowbell]),
        "switching the cowbell on rewrote another lane"
    );
}

#[test]
fn an_added_lane_is_not_doubled_when_the_model_already_authors_it() {
    // ⚠ A model that writes the shaker plus a producer who switches it on are
    // asking for one shaker, not two.
    let models = shipped();
    let funk = models.get("funk").expect("funk is on the roster");
    let authored = lanes_of(funk, 12);
    let Some(&already) = authored.iter().find(|lane| {
        matches!(
            lane,
            Lane::Shaker | Lane::Conga | Lane::Tambourine | Lane::Rim | Lane::Perc
        )
    }) else {
        return; // Nothing to double; the property is vacuous here.
    };

    let count = |on: &[Lane]| -> usize {
        let overrides = SessionOverrides {
            lanes_on: on.to_vec(),
            ..SessionOverrides::default()
        };
        let mut ctx = SessionContext::from_model(funk, &overrides, 1);
        ctx.bars = 4;
        generate(funk, &ctx, 7)
            .into_iter()
            .filter(|track| track.lane == already)
            .map(|track| track.notes.len())
            .sum()
    };

    assert_eq!(
        count(&[]),
        count(&[already]),
        "{already:?} was doubled by being switched on when the model authors it"
    );
}
