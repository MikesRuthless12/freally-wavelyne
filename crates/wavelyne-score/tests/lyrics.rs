//! Lyrics fitted to a part (owner instructions 92 and 99; PRD FR-091): every
//! fitting rule and refusal against small fixtures, and every classic's own
//! words on its own melody.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::classics;
use wavelyne_score::lyrics::{fit, words_at, LineStatus};
use wavelyne_score::model::{PartKind, PlayedNote};

const BEAT: u32 = 960;
const BAR: u32 = 4 * BEAT;

/// Notes at `(start in beats, length in beats, pitch)`, in 4/4.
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

/// Four quarter notes in each of `bars` bars.
fn quarters(bars: u32) -> Vec<PlayedNote> {
    let spec: Vec<(f32, f32, u8)> = (0..bars * 4).map(|i| (i as f32, 1.0, 60)).collect();
    notes(&spec)
}

#[test]
fn an_exact_fit_places_each_syllable_on_its_note() {
    let f = fit("Ma-ry had a\nlit-tle lamb.", &quarters(2), (4, 4), 2);
    assert!(f.fits(), "{f:?}");
    let texts: Vec<&str> = f.placed.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["Ma", "ry", "had", "a", "lit", "tle", "lamb."]);
    let ticks: Vec<u32> = f.placed.iter().map(|p| p.tick).collect();
    assert_eq!(ticks, [0, 960, 1920, 2880, 3840, 4800, 5760]);
    // Bar 2 has a free note: "lamb." is the line's last syllable.
    assert_eq!(f.lines[1].status, LineStatus::Free { notes: 1 });
    assert!(f.placed[0].hyphen && f.placed[0].word_start);
    assert!(!f.placed[1].hyphen && !f.placed[1].word_start);
}

#[test]
fn a_melisma_holds_one_syllable_over_more_notes() {
    // "Glo" over three notes, "ri" on the fourth.
    let f = fit("Glo__ri", &quarters(1), (4, 4), 1);
    assert_eq!(f.lines[0].status, LineStatus::Fits);
    assert_eq!(f.placed.len(), 2);
    assert!(f.placed[0].hyphen, "the word goes on after the holds");
    assert!(f.placed[0].held);
    assert_eq!(
        f.placed[0].end_tick,
        3 * BEAT,
        "held to the end of the third note"
    );
    assert_eq!(f.placed[1].tick, 3 * BEAT);
}

#[test]
fn too_many_syllables_are_said_and_not_sung() {
    let f = fit("one two three four five six", &quarters(1), (4, 4), 1);
    assert_eq!(f.lines[0].status, LineStatus::Long { by: 2 });
    assert_eq!(f.placed.len(), 4);
    assert!(!f.fits());
}

#[test]
fn fewer_syllables_than_notes_leave_notes_free() {
    let f = fit("la la", &quarters(1), (4, 4), 1);
    assert_eq!(f.lines[0].status, LineStatus::Free { notes: 2 });
    assert_eq!(f.lines[0].syllables, 2);
    assert_eq!(f.lines[0].notes, 4);
}

#[test]
fn a_line_past_the_last_bar_has_no_bar() {
    let f = fit("la la la la\nla la la la", &quarters(1), (4, 4), 1);
    assert_eq!(f.lines[1].status, LineStatus::NoBar);
    assert_eq!(f.placed.len(), 4);
}

#[test]
fn a_word_across_a_rest_of_a_beat_is_broken() {
    // Two notes, then a rest of two beats, then two more.
    let n = notes(&[
        (0.0, 1.0, 60),
        (1.0, 1.0, 62),
        (3.0, 0.5, 64),
        (3.5, 0.5, 65),
    ]);
    let f = fit("a won-der ful", &n, (4, 4), 1);
    assert_eq!(f.broken.len(), 1, "{f:?}");
    assert_eq!(f.broken[0].word, "wonder");
    // A rest under a beat does not break a word.
    let n = notes(&[
        (0.0, 1.0, 60),
        (1.0, 0.5, 62),
        (2.0, 1.0, 64),
        (3.0, 1.0, 65),
    ]);
    assert!(fit("a won-der-ful", &n, (4, 4), 1).broken.is_empty());
}

#[test]
fn a_stack_of_notes_is_one_onset_sung_on_its_top_note() {
    let n = notes(&[
        (0.0, 1.0, 60),
        (0.0, 1.0, 67),
        (0.0, 1.0, 64),
        (1.0, 3.0, 62),
    ]);
    let f = fit("Hal-lo", &n, (4, 4), 1);
    assert_eq!(f.lines[0].status, LineStatus::Fits);
    assert_eq!(f.placed[0].note_id, 1, "the G, the top of the stack");
}

#[test]
fn a_rappers_bar_line_is_dropped_and_a_full_stop_kept() {
    let f = fit("yeah we go up /\nthat's the end.", &quarters(2), (4, 4), 2);
    assert_eq!(f.lines[0].status, LineStatus::Fits);
    assert_eq!(f.placed[3].text, "up");
    assert_eq!(f.placed.last().unwrap().text, "end.");
}

#[test]
fn words_of_any_script_fit_by_syllable() {
    let f = fit("ほ-し が\nЗвез-да мо-я", &quarters(2), (4, 4), 2);
    assert_eq!(f.lines[0].syllables, 3);
    assert_eq!(f.lines[1].syllables, 4);
    assert_eq!(f.lines[1].status, LineStatus::Fits);
    assert_eq!(f.placed[3].text, "Звез");
}

#[test]
fn a_bar_without_words_is_a_blank_line() {
    let f = fit("\nla la la la", &quarters(2), (4, 4), 2);
    assert_eq!(f.lines[0].status, LineStatus::Free { notes: 4 });
    assert_eq!(f.placed[0].tick, BAR);
}

#[test]
fn the_preview_reads_the_word_sung_and_the_two_after_it() {
    let f = fit("Ma-ry had a\nlit-tle lamb", &quarters(2), (4, 4), 2);
    // At the second beat, "Mary" is still being sung.
    assert_eq!(words_at(&f.placed, BEAT + 10, 2), ["Mary", "had", "a"]);
    assert_eq!(words_at(&f.placed, 4 * BEAT, 2), ["little", "lamb"]);
    // Before the first word: the first ones.
    assert_eq!(words_at(&f.placed, 0, 2), ["Mary", "had", "a"]);
}

/// ⛔ Owner instruction 92: a classic's words fit its melody exactly.
#[test]
fn every_classic_with_words_fits_its_own_melody() {
    let mut with_words = 0;
    for classic in classics::all() {
        let a = classic.arrangement();
        let Some(words) = a.lyrics.iter().find(|l| l.part == PartKind::Melody) else {
            continue;
        };
        with_words += 1;
        let melody = &a
            .parts
            .iter()
            .find(|p| p.kind == PartKind::Melody)
            .unwrap()
            .notes;
        let f = fit(&words.text, melody, a.time_sig, a.bars);
        let wrong: Vec<String> = f
            .lines
            .iter()
            .filter(|l| !matches!(l.status, LineStatus::Fits | LineStatus::Free { .. }))
            .map(|l| format!("bar {}: {:?}", l.bar + 1, l.status))
            .collect();
        assert!(wrong.is_empty(), "{}: {wrong:?}", classic.id);
        assert!(f.broken.is_empty(), "{}: {:?}", classic.id, f.broken);
        // Every note of the tune has its syllable or is held: no free notes but rests.
        let free: Vec<u16> = f
            .lines
            .iter()
            .filter(|l| matches!(l.status, LineStatus::Free { .. }))
            .map(|l| l.bar + 1)
            .collect();
        assert!(
            free.is_empty(),
            "{}: notes without words in bars {free:?}",
            classic.id
        );
    }
    assert!(with_words >= 30, "only {with_words} classics have words");
}
