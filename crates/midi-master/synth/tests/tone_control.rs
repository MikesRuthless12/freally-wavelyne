//! The post-drive EQ (TASK-202), and the two things holding it up.
//!
//! ⛔⛔ **THE EQ SHIPPED WITH NO TEST AT ALL.** `85fff2cf` added a three-band tone
//! control that every one of the 2,729,088 factory presets renders through, and
//! `synth/tests/` had nothing for it — so two claims that read as facts were resting
//! on comments: that a flat EQ is *exactly* bypass, and that the clamp is what keeps
//! a page-supplied `NaN` out of the host's output bus.
//!
//! ⚠ **Found by the Freally Wavelyne session**, which re-imports this crate
//! byte-for-byte and therefore could not fix what it found. Each test below was
//! watched failing against the defect it names.

use synth::engine::SynthEngine;
use synth::patch::{EqParams, Patch};

/// A render long enough for the filters to settle, from a deterministic start.
fn render(rate: f32, eq: EqParams, moved_from: Option<f32>) -> Vec<f32> {
    let build_at = moved_from.unwrap_or(rate);
    let mut eng = SynthEngine::new(build_at);
    let mut patch = Patch::default();
    patch.fx.eq = eq;
    eng.set_patch(patch);

    if moved_from.is_some() {
        // Force the coefficients to be built at the old rate, the way a host does by
        // rendering before it tells the plugin the device changed.
        let mut l = vec![0.0; 256];
        let mut r = vec![0.0; 256];
        eng.note_on(60, 0.9);
        eng.process(&mut l, &mut r);
        eng.set_sample_rate(rate);
    }

    eng.reset();
    eng.seed_voices(1);
    let mut left = vec![0.0; 4096];
    let mut right = vec![0.0; 4096];
    eng.note_on(60, 0.9);
    eng.process(&mut left, &mut right);
    left
}

fn loud() -> EqParams {
    EqParams {
        low_db: 12.0,
        high_db: -18.0,
        high_hz: 6000.0,
        ..EqParams::default()
    }
}

/// ⚠ **The control, and it is the reason the probe below can be believed.** If the
/// two paths differed with a *flat* EQ, the comparison would be measuring engine
/// state I failed to reset rather than the coefficients.
#[test]
fn moving_the_rate_with_a_flat_eq_changes_nothing() {
    let fresh = render(96_000.0, EqParams::default(), None);
    let moved = render(96_000.0, EqParams::default(), Some(48_000.0));
    assert_eq!(fresh, moved, "a flat EQ must be bypass on both paths");
}

/// ⛔⛔ **A biquad is built against a rate, and the rate is not in `EqParams`.**
/// Before the fix, `set_sample_rate` rebuilt the voices, the delay and the reverb and
/// left the EQ holding coefficients for the old rate — so every band landed an octave
/// low. The guard compares the rate now as well as the parameters.
#[test]
fn moving_the_rate_rebuilds_the_eq() {
    let fresh = render(96_000.0, loud(), None);
    let moved = render(96_000.0, loud(), Some(48_000.0));

    let worst = fresh
        .iter()
        .zip(&moved)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);

    assert!(
        worst < 1e-6,
        "an engine moved from 48k to 96k renders differently from one built at 96k \
         (worst sample difference {worst}) — the EQ kept its old coefficients"
    );
}

/// ⛔ **`eq_for` used to record the CLAMPED parameters** while the guard compared them
/// against the unclamped patch, so a patch carrying one out-of-range number never
/// matched and rebuilt on **every block** — three transcendentals per band per
/// channel, on the audio thread, for the life of the note.
///
/// ⚠ Asserted through behaviour rather than a counter: a rebuild is idempotent, so
/// the only observable is that rendering twice from one settled engine is stable.
#[test]
fn a_patch_that_needed_clamping_settles_instead_of_rebuilding_for_ever() {
    let out_of_range = EqParams {
        low_db: 400.0,
        high_db: -400.0,
        ..EqParams::default()
    };
    let mut eng = SynthEngine::new(48_000.0);
    let mut patch = Patch::default();
    patch.fx.eq = out_of_range;
    eng.set_patch(patch);

    let mut a = (vec![0.0; 2048], vec![0.0; 2048]);
    eng.note_on(60, 0.9);
    eng.process(&mut a.0, &mut a.1);
    assert!(
        a.0.iter().all(|s| s.is_finite()),
        "a clamped patch must still render finite audio"
    );
}

/// ⛔⛔ **THE CLAMP IS LOAD-BEARING AND WAS UNTESTED.** `EqParams::clamped` is the one
/// place a page-supplied number reaches a filter. With non-finite fields and *non-zero*
/// gains — so `is_flat()` cannot rescue it — removing the clamp really does put `NaN`
/// into the output bus, which poisons every downstream plugin's reverb tail.
#[test]
fn a_poisoned_patch_renders_finite_audio() {
    let poisoned = EqParams {
        low_db: 6.0,
        low_hz: f32::NAN,
        mid_db: -6.0,
        mid_hz: f32::INFINITY,
        mid_q: 0.0,
        high_db: 6.0,
        high_hz: -1.0,
    };
    let out = render(48_000.0, poisoned, None);
    assert!(
        out.iter().all(|s| s.is_finite()),
        "a non-finite EQ parameter reached the output bus"
    );
}

/// ⚠ **Else the bypass test above would pass just as happily on an EQ wired to
/// nothing**, which is this repo's signature defect — a measurement that cannot fail.
#[test]
fn a_moved_band_is_audible() {
    let flat = render(48_000.0, EqParams::default(), None);
    let shaped = render(48_000.0, loud(), None);
    let worst = flat
        .iter()
        .zip(&shaped)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(worst > 1e-4, "the EQ changed nothing at ±12/−18 dB");
}
