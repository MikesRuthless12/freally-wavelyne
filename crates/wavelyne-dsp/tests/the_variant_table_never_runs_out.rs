//! ⛔⛔ **A FRESH VARIANT STILL RESOLVES AFTER SIXTEEN THOUSAND OTHERS** —
//! B-8 of the M2 closeout review.
//!
//! ▶ A variant's row is made the first time its id is asked for and kept for
//! the life of the process (`secretarium::find` answers `&'static`). The table
//! refused every new one past 16,384 — so a long session, or one project that
//! named that many, left every later variant a placeholder for the rest of the
//! process, a real Song Mode drop included. And it built the patch BEFORE it
//! looked at the cap, so a lookup it was going to refuse rebuilt one anyway,
//! every time it was asked.
//!
//! ⚠ **Its own test binary**, because the table is the process's: a test that
//! fills it beside the crate's own tests would starve them of the rows they
//! ask for.

// ⚠ The crate's own dependencies are not this test binary's. Same stanza as
// `the_gate_suite.rs`.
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

use wavelyne_dsp::secretarium;

/// ⛔ **The ceiling the table used to stop at** — every variant past it was
/// `None` for the life of the process.
const THE_OLD_CEILING: usize = 16_384;

/// ⚠ **Every Cello preset but its signature, by MIDI Master's four indices** —
/// genre, variation, articulation, tone, each inside the taxonomy's own lists
/// (69 genres, 24 variations, 14 articulations, 10 tones), so each is a valid
/// id in the one spelling `secretarium::id_of` writes.
fn cello_variants() -> impl Iterator<Item = String> {
    (0..10_usize).flat_map(|tone| {
        (0..14_usize).flat_map(move |articulation| {
            (0..24_usize).flat_map(move |variation| {
                (0..69_usize)
                    // ⚠ `0.0.0.0` is the signature, whose id is the plain one.
                    .filter(move |genre| genre + variation + articulation + tone > 0)
                    .map(move |genre| {
                        format!("factory.cello@{genre}.{variation}.{articulation}.{tone}")
                    })
            })
        })
    })
}

/// ⛔⛔ **THE GATE: SIXTEEN THOUSAND VARIANTS IN, A FRESH ONE STILL PLAYS.**
///
/// ▶ Red before B-8: the 16,385th distinct variant resolved to `None`, which
/// the registry turns into a named placeholder — a Song Mode part dropped late
/// in a long session played nothing.
#[test]
fn a_fresh_variant_resolves_after_sixteen_thousand_others() {
    let mut ids = cello_variants();
    for made in 0..THE_OLD_CEILING {
        let Some(id) = ids.next() else {
            panic!("the taxonomy ran out of Cello presets after {made}");
        };
        assert!(
            secretarium::find(&id).is_some(),
            "{id} did not resolve, {made} variants in — before any ceiling"
        );
    }
    let Some(fresh) = ids.next() else {
        panic!("the taxonomy ran out of Cello presets");
    };
    let found = secretarium::find(&fresh);
    assert!(
        found.is_some(),
        "⛔ {fresh}, a valid preset asked for after {THE_OLD_CEILING} others, resolved to \
         nothing — the table is spent for the life of the process, and a Song Mode drop now \
         plays as a placeholder"
    );
    assert_eq!(found.map(|row| row.id.as_str()), Some(fresh.as_str()));
    // ⚠ And asked again, it is the same row — kept, not made twice.
    let again = secretarium::find(&fresh);
    assert!(
        matches!((found, again), (Some(one), Some(other)) if std::ptr::eq(one, other)),
        "a second ask made a second row"
    );
}
