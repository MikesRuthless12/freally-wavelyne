//! ⛔⛔ **§ F-16's second gate: tracks in disjoint bands score zero.**
//!
//! ▶ **The one that decides whether the feature is usable.** A radar with false
//! positives is worse than no radar: a producer who is told a kick and a hi-hat
//! are fighting, checks, and finds they are not, stops opening the panel — and
//! then never sees the collision that was real.

// ⚠ The workspace denies `unused_crate_dependencies`, and a test binary links
// every dev-dependency whether it uses one or not. Same stanza as
// `the_gate_suite.rs` and `every_label_has_a_key.rs`.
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

use wavelyne_dsp::analysis::masking::{score, BandEnergies, Radar, COLLISION_SCORE};
use wavelyne_dsp::analysis::BANDS;
use wavelyne_dsp::fft::Analyser;

const RATE: f64 = 48_000.0;
const SIZE: usize = 4_096;

fn heard(hz: f64, db: f64) -> BandEnergies {
    let mut analyser = Analyser::new(SIZE, RATE);
    let amplitude = 10.0_f64.powf(db / 20.0);
    let mut window = vec![0.0_f32; SIZE];
    for pass in 0..40 {
        for (index, slot) in window.iter_mut().enumerate() {
            let n = (pass * SIZE + index) as f64;
            let phase = std::f64::consts::TAU * hz * n / RATE;
            *slot = (amplitude * phase.sin()) as f32;
        }
        analyser.push_window(&window);
    }
    let mut out = BandEnergies::default();
    out.fill(analyser.bins_power(), analyser.calibration(), |index| {
        analyser.bin_frequency(index)
    });
    out
}

#[test]
fn a_low_part_and_a_high_part_never_collide() {
    // 80 Hz against 8 kHz — nearly seven octaves apart.
    let low = heard(80.0, -20.0);
    let high = heard(8_000.0, -20.0);

    let mut radar = Radar::new(2);
    for _ in 0..60 {
        radar.advance(&[low.clone(), high.clone()], 0.1);
    }

    // ⛔ `None` is the honest answer: nothing in common in any band.
    if let Some((band, worst)) = radar.worst_band(0, 1) {
        assert!(
            worst < COLLISION_SCORE,
            "two parts seven octaves apart scored {worst} in band {band}"
        );
    }
    assert!(
        radar.collisions().is_empty(),
        "disjoint parts produced collisions: {:?}",
        radar.collisions()
    );
}

#[test]
fn silence_does_not_agree_with_silence() {
    // ⛔⛔ THE BUG THE PRESENCE WEIGHT EXISTS FOR. Two silent tracks have
    // identical band energies, so they AGREE perfectly — and without a presence
    // term the whole matrix would light up on an empty session, which is the
    // first thing anybody would open it on.
    let quiet = BandEnergies {
        db: [-100.0; BANDS],
        presence: wavelyne_dsp::analysis::masking::Presence::Heard,
    };
    for band in 0..BANDS {
        let s = score(quiet.db[band], quiet.db[band]);
        assert_eq!(s, 0.0, "two silent tracks scored {s} in band {band}");
    }

    let mut radar = Radar::new(2);
    for _ in 0..60 {
        radar.advance(&[quiet.clone(), quiet.clone()], 0.1);
    }
    assert!(
        radar.collisions().is_empty(),
        "silence produced a collision"
    );
}

#[test]
fn adjacent_third_octave_tones_do_not_collide() {
    // ⚠ **This test asserted the opposite when it was written, and the radar was
    // right.** 1 kHz and 1.25 kHz are adjacent third-octave centres, so each tone
    // is present in its own band and at the floor in the other — the quieter of
    // the pair is silence in EVERY band, the presence weight is zero everywhere,
    // and no band is implicated. That is the correct answer for a masking radar:
    // two parts a third of an octave apart are not fighting.
    //
    // ⛔ It is kept because finding it is what showed `worst_band` returning
    // `(0, 0.0)` for a clean pair — indistinguishable from "band 0, barely" — and
    // that default is now a `None`.
    let a = heard(1_000.0, -20.0);
    let b = heard(1_250.0, -20.0);
    let mut radar = Radar::new(2);
    for _ in 0..60 {
        radar.advance(&[a.clone(), b.clone()], 0.1);
    }
    assert_eq!(
        radar.worst_band(0, 1),
        None,
        "adjacent third-octave tones implicated a band"
    );
    assert!(radar.collisions().is_empty());
}

#[test]
fn a_collision_needs_to_be_held_not_merely_reached() {
    // ⛔ § F-16: "over the threshold for longer than a hold time". One frame of
    // agreement is a cymbal and a hi-hat crossing, not two parts fighting.
    let a = heard(1_000.0, -20.0);
    let b = heard(1_000.0, -20.0);
    let mut radar = Radar::new(2);
    // Two ticks: the smoother has barely moved and nothing has been held.
    radar.advance(&[a.clone(), b.clone()], 0.1);
    radar.advance(&[a.clone(), b.clone()], 0.1);
    assert!(
        radar.collisions().is_empty(),
        "a collision was reported after 0.2 s of agreement"
    );
}
