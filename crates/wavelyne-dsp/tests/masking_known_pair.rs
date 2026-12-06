//! ⛔⛔ **§ F-16's first gate: two synthetic tracks with known overlap produce
//! the expected band and score.**
//!
//! ▶ **The real analyser, not a stub.** These build a real
//! [`wavelyne_dsp::fft::Analyser`], push real sine windows through it and reduce
//! the real spectrum with [`BandEnergies::fill`]. A test that handed the radar a
//! table of decibels it wrote itself would prove the arithmetic and nothing
//! about whether a spectrum ever reaches it — and a stub is not the code under
//! test.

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
use wavelyne_wavetable as _;
use wavelyne_tune as _;

use wavelyne_dsp::analysis::masking::{score, BandEnergies, Presence, Radar, COLLISION_SCORE};
use wavelyne_dsp::analysis::{band_of, BANDS};
use wavelyne_dsp::fft::Analyser;

const RATE: f64 = 48_000.0;
const SIZE: usize = 4_096;

/// One track's spectrum, from a pure tone at `hz` and `db` full scale.
fn heard(hz: f64, db: f64) -> BandEnergies {
    let mut analyser = Analyser::new(SIZE, RATE);
    let amplitude = 10.0_f64.powf(db / 20.0);
    let mut window = vec![0.0_f32; SIZE];
    // ⚠ Several windows: the analyser is ballistic, so one push has not settled
    // and asserting on it would be asserting the attack time.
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
fn a_tone_lands_in_the_band_it_belongs_to() {
    // ⛔ The anti-vacuity control for the whole file. If the reduction put every
    // tone in band zero, every assertion below would still pass by agreeing
    // about nothing.
    for hz in [125.0, 1_000.0, 5_000.0] {
        let track = heard(hz, -20.0);
        let loudest = (0..BANDS)
            .max_by(|&a, &b| track.db[a].total_cmp(&track.db[b]))
            .expect("there is always a band");
        assert_eq!(
            Some(loudest),
            band_of(hz),
            "a {hz} Hz tone reduced to band {loudest}, not the band it belongs to"
        );
    }
}

#[test]
fn two_tracks_in_the_same_band_at_the_same_level_collide() {
    let a = heard(1_000.0, -20.0);
    let b = heard(1_000.0, -20.0);
    let band = band_of(1_000.0).expect("1 kHz is in the table");

    let direct = score(a.db[band], b.db[band]);
    assert!(
        direct > COLLISION_SCORE,
        "two equal tones in one band scored {direct}, under the {COLLISION_SCORE} threshold"
    );

    // ⛔ And through the real radar, held long enough to be named — which is the
    // observable a producer actually sees.
    let mut radar = Radar::new(2);
    for _ in 0..40 {
        radar.advance(&[a.clone(), b.clone()], 0.1);
    }
    let (worst, worst_score) = radar
        .worst_band(0, 1)
        .expect("two equal tones implicate a band");
    assert_eq!(worst, band, "the worst band was {worst}, not {band}");
    assert!(
        worst_score > COLLISION_SCORE,
        "the smoothed score was {worst_score}"
    );

    let collisions = radar.collisions();
    assert!(
        collisions
            .iter()
            .any(|c| c.a == 0 && c.b == 1 && c.band == band),
        "the pair never became a collision: {collisions:?}"
    );
}

#[test]
fn a_track_thirty_decibels_down_is_not_being_masked() {
    // ⛔ § F-16's "weighted by their relative level". A quiet pad under a loud
    // kick is not a collision, and a radar that called it one would light every
    // cell in every real mix.
    let loud = heard(1_000.0, -12.0);
    let quiet = heard(1_000.0, -60.0);
    let band = band_of(1_000.0).expect("1 kHz is in the table");
    let s = score(loud.db[band], quiet.db[band]);
    assert!(
        s < COLLISION_SCORE,
        "a 48 dB difference still scored {s}, at or over the {COLLISION_SCORE} threshold"
    );
}

#[test]
fn a_track_nothing_has_written_for_is_unknown_and_never_clean() {
    // ⛔⛔ THE RECORDED FAILURE THIS GUARDS. A correction only ever subtracts:
    // a panel that has heard nothing must say so, not report "no collision".
    let silent = BandEnergies::default();
    assert_eq!(silent.presence, Presence::Unknown);

    let mut radar = Radar::new(2);
    radar.advance(&[heard(1_000.0, -20.0), silent.clone()], 0.1);

    // ⚠ **This line used to re-assert `silent.presence` and measured NOTHING.**
    // ⛔ `advance` takes `&[BandEnergies]` and cannot write back, so asserting
    // the same field of the same untouched local ten lines later was a green
    // that `advance` could be deleted entirely without disturbing. ▶ The real
    // property is that the radar SCORES nothing against a track nobody has
    // heard, and that is what is asserted now — `None`, not band zero, so the
    // matrix cannot invent a band for it.
    assert_eq!(
        radar.worst_band(0, 1),
        None,
        "a band was implicated against a track nothing has been written for"
    );

    // ⛔⛔ **ANTI-VACUITY, AND IT IS THE WHOLE POINT.** `worst_band` returning
    // `None` for everything would satisfy the assertion above while measuring
    // nothing. The same radar, given two tracks it HAS heard in the same band,
    // must name it.
    let mut both = Radar::new(2);
    for _ in 0..20 {
        both.advance(&[heard(1_000.0, -20.0), heard(1_000.0, -20.0)], 0.1);
    }
    let (band, score) = both
        .worst_band(0, 1)
        .expect("two heard tracks on one tone implicate a band");
    assert_eq!(Some(band), band_of(1_000.0));
    assert!(score > 0.0);
}
