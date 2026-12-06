//! ⛔⛔ **A SECTION BUILDS IN UNDER A SECOND, AS THE GRAPH BUILDS IT** —
//! TASK-384B.
//!
//! ▶ Found by TASK-384A's measurement, 2026-10-31: eight `Wavelyne Section Player`s took
//! **153 s** to build off the audio thread, about **19 s each**, against
//! 18.5 s for eight `Wavelyne Modelled Synth`s. A new section track, or a plan that builds one
//! fresh, played nothing for that long.
//!
//! ⛔ **Where it went** (test profile, opt-level 3, a shared i9-13900HX): every
//! second of it was `synth::SynthEngine::new`, and 99 % of that is
//! `WavetableSet::factory()` — ten wavetables summed from ~1,024 harmonics over
//! 2,048 samples for 62 frames (about 115 million `sin()` calls) and ~740 FFTs
//! for their band-limited mips, **the same tables in every engine**. One engine
//! measured 0.5 s on a quiet machine and 1.1–1.3 s on a busy one. `Wavelyne Section Player` built
//! **sixteen** at its default of four players: twelve in `new` that `prepare`
//! threw away, then the four it plays. `Wavelyne Modelled Synth` built two, `Wavelyne Instrument Rack` nine.
//!
//! ⚠ **What this tree can do, it now does**: a device builds only the engines
//! that will sound (`devices::instrument`'s own count test), and a section
//! builds its players side by side. What it cannot do is make one engine cheap
//! — the table is built inside the shared synth's constructor, which this
//! product never edits — so that is MIDI Master's to share (TASK-384B's ask).
//!
//! ## ⚠ The budget, and when it can flake
//!
//! The section is timed exactly as `wavelyne-audio`'s graph builds a fresh
//! device: `registry::build`, every control through `set_param`, `settle`.
//! Best of [`TRIES`], so one scheduling hiccup on a shared machine is not the
//! answer.
//!
//! ⛔ **The budget is a second, or [`FLOOR_RATIO`] engines of the shared synth
//! if one engine alone is slower than half that.** One engine is the floor no
//! device here can go under while the shared synth builds its tables per
//! engine, and on a busy machine that floor alone passes a second. So the bound
//! moves with it, measured in the same run, and a section that went back to
//! building its players one after another (four engines' time) or to wasting
//! them (sixteen) still fails. ⚠ On a quiet machine the floor is 0.5 s and the
//! budget is the plain second. Once the shared synth shares its tables, one
//! engine is a few milliseconds and the budget is the plain second everywhere,
//! fifty times over.
//!
//! ⛔ **So it is `#[ignore]`d, and run by hand** (the main session, 2026-10-31).
//! The players are built side by side, so the section takes one engine's time
//! only while four cores are free. `ci:local` runs the test binaries in
//! parallel lanes; with every core busy, four engines take four engines' time,
//! over the 2× bound, and this would go red for the machine, not the code. The
//! regression it guards is held without a clock by `devices::instrument`'s
//! `a_device_builds_only_the_engines_that_sound`, which counts the engines
//! built. Run this one alone:
//! `cargo test -p wavelyne-dsp --test a_section_builds_in_a_second -- --ignored`.

use std::time::{Duration, Instant};

use wavelyne_dsp::registry;

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

/// The rate a project plays at here.
const RATE: f64 = 48_000.0;

/// ⚠ The block a track renders in.
const BLOCK: usize = 256;

/// The claim: a section is playable within a second of being asked for.
const BUDGET: Duration = Duration::from_secs(1);

/// ⛔ How many engines of the shared synth a section may cost, at most, while
/// one engine alone is over half the budget — see this file's note.
const FLOOR_RATIO: u32 = 2;

/// How many times each is timed; the best is the answer.
const TRIES: usize = 3;

/// ⛔ **`type_id` built as the graph builds a fresh device** — `wavelyne-audio`'s
/// `rack_keyed`: the registry's one door, then every control, then settled.
fn as_the_graph_builds(type_id: &str) -> Duration {
    let started = Instant::now();
    let Some(mut device) = registry::build(type_id, RATE, BLOCK) else {
        panic!("⛔ {type_id} could not be built");
    };
    let Some(spec) = registry::find(type_id) else {
        panic!("⛔ {type_id} is not on the roster");
    };
    for (index, param) in spec.params.iter().enumerate() {
        device.set_param(index, param.default);
    }
    device.settle();
    let took = started.elapsed();
    drop(device);
    took
}

/// The best of [`TRIES`] runs of `body`.
fn best(mut body: impl FnMut() -> Duration) -> Duration {
    (0..TRIES).map(|_| body()).min().unwrap_or(Duration::MAX)
}

#[test]
#[ignore = "a timing test, run alone on a quiet machine (TASK-384B); see the comment above"]
fn a_section_builds_in_under_a_second() {
    // ⛔ The floor: one engine of the shared synth, timed here, now.
    let engine = best(|| {
        let started = Instant::now();
        let engine = synth::SynthEngine::new(48_000.0);
        let took = started.elapsed();
        drop(engine);
        took
    });
    let section = best(|| as_the_graph_builds("section_player"));
    let budget = if engine * 2 > BUDGET {
        engine * FLOOR_RATIO
    } else {
        BUDGET
    };
    println!(
        "a section of four built in {:.3} s (best of {TRIES}); one engine of the shared synth \
         {:.3} s; budget {:.3} s",
        section.as_secs_f64(),
        engine.as_secs_f64(),
        budget.as_secs_f64()
    );
    assert!(
        section < budget,
        "⛔ a section of four took {:.3} s to build as the graph builds it (best of {TRIES}), \
         over its {:.3} s budget — one engine of the shared synth took {:.3} s. A new section \
         track plays nothing for that long. More than {FLOOR_RATIO} engines' time means the \
         players are being built one after another, or built and thrown away.",
        section.as_secs_f64(),
        budget.as_secs_f64(),
        engine.as_secs_f64()
    );
}
