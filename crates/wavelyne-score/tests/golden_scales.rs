//! The 41 scales' pitch classes, for the page's mock (owner instruction 96):
//! the plugin answers `scale_pitches` from the engine's one table, and
//! `src/lib/ipc-scales.json` holds that table for the mock so the rolls tint
//! and fold alike without a plugin. Rewritten with `UPDATE_GOLDENS=1`,
//! compared byte for byte here.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the table was `src/lib/ipc-scales.json` at Handscore's
//! root. Handscore's page — whose mock these goldens fed — comes into Wavelyne in Phase M2, so
//! until then each golden is held here, in `tests/page/`, taken from Handscore's `7949472` byte
//! for byte: the core's output still has its snapshot, and M2 moves it back beside the page's
//! mock.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::Path;

use engine::pattern::Scale;
use wavelyne_score::model::scale_semitones;

#[test]
fn the_mocks_scales_are_the_engines() {
    let table: serde_json::Map<String, serde_json::Value> = Scale::ALL
        .iter()
        .map(|&scale| {
            let name = serde_json::to_value(scale).unwrap();
            (
                name.as_str().unwrap().to_owned(),
                serde_json::json!(scale_semitones(scale)),
            )
        })
        .collect();
    let json = serde_json::to_string_pretty(&table).unwrap() + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/ipc-scales.json");
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        fs::write(&path, &json).unwrap();
    }
    assert!(
        fs::read_to_string(&path).unwrap_or_default() == json,
        "tests/page/ipc-scales.json is not the engine's scales: rewrite with UPDATE_GOLDENS=1"
    );
}
