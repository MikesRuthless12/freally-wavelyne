//! ⛔⛔ **THE TONE CONTROL EVERY CRUCIBLE SOUND RENDERS THROUGH — HELD HERE,
//! WHERE THAT SOUND IS RELIED ON.**
//!
//! ▶ Written 2026-09-17 against the vendored `synth/` (re-import `0e36a6ab`):
//! the one behavioural change that re-import carried was `85fff2cf`, a
//! three-band EQ on every part's output after the drive stage, and it arrived
//! with no test upstream. Moved here from `synth/tests/` by TASK-312
//! (2026-10-28), when the vendored copy left the workspace and Freally MIDI
//! Master's own `synth` came in at `shared-v25`.
//!
//! ⚠ **Upstream covers part of it now, and not the part this product leans
//! on.** MIDI Master's `synth/tests/tone_control.rs` (five tests, written from
//! this file's findings) holds the rate change, the clamp and a poisoned patch.
//! It does not hold **the bypass promise** — `patch.rs`'s *"every field at its
//! default must be EXACTLY bypass"*, which is what keeps every Wavelyne Modelled Synth
//! instrument the sound its patch was authored as — nor the bands' shapes, the
//! project file that predates the EQ, the declared ranges or `reset`. A gate
//! that exists only in the other repository is one this repository does not
//! have, and a tag bump is exactly when it is needed.
//!
//! ⛔ **`synth` is MIDI Master's, pinned by tag, and is never patched here.** A
//! defect this finds is reported upstream and comes back with a new tag.
//!
//! ## What is checked, and why each one earns its place
//!
//! - **The bypass promise**, because it is the whole safety argument.
//! - **That the bands do what their names say** — measured as a magnitude
//!   response in dB, not as "the output changed". ⛔ A test that only asserts
//!   *different* passes just as happily on an EQ wired up backwards.
//! - **Numbers that arrive off disk**, because a `Patch` is deserialised from a
//!   project file, a preset and a session blob.
//! - **State that outlives a render**, because two samples carried into the next
//!   one measurably changed a preset's level before — that is why
//!   `SynthEngine::reset` exists in the shape it does.

use synth::engine::SynthEngine;
use synth::patch::{EqParams, Patch};
use synth::resonator::Biquad;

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
use wavelyne_dsp as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use wavelyne_tune as _;

const RATE: f32 = 48_000.0;

/// A note rendered through an engine whose tone control has been set by `edit`.
///
/// ⚠ **Seeded**, so two engines built the same way render the same samples and a
/// difference can only have come from the thing under test.
fn rendered_with(rate: f32, edit: impl FnOnce(&mut EqParams)) -> Vec<f32> {
    let mut engine = SynthEngine::new(rate);
    engine.seed_voices(1);
    edit(&mut engine.patch_mut().fx.eq);
    engine.note_on(60, 1.0);
    let mut left = vec![0.0_f32; 4_096];
    let mut right = vec![0.0_f32; 4_096];
    engine.process(&mut left, &mut right);
    left.extend_from_slice(&right);
    left
}

fn rendered(edit: impl FnOnce(&mut EqParams)) -> Vec<f32> {
    rendered_with(RATE, edit)
}

/// ⛔⛔ **THE MAGNITUDE RESPONSE OF ONE BAND AT ONE FREQUENCY, IN dB.**
///
/// ▶ A steady sine in, RMS out over RMS in. The first tenth of a second is
/// discarded so the filter's own settling does not count toward the answer —
/// without that, a shelf reads a decibel or so light and every threshold below
/// would have had to be loosened to fit, which is how a gate stops meaning
/// anything.
fn gain_db_at(build: impl Fn(&mut Biquad), probe_hz: f32) -> f32 {
    let mut band = Biquad::default();
    build(&mut band);
    let (mut energy_in, mut energy_out) = (0.0_f64, 0.0_f64);
    let settle = (RATE * 0.1) as usize;
    for i in 0..(RATE as usize) {
        let x = (core::f32::consts::TAU * probe_hz * i as f32 / RATE).sin();
        let y = band.process(x);
        if i >= settle {
            energy_in += f64::from(x) * f64::from(x);
            energy_out += f64::from(y) * f64::from(y);
        }
    }
    20.0 * (energy_out.sqrt() / energy_in.sqrt()).log10() as f32
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ THE BYPASS PROMISE
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **A DEFAULT PATCH IS BIT-IDENTICAL TO ONE WITH NO EQ STAGE AT ALL.**
///
/// ▶ Not "close", not "inaudible" — the same bits. `is_flat()` short-circuits
/// before a biquad runs, so the flat path is the *same line* it was before the
/// stage existed. That is why every session ever saved still sounds like itself,
/// and why re-baking all 1,648 one-shots after the import moved none of them.
#[test]
fn a_default_patch_is_exactly_bypass() {
    assert!(
        EqParams::default().is_flat(),
        "the default tone control is not flat, so every existing sound just moved"
    );
    // ⚠ The frequencies are nonsense on purpose. With every gain at 0 dB the
    // stage is skipped outright, so where the bands *would* sit cannot reach the
    // output — and a refactor that rebuilt coefficients before testing for
    // flatness would show up right here.
    let untouched = rendered(|_| {});
    let absurd = rendered(|eq| {
        eq.low_hz = 19_000.0;
        eq.mid_hz = 40.0;
        eq.mid_q = 8.0;
        eq.high_hz = 25.0;
    });
    assert_eq!(
        untouched, absurd,
        "a flat EQ let its centre frequencies reach the output — bypass is not bypass"
    );
}

/// ⚠ **Flatness is a question about the gains only**, which is what makes the
/// check above legitimate rather than a coincidence.
#[test]
fn only_the_gains_decide_whether_it_is_flat() {
    let eq = EqParams {
        low_hz: 2_000.0,
        mid_hz: 80.0,
        mid_q: 7.5,
        high_hz: 300.0,
        ..EqParams::default()
    };
    assert!(
        eq.is_flat(),
        "moving a band's frequency alone unflattened it"
    );

    for touch in [
        |e: &mut EqParams| e.low_db = 0.5,
        |e: &mut EqParams| e.mid_db = -0.5,
        |e: &mut EqParams| e.high_db = 0.5,
    ] {
        let mut eq = EqParams::default();
        touch(&mut eq);
        assert!(
            !eq.is_flat(),
            "a band at a non-zero gain still reported flat"
        );
    }
}

/// ⛔⛔ **A SESSION SAVED BEFORE THIS FIELD EXISTED STILL LOADS, AND LOADS FLAT.**
///
/// ▶ `#[serde(default)]` on the field and on the struct is the whole
/// compatibility story, and it is one attribute away from silently breaking
/// every project file a producer already has. ⚠ This is the case that would not
/// show up in any amount of playing with the app — only in opening last month's
/// project.
#[test]
fn a_patch_saved_before_the_eq_existed_still_loads() {
    // ⚠ **The JSON a previous version would have written**: today's patch with
    // the `eq` key deleted. ⛔ Not `{}` — a `Patch` has no struct-level
    // `serde(default)` and never did, so an empty document proves nothing about
    // this field and fails on `version` long before reaching it.
    let mut document = serde_json::to_value(Patch::default()).expect("a patch must serialise");
    let removed = document
        .get_mut("fx")
        .and_then(serde_json::Value::as_object_mut)
        .and_then(|fx| fx.remove("eq"));
    // ⛔ **A gate that selects nothing must not look like a pass.** If the field
    // is ever renamed, deleting a key that is not there would leave the rest of
    // this test loading a perfectly modern document and reporting success.
    assert!(
        removed.is_some(),
        "no `eq` key was found under `fx` to remove — this test is checking nothing"
    );

    let patch: Patch = serde_json::from_value(document)
        .expect("a patch saved before the tone control existed must still load");
    assert!(
        patch.fx.eq.is_flat(),
        "an absent tone control did not come back flat — every old session would change sound"
    );

    // ⚠ And a round trip preserves a real setting, which is the other half: the
    // field has to actually persist, not merely default politely.
    let mut set = Patch::default();
    set.fx.eq.mid_db = -6.5;
    set.fx.eq.mid_hz = 420.0;
    let json = serde_json::to_string(&set).expect("a patch must serialise");
    let back: Patch = serde_json::from_str(&json).expect("a patch must round trip");
    assert_eq!(
        back.fx.eq, set.fx.eq,
        "the tone control did not survive a save"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ THE BANDS DO WHAT THEIR NAMES SAY
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **AND IT IS NOT DEAD CODE.**
///
/// ⚠ This project's signature defect is a mechanism that works with nothing
/// calling it — recorded seventeen times. A bypass test alone would pass just as
/// happily if the EQ were never wired to the output, so: move one band and
/// require the audio to move with it.
#[test]
fn a_band_that_is_moved_is_audible() {
    let flat = rendered(|_| {});
    let ducked = rendered(|eq| eq.high_db = -18.0);
    assert_ne!(
        flat, ducked,
        "ducking the highs by 18 dB changed nothing — the EQ reaches no output"
    );
}

/// ⛔⛔ **EVERY BAND AT 0 dB IS UNITY, AND THE THREE DERIVATIONS AGREE.**
///
/// ▶ `resonator.rs` states the risk in its own words: *"a shelf and a peak that
/// came from two derivations would not sum to a flat response at 0 dB, and
/// 'every band at zero changes nothing' is the one thing a producer will check
/// first."* ⚠ The engine's `is_flat()` bypass hides exactly this — so it is
/// asserted here at the filter, where the bypass cannot rescue it.
#[test]
fn every_band_at_zero_db_is_unity() {
    for probe in [50.0, 200.0, 1_000.0, 5_000.0, 12_000.0] {
        for (name, gain) in [
            (
                "low shelf",
                gain_db_at(|b| b.low_shelf(120.0, 0.0, RATE), probe),
            ),
            (
                "mid peak",
                gain_db_at(|b| b.peaking(1_000.0, 0.9, 0.0, RATE), probe),
            ),
            (
                "high shelf",
                gain_db_at(|b| b.high_shelf(6_000.0, 0.0, RATE), probe),
            ),
        ] {
            assert!(
                gain.abs() < 0.05,
                "{name} at 0 dB was {gain:.3} dB at {probe} Hz — a flat setting is not flat"
            );
        }
    }
}

/// ⛔ **A LOW SHELF LIFTS THE LOWS AND LEAVES THE HIGHS.**
///
/// ⚠ A shelf that boosted everything, or that was wired to the wrong end, would
/// pass `a_band_that_is_moved_is_audible` without complaint. This is the test
/// that says *which* end moved, and by roughly how much.
#[test]
fn a_low_shelf_lifts_the_lows_and_leaves_the_highs() {
    let boosted = gain_db_at(|b| b.low_shelf(500.0, 12.0, RATE), 50.0);
    assert!(
        (10.0..=14.0).contains(&boosted),
        "a +12 dB low shelf gave {boosted:.2} dB at 50 Hz"
    );
    let far_above = gain_db_at(|b| b.low_shelf(500.0, 12.0, RATE), 12_000.0);
    assert!(
        far_above.abs() < 0.5,
        "a low shelf moved 12 kHz by {far_above:.2} dB — it is not a shelf"
    );
    // ⚠ And it ducks as well as it lifts. A shelf implemented with `abs` or a
    // clamp on the wrong side would boost in both directions.
    let cut = gain_db_at(|b| b.low_shelf(500.0, -12.0, RATE), 50.0);
    assert!(
        (-14.0..=-10.0).contains(&cut),
        "a -12 dB low shelf gave {cut:.2} dB at 50 Hz"
    );
}

/// ⛔ **A HIGH SHELF LIFTS THE HIGHS AND LEAVES THE LOWS.**
#[test]
fn a_high_shelf_lifts_the_highs_and_leaves_the_lows() {
    let boosted = gain_db_at(|b| b.high_shelf(4_000.0, 12.0, RATE), 15_000.0);
    assert!(
        (10.0..=14.0).contains(&boosted),
        "a +12 dB high shelf gave {boosted:.2} dB at 15 kHz"
    );
    let far_below = gain_db_at(|b| b.high_shelf(4_000.0, 12.0, RATE), 60.0);
    assert!(
        far_below.abs() < 0.5,
        "a high shelf moved 60 Hz by {far_below:.2} dB — it is not a shelf"
    );
    let cut = gain_db_at(|b| b.high_shelf(4_000.0, -12.0, RATE), 15_000.0);
    assert!(
        (-14.0..=-10.0).contains(&cut),
        "a -12 dB high shelf gave {cut:.2} dB at 15 kHz"
    );
}

/// ⛔ **THE MID PEAK MOVES ITS CENTRE AND NOT THE ENDS.**
///
/// ▶ This is the band a producer reaches for to *"duck the mids"*, and a peak
/// that behaved like a shelf would take the top or the bottom with it.
#[test]
fn the_mid_peak_moves_its_centre_and_not_the_ends() {
    let at_centre = gain_db_at(|b| b.peaking(1_000.0, 1.0, 12.0, RATE), 1_000.0);
    assert!(
        (10.0..=14.0).contains(&at_centre),
        "a +12 dB peak gave {at_centre:.2} dB at its own centre"
    );
    for edge in [40.0, 16_000.0] {
        let gain = gain_db_at(|b| b.peaking(1_000.0, 1.0, 12.0, RATE), edge);
        assert!(
            gain.abs() < 1.0,
            "a peak at 1 kHz moved {edge} Hz by {gain:.2} dB — it is behaving like a shelf"
        );
    }
    // ⚠ Q decides the width, and a Q that did nothing would leave both readings
    // equal. Narrow at the centre still boosts; narrow an octave out does not.
    let narrow_away = gain_db_at(|b| b.peaking(1_000.0, 8.0, 12.0, RATE), 2_000.0);
    let wide_away = gain_db_at(|b| b.peaking(1_000.0, 0.3, 12.0, RATE), 2_000.0);
    assert!(
        wide_away > narrow_away + 3.0,
        "Q changed nothing: wide gave {wide_away:.2} dB and narrow {narrow_away:.2} dB an octave out"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ NUMBERS THAT ARRIVE OFF DISK
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **A NON-FINITE FIELD MUST NOT PUT `NaN` INTO THE OUTPUT BUS.**
///
/// ▶ `patch.rs` states the threat: a `Patch` arrives from a project file, a
/// preset or a session blob — all disk-supplied — so a `NaN` centre frequency
/// reaching `Biquad::set` poisons every downstream plugin's reverb tail.
/// `clamped()` is the only thing between the two.
///
/// ⚠ The gains are deliberately non-zero, so `is_flat()` does **not** rescue
/// this by skipping the stage. The clamp has to do the work itself.
#[test]
fn a_poisoned_patch_still_renders_finite_audio() {
    let out = rendered(|eq| {
        eq.low_db = f32::NAN;
        eq.low_hz = f32::INFINITY;
        eq.mid_db = 6.0;
        eq.mid_hz = -1.0;
        eq.mid_q = 0.0;
        eq.high_db = 3.0;
        eq.high_hz = f32::NAN;
    });
    assert!(
        out.iter().all(|s| s.is_finite()),
        "a patch with NaN and infinite EQ fields rendered non-finite audio"
    );
}

/// ⚠ **A hand-edited project file asking for +40 dB gets +18**, which is the
/// range the control declares. Rendering at 40 and at 18 must be the same audio.
#[test]
fn the_declared_gain_range_is_the_real_one() {
    let absurd = rendered(|eq| {
        eq.low_db = 40.0;
        eq.high_db = -400.0;
    });
    let clamped = rendered(|eq| {
        eq.low_db = 18.0;
        eq.high_db = -18.0;
    });
    assert_eq!(
        absurd, clamped,
        "a patch asking for 40 dB was not clamped to the declared 18"
    );
}

/// ⚠ **And the frequencies and Q are held inside the audio band**, for the same
/// reason: a centre above Nyquist or a zero Q is a degenerate filter, and both
/// are one typo away in a JSON file.
#[test]
fn the_declared_frequency_range_is_the_real_one() {
    let absurd = rendered(|eq| {
        eq.mid_db = 9.0;
        eq.mid_hz = 500_000.0;
        eq.mid_q = 900.0;
    });
    let clamped = rendered(|eq| {
        eq.mid_db = 9.0;
        eq.mid_hz = 20_000.0;
        eq.mid_q = 8.0;
    });
    assert_eq!(
        absurd, clamped,
        "a centre frequency far above Nyquist was not clamped into the audio band"
    );
    assert!(
        absurd.iter().all(|s| s.is_finite()),
        "a degenerate Q rendered non-finite audio"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ STATE THAT OUTLIVES A RENDER
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **`reset` CLEARS THE TONE CONTROL'S MEMORY TOO.**
///
/// ▶ `SynthEngine::reset` carries a comment earned the hard way: two samples of
/// filter state carried into the next render *"measurably changed the next
/// preset's level"*, by up to four times. The EQ adds three more biquads per
/// channel, and the exporter renders thousands of presets through one engine
/// back to back — so this is the path every baked one-shot takes.
#[test]
fn reset_clears_the_tone_controls_memory() {
    let eq = |e: &mut EqParams| {
        e.low_db = 12.0;
        e.high_db = -12.0;
    };

    let fresh = rendered(eq);

    // ⚠ The same engine, having already rendered a note through the same EQ.
    let mut engine = SynthEngine::new(RATE);
    engine.seed_voices(1);
    eq(&mut engine.patch_mut().fx.eq);
    engine.note_on(60, 1.0);
    let (mut l, mut r) = (vec![0.0_f32; 4_096], vec![0.0_f32; 4_096]);
    engine.process(&mut l, &mut r);
    engine.reset();
    engine.seed_voices(1);
    engine.note_on(60, 1.0);
    let (mut l2, mut r2) = (vec![0.0_f32; 4_096], vec![0.0_f32; 4_096]);
    engine.process(&mut l2, &mut r2);
    l2.extend_from_slice(&r2);

    assert_eq!(
        fresh, l2,
        "a reset engine did not render what a fresh one did — EQ state survived the reset"
    );
}

/// ⛔⛔ **THE COEFFICIENTS FOLLOW THE SAMPLE RATE.**
///
/// ▶ **Found here on 2026-09-17, fixed upstream in `ff99972c`, and this is what
/// stops a future re-import quietly losing it.** A biquad is built against a
/// rate, and the rate is not a field of `EqParams` — so the original guard,
/// `eq != eq_for`, could not see a rate change at all. `set_sample_rate`
/// rebuilds the voices, the delay and the reverb; the tone control kept
/// coefficients computed for the old rate and every band landed an octave low,
/// a 6 kHz shelf acting at 3 kHz.
///
/// ⚠ **Wavelyne could not reach the defect** — `prepare` reconstructs the
/// engine rather than mutating its rate, and nothing here writes `patch.fx.eq`,
/// so the stage is skipped outright. ⛔ Which is exactly why the test belongs
/// here anyway: the day this product does expose the control, nobody will
/// remember that the crate once got this wrong.
///
/// ## ⛔ The control is half the test
///
/// Two paths to one place: an engine built at the target rate, and an engine
/// built at 48 kHz that rendered once and was then moved. ⚠ With a **flat** EQ
/// the two must be bit-identical — that is what says this compares coefficients
/// rather than engine state the test failed to reset. Without it, a difference
/// would be unattributable and the test would be measuring its own harness.
#[test]
fn the_coefficients_follow_a_sample_rate_change() {
    /// A fresh engine at `rate`.
    fn fresh(rate: f32, eq: EqParams) -> Vec<f32> {
        let mut engine = SynthEngine::new(rate);
        engine.seed_voices(1);
        engine.patch_mut().fx.eq = eq;
        engine.note_on(60, 1.0);
        let (mut left, mut right) = (vec![0.0_f32; 4_096], vec![0.0_f32; 4_096]);
        engine.process(&mut left, &mut right);
        left.extend_from_slice(&right);
        left
    }

    /// An engine that rendered at 48 kHz first, then was moved to `rate`.
    fn moved(rate: f32, eq: EqParams) -> Vec<f32> {
        let mut engine = SynthEngine::new(RATE);
        engine.seed_voices(1);
        engine.patch_mut().fx.eq = eq;
        engine.note_on(60, 1.0);
        let (mut left, mut right) = (vec![0.0_f32; 4_096], vec![0.0_f32; 4_096]);
        engine.process(&mut left, &mut right);

        engine.set_sample_rate(rate);
        engine.reset();
        engine.seed_voices(1);
        engine.note_on(60, 1.0);
        let (mut left, mut right) = (vec![0.0_f32; 4_096], vec![0.0_f32; 4_096]);
        engine.process(&mut left, &mut right);
        left.extend_from_slice(&right);
        left
    }

    let flat = EqParams::default();
    assert_eq!(
        fresh(96_000.0, flat),
        moved(96_000.0, flat),
        "the control failed — these two paths differ even with no EQ at all, so this \
         test cannot attribute anything to the tone control"
    );

    let shaped = EqParams {
        low_db: 12.0,
        high_db: -18.0,
        high_hz: 6_000.0,
        ..EqParams::default()
    };
    assert_eq!(
        fresh(96_000.0, shaped),
        moved(96_000.0, shaped),
        "the tone control did not follow the sample rate change — its bands are still \
         built for the rate the engine was created at"
    );
}
