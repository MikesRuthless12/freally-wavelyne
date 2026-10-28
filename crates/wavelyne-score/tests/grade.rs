//! The hit-readiness grade (PRD FR-121; roadmap TASK-361): each of its twelve checks against
//! a song written to pass it and one written to miss it, the score over only what was graded,
//! and the same song always the same grade. ⛔ A rule-based grade: nothing here is a chance.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the songs these were written into were boom-bap's
//! generated song at seed 7, every clip replaced; the same-grade tests read trap's, boom-bap's
//! and house's. No generator came into Wavelyne, so the song built by hand (`common::song`,
//! `common::SONG_CLASSICS`) is the template and the material. And with no style roster the
//! grade's tempo range comes only from its caller (`grade`'s second argument): the assertion
//! that a style's song is set against the style's own range (`style_tempo`) left with the roster,
//! and the same-grade tests grade against this file's `RANGE`.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeMap;

use engine::pattern::{Lane, LaneTrack, Note, Part, Pattern, PatternRef, Section, SectionKind};
use wavelyne_score::grade::{grade, Check, CheckId, Grade, Letter, Missing, Outcome};
use wavelyne_score::model::{Voicing, PPQ};
use wavelyne_score::song::SongDoc;

/// A clip `id` of `part`, `bars` long: each note a quarter, `(beat, pitch, velocity)`.
fn clip(id: &str, part: Part, bars: u16, notes: &[(u32, u8, u8)]) -> Pattern {
    let mut p = common::song().song.patterns.into_values().next().unwrap();
    let lane = match part {
        Part::Chords => Lane::Chords,
        Part::Melody => Lane::Melody,
        Part::Counter => Lane::Counter,
        _ => Lane::Bass,
    };
    let notes = notes
        .iter()
        .map(|&(beat, pitch, vel)| {
            serde_json::from_value::<Note>(serde_json::json!({
                "startTick": beat * PPQ,
                "lenTicks": PPQ,
                "pitch": pitch,
                "vel": vel,
            }))
            .unwrap()
        })
        .collect();
    (p.id, p.part, p.bars) = (id.into(), part, bars);
    p.lanes = vec![LaneTrack { lane, notes }];
    (p.loop_region, p.clip_region) = (None, None);
    p
}

/// Two bars a step at a time, with a leap or two, in the middle of the voice (top 65).
fn verse_melody() -> Pattern {
    let line = [60, 64, 62, 60, 65, 64, 62, 60];
    let notes: Vec<_> = (0..8).map(|i| (i, line[i as usize], 70)).collect();
    clip("verse", Part::Melody, 2, &notes)
}

/// Two bars of one rhythm, a fifth above the verse and louder (top 74).
fn hook_melody() -> Pattern {
    let line = [67, 69, 71, 72, 67, 69, 71, 74];
    let notes: Vec<_> = (0..8).map(|i| (i, line[i as usize], 100)).collect();
    clip("hook", Part::Melody, 2, &notes)
}

fn chords() -> Pattern {
    clip(
        "chords",
        Part::Chords,
        1,
        &[(0, 48, 80), (0, 52, 80), (0, 55, 80)],
    )
}

/// A song of `form` — each section's kind, its bars and the clips it plays — at 100 BPM in 4/4
/// (a bar is 2.4 seconds), its notes exactly as written.
fn song(form: &[(SectionKind, u16, &[&str])], clips: Vec<Pattern>, words: Option<&str>) -> SongDoc {
    let mut doc = common::song();
    let song = &mut doc.song;
    (song.bpm, song.time_sig_num, song.time_sig_den) = (100.0, 4, 4);
    let parts: BTreeMap<String, Part> = clips.iter().map(|c| (c.id.clone(), c.part)).collect();
    song.patterns = clips.into_iter().map(|c| (c.id.clone(), c)).collect();
    let mut start_bar = 0;
    song.sections = form
        .iter()
        .map(|&(kind, bars, ids)| {
            let section = Section {
                kind,
                start_bar,
                bars,
                patterns: ids
                    .iter()
                    .map(|id| {
                        let reference = PatternRef {
                            pattern_id: (*id).into(),
                            bars: None,
                            fade: None,
                        };
                        (parts[*id], reference)
                    })
                    .collect(),
                drop_out_beats: 0,
                decay: false,
                markers: Vec::new(),
            };
            start_bar += u32::from(bars);
            section
        })
        .collect();
    doc.voicing = Voicing::Raw;
    doc.words = words.map(str::to_owned);
    doc
}

use SectionKind::{Bridge, Hook, Intro, Outro, Verse};

const VERSE: &[&str] = &["verse", "chords"];
const HOOK: &[&str] = &["hook", "chords"];

/// The common form: a 4-bar intro, verse, hook, verse, hook, bridge, hook, outro.
const FORM: &[(SectionKind, u16, &[&str])] = &[
    (Intro, 4, &["chords"]),
    (Verse, 8, VERSE),
    (Hook, 8, HOOK),
    (Verse, 8, VERSE),
    (Hook, 8, HOOK),
    (Bridge, 4, &["chords"]),
    (Hook, 8, HOOK),
    (Outro, 4, &["chords"]),
];

fn clips() -> Vec<Pattern> {
    vec![verse_melody(), hook_melody(), chords()]
}

/// The intro's four bars without words, then the first verse and hook: four syllables a bar,
/// in rhyming couplets, the hook's two lines coming back.
const WORDS: &str = "\n\n\n\nI walk a-lone\na-long the stone\nthe stars are bright\nthey hold the night\nthe road is long\nI sing my song\nthe wind is cold\nmy heart is bold\nwe rise to-night\nwe hold the light\nwe rise to-night\nwe hold the light\nwe rise to-night\nwe hold the light\nwe rise to-night\nwe hold the light";

/// Eight lines, four syllables each, none rhyming with its neighbours and none returning.
const PLAIN: &str = "\n\n\n\nI walk a-lone\nthe stars are bright\nI sing my song\nthe wind is cold\nthe sea is blue\nthe day is gray\na tree will fall\nmy hand is warm";

const RANGE: Option<(f32, f32)> = Some((90.0, 110.0));

fn graded(doc: &SongDoc) -> Grade {
    grade(doc, RANGE).expect("a song with sections is graded")
}

fn the(grade: &Grade, id: CheckId) -> Check {
    grade.checks.iter().find(|c| c.id == id).unwrap().clone()
}

fn outcome(doc: &SongDoc, id: CheckId) -> Outcome {
    the(&graded(doc), id).outcome
}

fn good() -> SongDoc {
    song(FORM, clips(), Some(WORDS))
}

#[test]
fn a_song_written_to_every_rule_passes_every_check() {
    let g = graded(&good());
    for c in &g.checks {
        assert_eq!(c.outcome, Outcome::Pass, "{c:?}");
        assert_eq!(c.points, c.weight);
    }
    assert_eq!((g.score, g.letter), (100, Letter::A));
    assert_eq!(g.checks.len(), 12);
}

#[test]
fn the_hook_returns_three_times_twice_is_half() {
    assert_eq!(outcome(&good(), CheckId::HookReturns), Outcome::Pass);
    let twice = [
        (Intro, 4, &["chords"][..]),
        (Verse, 8, VERSE),
        (Hook, 8, HOOK),
        (Verse, 8, VERSE),
        (Hook, 8, HOOK),
    ];
    assert_eq!(
        outcome(&song(&twice, clips(), None), CheckId::HookReturns),
        Outcome::Partly
    );
    let once = [(Verse, 8, VERSE), (Hook, 8, HOOK), (Verse, 8, VERSE)];
    let doc = song(&once, clips(), None);
    let check = the(&graded(&doc), CheckId::HookReturns);
    assert_eq!((check.outcome, check.found["count"]), (Outcome::Miss, 1));
}

#[test]
fn the_chorus_arrives_by_the_first_minute() {
    let c = the(&graded(&good()), CheckId::ChorusEarly);
    assert_eq!(
        (c.outcome, c.found["seconds"]),
        (Outcome::Pass, 29),
        "bar 12 at 100 BPM"
    );
    // Four verses first: the hook at bar 32, 77 seconds in.
    let late = [
        (Verse, 8, VERSE),
        (Verse, 8, VERSE),
        (Verse, 8, VERSE),
        (Verse, 8, VERSE),
        (Hook, 8, HOOK),
    ];
    let c = the(&graded(&song(&late, clips(), None)), CheckId::ChorusEarly);
    assert_eq!((c.outcome, c.found["seconds"]), (Outcome::Miss, 77));
    let none = [(Verse, 8, VERSE), (Bridge, 4, VERSE)];
    let c = the(&graded(&song(&none, clips(), None)), CheckId::ChorusEarly);
    assert_eq!(
        (c.outcome, c.missing),
        (Outcome::Miss, Some(Missing::NoHook))
    );
}

#[test]
fn the_intro_is_under_about_fifteen_seconds() {
    assert_eq!(outcome(&good(), CheckId::IntroLength), Outcome::Pass);
    let with_intro = |bars| {
        let mut form = FORM.to_vec();
        form[0].1 = bars;
        song(&form, clips(), None)
    };
    assert_eq!(
        outcome(&with_intro(8), CheckId::IntroLength),
        Outcome::Partly,
        "19 s"
    );
    let c = the(&graded(&with_intro(12)), CheckId::IntroLength);
    assert_eq!((c.outcome, c.found["seconds"]), (Outcome::Miss, 29));
    let no_intro = song(&FORM[1..], clips(), None);
    assert_eq!(outcome(&no_intro, CheckId::IntroLength), Outcome::Pass);
}

#[test]
fn a_song_repeats_its_clips_and_varies_its_sections() {
    assert_eq!(outcome(&good(), CheckId::Variety), Outcome::Pass);
    // One kind of section, and nothing played twice.
    let mut other = hook_melody();
    other.id = "other".into();
    let flat = [(Verse, 8, &["verse"][..]), (Verse, 8, &["other"][..])];
    let c = the(
        &graded(&song(&flat, vec![verse_melody(), other], None)),
        CheckId::Variety,
    );
    assert_eq!(
        (c.outcome, c.found["kinds"], c.found["shared"]),
        (Outcome::Miss, 1, 0)
    );
}

#[test]
fn the_hook_stands_apart_from_the_verses() {
    let c = the(&graded(&good()), CheckId::Contrast);
    assert_eq!(c.outcome, Outcome::Pass, "{c:?}");
    // The hook playing the verse's own clips: nothing sets it apart.
    let same: Vec<_> = FORM
        .iter()
        .map(|&(kind, bars, ids)| (kind, bars, if kind == Hook { VERSE } else { ids }))
        .collect();
    let c = the(&graded(&song(&same, clips(), None)), CheckId::Contrast);
    assert_eq!((c.outcome, c.found["count"]), (Outcome::Miss, 0));
    let no_verse = [
        (Intro, 4, &["chords"][..]),
        (Hook, 8, HOOK),
        (Hook, 8, HOOK),
    ];
    let c = the(&graded(&song(&no_verse, clips(), None)), CheckId::Contrast);
    assert_eq!(
        (c.outcome, c.missing),
        (Outcome::NotGraded, Some(Missing::NoVerse))
    );
}

#[test]
fn the_tempo_sits_in_the_styles_own_range() {
    let doc = good();
    let tempo = |range| the(&grade(&doc, range).unwrap(), CheckId::Tempo);
    assert_eq!(tempo(RANGE).outcome, Outcome::Pass);
    assert_eq!(
        tempo(Some((110.0, 120.0))).outcome,
        Outcome::Partly,
        "100 is within 15%"
    );
    let c = tempo(Some((140.0, 160.0)));
    assert_eq!(
        (c.outcome, c.found["bpm"], c.found["low"]),
        (Outcome::Miss, 100, 140)
    );
    let c = tempo(None);
    assert_eq!(
        (c.outcome, c.missing),
        (Outcome::NotGraded, Some(Missing::NoStyle))
    );
}

#[test]
fn a_strong_hook_repeats_a_figure_and_lifts() {
    let c = the(&graded(&good()), CheckId::HookStrength);
    assert_eq!((c.outcome, c.found["figure"]), (Outcome::Pass, 100));
    assert!(c.found["lift"] > 0);
    // Eight bars, each its own rhythm, and lower than the verse.
    let rhythms: [&[u32]; 8] = [&[0], &[1], &[2], &[3], &[0, 1], &[0, 2], &[0, 3], &[1, 2]];
    let mut notes = Vec::new();
    for (bar, beats) in (0u32..).zip(rhythms) {
        for (i, &beat) in (0u8..).zip(beats) {
            notes.push((bar * 4 + beat, 55 + i, 90));
        }
    }
    let wandering = clip("hook", Part::Melody, 8, &notes);
    let doc = song(FORM, vec![verse_melody(), wandering, chords()], None);
    let c = the(&graded(&doc), CheckId::HookStrength);
    assert_eq!(c.outcome, Outcome::Miss, "{c:?}");
    // A hook with nothing sung in it is not graded on its melody.
    let silent = [(Verse, 8, VERSE), (Hook, 8, &["chords"][..])];
    let c = the(
        &graded(&song(&silent, clips(), None)),
        CheckId::HookStrength,
    );
    assert_eq!(
        (c.outcome, c.missing),
        (Outcome::NotGraded, Some(Missing::NoMelody))
    );
}

#[test]
fn the_melody_spans_about_an_octave_to_an_octave_and_a_half() {
    let c = the(&graded(&good()), CheckId::MelodyRange);
    assert_eq!((c.outcome, c.found["span"]), (Outcome::Pass, 14));
    let narrow = clip(
        "verse",
        Part::Melody,
        1,
        &[(0, 60, 80), (1, 62, 80), (2, 63, 80), (3, 61, 80)],
    );
    let doc = song(&[(Verse, 4, &["verse"][..])], vec![narrow], None);
    let c = the(&graded(&doc), CheckId::MelodyRange);
    assert_eq!((c.outcome, c.found["span"]), (Outcome::Miss, 3));
    let none = song(&[(Verse, 4, &["chords"][..])], clips(), None);
    assert_eq!(outcome(&none, CheckId::MelodyRange), Outcome::NotGraded);
}

#[test]
fn a_singable_line_moves_mostly_by_step() {
    let c = the(&graded(&good()), CheckId::MelodyContour);
    assert_eq!(c.outcome, Outcome::Pass, "{c:?}");
    // One note over and over: no line at all.
    let drone = clip(
        "verse",
        Part::Melody,
        1,
        &[(0, 60, 80), (1, 60, 80), (2, 60, 80), (3, 60, 80)],
    );
    let doc = song(&[(Verse, 4, &["verse"][..])], vec![drone], None);
    let c = the(&graded(&doc), CheckId::MelodyContour);
    assert_eq!((c.outcome, c.found["repeats"]), (Outcome::Miss, 100));
}

#[test]
fn each_line_of_words_fits_its_bar() {
    let c = the(&graded(&good()), CheckId::Syllables);
    assert_eq!((c.outcome, c.found["fits"]), (Outcome::Pass, 100));
    let long = "\n\n\n\nI walk a-lone in-to the night\nI walk a-lone in-to the night";
    let c = the(
        &graded(&song(FORM, clips(), Some(long))),
        CheckId::Syllables,
    );
    assert_eq!((c.outcome, c.found["fits"]), (Outcome::Miss, 0));
    let c = the(&graded(&song(FORM, clips(), None)), CheckId::Syllables);
    assert_eq!(
        (c.outcome, c.missing),
        (Outcome::NotGraded, Some(Missing::NoWords))
    );
    let blank = the(
        &graded(&song(FORM, clips(), Some("  \n "))),
        CheckId::Syllables,
    );
    assert_eq!(
        blank.missing,
        Some(Missing::NoWords),
        "blank words are none"
    );
}

#[test]
fn the_lines_rhyme_with_their_neighbours() {
    let c = the(&graded(&good()), CheckId::Rhyme);
    assert_eq!((c.outcome, c.found["rhymes"]), (Outcome::Pass, 100));
    let c = the(&graded(&song(FORM, clips(), Some(PLAIN))), CheckId::Rhyme);
    assert_eq!((c.outcome, c.found["rhymes"]), (Outcome::Miss, 0));
}

#[test]
fn a_refrain_comes_back_word_for_word() {
    let c = the(&graded(&good()), CheckId::Refrain);
    assert_eq!((c.outcome, c.found["count"]), (Outcome::Pass, 2));
    let c = the(&graded(&song(FORM, clips(), Some(PLAIN))), CheckId::Refrain);
    assert_eq!((c.outcome, c.found["count"]), (Outcome::Miss, 0));
}

#[test]
fn the_score_counts_only_what_was_graded() {
    // No words and no style: 22 + 6 points not graded, the rest all passed.
    let doc = song(FORM, clips(), None);
    let g = grade(&doc, None).unwrap();
    let not_graded: Vec<CheckId> = g
        .checks
        .iter()
        .filter(|c| c.outcome == Outcome::NotGraded)
        .map(|c| c.id)
        .collect();
    assert_eq!(
        not_graded,
        [
            CheckId::Tempo,
            CheckId::Syllables,
            CheckId::Rhyme,
            CheckId::Refrain
        ]
    );
    assert_eq!((g.score, g.letter), (100, Letter::A));
    // Plain words: the rhyme and the refrain missed, 10 of 100 points.
    let g = graded(&song(FORM, clips(), Some(PLAIN)));
    assert_eq!((g.score, g.letter), (90, Letter::A));
    let g = graded(&song(&[(Verse, 8, VERSE)], clips(), Some(PLAIN)));
    assert_eq!(g.letter, Letter::of(g.score));
    assert!(g.score < 60, "{}", g.score);
    let empty = song(&[], clips(), None);
    assert_eq!(
        grade(&empty, RANGE),
        None,
        "a song with no sections has no grade"
    );
}

#[test]
fn the_same_song_always_gets_the_same_grade() {
    for style in &common::SONG_CLASSICS[..3] {
        let doc = common::song_of(style);
        let first = grade(&doc, RANGE).unwrap();
        let reread: SongDoc = serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
        assert_eq!(grade(&reread, RANGE).unwrap(), first, "{style}");
        assert_eq!(grade(&doc, RANGE).unwrap(), first, "{style}");
        let points: u32 = first.checks.iter().map(|c| u32::from(c.points)).sum();
        assert!(points <= 100 && first.score <= 100, "{style}");
    }
}

#[test]
fn the_grade_reads_the_notes_as_written_whatever_the_voicing() {
    for style in &common::SONG_CLASSICS[..2] {
        let mut doc = common::song_of(style);
        doc.voicing = Voicing::Playable;
        let playable = grade(&doc, RANGE).unwrap();
        doc.voicing = Voicing::Raw;
        assert_eq!(grade(&doc, RANGE).unwrap(), playable, "{style}");
    }
}

#[test]
fn words_past_the_songs_last_bar_are_never_graded() {
    // A 4-bar song: the refrain and the rhymes typed past bar 4 are never sung.
    let short = [(Verse, 4, VERSE)];
    let words = "\n\n\n\nwe rise to-night\nwe hold the light\nwe rise to-night";
    let g = graded(&song(&short, clips(), Some(words)));
    assert_eq!(the(&g, CheckId::Refrain).found["count"], 0);
    assert_eq!(the(&g, CheckId::Rhyme).found["rhymes"], 0);
}
