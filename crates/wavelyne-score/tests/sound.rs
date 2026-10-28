//! ⛔ The bounds a reopened project is held to (`Arrangement::is_sound`, the
//! code review of 2026-10-15) never refuse a song the app itself makes: every
//! classic, raw and voiced, and every built-in passage.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** Handscore swept generated records in
//! every genre here too, at 4 and 8 bars and through the bar switch. No
//! generator came into Wavelyne, so the records are gone from the sweep; the
//! classics are voiced instead (their chords read as the song's stage reads a
//! chord plan, `song::chords_of`), so the Playable voicing is still held to the
//! bounds.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::arrange::pianist;
use wavelyne_score::model::{PartKind, Voicing};
use wavelyne_score::song::chords_of;
use wavelyne_score::{classics, fixtures};

#[test]
fn every_song_the_app_makes_is_sound() {
    for classic in classics::all() {
        let a = classic.arrangement();
        assert!(a.is_sound(), "{}", classic.id);
        let chords = a
            .parts
            .iter()
            .find(|p| p.kind == PartKind::Chords)
            .map_or_else(Vec::new, |p| chords_of(&p.notes));
        for voicing in [Voicing::Playable, Voicing::Raw] {
            let mut voiced = a.clone();
            voiced.parts = pianist(&voiced.parts, &chords, voicing);
            assert!(voiced.is_sound(), "{}, {voicing:?}", classic.id);
        }
    }
    for fixture in &fixtures::ALL {
        assert!(fixture.arrangement().is_sound(), "{}", fixture.id);
    }
}
