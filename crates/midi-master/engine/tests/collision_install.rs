//! The installed-corpus path, in a process of its own.
//!
//! ⛔⛔ **ITS OWN TEST BINARY, BECAUSE `install` CAN ONLY HAPPEN ONCE.**
//! `fingerprint::INSTALLED` is a `OnceLock` on purpose — a corpus swapped
//! mid-session would make two takes a minute apart answer differently with
//! nothing on screen saying why. That also means a unit test that filled it
//! would change the answer for every test after it in the same binary. Cargo
//! runs each file under `tests/` as its own process, so this is the one place
//! the real path can be exercised without leaking into anything else.
//!
//! ⚠ **The unit tests cover the arithmetic**; this covers the wiring — that
//! `install` takes, that `reportable` reads what was installed, and that a
//! second install is refused rather than silently replacing the first.

use engine::fingerprint::{fingerprints, install, installed, reportable, Bloom, Corpus};
use engine::pattern::Note;

/// A line at the given pitches, one note per eighth.
fn melody(pitches: &[u8]) -> Vec<Note> {
    pitches
        .iter()
        .enumerate()
        .map(|(at, pitch)| Note {
            start_tick: at as u32 * 240,
            len_ticks: 240,
            pitch: *pitch,
            vel: 100,
            model_vel: None,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        })
        .collect()
}

const KNOWN: [u8; 14] = [60, 62, 64, 65, 67, 65, 64, 62, 60, 64, 67, 72, 71, 69];

#[test]
fn a_take_is_checked_against_the_corpus_the_host_installed() {
    // ⚠ **Nothing is installed yet, and that has to be silent.** A build with no
    // corpus file generates exactly as it did before — the check is a warning a
    // producer may have, never a gate they must pass.
    assert!(installed().is_none(), "something installed a corpus first");
    assert_eq!(
        reportable(&melody(&KNOWN)),
        None,
        "with no corpus there is nothing to match against"
    );

    let exact = Corpus::new(
        fingerprints(&melody(&KNOWN))
            .into_iter()
            .map(|gram| gram.hash),
    );
    let mut bloom = Bloom::sized_for(exact.len(), 0.001);
    for hash in exact.hashes() {
        bloom.insert(*hash);
    }

    assert!(install(bloom.clone()), "the first install must take");
    assert!(installed().is_some());

    // ⛔ **The whole point**: a take that quotes the corpus is reported through
    // the global path, not just through a corpus passed by hand.
    let found = reportable(&melody(&KNOWN)).expect("the take is the corpus");
    assert_eq!(found.notes, KNOWN.len());
    assert_eq!(found.at_note, 0);

    // ⚠ And something unrelated still answers nothing, or the check would be
    // reporting on everything and saying nothing.
    let other = melody(&[36, 48, 37, 49, 38, 50, 39, 51, 40, 52, 41, 53, 42, 54]);
    assert_eq!(reportable(&other), None);

    // ⛔ **A second install is refused rather than replacing the first.**
    assert!(
        !install(bloom),
        "a corpus swapped mid-session is the thing the OnceLock exists to stop"
    );
}
