//! The kit planner's fixtures (roadmap TASK-203, PRD FR-149): grooves written from standard
//! drum pedagogy — a rock beat, a funk groove with ghost notes, a shuffle, a paradiddle fill, a
//! double-kick metal pattern and a brush swing pattern — each with the piece, the limb, the
//! technique and the stroke of every hit, and the hi-hat pedal's moves. All must pass exactly;
//! and over generated drums, no limb ever strikes again inside its limit, no limb strikes two
//! pieces at once, and every hit is played or listed.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the sweep over the *generator's own* drums (twelve
//! genres' loops) is a sweep over the drums of the ten songs built by hand
//! (`common::song_of`) as their stage plays them: no generator came into Wavelyne. The
//! seeded random drums below never came from the generator and are unchanged.
//!
//! A fixture (`tests/fixtures/kit/*.json`): its notes as bars, a character a step — `.` none,
//! `g` a ghost note (velocity 40), `x` a normal stroke (80), `X` an accent (120) — and, for
//! each set of options it is played with, every event as `step piece limb technique stroke`
//! (`RH`, `LH`, `RF`, `LF`; a layered note's pitch after a `+`) in the plan's order (by time,
//! then right hand, left hand, right foot, left foot), and the pedal's moves as `tick:open`.
//!
//! ⛔ **Written before the planner. A failing fixture is fixed in the planner, never by editing
//! the fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use wavelyne_score::drummap::{gm, KitPiece, Target};
use wavelyne_score::drums::{gm_drum_note, playable, FOOT_MIN_MS, HAND_MIN_MS, LANES};
use wavelyne_score::model::{ms_per_tick, PlayedNote, PPQ};
use wavelyne_score::sticking::kit::{
    plan, plan_given, Implement, KitOptions, KitPlan, KitStyle, Limb,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    bpm: f32,
    /// Steps in a bar: 16 for sixteenths, 12 for eighth-note triplets.
    steps: u32,
    /// Each note's bars, a step a character.
    hits: BTreeMap<String, String>,
    plays: Vec<Play>,
}

/// The fixture played with one set of options, and what the plan must be.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Play {
    options: KitOptions,
    implement: Implement,
    double_pedal: bool,
    events: Vec<String>,
    hats: Vec<String>,
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/kit");
    let mut out: Vec<(String, Fixture)> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let fixture = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, fixture)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

const fn step_ticks(fixture: &Fixture) -> u32 {
    PPQ * 4 / fixture.steps
}

/// The fixture's hits as notes, a step long each.
fn notes(fixture: &Fixture) -> Vec<PlayedNote> {
    let step = step_ticks(fixture);
    let bars: Vec<usize> = fixture.hits.values().map(|b| b.chars().count()).collect();
    assert!(
        bars.iter()
            .all(|&n| n == bars[0] && n.is_multiple_of(fixture.steps as usize)),
        "{}: whole bars, the same for every note",
        fixture.about
    );
    let mut out = Vec::new();
    for (note, bar) in &fixture.hits {
        let pitch: u8 = note.parse().unwrap();
        for (k, c) in bar.chars().enumerate() {
            let vel = match c {
                '.' => continue,
                'g' => 40,
                'x' => 80,
                'X' => 120,
                _ => panic!("{}: {c:?} in {note}'s bars", fixture.about),
            };
            out.push(PlayedNote::new(
                u32::try_from(out.len()).unwrap(),
                u32::try_from(k).unwrap() * step,
                step,
                pitch,
                vel,
            ));
        }
    }
    out.sort_by_key(|n| (n.start_tick, n.pitch));
    out
}

/// A value's serde name: `hatClosed`, `bow`, `full` …
fn name<T: Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

const fn limb(limb: Limb) -> &'static str {
    match limb {
        Limb::RightHand => "RH",
        Limb::LeftHand => "LH",
        Limb::RightFoot => "RF",
        Limb::LeftFoot => "LF",
    }
}

#[test]
fn every_fixture_is_played_as_a_drummer_plays_it() {
    let all = fixtures();
    assert!(all.len() >= 6, "the six fixtures");
    for (name_of, fixture) in &all {
        let step = step_ticks(fixture);
        let notes = notes(fixture);
        let pitch_of: BTreeMap<u32, u8> = notes.iter().map(|n| (n.id, n.pitch)).collect();
        assert!(!fixture.plays.is_empty(), "{name_of}");
        for play in &fixture.plays {
            let planned = plan(&notes, fixture.bpm, &play.options);
            let what = format!("{name_of} ({:?}): {}", play.options, fixture.about);
            assert!(
                planned.not_on_kit.is_empty() && planned.unplayable.is_empty(),
                "{what}: {planned:?}"
            );
            let got: Vec<String> = planned
                .events
                .iter()
                .map(|e| {
                    let mut line = format!(
                        "{} {} {} {} {}",
                        e.start_tick / step,
                        name(e.piece),
                        limb(e.limb),
                        name(e.technique),
                        name(e.stroke)
                    );
                    if !e.layered.is_empty() {
                        let layers: Vec<String> = e
                            .layered
                            .iter()
                            .map(|id| pitch_of[id].to_string())
                            .collect();
                        line.push_str(&format!(" +{}", layers.join(",")));
                    }
                    line
                })
                .collect();
            assert_eq!(got, play.events, "{what}");
            let hats: Vec<String> = planned
                .hats
                .iter()
                .map(|m| format!("{}:{}", m.tick, m.open))
                .collect();
            assert_eq!(hats, play.hats, "{what}: the hi-hat pedal");
            assert_eq!(planned.implement, play.implement, "{what}");
            assert_eq!(planned.double_pedal, play.double_pedal, "{what}");
        }
    }
}

/// What every plan must be, whatever the hits: each hit played or listed exactly once; no
/// limb two strokes at once, nor again inside its limit; the events in the plan's order; the
/// double pedal only where two kicks come closer than one foot can play them.
fn assert_sound(notes: &[PlayedNote], bpm: f32, options: &KitOptions, what: &str) -> KitPlan {
    let planned = plan(notes, bpm, options);
    let mut seen: Vec<u32> = planned
        .events
        .iter()
        .flat_map(|e| std::iter::once(e.note_id).chain(e.layered.iter().copied()))
        .chain(planned.not_on_kit.iter().copied())
        .chain(planned.unplayable.iter().copied())
        .collect();
    seen.sort_unstable();
    let mut ids: Vec<u32> = notes.iter().map(|n| n.id).collect();
    ids.sort_unstable();
    assert_eq!(seen, ids, "{what}: every hit played or listed, once");
    for id in &planned.not_on_kit {
        let n = notes.iter().find(|n| n.id == *id).unwrap();
        assert!(!matches!(gm(n.pitch), Target::Piece(_)), "{what}: {n:?}");
    }
    let ms = ms_per_tick(bpm);
    let mut last: BTreeMap<Limb, u32> = BTreeMap::new();
    for e in &planned.events {
        if let Some(&before) = last.get(&e.limb) {
            assert_ne!(before, e.start_tick, "{what}: {:?} twice at once", e.limb);
            let apart = f64::from(e.start_tick - before) * ms;
            let limit = match e.limb {
                Limb::RightHand | Limb::LeftHand => HAND_MIN_MS,
                Limb::RightFoot | Limb::LeftFoot => FOOT_MIN_MS,
            };
            assert!(
                apart >= limit - 1e-9,
                "{what}: {:?} again after {apart} ms",
                e.limb
            );
        }
        last.insert(e.limb, e.start_tick);
    }
    assert!(
        planned
            .events
            .windows(2)
            .all(|w| (w[0].start_tick, w[0].limb) < (w[1].start_tick, w[1].limb)),
        "{what}: the plan's order"
    );
    let hat_foot = if options.left_handed {
        Limb::RightFoot
    } else {
        Limb::LeftFoot
    };
    let second_kicks = planned
        .events
        .iter()
        .any(|e| e.limb == hat_foot && e.piece == KitPiece::Kick);
    assert_eq!(planned.double_pedal, second_kicks, "{what}");
    if planned.double_pedal {
        let kicks: Vec<u32> = notes
            .iter()
            .filter(|n| gm(n.pitch) == Target::Piece(KitPiece::Kick))
            .map(|n| n.start_tick)
            .collect();
        assert!(
            kicks
                .windows(2)
                .any(|w| w[0] != w[1] && f64::from(w[1] - w[0]) * ms < FOOT_MIN_MS),
            "{what}: a double pedal with no kicks too fast for one foot"
        );
    }
    assert!(planned.hats.windows(2).all(|w| w[0].tick <= w[1].tick));
    assert!(planned.hats.iter().all(|m| (0.0..=1.0).contains(&m.open)));
    planned
}

/// A small fixed generator: the same "random" drums on every run.
fn lcg(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed >> 33
}

/// The options a round plays with, from its seed: every combination in turn.
fn options_of(round: u64) -> KitOptions {
    let style = [
        KitStyle::Standard,
        KitStyle::Driving,
        KitStyle::Soft,
        KitStyle::Jazz,
    ][(round % 4) as usize];
    let implement = [
        None,
        Some(Implement::Sticks),
        Some(Implement::Rods),
        Some(Implement::Brushes),
    ][((round / 4) % 4) as usize];
    KitOptions {
        left_handed: (round / 16) % 2 == 1,
        open_handed: (round / 32) % 2 == 1,
        implement,
        style,
    }
}

#[test]
fn over_generated_drums_every_limb_keeps_its_limit_and_every_hit_is_played_or_listed() {
    let mut seed = 0x0d12_u64;
    // The generator's notes, and the kit's General MIDI notes it never writes.
    let mut pool: Vec<u8> = LANES.iter().map(|&l| gm_drum_note(l)).collect();
    pool.extend([37, 39, 48, 52, 55, 57, 59]);
    for round in 0..256u64 {
        let bpm = 60.0 + (lcg(&mut seed) % 150) as f32;
        // Sixteenths, or thirty-seconds every fourth round.
        let step = if round % 4 == 3 { PPQ / 8 } else { PPQ / 4 };
        let mut notes = Vec::new();
        for k in 0..64u32 {
            for _ in 0..(lcg(&mut seed) % 4) {
                let pitch = pool[(lcg(&mut seed) as usize) % pool.len()];
                notes.push(PlayedNote::new(
                    u32::try_from(notes.len()).unwrap(),
                    k * step,
                    step,
                    pitch,
                    1 + u8::try_from(lcg(&mut seed) % 127).unwrap(),
                ));
            }
        }
        notes.sort_by_key(|n| (n.start_tick, n.pitch));
        notes.dedup_by(|b, a| a.start_tick == b.start_tick && a.pitch == b.pitch);
        let options = options_of(round);
        let what = format!("round {round} at {bpm} BPM, {options:?}");
        assert_sound(&notes, bpm, &options, &what);
        // Playable drums are always played whole on the kit, with no double pedal.
        let kept = playable(&notes, bpm);
        let planned = assert_sound(&kept, bpm, &options, &format!("{what}, Playable"));
        assert!(
            planned.unplayable.is_empty() && !planned.double_pedal,
            "{what}: Playable drums unplayable on the kit: {:?}",
            planned.unplayable
        );
    }
}

/// ▶ Was `the_generator_s_own_drums_are_played_or_listed_and_playable_drums_played_whole`,
/// over the generator's loops; over the songs built by hand now (TASK-315), the same rules.
#[test]
fn a_songs_drums_are_played_or_listed_and_playable_drums_played_whole() {
    let mut with_drums = 0;
    for (i, id) in common::SONG_CLASSICS.iter().enumerate() {
        let doc = common::song_of(id);
        let a = doc
            .stage_as(None, wavelyne_score::model::Voicing::Raw)
            .unwrap_or_else(|| panic!("{id}: no bars"));
        let Some(drums) = &a.drums else {
            continue;
        };
        with_drums += 1;
        let options = options_of(i as u64);
        assert_sound(&drums.notes, a.bpm, &options, id);
        let kept = playable(&drums.notes, a.bpm);
        let planned = assert_sound(&kept, a.bpm, &options, &format!("{id}, Playable"));
        assert!(
            planned.unplayable.is_empty(),
            "{id}: {:?}",
            planned.unplayable
        );
    }
    assert!(with_drums >= 4, "{with_drums} songs with drums");
}

#[test]
fn a_lessons_sticking_is_kept() {
    // The double-stroke roll on the snare, RRLL, as a lesson writes it: left to itself the
    // planner would play these eighth notes hand to hand.
    let notes: Vec<PlayedNote> = (0..8u32)
        .map(|k| PlayedNote::new(k, k * PPQ / 2, PPQ / 2, 38, 80))
        .collect();
    let given: BTreeMap<u32, Limb> = notes
        .iter()
        .map(|n| {
            let hand = if n.id % 4 < 2 {
                Limb::RightHand
            } else {
                Limb::LeftHand
            };
            (n.id, hand)
        })
        .collect();
    let alone: Vec<Limb> = plan(&notes, 90.0, &KitOptions::default())
        .events
        .iter()
        .map(|e| e.limb)
        .collect();
    assert_ne!(alone, given.values().copied().collect::<Vec<_>>());
    let planned = plan_given(&notes, 90.0, &KitOptions::default(), &given);
    let hands: Vec<Limb> = planned.events.iter().map(|e| e.limb).collect();
    let want: Vec<Limb> = notes.iter().map(|n| given[&n.id]).collect();
    assert_eq!(hands, want);
}
