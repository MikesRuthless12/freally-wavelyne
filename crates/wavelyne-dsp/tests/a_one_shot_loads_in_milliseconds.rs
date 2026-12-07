//! ⛔⛔ **A PREVIEW IS A FILE READ, NOT A SYNTHESIS ENGINE.**
//!
//! ▶ Owner instruction: *"it should just load an audio clip for the one shot,
//! not the whole instrument unless it's added to the arrangement view"*, and
//! *"the instruments load really slow ... they need to load a LOT faster"*.
//!
//! ⛔ **What it was.** Every ▶ click built the modelled instrument and rendered
//! it live, on the UI thread. Measured in release at 48 kHz: `Wavelyne Section Player`
//! **8,886 ms**, `Wavelyne Instrument Rack` **5,238 ms**, `Wavelyne Modelled Synth` **1,006 ms**. Nine seconds of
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
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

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

/// How many clips the warm pass times.
///
/// ⚠ 64 × 517 kB is ~33 MB, which any page cache holds. It is a sample on
/// purpose: the point of the warm pass is the *per-read code path*, and that does
/// not vary by instrument — every clip is the same size and the same header.
const WARM_SAMPLE: usize = 64;

#[test]
fn reading_a_one_shot_is_a_file_read_not_a_synthesis() {
    // ⛔⛔ **THE WARM MEAN IS THE CLAIM; THE COLD PASS IS THE DISK.**
    //
    // ⚠ **This gate has now gone red in `ci:local` TWICE with the code fine**, and
    // the second time is why it was rebuilt rather than retuned again.
    //
    //   · 2026-09-03 — `Bowed Iron` read in 75.0 ms against a 50 ms *worst-case*
    //     bound while the mean over 248 clips was 1.10 ms. The fix moved the tight
    //     bound to the mean, reasoning that "load averages out".
    //   · 2026-09-11 — the **mean** was 44.09 ms against a 10 ms bound, and the
    //     same 1,648 reads took 0.46 s on a quiet machine (0.28 ms mean) against
    //     72.7 s under four lanes. A 157× swing.
    //
    // ⛔ **Load does not average out, and the catalogue is why.** It was 248 clips
    // (~128 MB) when that reasoning was written and it is **1,648 now (~850 MB)**.
    // `ci:local` bakes all of them in the gate immediately before this one, so
    // every read here is a first touch of a file just written, and no page cache
    // on any machine holds 850 MB. The cold mean is now *necessarily* dominated by
    // the disk — it is not a number about this product at all, and no threshold
    // over it can be both tight and honest.
    //
    // ▸ **What the gate is FOR is unchanged**: previewing must be a **file read**,
    // not the synthesis it replaced — 1,006 ms at the cheapest instrument
    // (`Wavelyne Modelled Synth`), 8,886 ms at the worst (`Wavelyne Section Player`).
    //
    // ⛔ **So the two claims are measured separately, each where it is real.**
    //
    //   · The **cold pass** reads every clip, proves every one is there, and keeps
    //     the loose 500 ms worst-case ceiling. That is the regression guard, and
    //     it separates a read from the cheapest synthesis with 2× margin.
    //   · The **warm pass** re-reads a sample back to back, so each timed read is
    //     served from cache. That measures the *code path* — open, parse a 44-byte
    //     header, convert i16 to f32 — which is the thing that would change if
    //     previewing started synthesising again, and it is the number that can
    //     carry a tight bound.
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

    let cold = total / all.len() as f64;

    // ── the warm pass: the same read, served from cache ─────────────────────
    //
    // ⚠ **Read twice, back to back, and time the second.** Anything less does not
    // guarantee a cache hit: the cold pass above walked ~850 MB, so the clips it
    // started with are long evicted by the time it ends.
    let mut warm_total = 0.0_f64;
    let mut warm_worst = (0.0_f64, String::new());
    for instrument in all.iter().take(WARM_SAMPLE) {
        let path = dir.join(format!("{}.wav", instrument.id));
        let _ = read(&path);
        let t = Instant::now();
        let got = read(&path);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(got.is_some(), "{} did not read twice", instrument.name);
        warm_total += ms;
        if ms > warm_worst.0 {
            warm_worst = (ms, instrument.name.to_owned());
        }
    }
    let warm = warm_total / WARM_SAMPLE as f64;

    println!(
        "cold mean {cold:.2} ms over {} clips (worst {} at {:.1} ms); warm mean {warm:.2} ms over \
         {WARM_SAMPLE} (worst {} at {:.1} ms)",
        all.len(),
        worst.1,
        worst.0,
        warm_worst.1,
        warm_worst.0
    );

    // ⛔ **The claim: previewing is instant.** A cached 517 kB read plus the i16 →
    // f32 conversion is a fraction of a millisecond; 10 ms leaves well over an
    // order of magnitude for CPU contention and is still a hundredth of the
    // cheapest synthesis this replaced.
    assert!(
        warm < 10.0,
        "⛔ reading a cached one-shot averages {warm:.2} ms over {WARM_SAMPLE} clips. Previewing \
         is supposed to be a file read, and the read path itself is now slow enough that \
         somebody would notice. ⚠ This is the WARM mean, so it is not disk weather — the cold \
         mean this run was {cold:.2} ms."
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
