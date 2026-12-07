//! ⛔⛔ **THE HIGHLIGHTED SYLLABLE MATCHES THE PLAYHEAD TICK, AT EVERY TEMPO** —
//! TASK-118, FR-025, § F-14's first named test.
//!
//! § F-14: *"Never let the prompter lag the transport. It is driven by the same
//! tick source as the playhead, never by a timer."* The tick source is
//! `state/meters.ts`, on the other side of the seam; what **this** file holds is
//! the other half — that the arithmetic answering *"which word is it now"* is
//! right at every tick, including through a tempo change.
//!
//! ⛔ **It drives [`lyrics::line_at`] and [`lyrics::syllable_at`] — the SAME two
//! functions the lane and the prompter call.** A test that re-implemented the
//! lookup and compared the two would pass whatever both of them did; this one
//! asserts a **property** instead: the syllable answered is the last one whose
//! tick is at or before `t`, and the one after it starts later.
//!
//! ⛔ **There is no stored `activeSyllable` anywhere in the model**, deliberately
//! — Build Philosophy § 5 — so what is asserted here is the computed answer and
//! there is nothing else it could be.
//!
//! ▶ **Watch it go red**: change `syllable_at`'s `partition_point(|s| s.tick <=
//! tick)` to `s.tick < tick` in `src/lyrics.rs`. Every exact syllable boundary
//! then reports the syllable before it, and
//! [`the_lit_syllable_is_the_last_one_at_or_before_the_tick`] fails on the first
//! stamp — which is every stamp a `.lrc` file produces, because its timings land
//! on ticks the transport hits.

use wavelyne_project::lyrics::{line_at, syllable_at, LyricLine, LyricSyllable};
use wavelyne_project::project::{TempoCurve, TempoMark};
use wavelyne_project::timeline::tick_at;

// ⚠ Workspace dependencies this test binary does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const PPQ: u32 = 960;
const BAR: u64 = PPQ as u64 * 4;
/// One sixteenth note, the step the sweep below walks in.
const SIXTEENTH: u64 = PPQ as u64 / 4;

/// ⛔ **A tempo map that CHANGES mid-song** — the case § F-14 names.
///
/// ⚠ 120 BPM from the top, 84 BPM from bar nine. A sheet whose ticks were
/// computed from seconds by dividing by an average tempo drifts further wrong
/// with every stamp past the change, and this is what makes that visible.
fn map() -> Vec<TempoMark> {
    vec![
        TempoMark {
            tick: 0,
            bpm: 120.0,
            curve: TempoCurve::Instant,
        },
        TempoMark {
            tick: BAR * 8,
            bpm: 84.0,
            curve: TempoCurve::Instant,
        },
    ]
}

/// A real `.lrc`, with stamps either side of the tempo change.
///
/// ⚠ **Real timings rather than round numbers.** A fixture on whole seconds
/// would land on whole beats at 120 BPM and hide a centisecond that never
/// reached the conversion.
const SHEET: &str = "\
[00:00.00]<00:00.00>Hold <00:00.75>the <00:01.50>line
[00:04.00]<00:04.00>through <00:04.62>the <00:05.25>turn
[00:17.30]<00:17.30>and <00:18.05>slower <00:19.40>now
[00:26.90]<00:26.90>the <00:27.55>last <00:28.80>word
";

fn sheet() -> Vec<LyricLine> {
    let lines = wavelyne_project::lyrics::parse_lrc(SHEET, PPQ, &map());
    assert_eq!(lines.len(), 4, "the fixture did not parse: {lines:?}");
    lines
}

#[test]
fn the_lit_syllable_is_the_last_one_at_or_before_the_tick() {
    // ⛔ The property, swept. Not a table of expected answers — a table would
    // have to be recomputed by hand every time the fixture moved, and a
    // recomputed table is a second implementation.
    let lines = sheet();
    let end = lines.last().map_or(0, |line| line.end_tick);
    assert!(end > BAR * 8, "the fixture never crosses the tempo change");

    let mut lit = 0_u32;
    let mut tick = 0_u64;
    while tick < end {
        if let Some(index) = line_at(&lines, tick) {
            let line = &lines[index];
            match syllable_at(line, tick) {
                Some(at) => {
                    lit += 1;
                    let syllable: &LyricSyllable = &line.syllables[at];
                    assert!(
                        syllable.tick <= tick,
                        "tick {tick} lit `{}`, which is not sung until {}",
                        syllable.text,
                        syllable.tick
                    );
                    if let Some(next) = line.syllables.get(at + 1) {
                        assert!(
                            next.tick > tick,
                            "tick {tick} lit `{}` when `{}` had already started",
                            syllable.text,
                            next.text
                        );
                    }
                }
                None => assert!(
                    line.syllables.first().is_none_or(|first| first.tick > tick),
                    "tick {tick} lit nothing inside a line whose words had begun"
                ),
            }
        }
        tick += SIXTEENTH;
    }
    // ⛔ **Anti-vacuity.** A sweep that lit nothing would pass every assertion
    // above, and this whole file would be green over a `syllable_at` that
    // answered `None` for ever.
    assert!(lit > 20, "the sweep only lit {lit} syllables");
}

#[test]
fn every_syllable_is_lit_on_its_own_exact_tick() {
    // ⛔⛔ **THE BOUNDARY, AND THIS IS THE ASSERTION THAT GOES RED.** The sweep
    // above steps in sixteenths and can miss a stamp that falls between two of
    // them; this asks each syllable directly, on the tick it is sung.
    let lines = sheet();
    for line in &lines {
        for (index, syllable) in line.syllables.iter().enumerate() {
            assert_eq!(
                syllable_at(line, syllable.tick),
                Some(index),
                "`{}` is not lit on its own tick {}",
                syllable.text,
                syllable.tick
            );
        }
    }
}

#[test]
fn the_tempo_change_moved_the_later_lines_and_not_the_earlier_ones() {
    // ⛔ **A `.lrc`'s seconds are converted through the tempo MAP.** Dividing by
    // one tempo would put the last line about a bar and a half early, and the
    // sheet would drift further wrong the longer the song ran.
    let lines = sheet();
    let straight: Vec<u64> = [0.0_f64, 4.0, 17.30, 26.90]
        .iter()
        .map(|seconds| {
            tick_at(
                *seconds,
                PPQ,
                &[TempoMark {
                    tick: 0,
                    bpm: 120.0,
                    curve: TempoCurve::Instant,
                }],
            )
        })
        .collect();

    assert_eq!(
        lines[0].start_tick, straight[0],
        "a line before the change moved"
    );
    assert_eq!(
        lines[1].start_tick, straight[1],
        "a line before the change moved"
    );
    assert!(
        lines[3].start_tick < straight[3],
        "the slower section did not shorten the tick distance: {} vs {}",
        lines[3].start_tick,
        straight[3]
    );
}

#[test]
fn nothing_is_lit_in_the_bar_of_silence_before_a_verse() {
    // ⛔ A prompter that kept the last line lit through the gap is telling the
    // singer to sing. ⚠ A `.lrc`'s lines are contiguous by construction — each
    // ends where the next begins — so the gap is made here on purpose, which is
    // exactly the shape a producer's own dragged sheet has.
    let mut lines = sheet();
    lines[0].end_tick = lines[0].start_tick + SIXTEENTH;
    let gap = lines[0].end_tick;
    assert!(gap < lines[1].start_tick, "the fixture has no gap in it");
    assert_eq!(line_at(&lines, gap), None, "a line outlived its own end");
    assert_eq!(
        line_at(&lines, lines[1].start_tick),
        Some(1),
        "the next line did not take over on its own tick"
    );

    // ⚠ And nothing at all past the sheet.
    let past = lines.last().map_or(0, |line| line.end_tick);
    assert_eq!(line_at(&lines, past), None, "the sheet outlived itself");
}
