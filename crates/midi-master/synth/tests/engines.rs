// ⚠ Imported with the crate and kept identical — see `synth/src/lib.rs`.
#![allow(clippy::field_reassign_with_default)]

//! End-to-end tests for the physically-modelled engines, driven through the
//! *full* voice path (engine -> filter -> amp -> FX) exactly as the plugin runs
//! them. A module can pass its own unit tests and still be silent once wired in,
//! so these check the integration rather than the DSP in isolation.

use synth::engine_kind::EngineKind;
use synth::patch::Patch;
use synth::{peak, rms, SynthEngine};

const SR: f32 = 48000.0;

fn engine_patch(engine: EngineKind) -> Patch {
    let mut p = Patch::default();
    p.engine = engine;
    // Let the model's own decay through rather than gating it with the ADSR.
    p.amp_env.attack = 0.001;
    p.amp_env.decay = 0.05;
    p.amp_env.sustain = 1.0;
    p.amp_env.release = 0.4;
    p.filter.enabled = false;
    p.fx.delay.enabled = false;
    p.fx.reverb.enabled = false;
    p.fx.drive = 0.0;
    p.master_gain = 0.85;
    p
}

/// Engines that are wired into `ModelVoice` today.
const WIRED: &[EngineKind] = &[
    EngineKind::Percussion,
    EngineKind::WorldPerc,
    EngineKind::Impact,
    EngineKind::Signature,
    EngineKind::Modal,
    EngineKind::String,
    EngineKind::Bowed,
    EngineKind::Wind,
    EngineKind::Piano,
    EngineKind::Reed,
    EngineKind::Vocal,
    EngineKind::DrumMachine,
];

#[test]
fn every_wired_engine_makes_sound_through_the_voice() {
    for &engine in WIRED {
        let mut eng = SynthEngine::new(SR);
        eng.set_patch(engine_patch(engine));
        let (l, r) = eng.render_note(60, 0.95, 1.0, 1.5);
        let pk = peak(&l).max(peak(&r));
        assert!(
            pk > 0.01,
            "{} produced no audible output through the voice (peak {pk:.5})",
            engine.name()
        );
    }
}

#[test]
fn engines_stay_bounded_through_the_voice() {
    for &engine in WIRED {
        let mut p = engine_patch(engine);
        // Push it: filter drive, master FX, full velocity.
        p.filter.enabled = true;
        p.filter.drive = 0.6;
        p.fx.drive = 0.5;
        p.fx.reverb.enabled = true;
        p.fx.reverb.mix = 0.4;
        p.master_gain = 1.0;

        let mut eng = SynthEngine::new(SR);
        eng.set_patch(p);
        let (l, r) = eng.render_note(48, 1.0, 1.0, 1.5);
        let pk = peak(&l).max(peak(&r));
        assert!(
            pk <= 2.0,
            "{} exceeded the output ceiling through the voice (peak {pk:.3})",
            engine.name()
        );
        assert!(
            l.iter().chain(r.iter()).all(|s| s.is_finite()),
            "{} produced a non-finite sample",
            engine.name()
        );
    }
}

#[test]
fn engines_release_their_voices() {
    // A voice that never retires leaks polyphony. Long tails are fine, but they
    // must end.
    for &engine in WIRED {
        let mut eng = SynthEngine::new(SR);
        eng.set_patch(engine_patch(engine));

        eng.note_on(60, 0.9);
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        // Hold briefly, then release and run well past any sane tail.
        for _ in 0..40 {
            eng.process(&mut l, &mut r);
        }
        eng.note_off(60);
        // 30 seconds of tail at 48 kHz.
        let blocks = (30.0 * SR / 512.0) as usize;
        for _ in 0..blocks {
            eng.process(&mut l, &mut r);
        }
        assert_eq!(
            eng.active_voice_count(),
            0,
            "{} never released its voice after note_off",
            engine.name()
        );
    }
}

/// Run `secs` of the engine; the left channel.
fn run(eng: &mut SynthEngine, secs: f32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    eng.process(&mut l, &mut r);
    l
}

/// ⛔ `PianoParams::repedal` (Mike, 2026-10-12: *"it plays the whole note
/// out"*): a released note rings on until the next note is struck, that strike
/// damps it, and a key still held is not damped.
#[test]
fn a_repedalled_piano_rings_a_released_note_until_the_next_one() {
    let mut patch = engine_patch(EngineKind::Piano);
    patch.model.piano.acoustic = true;
    patch.model.piano.repedal = true;

    let tail = |released: bool, repedal: bool| {
        let mut patch = patch.clone();
        patch.model.piano.repedal = repedal;
        let mut eng = SynthEngine::new(SR);
        eng.set_patch(patch);
        eng.note_on(60, 0.9);
        run(&mut eng, 0.3);
        if released {
            eng.note_off(60);
        }
        rms(&run(&mut eng, 1.5)[(0.5 * SR) as usize..])
    };
    let held = tail(false, true);
    let (rung, damped) = (tail(true, true), tail(true, false));
    assert!(
        rung > held * 0.7 && damped < held * 0.01,
        "released under the pedal {rung}, without it {damped}, held {held}"
    );

    let mut eng = SynthEngine::new(SR);
    eng.set_patch(patch);
    eng.note_on(48, 0.9); // held throughout
    eng.note_on(60, 0.9);
    run(&mut eng, 0.3);
    eng.note_off(60);
    run(&mut eng, 1.0);
    assert_eq!(
        eng.active_voice_count(),
        2,
        "the released note stopped on its own"
    );
    eng.note_on(64, 0.9);
    run(&mut eng, 1.5);
    assert_eq!(
        eng.active_voice_count(),
        2,
        "the next note did not damp the released one, or damped the held one"
    );
}

/// ⛔ A steal takes a released note before a held one (review, 2026-10-12): a
/// repedalled piano keeps its released notes sounding, so the oldest voice is
/// often a bass still held under them — and a stolen voice is cut.
#[test]
fn a_steal_takes_a_released_note_before_a_held_one() {
    let mut patch = engine_patch(EngineKind::Piano);
    patch.model.piano.acoustic = true;
    patch.model.piano.repedal = true;
    patch.voices = 2;
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(patch);
    eng.note_on(36, 0.9); // the bass, held, and the oldest
    run(&mut eng, 0.2);
    eng.note_on(60, 0.9);
    run(&mut eng, 0.2);
    eng.note_off(60); // released, still ringing
    run(&mut eng, 0.2);
    eng.note_on(64, 0.9); // no free voice: one must go
    assert_eq!(eng.held_voice_count(), 2, "the held bass was stolen");
}

#[test]
fn engines_are_polyphonic() {
    for &engine in WIRED {
        let mut p = engine_patch(engine);
        p.voices = 8;
        let mut eng = SynthEngine::new(SR);
        eng.set_patch(p);

        for &n in &[55u8, 59, 62] {
            eng.note_on(n, 0.9);
        }
        let mut l = vec![0.0f32; 4096];
        let mut r = vec![0.0f32; 4096];
        eng.process(&mut l, &mut r);
        assert!(
            eng.active_voice_count() >= 2,
            "{} did not allocate separate voices for a chord",
            engine.name()
        );
        assert!(
            rms(&l).max(rms(&r)) > 0.0005,
            "{} chord was silent",
            engine.name()
        );
    }
}

#[test]
fn switching_engine_does_not_carry_over_sound() {
    // Loading a new preset must not leave the previous engine ringing.
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(engine_patch(EngineKind::Modal));
    eng.note_on(60, 1.0);
    let mut l = vec![0.0f32; 2048];
    let mut r = vec![0.0f32; 2048];
    eng.process(&mut l, &mut r);

    eng.set_patch(engine_patch(EngineKind::Wind));
    eng.reset();
    let (l2, r2) = eng.render_note(60, 0.9, 0.5, 0.5);
    assert!(
        l2.iter().chain(r2.iter()).all(|s| s.is_finite()),
        "engine switch produced non-finite output"
    );
    assert!(
        peak(&l2).max(peak(&r2)) > 0.01,
        "engine switch left the voice silent"
    );
}

#[test]
fn wavetable_engine_still_works() {
    // The original path must be untouched by the engine plumbing.
    let mut p = Patch::default();
    p.engine = EngineKind::Wavetable;
    let mut eng = SynthEngine::new(SR);
    eng.set_patch(p);
    let (l, _r) = eng.render_note(60, 1.0, 0.4, 0.3);
    assert!(peak(&l) > 0.05, "wavetable engine regressed: {}", peak(&l));
}

#[test]
fn patch_with_engine_roundtrips_json() {
    for &engine in WIRED {
        let p = engine_patch(engine);
        let json = p.to_json();
        let back = Patch::from_json(&json)
            .unwrap_or_else(|e| panic!("{} patch failed to parse: {e}", engine.name()));
        assert_eq!(back.engine, engine, "engine did not survive serialization");
    }
}

#[test]
fn old_presets_without_an_engine_field_still_load() {
    // Presets written before engines existed must default to wavetable rather
    // than failing to parse.
    let legacy = r#"{
        "version": 1,
        "name": "Legacy",
        "author": "Mike Weaver",
        "genre": "Techno",
        "instrument": "Reese Bass",
        "osc_a": {"enabled": true, "wavetable": 2, "wt_pos": 0.5, "octave": 0,
                  "semitones": 0, "fine": 0.0, "level": 0.8, "pan": 0.0,
                  "unison": 3, "unison_detune": 20.0, "unison_spread": 0.6,
                  "warp": "Off", "warp_amt": 0.0, "phase_free": true},
        "osc_b": {"enabled": false, "wavetable": 1, "wt_pos": 0.0, "octave": 0,
                  "semitones": 0, "fine": 0.0, "level": 0.75, "pan": 0.0,
                  "unison": 1, "unison_detune": 15.0, "unison_spread": 0.6,
                  "warp": "Off", "warp_amt": 0.0, "phase_free": true},
        "sub": {"enabled": false, "shape": "Sine", "octave": -1, "level": 0.5},
        "noise": {"enabled": false, "color": "White", "level": 0.3},
        "filter": {"enabled": true, "mode": "LowPass", "cutoff": 12000.0,
                   "res": 0.12, "drive": 0.0, "key_track": 0.0, "env_amount": 0.0},
        "amp_env": {"attack": 0.004, "decay": 0.25, "sustain": 0.8, "release": 0.35},
        "mod_env": {"attack": 0.002, "decay": 0.4, "sustain": 0.0, "release": 0.3},
        "lfo1": {"rate_hz": 5.0, "shape": "Sine", "retrig": true},
        "lfo2": {"rate_hz": 5.0, "shape": "Sine", "retrig": true},
        "mod_matrix": [],
        "macros": [0.0, 0.0, 0.0, 0.0],
        "master_gain": 0.7,
        "glide": 0.0,
        "voices": 16,
        "fx": {"drive": 0.0,
               "delay": {"enabled": false, "time_l": 0.375, "time_r": 0.5,
                         "feedback": 0.35, "mix": 0.25},
               "reverb": {"enabled": false, "size": 0.7, "damp": 0.4,
                          "width": 1.0, "mix": 0.2}}
    }"#;
    let p = Patch::from_json(legacy).expect("legacy preset should still parse");
    assert_eq!(p.engine, EngineKind::Wavetable);
    assert_eq!(p.name, "Legacy");
}

/// ⛔ **A modelled voice follows the engine to a new rate** (Freally Flipcopy,
/// 2026-10-23). `Voice::set_sample_rate` re-rated the filters, envelopes and
/// LFOs but not the modelled voice a note had already built, and `note_on`
/// rebuilds one only when the engine changes — so an engine moved from
/// 48 kHz to 44.1 kHz played every modelled instrument 147 cents flat: a host
/// that changes its rate, or a warm renderer lent at another. Moved, it
/// renders what an engine made at the new rate renders.
#[test]
fn a_modelled_voice_follows_the_engine_to_a_new_rate() {
    for &engine in WIRED {
        let render = |eng: &mut SynthEngine| {
            eng.seed_voices(7);
            eng.render_note(60, 0.95, 0.4, 0.4)
        };
        let mut moved = SynthEngine::new(48_000.0);
        moved.set_patch(engine_patch(engine));
        moved.prime();
        render(&mut moved);
        moved.set_sample_rate(44_100.0);
        let mut fresh = SynthEngine::new(44_100.0);
        fresh.set_patch(engine_patch(engine));
        fresh.prime();
        let (heard, played) = (render(&mut moved), render(&mut fresh));
        // ⚠ The Signature engine's drift carries on from one render to the
        // next, so even a fresh engine never plays a note twice the same: it
        // is compared by its pitch below instead, never skipped.
        if engine == EngineKind::Signature {
            assert!(
                render(&mut fresh) != played,
                "Signature repeats itself now: compare it whole"
            );
            assert_eq!(
                crossings(&heard.0),
                crossings(&played.0),
                "Signature: moved to 44.1 kHz, it plays another pitch"
            );
            continue;
        }
        assert!(
            heard == played,
            "{}: moved to 44.1 kHz, it is not what an engine made there plays",
            engine.name()
        );
    }
}

/// Upward zero crossings in the note's middle: its pitch, near enough to tell
/// 147 cents apart (about one crossing in twelve).
fn crossings(samples: &[f32]) -> usize {
    let middle = &samples[samples.len() / 8..samples.len() / 2];
    middle
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count()
}
