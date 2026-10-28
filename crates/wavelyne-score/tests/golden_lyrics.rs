//! The words' fitting, answered once (owner instructions 92, 99): the page fits
//! lyrics as the producer types (`src/lyrics/fit.ts`) and the plugin fits
//! them for what leaves; `src/lyrics/fixtures.json` holds the core's answers
//! to a spread of cases, and `src/lyrics/fit.test.ts` holds the page to them.
//! Rewritten with `UPDATE_GOLDENS=1`, compared byte for byte here.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the fitting was `src/lyrics/fixtures.json` at
//! Handscore's root. Handscore's page — whose mock these goldens fed — comes into Wavelyne in
//! Phase M2, so until then each golden is held here, in `tests/page/`, taken from Handscore's
//! `7949472` byte for byte: the core's output still has its snapshot, and M2 moves it back
//! beside the page's mock.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::Path;

use wavelyne_score::classics;
use wavelyne_score::lyrics::{fit, words_at};
use wavelyne_score::model::{PartKind, PlayedNote};

const BEAT: u32 = 960;

/// Notes at `(start in beats, length in beats, pitch)`.
fn notes(spec: &[(f32, f32, u8)]) -> Vec<PlayedNote> {
    spec.iter()
        .enumerate()
        .map(|(i, &(start, len, pitch))| {
            PlayedNote::new(
                i as u32,
                (start * BEAT as f32) as u32,
                (len * BEAT as f32) as u32,
                pitch,
                90,
            )
        })
        .collect()
}

fn quarters(bars: u32) -> Vec<PlayedNote> {
    let spec: Vec<(f32, f32, u8)> = (0..bars * 4)
        .map(|i| (i as f32, 1.0, 60 + (i % 5) as u8))
        .collect();
    notes(&spec)
}

/// A case: its name, the words, the notes, the time signature and the bars.
type Case = (String, String, Vec<PlayedNote>, (u8, u8), u16);

#[test]
fn the_pages_fitting_is_the_cores() {
    let mut cases: Vec<Case> = vec![
        (
            "exact".into(),
            "Ma-ry had a\nlit-tle lamb.".into(),
            quarters(2),
            (4, 4),
            2,
        ),
        (
            "melisma".into(),
            "Glo__ri\nA-men_ /".into(),
            quarters(2),
            (4, 4),
            2,
        ),
        (
            "long".into(),
            "one two three four five six".into(),
            quarters(1),
            (4, 4),
            1,
        ),
        (
            "free and blank".into(),
            "la la\n\nla".into(),
            quarters(3),
            (4, 4),
            3,
        ),
        ("no bar".into(), "la\nla\nla".into(), quarters(2), (4, 4), 2),
        (
            "broken".into(),
            "a won-der ful".into(),
            notes(&[
                (0.0, 1.0, 60),
                (1.0, 1.0, 62),
                (3.0, 0.5, 64),
                (3.5, 0.5, 65),
            ]),
            (4, 4),
            1,
        ),
        (
            "stack".into(),
            "Hal-lo".into(),
            notes(&[
                (0.0, 1.0, 60),
                (0.0, 1.0, 67),
                (0.0, 1.0, 64),
                (1.0, 3.0, 62),
            ]),
            (4, 4),
            1,
        ),
        (
            "scripts".into(),
            "ほ-し が\nЗвез-да мо-я".into(),
            quarters(2),
            (4, 4),
            2,
        ),
        (
            "waltz".into(),
            "Hap-py, hap-py\nday_ /".into(),
            notes(&[
                (0.0, 1.0, 60),
                (1.0, 1.0, 62),
                (2.0, 1.0, 64),
                (3.0, 2.0, 65),
                (5.0, 1.0, 67),
            ]),
            (3, 4),
            2,
        ),
        (
            "spaces".into(),
            "  la  -  la__ \t la-\n_ -la".into(),
            quarters(2),
            (4, 4),
            2,
        ),
        (
            "across".into(),
            "Ma- -ry had a lit-\n-tle lamb_ his_".into(),
            quarters(2),
            (4, 4),
            2,
        ),
    ];
    // Every classic with words, on its own melody.
    for classic in classics::all() {
        let a = classic.arrangement();
        if let Some(words) = a.lyrics.iter().find(|l| l.part == PartKind::Melody) {
            let melody = a.parts.iter().find(|p| p.kind == PartKind::Melody).unwrap();
            cases.push((
                classic.id.clone(),
                words.text.clone(),
                melody.notes.clone(),
                a.time_sig,
                a.bars,
            ));
        }
    }
    let fixtures: Vec<serde_json::Value> = cases
        .iter()
        .map(|(name, text, notes, time_sig, bars)| {
            let f = fit(text, notes, *time_sig, *bars);
            let end = notes.iter().map(|n| n.start_tick + n.len_ticks).max().unwrap_or(0);
            let words: Vec<serde_json::Value> = [0, end / 3, end / 2, end.saturating_sub(1)]
                .iter()
                .map(|&tick| serde_json::json!({ "tick": tick, "words": words_at(&f.placed, tick, 2) }))
                .collect();
            serde_json::json!({
                "name": name,
                "text": text,
                "timeSig": time_sig,
                "bars": bars,
                "notes": notes,
                "fit": f,
                "wordsAt": words,
            })
        })
        .collect();
    let json = format!("{}\n", serde_json::to_string(&fixtures).unwrap());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/lyrics-fixtures.json");
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        fs::write(&path, &json).unwrap();
        return;
    }
    assert!(
        fs::read_to_string(&path).unwrap_or_default() == json,
        "tests/page/lyrics-fixtures.json is not the core's fitting: rewrite with UPDATE_GOLDENS=1"
    );
}
