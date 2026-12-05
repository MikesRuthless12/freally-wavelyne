//! What a patch or a host can hand the engine that no factory sound ever does
//! (the RC mark, 2026-11-12).
//!
//! ⛔⛔ **A PATCH ARRIVES WHOLE FROM OUTSIDE.** The web app's session import and
//! the plugin's saved sounds deserialize a complete `Patch`, so every field is
//! whatever the file says: JSON cannot carry `NaN`, but its `1e39` is an `f32`
//! infinity and any finite number is allowed. And the plugin hands the host's
//! sample rate straight in. Each test below was watched failing against the
//! defect it names; every one of them renders the factory range unchanged.

use synth::patch::{EqParams, Patch};
use synth::{peak, SynthEngine};

const SR: f32 = 48_000.0;

/// A patch from "a file": the default sound with `edit` applied to its JSON.
fn from_file(edit: impl FnOnce(&mut serde_json::Value)) -> Patch {
    let mut json = serde_json::to_value(Patch::default()).expect("serialize");
    edit(&mut json);
    Patch::from_json(&json.to_string()).expect("a file the engine accepts")
}

/// Strike middle C for `gate` seconds and render `total` seconds of the left side.
fn render(patch: Patch, gate: f32, total: f32) -> Vec<f32> {
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(patch);
    eng.reset();
    eng.seed_voices(7);
    eng.note_on(60, 0.9);
    let mut left = vec![0.0; (total * SR) as usize];
    let mut right = vec![0.0; left.len()];
    let gate = (gate * SR) as usize;
    for start in (0..left.len()).step_by(256) {
        if start == gate {
            eng.note_off(60);
        }
        let end = (start + 256).min(left.len());
        eng.process(&mut left[start..end], &mut right[start..end]);
    }
    left
}

/// ⛔ **A zero delay time is no delay, not the longest one.** The ring's cell at
/// the write head is the oldest, so a delay of 0 samples read four seconds back:
/// a zero (or negative) echo time put the echo where nothing within the next four
/// seconds could hear it.
#[test]
fn a_zero_delay_time_echoes_at_once() {
    let delayed = |time: f32| {
        from_file(|p| {
            p["fx"]["delay"]["enabled"] = true.into();
            p["fx"]["delay"]["time_l"] = time.into();
            p["fx"]["delay"]["time_r"] = time.into();
            p["fx"]["delay"]["feedback"] = 0.0.into();
            p["fx"]["delay"]["mix"] = 1.0.into();
        })
    };
    let dry = peak(&render(Patch::default(), 0.2, 0.5));
    for time in [0.0, -1.0] {
        let wet = peak(&render(delayed(time), 0.2, 0.5));
        assert!(
            wet > dry * 1.5,
            "a {time} s echo was not heard within half a second: peak {wet} against {dry} dry"
        );
    }
}

/// ⛔ **A feedback at or past unity grows every echo until the bus is `inf`.**
#[test]
fn a_runaway_delay_feedback_stays_bounded() {
    let patch = from_file(|p| {
        p["fx"]["delay"]["enabled"] = true.into();
        p["fx"]["delay"]["time_l"] = 0.01.into();
        p["fx"]["delay"]["time_r"] = 0.01.into();
        p["fx"]["delay"]["feedback"] = 1.5.into();
    });
    let out = render(patch, 0.1, 2.0);
    let loudest = peak(&out);
    assert!(
        out.iter().all(|s| s.is_finite()) && loudest < 40.0,
        "a feedback of 1.5 ran away: peak {loudest}"
    );
}

/// ⛔ **The reverb's comb loop: a size past ~1.03 or a negative damp lifts its
/// gain above 1.**
#[test]
fn a_runaway_reverb_stays_bounded() {
    for (field, value) in [("size", 3.0), ("damp", -5.0)] {
        let patch = from_file(|p| {
            p["fx"]["reverb"]["enabled"] = true.into();
            p["fx"]["reverb"][field] = value.into();
        });
        let out = render(patch, 0.1, 3.0);
        let loudest = peak(&out);
        assert!(
            out.iter().all(|s| s.is_finite()) && loudest < 40.0,
            "a reverb {field} of {value} ran away: peak {loudest}"
        );
    }
}

/// ⛔⛔ **`NaN` never reaches the host.** `1e39` is a number JSON allows and an
/// `f32` infinity once read, so a master gain of it made every silent sample
/// `0 × ∞ = NaN`.
///
/// ⚠ **The infinity is set, not read** (found by MIDI Master's
/// `cargo test --workspace`, 2026-11-12): whether `1e39` reads as ∞ or is
/// refused depends on `serde_json`'s `float_roundtrip`, which another crate in
/// a workspace can turn on (`jsonschema` does). Refused is safe too; the guard
/// is what this tests, so it gets the ∞ either way.
#[test]
fn an_infinite_gain_from_a_file_never_reaches_the_host() {
    let patch = Patch {
        master_gain: f32::INFINITY,
        ..Patch::default()
    };
    let out = render(patch, 0.1, 0.5);
    assert!(
        out.iter().all(|s| s.is_finite()),
        "a non-finite sample left the engine"
    );
}

/// ⛔⛔ **A nonsense host rate aborted the host.** `f32::clamp` panics on crossed
/// or `NaN` bounds and ∞ sized the delay at `usize::MAX`; the plugin builds with
/// `panic = "abort"`.
#[test]
fn a_nonsense_host_rate_does_not_take_the_host_down() {
    let block = |eng: &mut SynthEngine| {
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        eng.note_on(60, 0.9);
        eng.process(&mut l, &mut r);
        assert!(l.iter().all(|s| s.is_finite()));
    };
    for rate in [f32::NAN, 0.0, -48_000.0, 1.0, f32::INFINITY] {
        block(&mut SynthEngine::new(rate));
        let mut moved = SynthEngine::new(SR);
        moved.set_sample_rate(rate);
        block(&mut moved);
    }
}

/// ⛔ **A bypassed EQ keeps no memory.** Its biquads stopped being run, not
/// emptied, so moving a band again after setting it back to 0 dB rang out what
/// it had heard seconds before: here, sound out of a silent engine.
#[test]
fn a_re_engaged_eq_starts_from_silence() {
    let loud = EqParams {
        low_db: 12.0,
        high_db: -18.0,
        ..EqParams::default()
    };
    let mut eng = SynthEngine::new(SR);
    let mut patch = Patch::default();
    patch.fx.eq = loud;
    eng.set_patch(patch);
    let (mut l, mut r) = (vec![0.0; 4096], vec![0.0; 4096]);
    eng.note_on(48, 0.9);
    eng.process(&mut l, &mut r);

    // Let go, set the EQ flat and let every voice die.
    eng.all_notes_off();
    eng.patch_mut().fx.eq = EqParams::default();
    let (mut l, mut r) = (vec![0.0; 2 * SR as usize], vec![0.0; 2 * SR as usize]);
    eng.process(&mut l, &mut r);
    assert_eq!(eng.active_voice_count(), 0, "the release outlived the wait");

    // The same bands again, over silence.
    eng.patch_mut().fx.eq = loud;
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    eng.process(&mut l, &mut r);
    let ghost = peak(&l).max(peak(&r));
    assert!(
        ghost == 0.0,
        "a silent engine sounded {ghost} through a re-engaged EQ"
    );
}

/// ⛔ **A swapped patch's unison count reaches a held note.** The oscillator's
/// tables were keyed on detune, spread and pan but not the count, so a patch
/// that only changed unison (the defaults keep the rest) left the added voices
/// undetuned, centred and hot: the stack stayed mono until the next note.
#[test]
fn a_new_unison_count_reaches_a_held_note() {
    let mut patch = Patch::default();
    patch.osc_a.unison = 1;
    patch.osc_a.phase_free = false;
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(patch);
    eng.note_on(60, 0.9);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    eng.process(&mut l, &mut r);

    eng.patch_mut().osc_a.unison = 3;
    let (mut l, mut r) = (vec![0.0; 4800], vec![0.0; 4800]);
    eng.process(&mut l, &mut r);
    let width = l
        .iter()
        .zip(&r)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        width > 0.01,
        "three spread voices rendered mono: the widest left/right difference was {width}"
    );
}

/// ⛔ **The matrix is read to a fixed depth.** Every voice walks the routes on
/// every sample, so a file carrying a hundred thousand of them (a few megabytes
/// of JSON) was a loop with no bound on the audio thread: the host's deadline
/// missed on every block. Past `MAX_ROUTES` a route is not read; the library
/// authors a dozen at most.
#[test]
fn routes_past_the_matrix_depth_are_not_read() {
    use synth::modulation::{ModDest, ModRoute, ModSource, MAX_ROUTES};
    let mut routes = vec![ModRoute::new(ModSource::Velocity, ModDest::OscALevel, 0.0); MAX_ROUTES];
    // One route past the depth that would silence the note if it were read.
    routes.push(ModRoute::new(ModSource::Velocity, ModDest::Volume, -10.0));
    let patch = Patch {
        mod_matrix: routes,
        ..Patch::default()
    };
    let level = peak(&render(patch, 0.2, 0.3));
    assert!(
        level > 0.01,
        "a route past the matrix depth was read: peak {level}"
    );
}
