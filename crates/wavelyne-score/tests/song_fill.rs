//! Filling cells (PRD FR-114; roadmap TASK-282): the loop on stage sent to a section, a `.mid`
//! split into a section's clips or read as a whole song, and a take played into a cell —
//! quantised when asked — each the section's own clip, every one notes.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** Handscore's loop was boom-bap's at seed 7 and its
//! empty song that style's generated song, cleared. No generator came into Wavelyne, so the
//! loop is built by hand (Ode to Joy's first four bars, with a root bassline) and the song is
//! `common::song`, cleared the same way. The fills and their promises are unchanged.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use engine::pattern::{Part as EnginePart, Section, SectionKind};
use wavelyne_score::classics;
use wavelyne_score::edit::NewNote;
use wavelyne_score::model::{bar_ticks, Arrangement, Origin, PartKind, Voicing};
use wavelyne_score::smf;
use wavelyne_score::song::fill::{
    from_loop, from_midi, place, quantise, song_from_midi, take_clip,
};
use wavelyne_score::song::SongDoc;

/// A four-bar loop built by hand, as the stage plays it: Ode to Joy's first four bars — its
/// chords, its melody and a root bassline (`common::classic_with_bass`) — the producer's own.
fn the_loop() -> Arrangement {
    let mut a = common::classic_with_bass("ode-to-joy");
    a.origin = Origin::Hand;
    a.bars = 4;
    a.loop_ticks = 4 * bar_ticks(a.time_sig);
    for part in &mut a.parts {
        part.notes.retain(|n| n.start_tick < a.loop_ticks);
        for n in &mut part.notes {
            n.len_ticks = n.len_ticks.min(a.loop_ticks - n.start_tick);
        }
    }
    a
}

/// A song built by hand: two empty verses of 8 bars, in the loop's tempo, metre and key, in
/// Raw voicing.
///
/// ⚠ **Raw, so a count of notes on stage is a count of what the clips hold** (TASK-315): the
/// pianist's Playable voicing thins this loop's chords under its melody and bass (16 of the 24
/// an 8-bar section plays), where Handscore's generated loop happened to need no thinning.
fn hand_song() -> SongDoc {
    let mut doc = common::song();
    doc.origin = Origin::Hand;
    doc.voicing = Voicing::Raw;
    doc.song.patterns.clear();
    let verse = |start_bar| Section {
        kind: SectionKind::Verse,
        start_bar,
        bars: 8,
        patterns: Default::default(),
        drop_out_beats: 0,
        decay: false,
        markers: Vec::new(),
    };
    doc.song.sections = vec![verse(0), verse(8)];
    doc
}

fn notes_in(doc: &SongDoc, kind: PartKind, from_bar: u32, to_bar: u32) -> usize {
    let a = doc.stage(None).unwrap();
    let bar = bar_ticks(a.time_sig);
    a.parts
        .iter()
        .filter(|p| p.kind == kind)
        .flat_map(|p| &p.notes)
        .filter(|n| n.start_tick >= from_bar * bar && n.start_tick < to_bar * bar)
        .count()
}

#[test]
fn the_loop_sent_to_a_section_plays_there_and_only_there() {
    let lp = the_loop();
    let clips = from_loop(&lp).unwrap();
    assert_eq!(clips.len(), lp.parts.len());
    let doc = place(&hand_song(), 1, clips, "loop").unwrap();
    assert!(doc.is_sound());
    let chords = lp
        .parts
        .iter()
        .find(|p| p.kind == PartKind::Chords)
        .unwrap()
        .notes
        .len();
    // An 8-bar section plays the 4-bar loop twice; the first verse stays empty.
    assert_eq!(notes_in(&doc, PartKind::Chords, 8, 16), chords * 2);
    assert_eq!(notes_in(&doc, PartKind::Chords, 0, 8), 0);
    // Each fill is the section's own: filling the other verse makes clips of its own.
    let both = place(&doc, 0, from_loop(&lp).unwrap(), "loop").unwrap();
    assert_ne!(
        both.song.sections[0].patterns[&EnginePart::Chords],
        both.song.sections[1].patterns[&EnginePart::Chords]
    );
}

#[test]
fn a_classic_is_never_sent_to_a_section() {
    let classic = classics::all().first().unwrap().arrangement();
    assert!(from_loop(&classic).is_err());
}

#[test]
fn a_mid_lands_in_its_section_or_comes_in_as_a_whole_song() {
    let lp = the_loop();
    let bytes = smf::song_to_smf(&lp, "loop", |k| format!("{k:?}"));
    let clips = from_midi(&bytes, "file").unwrap();
    let parts: Vec<EnginePart> = clips.iter().map(|(p, _)| *p).collect();
    assert!(parts.contains(&EnginePart::Melody), "{parts:?}");
    let doc = place(&hand_song(), 0, clips, "midi").unwrap();
    assert!(notes_in(&doc, PartKind::Melody, 0, 8) > 0);
    assert_eq!(notes_in(&doc, PartKind::Melody, 8, 16), 0);

    let song = song_from_midi(&bytes, "loop.mid").unwrap();
    assert!(song.is_sound());
    assert!(!song.song.sections.is_empty());
    assert!(song
        .song
        .sections
        .iter()
        .all(|s| s.kind == SectionKind::Verse));
    assert_eq!(
        song.origin,
        Origin::ImportedMidi {
            file_name: "loop.mid".into(),
            check: None,
        }
    );
    assert!(from_midi(b"not a midi file", "x").is_err());
}

#[test]
fn a_take_lands_in_its_cell_folded_to_the_section_and_quantised_when_asked() {
    let doc = hand_song();
    let bar = doc.song.ticks_per_bar();
    let note = |start_tick, len_ticks| NewNote {
        start_tick,
        len_ticks,
        pitch: 64,
        vel: 90,
    };
    // Played over the second verse (bars 8–16), one note before it and one after.
    let played = [
        note(8 * bar + 13, 470),
        note(8 * bar + 950, 100),
        note(3 * bar, 480),
        note(16 * bar + 10, 480),
    ];
    let (part, clip) = take_clip(&doc, 1, PartKind::Melody, &played, Some(240)).unwrap();
    assert_eq!(part, EnginePart::Melody);
    let starts: Vec<(u32, u32)> = clip
        .lanes
        .iter()
        .flat_map(|l| &l.notes)
        .map(|n| (n.start_tick, n.len_ticks))
        .collect();
    assert_eq!(starts, [(0, 480), (960, 240)]);
    let doc = place(&doc, 1, vec![(part, clip)], "take").unwrap();
    assert_eq!(notes_in(&doc, PartKind::Melody, 8, 16), 2);
    assert!(take_clip(&doc, 0, PartKind::Melody, &played[3..4], None).is_err());

    let mut loose = [note(13, 470), note(611, 5)];
    quantise(&mut loose, 240);
    assert_eq!(
        loose.map(|n| (n.start_tick, n.len_ticks)),
        [(0, 480), (720, 240)]
    );
}

/// ⚠ A clip in another metre is measured again in the song's bar (core review, 4C): a 4/4
/// clip of 4 bars in a 6/8 song is 16 quarters, six bars of 6/8 — never cut to four.
#[test]
fn a_clip_in_another_metre_is_measured_in_the_songs_bar() {
    let mut doc = hand_song();
    (doc.song.time_sig_num, doc.song.time_sig_den) = (6, 8);
    let loop_ = the_loop();
    let clips = from_loop(&loop_).unwrap();
    let four = clips[0].1.clone();
    assert_eq!((four.time_sig_num, four.time_sig_den, four.bars), (4, 4, 4));
    let filled = place(&doc, 0, clips, "loop").unwrap();
    let id = &filled.song.sections[0]
        .patterns
        .values()
        .next()
        .unwrap()
        .pattern_id;
    let placed = &filled.song.patterns[id];
    assert_eq!((placed.time_sig_num, placed.time_sig_den), (6, 8));
    assert_eq!(placed.bars, 6, "16 quarters in bars of three");
    let end = placed.end_tick();
    assert!(end <= u32::from(placed.bars) * filled.song.ticks_per_bar());
}

/// A take into a section past 128 bars keeps what its clip plays: nothing past bar 128.
#[test]
fn a_take_keeps_only_what_its_clip_plays() {
    let mut doc = hand_song();
    doc.song.sections[0].bars = 200;
    doc.song.sections[1].start_bar = 200;
    let bar = doc.song.ticks_per_bar();
    let note = |start_tick| NewNote {
        start_tick,
        len_ticks: 480,
        pitch: 60,
        vel: 100,
    };
    let (_, clip) =
        take_clip(&doc, 0, PartKind::Melody, &[note(0), note(150 * bar)], None).unwrap();
    assert_eq!(clip.bars, 128);
    let notes: Vec<_> = clip.lanes.iter().flat_map(|l| l.notes.iter()).collect();
    assert_eq!(notes.len(), 1, "the note at bar 151 is past the clip");
}
