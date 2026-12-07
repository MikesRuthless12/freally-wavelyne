// ⚠ Imported with the crate and kept identical — see `synth/src/lib.rs`.
#![allow(clippy::field_reassign_with_default)]

//! End-to-end audio-render tests. These drive the *real* engine exactly as the
//! plugin would and make assertions on the rendered audio: pitch (via FFT),
//! loudness, envelope shape, and filter behaviour. This is the automated stand-in
//! for "load it in a DAW and listen".

use synth::fft::dominant_bin;
use synth::filter::FilterMode;
use synth::note::note_to_hz;
use synth::patch::Patch;
use synth::{peak, rms, SynthEngine};

const SR: f32 = 48000.0;

/// A clean single-oscillator sine patch with no filter colouring or FX, ideal
/// for measuring pitch.
fn sine_patch() -> Patch {
    let mut p = Patch::default();
    p.osc_a.wavetable = 0; // "Sine"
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

/// Extract a power-of-two analysis window from the sustain portion.
fn analysis_window(buf: &[f32], n: usize) -> Vec<f32> {
    let start = (SR as usize) / 5; // 0.2s in, past the attack
    buf[start..start + n].to_vec()
}

#[test]
fn pitch_is_accurate_across_the_keyboard() {
    let n = 16384usize;
    let bin_hz = SR / n as f32;
    for &midi in &[45u8, 57, 69, 81, 93] {
        let mut eng = engine_with(sine_patch());
        let (l, _r) = eng.render_note(midi, 1.0, 0.8, 0.2);
        let win = analysis_window(&l, n);
        let bin = dominant_bin(&win);
        let measured = bin as f32 * bin_hz;
        let expected = note_to_hz(midi as f32);
        let cents = 1200.0 * (measured / expected).log2();
        assert!(
            cents.abs() < 35.0,
            "note {midi}: expected {expected:.1} Hz, measured {measured:.1} Hz ({cents:.1} cents off)"
        );
    }
}

#[test]
fn every_factory_wavetable_makes_sound() {
    let n_tables = SynthEngine::new(SR).wts.len();
    assert!(
        n_tables >= 8,
        "expected a healthy factory set, got {n_tables}"
    );
    for wt in 0..n_tables {
        let mut p = sine_patch();
        p.osc_a.wavetable = wt;
        p.osc_a.wt_pos = 0.5;
        let mut eng = engine_with(p);
        let (l, _r) = eng.render_note(60, 1.0, 0.4, 0.2);
        assert!(peak(&l) > 0.02, "wavetable {wt} produced near-silence");
    }
}

#[test]
fn amp_envelope_attack_ramps_up() {
    let mut p = sine_patch();
    p.amp_env.attack = 0.25; // slow, obvious ramp
    p.amp_env.sustain = 1.0;
    let mut eng = engine_with(p);
    let (l, _r) = eng.render_note(60, 1.0, 0.6, 0.2);
    let early = rms(&l[0..2000]);
    let later = rms(&l[(SR as usize / 4)..(SR as usize / 4 + 2000)]);
    assert!(
        later > early * 2.0,
        "attack did not ramp: early={early:.4} later={later:.4}"
    );
}

#[test]
fn release_tail_decays_to_silence() {
    let mut eng = engine_with(sine_patch());
    let (l, _r) = eng.render_note(60, 1.0, 0.3, 0.5);
    let tail_start = ((0.3 + 0.45) * SR) as usize;
    let tail = &l[tail_start..];
    assert!(
        peak(tail) < 0.02,
        "note did not release to silence: tail peak {}",
        peak(tail)
    );
}

#[test]
fn lowpass_cutoff_reduces_brightness() {
    // A saw through a low cutoff should be quieter than through a high cutoff.
    let mut bright = sine_patch();
    bright.osc_a.wavetable = 3; // "Saw"
    bright.osc_a.wt_pos = 1.0;
    bright.filter.enabled = true;
    bright.filter.mode = FilterMode::LowPass;
    bright.filter.res = 0.0;

    let mut dark = bright.clone();
    bright.filter.cutoff = 18000.0;
    dark.filter.cutoff = 250.0;

    let mut e_bright = engine_with(bright);
    let mut e_dark = engine_with(dark);
    let (lb, _) = e_bright.render_note(72, 1.0, 0.5, 0.1);
    let (ld, _) = e_dark.render_note(72, 1.0, 0.5, 0.1);

    let n = 16384;
    let energy = |buf: &[f32]| -> f32 { rms(&analysis_window(buf, n)) };
    assert!(
        energy(&lb) > energy(&ld) * 1.3,
        "low cutoff did not darken the sound: bright={:.4} dark={:.4}",
        energy(&lb),
        energy(&ld)
    );
}

#[test]
fn polyphony_stacks_voices() {
    let mut eng = engine_with(sine_patch());
    // One note.
    let (mono, _) = eng.render_note(60, 1.0, 0.3, 0.1);
    let mono_rms = rms(&analysis_window(&mono, 8192));

    // A three-note chord rendered manually.
    eng.reset();
    let sr = SR as usize;
    let total = (0.4 * SR) as usize;
    let mut l = vec![0.0f32; total];
    let mut r = vec![0.0f32; total];
    for &midi in &[60u8, 64, 67] {
        eng.note_on(midi, 1.0);
    }
    let block = 128;
    let mut pos = 0;
    while pos < total {
        let end = (pos + block).min(total);
        eng.process(&mut l[pos..end], &mut r[pos..end]);
        pos = end;
    }
    let chord_rms = rms(&l[(sr / 5)..(sr / 5 + 8192)]);
    assert!(
        chord_rms > mono_rms * 1.2,
        "chord not louder than single note: mono={mono_rms:.4} chord={chord_rms:.4}"
    );
}

#[test]
fn output_stays_bounded() {
    // Even a dense, driven patch must not blow past a sane ceiling.
    let mut p = Patch::default();
    p.osc_a.wavetable = 3;
    p.osc_a.unison = 7;
    p.osc_b.enabled = true;
    p.osc_b.wavetable = 5;
    p.osc_b.unison = 7;
    p.sub.enabled = true;
    p.noise.enabled = true;
    p.fx.drive = 0.5;
    p.master_gain = 0.9;
    let mut eng = engine_with(p);
    let (l, r) = eng.render_note(48, 1.0, 0.5, 0.3);
    assert!(
        peak(&l) <= 1.5 && peak(&r) <= 1.5,
        "output exceeded ceiling"
    );
}

/// The mean of a rendered buffer — a DC offset, if it is not near zero.
fn dc(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    buf.iter().sum::<f32>() / buf.len() as f32
}

#[test]
fn a_phase_warp_does_not_leave_the_output_sitting_off_zero() {
    // ⛔⛔ **FOUND BY MEASURING THE BAKED LIBRARY, 2026-09-05.**
    //
    // `Current Pad` (Factory Expansion 3) baked with a **−0.262 DC offset**, and
    // thirteen more of the 1,648 one-shots were within 0.1 of it. ⚠ Every one is
    // `WarpMode::Bend` below 0.5 on a symmetric wave.
    //
    // ⛔ **This is not a bug in Bend.** Bend is a *phase skew*: at `warp_amt`
    // 0.25 the pivot lands at 0.255, so a sine's positive lobe is traversed in a
    // quarter of the cycle and its negative lobe in three quarters. The mean is
    // negative by construction — which is what a duty-cycle warp does, and why
    // hardware puts a blocker after the oscillator.
    //
    // ⚠ **What DC costs, so the threshold is not arbitrary.** It eats headroom
    // the music could have used, it thumps when a note starts or stops, and it
    // *sums* — sixteen voices each a quarter off zero rail the mix before
    // anything is loud. None of it shows on a meter as anything but level.
    //
    // ⛔ **Swept, not spot-checked.** A single amount would pass over a fix that
    // only corrected the value it was written against; the offset is worst near
    // the extremes and vanishes at 0.5, so the sweep has to include both.
    for &amt in &[0.0_f32, 0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0] {
        let mut p = sine_patch();
        p.osc_a.warp = synth::oscillator::WarpMode::Bend;
        p.osc_a.warp_amt = amt;

        let mut eng = engine_with(p);
        let (l, r) = eng.render_note(57, 1.0, 0.8, 0.2);

        // ⚠ **Measured past the attack**, so the envelope's own ramp is not read
        // as an offset.
        let from = (SR as usize) / 5;
        let left = dc(&l[from..]);
        let right = dc(&r[from..]);

        assert!(
            left.abs() < 0.02 && right.abs() < 0.02,
            "⛔ Bend at {amt} leaves the output at {left:+.4}/{right:+.4} rather \
             than near zero. A phase skew changes how long each lobe lasts, so \
             the mean walks off zero and the amp multiplies it — the blocker on \
             the voice output is what stops that reaching a producer's mix."
        );
    }
}

#[test]
fn blocking_dc_does_not_cost_the_note_its_level() {
    // ⛔ **The half a careless fix breaks.** A blocker with too high a corner
    // takes the bottom out of a bass, and one applied after the amp would chew
    // the envelope. ⚠ So: the same patch with and without a warp must still
    // arrive at a comparable level, and a low note must keep its weight.
    let mut plain = sine_patch();
    plain.osc_a.warp_amt = 0.0;
    let mut warped = sine_patch();
    warped.osc_a.warp = synth::oscillator::WarpMode::Bend;
    warped.osc_a.warp_amt = 0.25;

    // ⚠ A LOW note — 33 is A1 at about 55 Hz, which is where a 10 Hz corner
    // would show if it were too high.
    let (a, _) = engine_with(plain).render_note(33, 1.0, 0.8, 0.2);
    let (b, _) = engine_with(warped).render_note(33, 1.0, 0.8, 0.2);

    let quiet = rms(&a[(SR as usize) / 5..]);
    let warped_rms = rms(&b[(SR as usize) / 5..]);
    assert!(
        quiet > 0.01,
        "the unwarped fixture is silent, so this proves nothing"
    );
    assert!(
        warped_rms > quiet * 0.5,
        "⛔ blocking DC cost the warped note most of its level ({warped_rms:.4} \
         against {quiet:.4}) — the corner is too high, or the blocker is in the \
         wrong place in the chain"
    );
}
