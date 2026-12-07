//! ⛔ **The drum machine's hats, measured the way their reference is**
//! (the legal register's *tuning constants* flag, re-measured 2026-12-05).
//!
//! `drummachine.rs`'s hat lengths were first matched, in September 2026, to
//! one-shots from purchased sample packs, which the owner's rules forbid in
//! any statistic. Their reference now is **E-GMD** (CC BY 4.0, credited): its
//! `808 Simple` and `909 Simple` kits, each hat cut from a human performance
//! where nothing else sounds half a second before it or 0.6 s after
//! (`freally-extract`'s `tests/reference_drums.rs` prints those). This prints
//! ours through the same t20 (10 ms frames, from the loudest, the first under
//! −20 dB), at the panel's default decay, so the two can be compared.
//!
//! Run: `cargo test -p synth --test reference_drum_machine -- --ignored --nocapture`

use synth::drummachine::{DrumMachineKind, DrumMachineParams, DrumMachineVoice};
use synth::rng::Rng;

fn t20_ms(x: &[f32], rate: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hop = ((rate * 0.010) as usize).max(1);
    let frames: Vec<f32> = x
        .chunks(hop)
        .map(|c| {
            #[allow(clippy::cast_precision_loss)]
            let n = c.len() as f32;
            (c.iter().map(|v| v * v).sum::<f32>() / n).sqrt()
        })
        .collect();
    let top = frames.iter().copied().fold(0.0f32, f32::max).max(1e-9);
    let apex = frames
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i);
    #[allow(clippy::cast_precision_loss)]
    frames
        .iter()
        .skip(apex)
        .position(|&f| f < top * 0.1)
        .map_or(frames.len() as f32 * 10.0, |i| (i + apex) as f32 * 10.0)
}

/// The same two one-pole high-passes the E-GMD harness reads hats through.
fn highpass2(x: &[f32], rate: f32, cutoff: f32) -> Vec<f32> {
    let rc = 1.0 / (std::f32::consts::TAU * cutoff);
    let a = rc / (rc + 1.0 / rate);
    let mut out = x.to_vec();
    for _ in 0..2 {
        let (mut px, mut py) = (0.0f32, 0.0f32);
        for v in &mut out {
            let y = a * (py + *v - px);
            px = *v;
            py = y;
            *v = y;
        }
    }
    out
}

#[test]
#[ignore = "a measurement, printed"]
fn zz_drum_machine_hat_t20() {
    const SR: f32 = 48_000.0;
    for kind in [
        DrumMachineKind::ClosedHat808,
        DrumMachineKind::OpenHat808,
        DrumMachineKind::ClosedHat909,
        DrumMachineKind::OpenHat909,
        DrumMachineKind::ClosedHat707,
        DrumMachineKind::OpenHat707,
        DrumMachineKind::ClosedHat606,
        DrumMachineKind::OpenHat606,
    ] {
        let p = DrumMachineParams {
            kind,
            ..DrumMachineParams::default()
        };
        let mut voice = DrumMachineVoice::new(SR);
        let mut rng = Rng::new(0x00C0_FFEE);
        voice.note_on(261.63, 0.8, &p, &mut rng);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let x: Vec<f32> = (0..(SR * 1.5) as usize).map(|_| voice.render(&p)).collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let first = &x[..(SR * 0.6) as usize];
        println!(
            "{kind:?}: t20 {:.0} ms, above 6 kHz {:.0} ms",
            t20_ms(first, SR),
            t20_ms(&highpass2(first, SR, 6_000.0), SR)
        );
    }
}
