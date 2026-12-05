//! Auto Key from a sidechain-only harmonic signal (roadmap TASK-073; PRD
//! FR-043): a beat's chords — A minor, F, C, G, two seconds each, each chord
//! three tones with two partials apiece — and no voice at all, heard in the
//! chunks the plugin reads, settle on A minor's notes; silence settles on
//! nothing.

#![allow(clippy::unwrap_used, reason = "a test binary")]

use wavelyne_tune::scale::{Key, Scale};
use wavelyne_tune::sidechain::{SidechainKey, CHUNK_SECONDS};

// ⚠ The package's other dependencies, which this target does not read (the workspace's
// `unused_crate_dependencies`).
use freally_extract as _;
use serde as _;
use serde_json as _;

const RATE: f32 = 48_000.0;

/// `chords` (MIDI notes), each held `seconds`, as a pad would play them.
fn beat(chords: &[[f32; 3]], seconds: f32) -> Vec<f32> {
    let n = (RATE * seconds) as usize;
    let mut x = Vec::with_capacity(n * chords.len());
    for chord in chords {
        for i in 0..n {
            let t = i as f32 / RATE;
            let mut v = 0.0;
            for &note in chord {
                let f = 440.0 * 2f32.powf((note - 69.0) / 12.0);
                v += (std::f32::consts::TAU * f * t).sin()
                    + 0.4 * (std::f32::consts::TAU * 2.0 * f * t).sin();
            }
            x.push(0.1 * v);
        }
    }
    x
}

/// Hear `x` chunk by chunk; the seconds it took to settle, if it did.
fn settle(key: &mut SidechainKey, x: &[f32]) -> Option<f32> {
    let chunk = (RATE * CHUNK_SECONDS) as usize;
    let mut heard = 0.0;
    for c in x.chunks(chunk) {
        key.hear(c, RATE);
        heard += c.len() as f32 / RATE;
        if key.key().is_some() {
            return Some(heard);
        }
    }
    None
}

#[test]
fn a_beats_chords_settle_auto_key_with_no_voice() {
    // Am, F, C, G — A minor's notes (C major's), twice round
    let progression = [
        [57.0, 60.0, 64.0],
        [53.0, 57.0, 60.0],
        [48.0, 52.0, 55.0],
        [55.0, 59.0, 62.0],
    ];
    let x = beat(&[progression, progression].concat(), 2.0);
    let mut key = SidechainKey::default();
    let took = settle(&mut key, &x).expect("settled");
    let k = key.key().unwrap();
    let a_minor = Key {
        tonic: 9,
        scale: Scale::Minor,
    };
    let c_major = Key {
        tonic: 0,
        scale: Scale::Major,
    };
    assert!(k == a_minor || k == c_major, "{k:?}");
    assert!(took <= 8.0, "settled after {took} s");
}

#[test]
fn silence_settles_on_nothing() {
    let mut key = SidechainKey::default();
    assert!(!key.hear(&vec![0.0; (RATE * 4.0) as usize], RATE));
    assert_eq!(key.key(), None);
}

/// ⛔ A sidechain with nothing to read — a drum loop, no harmony — is heard
/// as nothing: Tune falls back to the voice rather than tuning chromatically
/// forever (code review, Phase 4.5).
#[test]
fn drums_alone_are_nothing_to_hear() {
    let chunk = (RATE * CHUNK_SECONDS) as usize;
    // a kick and a hat four to the bar: decaying noise bursts, no pitch
    let mut seed = 0x2545_f491_u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let beat: Vec<f32> = (0..chunk * 4)
        .map(|i| {
            let since = (i % (RATE as usize / 2)) as f32 / RATE;
            0.6 * noise() * (-since * 30.0).exp()
        })
        .collect();
    let mut key = SidechainKey::default();
    for c in beat.chunks(chunk) {
        assert!(!key.hear(c, RATE), "drums are no harmony to hear");
    }
    assert_eq!(key.key(), None);
}
