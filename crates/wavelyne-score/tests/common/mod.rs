//! ⛔ **Every dependency this crate's test binaries link, acknowledged once** —
//! the pattern of `src-tauri/tests/common/mod.rs`, which says it at length —
//! and **the material the tests play, built by hand**.
//!
//! `[workspace.lints.rust] unused_crate_dependencies = "warn"` and clippy's
//! `-D warnings` make a test crate that links a dependency it never names a
//! build failure, and an integration test links the package's whole list.
//! Handscore's crate had no such lint (Phase M1, TASK-315). ▶ The lint is
//! per crate, so naming each here — in a module every test file declares —
//! satisfies it for every binary, and **a dependency added to `Cargo.toml` is
//! added here, once**.
//!
//! ⚠ `tests/common/mod.rs`, not `tests/common.rs`: cargo makes every `.rs` file
//! directly in `tests/` a test binary of its own.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only; these are
// helpers no shipped code calls.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use engine as _;
use freally_library as _;
use include_dir as _;
use midly as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use toml as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_listensynth as _;
use wavelyne_score as _;

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ **The material the tests play, built by hand** (Phase M1, TASK-315).
//
// Handscore's tests drew their songs and loops from its generator — `four`,
// `song::generate` — over MIDI Master's style dataset. Neither came into
// Wavelyne (owner, 2026-10-28: no generator is built in, and no dataset is
// synced), so a test that needs *a real song* to check a planner, an edit, a
// fill, a lesson target or the grade takes one of these instead: the classics'
// own notes, laid out as a song by the rules a song built by hand on the Song
// view follows. Nothing here is a chance: the same call is the same song.
// ─────────────────────────────────────────────────────────────────────────────

use std::collections::BTreeMap;

use engine::pattern::{
    Lane, LaneTrack, Part as SongPart, Pattern, PatternRef, Section, SectionKind, Song,
};
use wavelyne_score::classics;
use wavelyne_score::model::{
    bar_ticks, Arrangement, Origin, Part, PartKind, PlayedNote, Voicing, PPQ,
};
use wavelyne_score::song::{chords_of, SongDoc};

/// The classics the song tests are built from: in 4/4, eight bars or more.
pub const SONG_CLASSICS: [&str; 10] = [
    "ode-to-joy",
    "jingle-bells",
    "deck-the-halls",
    "red-river-valley",
    "america-the-beautiful",
    "auld-lang-syne",
    "danny-boy-londonderry-air",
    "good-king-wenceslas",
    "michael-row-the-boat-ashore",
    "swing-low-sweet-chariot",
];

/// A bassline under `a`'s chords: each chord's root, from its onset to its end, in the
/// octave from C2 — the plainest line a bass player reads off a chord chart.
pub fn root_bass(a: &Arrangement) -> Part {
    let plan = a
        .parts
        .iter()
        .find(|p| p.kind == PartKind::Chords)
        .map_or_else(Vec::new, |p| chords_of(&p.notes));
    let notes = plan
        .iter()
        .enumerate()
        .map(|(i, c)| PlayedNote::new(i as u32, c.start_tick, c.len_ticks, 36 + c.root % 12, 84))
        .collect();
    Part::new(PartKind::Bass, notes)
}

/// Classic `id`'s loop with [`root_bass`] under it: three parts, as a song's stage holds them.
pub fn classic_with_bass(id: &str) -> Arrangement {
    let mut a = classics::by_id(id).expect("a classic").arrangement();
    let bass = root_bass(&a);
    a.parts.push(bass);
    wavelyne_score::parts::number(&mut a);
    a
}

/// `notes` from `from` to `to` (ticks), moved to start at 0 and cut at `to`.
fn window(notes: &[PlayedNote], from: u32, to: u32) -> Vec<PlayedNote> {
    notes
        .iter()
        .filter(|n| n.start_tick >= from && n.start_tick < to)
        .map(|n| PlayedNote {
            start_tick: n.start_tick - from,
            len_ticks: n.len_ticks.min(to - n.start_tick).max(1),
            ..n.clone()
        })
        .collect()
}

/// A clip of the engine's, `id`, of `part`, `bars` long in `song`'s key, tempo and metre.
pub fn clip(song: &Song, id: &str, part: SongPart, bars: u16, lanes: Vec<LaneTrack>) -> Pattern {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "part": part,
        "artistId": song.artist_id,
        "seed": song.seed.to_string(),
        "songSeed": song.seed.to_string(),
        "bars": bars,
        "bpm": song.bpm,
        "timeSigNum": song.time_sig_num,
        "timeSigDen": song.time_sig_den,
        "keyRoot": song.key_root,
        "scale": song.scale,
        "lanes": lanes,
        "ppq": song.ppq,
    }))
    .expect("a clip reads as the engine's pattern")
}

/// One lane of `notes`, as the engine writes it.
pub fn lane(lane: Lane, notes: &[PlayedNote]) -> LaneTrack {
    LaneTrack {
        lane,
        notes: notes.iter().map(PlayedNote::to_engine).collect(),
    }
}

/// A rock beat `bars` long in 4/4: the kick on one and three, the snare on two and four,
/// closed hats on the eighths — and, for a hook, a crash on every bar's one.
pub fn beat(bars: u16, hook: bool) -> Vec<LaneTrack> {
    let (beat, eighth) = (PPQ, PPQ / 2);
    let hit = |at: u32, vel: u8| PlayedNote::new(0, at, eighth / 2, 36, vel);
    let mut kick = Vec::new();
    let mut snare = Vec::new();
    let mut hats = Vec::new();
    let mut crash = Vec::new();
    for bar in 0..u32::from(bars) {
        let at = bar * 4 * beat;
        kick.extend([hit(at, 100), hit(at + 2 * beat, 92)]);
        snare.extend([hit(at + beat, 96), hit(at + 3 * beat, 96)]);
        hats.extend((0..8).map(|e| hit(at + e * eighth, if e % 2 == 0 { 78 } else { 60 })));
        if hook {
            crash.push(hit(at, 104));
        }
    }
    let mut lanes = vec![
        lane(Lane::Kick, &kick),
        lane(Lane::Snare, &snare),
        lane(Lane::ClosedHat, &hats),
    ];
    if hook {
        lanes.push(lane(Lane::Crash, &crash));
    }
    lanes
}

/// A whole song built by hand from classic `id` (4/4, eight bars or more): its first half
/// the verse and its second the hook, each its chords, its melody, [`root_bass`] and a
/// [`beat`]; in the form intro (the verse's chords), verse, hook, verse, hook, bridge (the
/// verse's chords and drums), hook, outro (the hook's chords) — every verse sharing the
/// verse's clips and every hook the hook's, as a song's repeats do. `Origin::Hand`.
pub fn song_of(id: &str) -> SongDoc {
    let c = classics::by_id(id).expect("a classic");
    assert_eq!(c.time_sig, (4, 4), "{id}: the songs are built in 4/4");
    let a = c.arrangement();
    let bar = bar_ticks(a.time_sig);
    let half = a.bars / 2;
    let mut song = Song {
        id: format!("{id}-song"),
        artist_id: String::new(),
        seed: 1,
        bpm: a.bpm,
        key_root: a.key_root,
        scale: a.scale,
        sections: Vec::new(),
        time_sig_num: 4,
        time_sig_den: 4,
        patterns: BTreeMap::new(),
        ppq: PPQ,
    };
    let part = |kind: PartKind| {
        a.parts
            .iter()
            .find(|p| p.kind == kind)
            .map_or(&[][..], |p| &p.notes[..])
    };
    let bass = root_bass(&a);
    for (name, from) in [("verse", 0u32), ("hook", u32::from(half) * bar)] {
        let to = from + u32::from(half) * bar;
        let clips = [
            (
                SongPart::Chords,
                vec![lane(
                    Lane::Chords,
                    &window(part(PartKind::Chords), from, to),
                )],
            ),
            (
                SongPart::Melody,
                vec![lane(
                    Lane::Melody,
                    &window(part(PartKind::Melody), from, to),
                )],
            ),
            (
                SongPart::Bass,
                vec![lane(Lane::Bass, &window(&bass.notes, from, to))],
            ),
            (SongPart::Drums, beat(half, name == "hook")),
        ];
        for (p, lanes) in clips {
            let id = format!("{name}-{p:?}").to_lowercase();
            let pattern = clip(&song, &id, p, half, lanes);
            song.patterns.insert(id, pattern);
        }
    }
    let all = [
        SongPart::Chords,
        SongPart::Melody,
        SongPart::Bass,
        SongPart::Drums,
    ];
    let form: [(SectionKind, &str, &[SongPart]); 8] = [
        (SectionKind::Intro, "verse", &[SongPart::Chords]),
        (SectionKind::Verse, "verse", &all),
        (SectionKind::Hook, "hook", &all),
        (SectionKind::Verse, "verse", &all),
        (SectionKind::Hook, "hook", &all),
        (
            SectionKind::Bridge,
            "verse",
            &[SongPart::Chords, SongPart::Drums],
        ),
        (SectionKind::Hook, "hook", &all),
        (SectionKind::Outro, "hook", &[SongPart::Chords]),
    ];
    let mut start_bar = 0;
    for (kind, name, parts) in form {
        let patterns = parts
            .iter()
            .map(|&p| {
                let reference = PatternRef {
                    pattern_id: format!("{name}-{p:?}").to_lowercase(),
                    bars: None,
                    fade: None,
                };
                (p, reference)
            })
            .collect();
        song.sections.push(Section {
            kind,
            start_bar,
            bars: half,
            patterns,
            drop_out_beats: 0,
            decay: false,
            markers: Vec::new(),
        });
        start_bar += u32::from(half);
    }
    let doc = SongDoc {
        song,
        origin: Origin::Hand,
        voicing: Voicing::Playable,
        words: None,
        title: None,
        versions: None,
    };
    doc.check()
        .unwrap_or_else(|e| panic!("{id}: the song built by hand: {e}"));
    doc
}

/// The song the tests reach for when any real song will do: [`song_of`] Ode to Joy.
pub fn song() -> SongDoc {
    song_of("ode-to-joy")
}
