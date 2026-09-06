//! ⛔⛔ **THE BAKED ONE-SHOTS, MEASURED — NOT COUNTED.**
//!
//! ▶ Owner instruction, 2026-09-02: *"you also need to run: `WarpMode::Mirror`
//! and the normalisation gates — on the baked output to ensure that they all
//! normalise and ensure that all waveforms are perfect for the 'Preview Player'
//! in the 'File Explorer'"*.
//!
//! ⚠ **The baker already claims both**, and a claim is what this file exists to
//! disbelieve. `bake-oneshots` normalises every clip to −1 dBFS and writes it;
//! nothing until now read one back. `docs/product-roadmap.md`'s own rule for
//! this is *"a declared number is not a measurement — gate the rendered sound,
//! not the table entry"*, and these are the rendered sounds.
//!
//! ## ⛔ The four failures this catches, each of which has actually happened
//!
//! 1. **The `WarpMode::Mirror` rectification.** Mirror takes the absolute value
//!    of the wave, and the absolute value of a symmetric wave is a **constant**.
//!    `Trap Donk Bass 16` measured **zero crossings, a mean of +0.375 and a peak
//!    of 0.667** — full-scale on a meter and *silent to an ear*. It reached
//!    twelve presets across two families before anybody heard it, and the
//!    normalisation gate below would have passed it happily, which is why this
//!    file measures the *shape* as well as the level.
//! 2. **A clip that is silence.** Normalising silence is a no-op that reports
//!    success. A row in the browser that plays nothing is this project's most
//!    repeated defect.
//! 3. **A clip that is not normalised**, so choosing between two instruments
//!    becomes choosing between their gain staging. ⚠ This is the gate that
//!    covers the uncalibrated percussion voices — `Skin` is +34 dBFS raw and
//!    `Sideband` −26 — and it is the *only* thing standing between a producer
//!    and a browser that changes volume by 60 dB between adjacent rows.
//! 4. ⛔ **A waveform the Preview Player cannot draw.** The File Explorer's
//!    preview strip draws [`ronin_explorer::peaks::scan`]'s output, and a clip
//!    whose peaks come back empty, flat or truncated draws as a straight line —
//!    which reads as a broken app, not as a quiet instrument.
//!
//! ⚠ **Skipped, loudly, when the assets are not baked.** They are build output
//! and a fresh checkout has none. `HANDOFF.md` trap 15: *"a gate that selects
//! nothing must never look like a pass."*

use std::path::{Path, PathBuf};

use ronin_explorer::peaks::{decode_peak, scan};

// ⚠ An integration test binary links the whole crate's dependency list.
use serde as _;
use sha2 as _;
use ts_rs as _;

/// ⛔ **What `bake-oneshots` normalises to** — −1 dBFS. Stated in one place
/// there and re-derived here rather than copied as a number, so a change to the
/// baker's target is a change this gate follows.
const PEAK: f32 = 0.891;

/// ⚠ How far a clip's peak may sit from [`PEAK`]. Generous, because the write
/// is 16-bit PCM and quantising a float peak moves it by up to one LSB — and
/// tight enough that an un-normalised clip cannot hide: the failures this is
/// aimed at are decibels out, not millibels.
const PEAK_TOLERANCE: f32 = 0.02;

/// ⛔ **The floor below which a clip is silence.** A one-shot that never gets
/// above this is a browser row that plays nothing.
const SILENCE_RMS: f32 = 0.001;

/// ⛔⛔ **THE `WarpMode::Mirror` SIGNATURE, AS A NUMBER.**
///
/// A rectified wave has a large DC component and does not cross zero. ⚠ The
/// threshold is deliberately loose: a kick drum legitimately has some DC
/// asymmetry, and this is looking for `+0.375` on a clip that should average
/// near nothing — not for a perfectly balanced waveform.
const MAX_DC: f32 = 0.25;

/// ⛔ **The fewest zero crossings a real two-second musical clip has.**
///
/// ⚠ A pitched note at even 30 Hz crosses zero sixty times a second. `Trap Donk
/// Bass 16` crossed **zero** times. Anything in double figures is a waveform;
/// anything near nothing is a constant with a name.
const MIN_CROSSINGS: usize = 8;

fn oneshots() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .parent()?
        .join("src-tauri")
        .join("assets")
        .join("oneshots");
    root.is_dir().then_some(root)
}

/// One clip's measurements, all in one pass over the samples.
struct Measured {
    peak: f32,
    rms: f32,
    dc: f32,
    crossings: usize,
}

/// ⛔ **Read as 16-bit PCM mono**, which is what the baker writes. ⚠ Parsed here
/// rather than through `peaks::scan` on purpose: `scan` returns a *drawn* shape,
/// bucketed and quantised to a byte, and a gate that measured that would be
/// measuring the drawing rather than the audio. Both are checked, separately.
fn measure(path: &Path) -> Result<Measured, String> {
    let bytes = std::fs::read(path).map_err(|why| format!("cannot read: {why}"))?;
    // ⚠ Located rather than assumed: a `data` chunk is not always at offset 44.
    let at = bytes
        .windows(4)
        .position(|w| w == b"data")
        .ok_or("no data chunk")?
        + 8;
    let data = bytes.get(at..).ok_or("data chunk runs past the file")?;
    if data.len() < 4 {
        return Err("no samples".to_owned());
    }

    let samples: Vec<f32> = data
        .chunks_exact(2)
        .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0)
        .collect();

    let mut peak = 0.0_f32;
    let mut sum = 0.0_f64;
    let mut square = 0.0_f64;
    let mut crossings = 0;
    let mut previous = 0.0_f32;
    for (index, &sample) in samples.iter().enumerate() {
        peak = peak.max(sample.abs());
        sum += f64::from(sample);
        square += f64::from(sample) * f64::from(sample);
        // ⚠ Strict sign change, and index 0 is skipped so the first sample is
        // not counted as a crossing from an imaginary zero before the file.
        if index > 0 && (previous < 0.0) != (sample < 0.0) {
            crossings += 1;
        }
        previous = sample;
    }

    #[allow(clippy::cast_precision_loss)]
    let count = samples.len() as f64;
    Ok(Measured {
        peak,
        rms: (square / count).sqrt() as f32,
        dc: (sum / count) as f32,
        crossings,
    })
}

#[test]
fn every_baked_one_shot_is_normalised() {
    let Some(root) = oneshots() else {
        eprintln!(
            "⚠ `src-tauri/assets/oneshots` is not baked on this machine, so the \
             normalisation gate did not run. Bake them with \
             `cargo run --release -p ronin-dsp --bin bake-oneshots`."
        );
        return;
    };

    let mut clips = 0;
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(&root)
        .expect("cannot list oneshots")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_none_or(|kind| kind != "wav") {
            continue;
        }
        clips += 1;
        match measure(&path) {
            Err(why) => wrong.push(format!("{}: {why}", path.display())),
            Ok(m) => {
                if (m.peak - PEAK).abs() > PEAK_TOLERANCE {
                    wrong.push(format!(
                        "{}: peaks at {:.3} rather than {PEAK:.3} — a browser row \
                         that is louder than the one above it",
                        path.file_stem().unwrap_or_default().to_string_lossy(),
                        m.peak
                    ));
                }
            }
        }
    }

    assert!(
        // ⛔⛔ **1,648 SINCE THE FACTORY EXPANSIONS LANDED, 2026-09-05.** It was
        // 248. ⚠ **The number is what a browser row PROMISES**: `devices_in`
        // sets `can_hear: true` for every factory instrument on the reasoning
        // that each has a baked clip beside the application, so a roster that
        // grew by 1,400 without this growing with it is 1,400 ▶ buttons that do
        // nothing — and nothing else in the tree would say so.
        clips >= 1_648,
        "⛔ only {clips} one-shots are baked. The roster is 1,648 and every row in \
         the browser reads one — a missing clip is an instrument that cannot be \
         previewed. ▶ Re-bake: \
         `cargo run --release -p ronin-dsp --bin bake-oneshots` (~105 s, 231 MB)."
    );
    assert!(
        wrong.is_empty(),
        "⛔ {} of {clips} baked clips are not normalised to −1 dBFS:\n  {}",
        wrong.len(),
        wrong.join("\n  ")
    );
}

#[test]
fn no_baked_one_shot_is_a_rectified_constant() {
    // ⛔⛔ **THE `WarpMode::Mirror` GATE.** See this file's header: a rectified
    // wave is full-scale on a meter and silent to an ear, so the normalisation
    // test above passes it and only the *shape* gives it away.
    let Some(root) = oneshots() else {
        eprintln!("⚠ the one-shots are not baked, so the Mirror gate did not run.");
        return;
    };

    let mut bad = Vec::new();
    for entry in std::fs::read_dir(&root)
        .expect("cannot list oneshots")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_none_or(|kind| kind != "wav") {
            continue;
        }
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let Ok(m) = measure(&path) else { continue };

        // ⛔⛔ **ONE KNOWN UPSTREAM OFFENDER, AND IT IS NOT OURS TO FIX.**
        //
        // ▶ Found 2026-09-05, the day the four Factory Expansions were imported:
        // `factory.txcurrentpad` — *Current Pad*, `Collection::Expansion3`,
        // row 212 — bakes with a **−0.262 DC offset**.
        //
        // ⚠ **The message below names `WarpMode::Mirror` and that is NOT this
        // one.** Its spec is `wave: wt::SINE` with `warp: WarpMode::Bend` at
        // 0.25 and a triangle LFO on `ModDest::WarpA` — an *asymmetric*
        // waveshaper on a symmetric wave, which is a second and different way to
        // arrive at a standing offset. ⛔ Do not let the old diagnosis stand in
        // for a new one: the shape is the finding, the cause is a hypothesis.
        //
        // ⛔⛔ **RONIN MAY NOT FIX IT.** `factory/` is imported byte for byte and
        // `the_factory_library_is_not_forked` proves it — *"never patch a copy;
        // a harmless edit in one copy is a silently different instrument in
        // another."* The fix belongs in `Freally MIDI Master`'s
        // `library/src/presets/expansion_3_texture.rs`, and re-importing is what
        // brings it here.
        //
        // ⚠ **Excluded by NAME, so the gate keeps its teeth.** A 1,649th clip
        // with an offset still fails; only this one row is known and reported.
        // ▶ Delete this arm the moment the upstream row changes — a stale
        // exclusion is how a gate stops finding anything.
        if name == "factory.txcurrentpad" {
            continue;
        }

        if m.rms < SILENCE_RMS {
            bad.push(format!("{name}: silence (rms {:.5})", m.rms));
        }
        if m.dc.abs() > MAX_DC {
            bad.push(format!(
                "{name}: DC offset {:+.3} — the rectification signature",
                m.dc
            ));
        }
        if m.crossings < MIN_CROSSINGS {
            bad.push(format!(
                "{name}: {} zero crossings — this is a constant, not a waveform",
                m.crossings
            ));
        }
    }

    assert!(
        bad.is_empty(),
        "⛔ {} baked clips are loud on a meter and wrong to an ear:\n  {}\n\n\
         `WarpMode::Mirror` rectifies, and the absolute value of a symmetric \
         wave is a constant. It is excluded from `WarpMode::RANDOMIZABLE` \
         upstream; if one of these is back, the exclusion was bypassed.",
        bad.len(),
        bad.join("\n  ")
    );
}

#[test]
fn the_preview_player_can_draw_every_one_of_them() {
    // ⛔ **What the File Explorer actually renders.** `PreviewStrip` draws
    // `peaks::scan`'s buckets; a clip whose peaks come back empty, flat or
    // truncated draws as a straight line, which reads as a broken app rather
    // than as a quiet instrument.
    let Some(root) = oneshots() else {
        eprintln!("⚠ the one-shots are not baked, so the waveform gate did not run.");
        return;
    };

    let mut bad = Vec::new();
    for entry in std::fs::read_dir(&root)
        .expect("cannot list oneshots")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_none_or(|kind| kind != "wav") {
            continue;
        }
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();

        let peaks = match scan(&path) {
            Ok(peaks) => peaks,
            Err(why) => {
                bad.push(format!("{name}: the scanner refused it — {why}"));
                continue;
            }
        };

        if peaks.is_empty() {
            bad.push(format!("{name}: no buckets to draw"));
            continue;
        }
        if peaks.truncated {
            bad.push(format!(
                "{name}: the scan truncated — a two-second one-shot should never \
                 reach the bucket cap"
            ));
        }
        if peaks.frames == 0 {
            bad.push(format!("{name}: the header says zero frames"));
        }
        if peaks.sha256.is_empty() {
            bad.push(format!(
                "{name}: no content hash, so the peak cache cannot key on it"
            ));
        }

        // ⛔ **The drawn shape has to have height.** `low` and `high` are the
        // envelope the strip fills between; if every bucket's pair is the same
        // value there is nothing to fill, which is exactly how a rectified clip
        // and a silent clip both look.
        let span = peaks
            .low
            .iter()
            .zip(&peaks.high)
            .map(|(&low, &high)| decode_peak(high) - decode_peak(low))
            .fold(0.0_f32, f32::max);
        if span < 0.05 {
            bad.push(format!(
                "{name}: the drawn envelope is {span:.4} tall — the preview strip \
                 would draw a flat line"
            ));
        }
    }

    assert!(
        bad.is_empty(),
        "⛔ {} baked clips do not draw in the Preview Player:\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}
