//! ⛔⛔ **THE PRESET GATE OVER EVERY FACTORY LIBRARY THIS BUILD SHIPS** — TASK-604 (PRD FR-194;
//! `build-prompts-guide.md` § F-48). Every preset renders its category's phrase clean, sits in
//! its loudness window, is no near-copy of another, is described, says where it came from and
//! shares its name with no other in its library. The rules and their planted failures are
//! `wavelyne_dsp::factory::gate`; this walks the real libraries. (Whose names they are is the
//! clean-room gate's: `the_clean_room.rs` holds every preset name to the list.)

use wavelyne_dsp::factory::{self, gate};

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use freally_library as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;

/// The rate every library is measured at.
const RATE: f64 = 48_000.0;

#[test]
fn every_factory_preset_passes_the_gate() {
    let libraries =
        factory::load().unwrap_or_else(|error| panic!("a library will not parse: {error}"));
    assert_eq!(libraries.len(), factory::FILES.len());
    let mut failures = Vec::new();
    for library in &libraries {
        for (preset, finding) in gate::check(library, RATE) {
            failures.push(format!("{} · {preset}: {finding:?}", library.id));
        }
    }
    assert!(
        failures.is_empty(),
        "{} finding(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
