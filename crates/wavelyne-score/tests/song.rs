//! The song document (PRD FR-111; roadmap TASK-279): a song plays on stage — every repeat a
//! note of its own, the 808 as the bassline where it is one, each strip's mix kept — and a song
//! past the shared guards or the stage's bounds is refused, never trimmed.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** Handscore's songs here were boom-bap's and trap's,
//! generated. No generator came into Wavelyne, so the songs are built by hand
//! (`common::song`), and the 808 bassline is written on the drums' sub lane by hand
//! ([`with_808`]). Eight tests left with what they tested, none of which came: a style's song
//! the same byte for byte at one seed; the style's forms; a section re-rolled with its chords
//! locked; a section built by hand then generated, and generated again in another style;
//! the whole song's Dreams; and the page's two mocks of a generated song (`ipc-song.json`,
//! `ipc-craft.json` — Handscore's page, which comes in Phase M2).

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeSet;

use engine::pattern::{Lane, Part as EnginePart, Section, SectionKind};
use wavelyne_score::model::{Arrangement, Origin, PartKind};
use wavelyne_score::parts::BASSLINE_808;
use wavelyne_score::song::{SongDoc, MAX_BARS};

fn stage(doc: &SongDoc) -> Arrangement {
    doc.stage(None).expect("the song has bars")
}

/// `doc` with its 808 as the bassline, as a trap song's is: every Bass row gone, and each
/// bass clip's notes on its section's drums clip's sub lane instead.
fn with_808(mut doc: SongDoc) -> SongDoc {
    for name in ["verse", "hook"] {
        let notes: Vec<_> = doc.song.patterns[&format!("{name}-bass")].lanes[0]
            .notes
            .clone();
        let drums = doc.song.patterns.get_mut(&format!("{name}-drums")).unwrap();
        drums.lanes.push(engine::pattern::LaneTrack {
            lane: Lane::Sub,
            notes,
        });
    }
    for section in &mut doc.song.sections {
        section.patterns.remove(&EnginePart::Bass);
    }
    doc.song.patterns.retain(|id, _| !id.ends_with("-bass"));
    doc.check().unwrap();
    doc
}

#[test]
fn a_song_plays_on_stage_every_repeat_a_note_of_its_own() {
    for style in &common::SONG_CLASSICS[..2] {
        let doc = common::song_of(style);
        assert!(doc.is_sound(), "{style}: {:?}", doc.check());
        let a = stage(&doc);
        assert!(a.is_sound(), "{style}");
        assert_eq!(u32::from(a.bars), doc.song.total_bars(), "{style}");
        assert!(a.parts.len() >= 3, "{style}: {:?}", a.parts.len());
        let ids: Vec<u32> = a
            .parts
            .iter()
            .flat_map(|p| p.notes.iter().map(|n| n.id))
            .collect();
        let unique: BTreeSet<u32> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{style}: every note its own id");
        // Two sections sharing one clip sound it twice, as two sets of notes.
        let sections = &doc.song.sections;
        let shared = sections.iter().enumerate().find_map(|(i, s)| {
            sections[i + 1..]
                .iter()
                .find(|t| t.patterns == s.patterns && !s.patterns.is_empty())
                .map(|t| (s.start_bar, t.start_bar))
        });
        let (first, again) = shared.expect("the song repeats a section");
        let bar = doc.song.ticks_per_bar();
        let at = |start: u32| {
            a.parts
                .iter()
                .flat_map(|p| &p.notes)
                .filter(|n| n.start_tick / bar == start)
                .count()
        };
        assert!(at(first) > 0 && at(again) > 0, "{style}");
    }
}

#[test]
fn an_808_bassline_is_the_songs_bass_row_and_says_so() {
    let bass = |doc: SongDoc| {
        stage(&doc)
            .parts
            .into_iter()
            .find(|p| p.kind == PartKind::Bass)
            .expect("a bassline")
    };
    assert_eq!(
        bass(with_808(common::song())).label.as_deref(),
        Some(BASSLINE_808)
    );
    assert_eq!(bass(common::song()).label, None);
}

#[test]
fn each_strip_keeps_its_mix_on_the_songs_stage() {
    let doc = common::song();
    let mut mix = stage(&doc);
    let melody = mix
        .parts
        .iter_mut()
        .find(|p| p.kind == PartKind::Melody)
        .unwrap();
    melody.level = -12.0;
    melody.pan = -1.0;
    melody.muted = true;
    let a = doc.stage(Some(&mix)).unwrap();
    let melody = a.parts.iter().find(|p| p.kind == PartKind::Melody).unwrap();
    assert_eq!(
        (melody.level, melody.pan, melody.muted),
        (-12.0, -1.0, true)
    );
}

#[test]
fn a_blank_song_is_sound_and_has_nothing_to_play() {
    let mut doc = common::song();
    doc.song.sections.clear();
    doc.song.patterns.clear();
    doc.origin = Origin::Hand;
    assert!(doc.is_sound(), "{:?}", doc.check());
    assert!(doc.stage(None).is_none());
}

#[test]
fn a_song_past_the_guards_or_the_stages_bounds_is_refused() {
    let base = common::song();
    let refused = |change: &dyn Fn(&mut SongDoc), why: &str| {
        let mut doc = base.clone();
        change(&mut doc);
        assert!(doc.check().is_err(), "{why} should be refused");
    };
    refused(
        &|d| {
            let first = d.song.sections[0].clone();
            d.song.sections.resize(65, first);
        },
        "65 sections",
    );
    refused(&|d| d.song.sections[0].bars = 4097, "a 4,097-bar section");
    refused(
        &|d| {
            let reference = d.song.sections[0].patterns.values_mut().next().unwrap();
            reference.pattern_id = "nothing".into();
        },
        "a clip id that names nothing",
    );
    refused(
        &|d| {
            let last = d.song.sections.last_mut().unwrap();
            last.start_bar = MAX_BARS;
        },
        "a song past the stage's bars",
    );
    refused(&|d| d.song.bpm = 10.0, "10 BPM");
    refused(&|d| d.song.ppq = 480, "another PPQ");
    assert!(base.is_sound());
}

#[test]
fn a_song_round_trips_through_its_json() {
    let doc = common::song();
    let json = serde_json::to_string(&doc).unwrap();
    let back: SongDoc = serde_json::from_str(&json).unwrap();
    assert_eq!(back, doc);
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
}

/// A section's header dragged (PRD FR-118; roadmap TASK-286): each section alone is the song's
/// stage cut at its span and rebased to bar 1, at its own length — every note of the song in
/// exactly one section's drag — and the song's markers name each section where it starts.
#[test]
fn a_section_dragged_alone_is_the_song_cut_at_its_span() {
    let doc = common::song();
    let whole = stage(&doc);
    let bar = doc.song.ticks_per_bar();
    let mut dragged = 0;
    for (i, section) in doc.song.sections.iter().enumerate() {
        let Some(a) = doc.section_stage(i, None) else {
            continue;
        };
        let from = section.start_bar * bar;
        let len = u32::from(section.bars) * bar;
        assert_eq!((a.bars, a.loop_ticks), (section.bars, len), "section {i}");
        for part in &a.parts {
            let song_part = whole.parts.iter().find(|p| p.kind == part.kind).unwrap();
            let want: Vec<_> = song_part
                .notes
                .iter()
                .filter(|n| n.start_tick >= from && n.start_tick < from + len)
                .map(|n| (n.start_tick - from, n.pitch, n.vel))
                .collect();
            let got: Vec<_> = part
                .notes
                .iter()
                .map(|n| (n.start_tick, n.pitch, n.vel))
                .collect();
            assert_eq!(got, want, "section {i} {:?}", part.kind);
            assert!(part.notes.iter().all(|n| n.start_tick + n.len_ticks <= len));
            dragged += got.len();
        }
        assert!(a.is_sound(), "section {i}");
    }
    let notes: usize = whole.parts.iter().map(|p| p.notes.len()).sum();
    assert_eq!(
        dragged, notes,
        "every note in one section's drag, none in two"
    );
    assert!(doc.section_stage(doc.song.sections.len(), None).is_none());

    let markers = doc.markers();
    assert_eq!(markers.len(), doc.song.sections.len());
    for ((tick, name), section) in markers.iter().zip(&doc.song.sections) {
        assert_eq!(*tick, section.start_bar * bar);
        assert!(!name.is_empty());
    }
    assert_eq!(markers[0].0, 0);
}

/// ⚠ The 808 row where only some sections have a Bass clip: a song whose 808 is its bassline,
/// with a bassline laid in one section, keeps its 808 everywhere else (core review, 4C).
#[test]
fn a_bass_clip_in_one_section_leaves_the_808_in_the_others() {
    use wavelyne_score::song::fill::{from_loop, place};

    let doc = with_808(common::song());
    let bar = doc.song.ticks_per_bar();
    let bass_in = |doc: &SongDoc, i: usize| {
        let section = &doc.song.sections[i];
        let (from, to) = (
            section.start_bar * bar,
            (section.start_bar + u32::from(section.bars)) * bar,
        );
        stage(doc)
            .parts
            .iter()
            .find(|p| p.kind == PartKind::Bass)
            .map_or(0, |p| {
                p.notes
                    .iter()
                    .filter(|n| n.start_tick >= from && n.start_tick < to)
                    .count()
            })
    };
    let with_808: Vec<usize> = (1..doc.song.sections.len())
        .filter(|&i| bass_in(&doc, i) > 0)
        .collect();
    assert!(
        !with_808.is_empty(),
        "the 808 plays somewhere past the first section"
    );
    let mut lp = common::classic_with_bass("ode-to-joy");
    lp.origin = Origin::Hand;
    let bass: Vec<_> = from_loop(&lp)
        .unwrap()
        .into_iter()
        .filter(|(part, _)| *part == EnginePart::Bass)
        .collect();
    let filled = place(&doc, 0, bass, "loop").unwrap();
    assert!(bass_in(&filled, 0) > 0);
    for i in with_808 {
        assert_eq!(
            bass_in(&filled, i),
            bass_in(&doc, i),
            "section {i} keeps its 808"
        );
    }
    let row = stage(&filled)
        .parts
        .into_iter()
        .find(|p| p.kind == PartKind::Bass)
        .unwrap();
    assert_eq!(row.label, None, "a Bass clip of its own: not only the 808");
}

/// ⛔ A project past the stage's bound is refused before its parts are voiced (security
/// review, 4C): a 1,024-bar verse looping one bar of 976 melody and 976 counter notes (just
/// under the engine's two million events) would hold the pianist for hours; it is refused at
/// once.
#[test]
fn a_song_whose_part_is_past_the_stages_bound_is_refused_before_it_is_voiced() {
    use engine::pattern::{Lane, LaneTrack, Note};
    let mut doc = common::song();
    doc.voicing = wavelyne_score::model::Voicing::Playable;
    let template = doc.song.patterns.values().next().unwrap().clone();
    let clip = |id: &str, part: EnginePart, lane: Lane| {
        let notes: Vec<Note> = (0..976u32)
            .map(|k| {
                serde_json::from_value(serde_json::json!({
                    "startTick": k * 3, "lenTicks": 3, "pitch": 60 + (k % 24), "vel": 90,
                }))
                .unwrap()
            })
            .collect();
        let mut p = template.clone();
        (p.id, p.part, p.bars) = (id.into(), part, 1);
        p.lanes = vec![LaneTrack { lane, notes }];
        (p.loop_region, p.clip_region) = (None, None);
        p
    };
    let reference = |id: &str| engine::pattern::PatternRef {
        pattern_id: id.into(),
        bars: None,
        fade: None,
    };
    doc.song.patterns = [
        clip("m", EnginePart::Melody, Lane::Melody),
        clip("c", EnginePart::Counter, Lane::Counter),
    ]
    .into_iter()
    .map(|p| (p.id.clone(), p))
    .collect();
    doc.song.sections = vec![Section {
        kind: SectionKind::Verse,
        start_bar: 0,
        bars: 1024,
        patterns: [
            (EnginePart::Melody, reference("m")),
            (EnginePart::Counter, reference("c")),
        ]
        .into_iter()
        .collect(),
        drop_out_beats: 0,
        decay: false,
        markers: Vec::new(),
    }];
    let started = std::time::Instant::now();
    assert!(doc.check().is_err());
    assert!(doc.stage(None).is_none());
    assert!(
        started.elapsed().as_secs() < 60,
        "refused before it is voiced"
    );
}

/// The whole song's type-1 file carries its drums on a track of their own (core review, 4C),
/// and a note added never takes a drum hit's id.
#[test]
fn the_whole_songs_file_carries_its_drums() {
    let doc = common::song();
    let a = stage(&doc);
    let drums = a.drums.as_ref().expect("the song has drums");
    let bytes =
        wavelyne_score::smf::song_to_smf_marked(&a, "Trap", |k| format!("{k:?}"), &doc.markers());
    let tracks = bytes.windows(4).filter(|w| *w == b"MTrk").count();
    assert_eq!(
        tracks,
        a.parts.len() + 2,
        "the conductor, each part, and the drums"
    );
    assert!(bytes.windows(5).any(|w| w == b"Drums"));
    let last = drums.notes.iter().map(|n| n.id).max().unwrap();
    assert!(a.next_note_id() > last);
}
