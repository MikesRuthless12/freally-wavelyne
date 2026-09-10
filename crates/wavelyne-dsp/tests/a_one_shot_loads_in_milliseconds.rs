//! ⛔⛔ **A PREVIEW IS A FILE READ, NOT A SYNTHESIS ENGINE.**
//!
//! ▶ Owner instruction: *"it should just load an audio clip for the one shot,
//! not the whole instrument unless it's added to the arrangement view"*, and
//! *"the instruments load really slow ... they need to load a LOT faster"*.
//!
//! ⛔ **What it was.** Every ▶ click built the modelled instrument and rendered
//! it live, on the UI thread. Measured in release at 48 kHz: `Muster`
//! **8,886 ms**, `Quiver` **5,238 ms**, `Crucible` **1,006 ms**. Nine seconds of
//! frozen application per click, and a second click queued another nine — which
//! is the crash the owner reported.
//!
//! ⚠ **This gate is about the shape, not only the speed**: it fails if a clip is
//! missing, if it is silent, or if reading one is slow enough that anybody would
//! notice. A budget in milliseconds is the only honest way to say *"a LOT
//! faster"*.

use std::path::PathBuf;
use std::time::Instant;

use wavelyne_dsp::secretarium;

// ⚠ An integration test binary links the whole crate's dependency list.
use wavelyne_factory as _;
use wavelyne_synth as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

fn oneshots() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/assets/oneshots")
}

/// The baker's own header shape — mono, 16-bit.
fn read(path: &std::path::Path) -> Option<(u32, Vec<f32>)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" {
        return None;
    }
    let rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let samples = bytes[44..]
        .chunks_exact(2)
        .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / f32::from(i16::MAX))
        .collect();
    Some((rate, samples))
}

#[test]
fn every_instrument_has_a_baked_one_shot_and_it_is_audible() {
    let dir = oneshots();
    assert!(
        dir.is_dir(),
        "⛔ assets/oneshots does not exist — run `cargo run --release -p wavelyne-dsp \
         --bin bake-oneshots`. Without it every instrument in the browser is silent."
    );
    let all = secretarium::all();
    assert!(
        all.len() >= 190,
        "only {} instruments in the catalogue — Secretarium has ~197",
        all.len()
    );

    for instrument in &all {
        let path = dir.join(format!("{}.wav", instrument.id));
        let Some((rate, samples)) = read(&path) else {
            panic!(
                "⛔ {} ({}) has no baked one-shot at {}",
                instrument.name,
                instrument.id,
                path.display()
            );
        };
        assert_eq!(rate, 44_100, "{} was baked at {rate} Hz", instrument.name);
        assert!(
            !samples.is_empty(),
            "{} baked to an empty file",
            instrument.name
        );
        let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(
            peak > 0.05,
            "⛔ {} baked to near-silence — peak {peak:.4}. A browser row that \
             plays nothing is worse than no row.",
            instrument.name
        );
    }
}

#[test]
fn reading_a_one_shot_is_a_file_read_not_a_synthesis() {
    // ⛔⛔ **THE MEAN IS THE CLAIM; THE WORST CASE IS THE DISK.**
    //
    // ⚠ **This gate went red in `ci:local` on 2026-09-03 and the code was
    // fine.** `Bowed Iron` read in **75.0 ms** against a 50 ms worst-case bound
    // — while the mean over all 248 clips was **1.10 ms**. Every clip is the
    // same 517 kB, so it was not a large file: the bake step had just rewritten
    // **31 MB**, and four test lanes hit a cold page cache at once.
    //
    // ▸ **What the gate is FOR is unchanged**, and worth restating because it
    // is why the bound moved rather than the assertion being deleted: previewing
    // must be a **file read**, not the synthesis it replaced. That defect costs
    // **1,006 ms at the cheapest instrument** (`Crucible`) and **8,886 ms at the
    // worst** (`Muster`). A 500 ms ceiling still catches the cheapest case with
    // 2× margin.
    //
    // ⛔ **So the tight bound goes on the MEAN, where load averages out.** ⚠ A
    // gate whose verdict depends on what else the machine is doing is not a
    // gate — it is a coin-toss that spends somebody's morning.
    let dir = oneshots();
    if !dir.is_dir() {
        panic!("assets/oneshots is missing — bake first");
    }
    let all = secretarium::all();
    let mut worst = (0.0_f64, String::new());
    let mut total = 0.0_f64;

    for instrument in &all {
        let path = dir.join(format!("{}.wav", instrument.id));
        let t = Instant::now();
        let got = read(&path);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(got.is_some(), "{} did not read", instrument.name);
        total += ms;
        if ms > worst.0 {
            worst = (ms, instrument.name.to_owned());
        }
    }

    let mean = total / all.len() as f64;
    println!(
        "mean {mean:.2} ms over {} clips, worst {} at {:.1} ms",
        all.len(),
        worst.1,
        worst.0
    );
    // ⛔ **The claim: previewing is instant.** 10 ms is roughly 10× the measured
    // mean under a loaded CI and still a hundredth of the cheapest synthesis.
    assert!(
        mean < 10.0,
        "⛔ reading a one-shot averages {mean:.2} ms across {} clips. Previewing is          supposed to be a file read, and this is not one.",
        all.len()
    );
    // ⛔ **The regression it guards against**: synthesis on preview, which is
    // seconds. ⚠ Deliberately NOT tight — a cold page cache under four parallel
    // test lanes is disk weather, not a defect.
    assert!(
        worst.0 < 500.0,
        "⛔ {} took {:.1} ms to load. Previewing is supposed to be a file read;          anything approaching the synthesis it replaced (1,006 ms at the cheapest          instrument) means the clip is not being used.",
        worst.1,
        worst.0
    );
}
