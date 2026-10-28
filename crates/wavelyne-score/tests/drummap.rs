//! The Drum Map (roadmap TASK-204, PRD FR-152): an imported drum part's note rows read by
//! General MIDI and by each preset as the fixture file says; every General MIDI drum note a
//! piece or *not on the kit*; a row changed changes exactly its hits; and each kit piece's pad,
//! and each pad's piece, carrying the same hits between the kit and the pads (FR-138, FR-153).
//!
//! ⛔ **A failing fixture is fixed in the map, never by editing the fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use wavelyne_score::drummap::{
    gm, note_of, pad_of, piece_of_pad, preset_target, DrumMap, KitPiece, Preset, Target,
};
use wavelyne_score::model::{PlayedNote, PPQ};
use wavelyne_score::padmap::{Layout, PADS};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Fixture {
    #[allow(dead_code)]
    about: String,
    /// Each note row's bar, sixteen steps, `x` a hit.
    hits: BTreeMap<String, String>,
    /// What General MIDI makes of each row: a piece's name, `notOnKit` or `bassline`.
    general_midi: BTreeMap<String, String>,
    /// Each preset's rows that differ from General MIDI's.
    presets: BTreeMap<String, BTreeMap<String, String>>,
}

fn fixture() -> Fixture {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/drummap/imported.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The fixture's hits as notes, in the file's order (by note, then step): ids 0, 1, 2 …
fn notes(fixture: &Fixture) -> Vec<PlayedNote> {
    let step = PPQ / 4;
    let mut out = Vec::new();
    for (note, bar) in &fixture.hits {
        let pitch: u8 = note.parse().unwrap();
        for (k, c) in bar.chars().enumerate() {
            if c == 'x' {
                let id = u32::try_from(out.len()).unwrap();
                let tick = u32::try_from(k).unwrap() * step;
                out.push(PlayedNote::new(id, tick, step, pitch, 90));
            }
        }
    }
    out
}

/// A value's serde name.
fn name<T: Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

fn label(target: Target) -> String {
    match target {
        Target::Piece(piece) => name(piece),
        Target::NotOnKit => "notOnKit".into(),
        Target::Bassline => "bassline".into(),
    }
}

const PRESETS: [Preset; 6] = [
    Preset::GeneralMidi,
    Preset::AbletonDrumRack,
    Preset::FlStudioFpc,
    Preset::LogicDrummer,
    Preset::Toontrack,
    Preset::AddictiveDrums,
];

/// The canonical General MIDI note of each piece, as the PRD's list gives them.
const CANONICAL: [(KitPiece, u8); 18] = [
    (KitPiece::Kick, 36),
    (KitPiece::Snare, 38),
    (KitPiece::CrossStick, 37),
    (KitPiece::Rimshot, 40),
    (KitPiece::HatClosed, 42),
    (KitPiece::HatOpen, 46),
    (KitPiece::HatPedal, 44),
    (KitPiece::Tom1, 50),
    (KitPiece::Tom2, 48),
    (KitPiece::Tom3, 45),
    (KitPiece::Tom4, 41),
    (KitPiece::CrashLeft, 49),
    (KitPiece::CrashRight, 57),
    (KitPiece::Ride, 51),
    (KitPiece::RideBell, 53),
    (KitPiece::China, 52),
    (KitPiece::Splash, 55),
    (KitPiece::Cowbell, 56),
];

#[test]
fn every_piece_has_its_canonical_general_midi_note() {
    assert_eq!(KitPiece::ALL.len(), CANONICAL.len());
    for (piece, note) in CANONICAL {
        assert!(KitPiece::ALL.contains(&piece));
        assert_eq!(note_of(piece), note, "{piece:?}");
        assert_eq!(gm(note), Target::Piece(piece), "{piece:?} back from {note}");
    }
}

#[test]
fn general_midi_and_each_preset_map_the_fixture_file_as_expected() {
    let fixture = fixture();
    let raw = notes(&fixture);
    assert_eq!(
        fixture.presets.len(),
        PRESETS.len(),
        "a row of changes for every preset"
    );
    for preset in PRESETS {
        let changes = &fixture.presets[&name(preset)];
        let want: BTreeMap<u8, String> = fixture
            .general_midi
            .iter()
            .map(|(note, piece)| {
                let piece = changes.get(note).unwrap_or(piece);
                (note.parse().unwrap(), piece.clone())
            })
            .collect();
        let map = DrumMap {
            preset,
            rows: BTreeMap::new(),
        };
        // The editor's rows: every note the file holds, its count and its piece.
        let found = map.rows_found(&raw);
        let got: BTreeMap<u8, String> = found.iter().map(|&(n, _, t)| (n, label(t))).collect();
        assert_eq!(got, want, "{preset:?}");
        for &(note, count, target) in &found {
            let bar = &fixture.hits[&note.to_string()];
            assert_eq!(
                count as usize,
                bar.matches('x').count(),
                "{preset:?} {note}"
            );
            assert_eq!(preset_target(preset, note), target, "{preset:?} {note}");
            assert_eq!(map.target(note), target);
        }
        // The kit plays each piece's own note; what is not on the kit is kept as it came. No
        // hit is lost: two rows on one piece at one moment are that piece's one hit.
        let played = map.apply(&raw);
        for r in &raw {
            assert!(
                played
                    .iter()
                    .any(|n| (n.start_tick, n.pitch) == (r.start_tick, map.plays(r.pitch))),
                "{preset:?}: {r:?} lost"
            );
        }
        for n in &played {
            let was = raw.iter().find(|r| r.id == n.id).unwrap();
            let want = match map.target(was.pitch) {
                Target::Piece(piece) => CANONICAL.iter().find(|(p, _)| *p == piece).unwrap().1,
                Target::NotOnKit | Target::Bassline => was.pitch,
            };
            assert_eq!(n.pitch, want, "{preset:?}: {was:?}");
            assert_eq!(
                (n.start_tick, n.len_ticks, n.vel),
                (was.start_tick, was.len_ticks, was.vel)
            );
        }
        assert!(
            played
                .windows(2)
                .all(|w| (w[0].start_tick, w[0].pitch) < (w[1].start_tick, w[1].pitch)),
            "{preset:?}: sorted by time, then pitch, a piece once a moment"
        );
    }
}

#[test]
fn every_general_midi_drum_note_is_a_piece_or_not_on_the_kit() {
    for note in 27..=87u8 {
        let target = gm(note);
        let on_kit = matches!(note, 34..=53 | 55..=57 | 59);
        assert_eq!(
            matches!(target, Target::Piece(_)),
            on_kit,
            "{note}: {target:?}"
        );
        assert_ne!(
            target,
            Target::Bassline,
            "{note}: General MIDI has no bassline"
        );
        for preset in PRESETS {
            // Every preset reads every drum note as something.
            let _ = preset_target(preset, note);
        }
    }
    // The clap is a rimshot alone (a layer of the snare beside one: the planner's); the
    // generator's ghost snare is the snare; its effects are not on the kit.
    assert_eq!(gm(39), Target::Piece(KitPiece::Rimshot));
    assert_eq!(gm(34), Target::Piece(KitPiece::Snare));
    for fx in [27, 28, 29] {
        assert_eq!(gm(fx), Target::NotOnKit);
    }
}

#[test]
fn a_row_changed_changes_exactly_its_hits() {
    let fixture = fixture();
    let raw = notes(&fixture);
    let before = DrumMap::default();
    for (note, target) in [
        (39, Target::Piece(KitPiece::Snare)),
        (38, Target::NotOnKit),
        (22, Target::Piece(KitPiece::HatClosed)),
        (35, Target::Bassline),
        (54, Target::Piece(KitPiece::Cowbell)),
    ] {
        let mut after = DrumMap::default();
        after.rows.insert(note, target);
        assert_eq!(after.target(note), target);
        for n in &after.apply(&raw) {
            let original = raw.iter().find(|r| r.id == n.id).unwrap();
            if original.pitch == note {
                let want = match target {
                    Target::Piece(piece) => note_of(piece),
                    Target::NotOnKit | Target::Bassline => note,
                };
                assert_eq!(n.pitch, want, "row {note}: {original:?}");
            } else {
                let was = PlayedNote {
                    pitch: before.plays(original.pitch),
                    ..original.clone()
                };
                assert_eq!(n, &was, "row {note} touched another row's hit");
            }
        }
        let rows = after.rows_found(&raw);
        assert!(rows.iter().any(|&(n, _, t)| n == note && t == target));
        assert!(rows
            .iter()
            .filter(|&&(n, _, _)| n != note)
            .all(|&(n, _, t)| t == before.target(n)));
    }
}

#[test]
fn a_map_saves_and_loads_as_it_was() {
    let mut map = DrumMap {
        preset: Preset::Toontrack,
        rows: BTreeMap::new(),
    };
    map.rows.insert(22, Target::Piece(KitPiece::HatOpen));
    map.rows.insert(54, Target::NotOnKit);
    map.rows.insert(24, Target::Bassline);
    let text = serde_json::to_string(&map).unwrap();
    assert_eq!(serde_json::from_str::<DrumMap>(&text).unwrap(), map);
    assert_eq!(DrumMap::default().preset, Preset::GeneralMidi);
    assert!(DrumMap::default().rows.is_empty());
}

#[test]
fn piece_to_pad_to_piece_gives_back_each_piece_with_a_pad_of_its_own_and_its_fold_otherwise() {
    for layout in [Layout::Default, Layout::Performance] {
        for piece in KitPiece::ALL {
            let pad = pad_of(piece, layout);
            assert!(pad < PADS, "{piece:?} in {layout:?}");
            let note = note_of(piece);
            let back = piece_of_pad(pad, layout);
            if layout.notes().contains(&note) {
                assert_eq!(back, piece, "{piece:?} has a pad of its own in {layout:?}");
            } else {
                let folded = layout
                    .fold(note)
                    .unwrap_or_else(|| panic!("{piece:?} folds onto a pad in {layout:?}"));
                assert_eq!(
                    Target::Piece(back),
                    gm(folded),
                    "{piece:?} plays on its fold's piece in {layout:?}"
                );
                assert_eq!(layout.pads_of(note).first(), Some(&pad));
            }
        }
        // And every pad is a piece.
        for pad in 0..PADS {
            let piece = piece_of_pad(pad, layout);
            assert_eq!(
                Target::Piece(piece),
                gm(layout.notes()[pad]),
                "pad {pad} in {layout:?}"
            );
        }
    }
    // A mirrored pair: the first of its pads.
    assert_eq!(pad_of(KitPiece::Kick, Layout::Performance), 1);
    assert_eq!(pad_of(KitPiece::HatClosed, Layout::Performance), 9);
    // The clap's pad is the rimshot's piece; the rimshot plays on the snare's pad there.
    assert_eq!(piece_of_pad(4, Layout::Performance), KitPiece::Rimshot);
    assert_eq!(pad_of(KitPiece::Rimshot, Layout::Performance), 5);
}

/// Two rows on one piece struck together (layered kicks, a Toontrack hat beside General
/// MIDI's) are one hit, the louder: the kit and the pads strike a piece once at a time.
#[test]
fn two_rows_on_one_piece_at_one_moment_are_one_hit() {
    let raw = vec![
        PlayedNote::new(1, 0, PPQ / 4, 35, 80),
        PlayedNote::new(2, 0, PPQ / 4, 36, 110),
        PlayedNote::new(3, PPQ, PPQ / 4, 36, 90),
    ];
    let notes = DrumMap::default().apply(&raw);
    let hits: Vec<(u32, u8, u8)> = notes
        .iter()
        .map(|n| (n.start_tick, n.pitch, n.vel))
        .collect();
    assert_eq!(hits, [(0, 36, 110), (PPQ, 36, 90)]);
}
