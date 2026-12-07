// ⚠ Imported with the crate and kept identical — see `synth/src/lib.rs`.
#![allow(clippy::field_reassign_with_default)]

//! ⛔ **Four behaviours of the voice, and the envelope on a modelled one**
//! (Mike, 2026-11-15, his picks of the synth review's 2026-11-12 findings):
//!
//! - (A) a modulation route to Pan, LFO 1 rate or LFO 2 rate was accepted and
//!   never read, so 26 factory presets' auto-pan did nothing;
//! - (B) a stolen voice, or a legato note on a mono glide patch, restarted its
//!   attack from silence: a click;
//! - (C) a retriggered sample-and-hold LFO kept the last note's value for its
//!   first cycle;
//! - (D) a reused engine's reset kept its LFOs', noise's and models' state, so
//!   a render depended on what the engine had rendered before;
//! - (2) the envelope changed nothing heard on a modelled instrument: it is
//!   heard once the producer has shaped it, and every factory sound stays.
//!
//! Each was watched failing on the code before its fix.

use synth::engine_kind::EngineKind;
use synth::lfo::LfoShape;
use synth::modulation::{ModDest, ModRoute, ModSource};
use synth::patch::{ModelEnvelope, Patch};
use synth::{rms, SynthEngine};

const SR: f32 = 48000.0;

/// A clean sine, no filter or effects: what the voice does is all there is.
fn sine_patch() -> Patch {
    let mut p = Patch::default();
    p.osc_a.wavetable = 0;
    p.osc_a.wt_pos = 0.0;
    p.osc_a.unison = 1;
    p.osc_a.level = 0.9;
    p.osc_b.enabled = false;
    p.sub.enabled = false;
    p.noise.enabled = false;
    p.filter.enabled = false;
    p.amp_env.attack = 0.002;
    p.amp_env.decay = 0.05;
    p.amp_env.sustain = 1.0;
    p.amp_env.release = 0.1;
    p.fx.delay.enabled = false;
    p.fx.reverb.enabled = false;
    p.fx.drive = 0.0;
    p.master_gain = 0.9;
    p
}

fn engine_with(patch: Patch) -> SynthEngine {
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(patch);
    eng
}

/// `seconds` of whatever the engine is playing.
fn run(eng: &mut SynthEngine, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let n = (seconds * SR) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    for at in (0..n).step_by(128) {
        let end = (at + 128).min(n);
        eng.process(&mut l[at..end], &mut r[at..end]);
    }
    (l, r)
}

/// The RMS of each `ms`-long window.
fn windows(buf: &[f32], ms: f32) -> Vec<f32> {
    buf.chunks((ms / 1000.0 * SR) as usize).map(rms).collect()
}

// ── (A) ─────────────────────────────────────────────────────────────────────

#[test]
fn a_route_to_pan_moves_the_sound_between_the_sides() {
    let mut p = sine_patch();
    p.lfo1.rate_hz = 2.0;
    p.lfo1.shape = LfoShape::Triangle;
    p.mod_matrix
        .push(ModRoute::new(ModSource::Lfo1, ModDest::Pan, 0.8));
    let mut eng = engine_with(p);
    eng.note_on(69, 0.9);
    let (l, r) = run(&mut eng, 1.0);
    let ratios: Vec<f32> = windows(&l, 20.0)
        .iter()
        .zip(windows(&r, 20.0))
        .skip(1)
        .map(|(l, r)| (l + 1e-6) / (r + 1e-6))
        .collect();
    let (most, least) = ratios
        .iter()
        .fold((0.0f32, f32::MAX), |(hi, lo), &x| (hi.max(x), lo.min(x)));
    assert!(
        most > 2.0 && least < 0.5,
        "left over right went from {least:.2} to {most:.2}: the sound stayed in the middle"
    );
}

#[test]
fn a_route_to_an_lfo_rate_changes_its_speed() {
    // A square tremolo, sped up by the wheel through a route to its rate.
    let tremolo = |wheel: f32| {
        let mut p = sine_patch();
        p.lfo1.rate_hz = 2.0;
        p.lfo1.shape = LfoShape::Square;
        p.mod_matrix
            .push(ModRoute::new(ModSource::Lfo1, ModDest::Volume, 1.0));
        p.mod_matrix
            .push(ModRoute::new(ModSource::ModWheel, ModDest::Lfo1Rate, 1.0));
        let mut eng = engine_with(p);
        eng.set_mod_wheel(wheel);
        eng.note_on(69, 0.9);
        let (l, _) = run(&mut eng, 1.0);
        // Each turn of the square takes the level from silence to loud or back.
        let loud: Vec<bool> = windows(&l, 4.0).iter().map(|&w| w > 0.3).collect();
        loud.windows(2).filter(|pair| pair[0] != pair[1]).count()
    };
    let (still, turned) = (tremolo(0.0), tremolo(1.0));
    assert!(
        turned > 2 * still.max(1),
        "{still} turns with the wheel down, {turned} with it up: the rate was not moved"
    );
}

// ── (B) ─────────────────────────────────────────────────────────────────────

/// The level just after a second note struck on the one voice, over the level
/// just before it, and the largest step between two samples across the strike
/// against the largest of the sustained note's own.
fn second_strike(glide: f32) -> (f32, f32) {
    let mut p = sine_patch();
    p.voices = 1;
    p.glide = glide;
    p.amp_env.attack = 0.05;
    let mut eng = engine_with(p);
    eng.note_on(60, 0.9);
    let (before, _) = run(&mut eng, 0.3);
    eng.note_on(64, 0.9);
    let (after, _) = run(&mut eng, 0.05);
    let window = (0.004 * SR) as usize;
    let level = rms(&after[..window]) / rms(&before[before.len() - window..]);
    let step = |buf: &[f32]| {
        buf.windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0f32, f32::max)
    };
    let across = step(&[before[before.len() - 1], after[0], after[1]]);
    (level, across / step(&before[before.len() - window..]))
}

#[test]
fn a_legato_note_on_a_glide_patch_carries_on_from_where_the_last_one_was() {
    let (level, jump) = second_strike(0.08);
    assert!(
        level > 0.8,
        "the new note started at {level:.2} of the last one's level"
    );
    assert!(
        jump < 1.5,
        "a step {jump:.2} times the note's own at the strike: a click"
    );
}

#[test]
fn a_stolen_voice_carries_on_from_where_its_last_note_was() {
    let (level, jump) = second_strike(0.0);
    assert!(
        level > 0.8,
        "the new note started at {level:.2} of the last one's level"
    );
    assert!(
        jump < 1.5,
        "a step {jump:.2} times the note's own at the strike: a click"
    );
}

// ── (D) ─────────────────────────────────────────────────────────────────────

#[test]
fn a_reset_engine_renders_a_note_as_a_new_one_does() {
    let mut p = sine_patch();
    // A free-running tremolo, a retriggered sample-and-hold on the level, and
    // coloured noise: three kinds of state a note leaves behind.
    p.lfo1.rate_hz = 3.3;
    p.lfo1.retrig = false;
    p.mod_matrix
        .push(ModRoute::new(ModSource::Lfo1, ModDest::Volume, 0.5));
    p.lfo2.rate_hz = 7.0;
    p.lfo2.shape = LfoShape::SampleHold;
    p.lfo2.retrig = true;
    p.mod_matrix
        .push(ModRoute::new(ModSource::Lfo2, ModDest::OscALevel, 0.5));
    p.noise.enabled = true;
    p.noise.level = 0.1;
    for engine in [EngineKind::Wavetable, EngineKind::String, EngineKind::Modal] {
        let mut p = p.clone();
        p.engine = engine;
        let fresh = {
            let mut eng = engine_with(p.clone());
            eng.seed_voices(7);
            eng.render_note(57, 0.9, 0.4, 0.2)
        };
        let reused = {
            let mut eng = engine_with(p.clone());
            eng.seed_voices(3);
            let _ = eng.render_note(64, 0.7, 0.33, 0.05);
            eng.seed_voices(7);
            eng.render_note(57, 0.9, 0.4, 0.2)
        };
        assert!(
            fresh == reused,
            "{engine:?}: the note rendered after another is not the note rendered alone"
        );
    }
}

// ── (2) ─────────────────────────────────────────────────────────────────────

/// A modelled flute, its envelope as a producer left it: `shape` sets the stages
/// and says which the producer touched.
fn flute(shape: impl Fn(&mut Patch)) -> (Vec<f32>, Vec<f32>) {
    let mut p = sine_patch();
    p.engine = EngineKind::Wind;
    p.amp_env.attack = 0.001;
    p.amp_env.decay = 0.05;
    p.amp_env.sustain = 1.0;
    p.amp_env.release = 0.35;
    shape(&mut p);
    let mut eng = engine_with(p);
    eng.seed_voices(11);
    eng.render_note(72, 0.9, 1.5, 1.0)
}

#[test]
fn a_shaped_attack_swells_a_modelled_instrument_in() {
    let (plain, _) = flute(|_| {});
    let (swelled, _) = flute(|p| {
        p.amp_env.attack = 1.2;
        p.model_envelope = ModelEnvelope::Held;
    });
    let first = (0.3 * SR) as usize;
    let db = 20.0 * (rms(&swelled[..first]) / rms(&plain[..first])).log10();
    assert!(
        db < -6.0,
        "the first 0.3 s with a 1.2 s attack was {db:.1} dB of the plain note"
    );
}

#[test]
fn an_untouched_envelope_leaves_a_modelled_instrument_as_it_was() {
    // `Gate` is every factory sound: the attack is the model's own, whatever
    // the stage says, as before.
    let (plain, _) = flute(|_| {});
    let (gated, _) = flute(|p| p.amp_env.attack = 1.2);
    assert!(plain == gated, "an untouched envelope changed the sound");
}

#[test]
fn a_shaped_held_note_still_rings_out_and_a_shaped_release_ends_it() {
    // After the key: the model rings on unless the producer shaped the release.
    let tail = |shape: &dyn Fn(&mut Patch)| {
        let (l, _) = flute(shape);
        let from = (1.6 * SR) as usize;
        rms(&l[from..])
    };
    let plain = tail(&|_| {});
    let held = tail(&|p| {
        p.amp_env.attack = 0.05;
        p.model_envelope = ModelEnvelope::Held;
    });
    let ended = tail(&|p| {
        p.amp_env.release = 0.02;
        p.model_envelope = ModelEnvelope::Whole;
    });
    assert!(
        (held / plain - 1.0).abs() < 0.12,
        "shaping the attack changed the tail: {held:.4} against {plain:.4}"
    );
    assert!(
        ended < plain * 0.2,
        "a 20 ms release left the tail at {ended:.4} against {plain:.4}"
    );
}
