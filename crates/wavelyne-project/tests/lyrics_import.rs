//! ⛔⛔ **`.lrc` TIMINGS SURVIVE THE ROUND TRIP** — TASK-118, FR-025, § F-14's
//! third named test.
//!
//! A producer imports the words they sang to, saves, closes Wavelyne, opens the
//! project the next morning and the highlight lands on the same syllables. That
//! is the whole claim, and it has three halves that can each fail alone:
//!
//! 1. the `[mm:ss.xx]` stamps are converted to ticks **through the tempo map**;
//! 2. the sheet survives `file::to_bytes` and `from_bytes` unchanged;
//! 3. the ticks, converted **back** to seconds, are the stamps that were in the
//!    file — within a millisecond, which is far finer than a syllable.
//!
//! ⚠ The third is what catches a conversion that is self-consistently wrong. A
//! test that only compared ticks to ticks would be green over a parser that
//! dropped the centiseconds, because the saved file would hold the same wrong
//! number it was given.
//!
//! ▶ **Watch it go red**: in `parse_lrc`'s `stamp_seconds`, drop the fraction —
//! return `mins * 60 + secs` and ignore `cents`. Every stamp with a non-zero
//! hundredth lands on the wrong tick and
//! [`the_stamps_come_back_as_the_seconds_they_were_written_as`] fails.
//!
//! ⛔ And a hostile file is refused rather than trusted — the `.wavelyne` rule
//! (`file/mod.rs`'s `a_hostile_file_errors_and_never_aborts`) applied to a `.lrc`
//! off the internet.

use wavelyne_project::lyrics::{
    self, LyricReadError, LyricTrack, MAX_LINES, MAX_LYRIC_FILE_BYTES, MAX_LYRIC_TEXT,
};
use wavelyne_project::project::{Project, TempoCurve, TempoMark};
use wavelyne_project::timeline::seconds_at;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, LyricTrackId, TrackId};

// ⚠ Workspace dependencies this test binary does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const PPQ: u32 = 960;

/// The stamps in the fixture, in seconds. ⚠ Real timings with real hundredths —
/// a fixture on whole seconds would land on whole beats at 120 BPM and hide a
/// centisecond that never reached the conversion.
const STAMPS: [f64; 4] = [0.0, 3.47, 8.09, 15.62];

const SHEET: &str = "\
[ti:Pale Hymnal]
[ar:Freally Wavelyne]
[00:00.00]<00:00.00>Cold <00:01.20>iron
[00:03.47]<00:03.47>under <00:05.10>the door
[00:08.09]<00:08.09>and the <00:10.55>hymn goes on
[00:15.62]<00:15.62>without <00:17.00>us
";

fn map() -> Vec<TempoMark> {
    vec![TempoMark {
        tick: 0,
        bpm: 120.0,
        curve: TempoCurve::Instant,
    }]
}

fn session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Lyrics", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    match project.commit(ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        other => panic!("the track did not commit: {other:?}"),
    }
    (project, id)
}

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) {
    match project.commit(gesture, 2) {
        Ok(Some(_)) => {}
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

#[test]
fn the_stamps_come_back_as_the_seconds_they_were_written_as() {
    // ⛔ **The assertion that catches a self-consistently wrong parser.** Ticks
    // back to seconds, compared against the text in the file.
    let lines = lyrics::parse_lrc(SHEET, PPQ, &map());
    assert_eq!(lines.len(), 4, "a metadata tag became a lyric: {lines:?}");

    for (line, wanted) in lines.iter().zip(STAMPS) {
        let back = seconds_at(line.start_tick, PPQ, &map());
        assert!(
            (back - wanted).abs() < 0.001,
            "`{}` came back at {back}s and was written at {wanted}s",
            line.text
        );
    }
    // ⚠ And the inline syllable stamps too, not just the line heads — the whole
    // point of § F-14 is the syllable.
    let first = &lines[1];
    assert_eq!(first.syllables.len(), 2, "the inline markers were lost");
    let word = seconds_at(first.syllables[1].tick, PPQ, &map());
    assert!(
        (word - 5.10).abs() < 0.001,
        "`{}` came back at {word}s and was written at 5.10s",
        first.syllables[1].text
    );
}

#[test]
fn a_saved_sheet_reopens_on_the_same_ticks() {
    // ⛔ **The half that only the file can prove.** `Project::lyrics` is a new
    // `serde(default)` field, and "the field that did not survive the file" is
    // this project's recorded shape of failure.
    let (mut project, track) = session();
    let lines = lyrics::parse_lrc(SHEET, PPQ, &map());
    let sheet = LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: track,
        name: "Pale Hymnal".to_owned(),
        lines: lines.clone(),
    };
    commit(&mut project, ops::set_lyrics(sheet.clone()));

    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match wavelyne_project::file::from_bytes(&bytes) {
        Ok(opened) => opened.project,
        Err(error) => panic!("the project would not read back: {error}"),
    };

    let back = match reopened.lyric_track(sheet.id) {
        Some(found) => found,
        None => panic!("the lyric track did not survive the file"),
    };
    assert_eq!(back.lines, lines, "the sheet came back on different ticks");
    assert_eq!(back.linked_track_id, track, "the sheet lost its vocal");
    assert_eq!(
        reopened.lyrics_for(track).map(|found| found.id),
        Some(sheet.id),
        "the reopened project could not find the words for the track"
    );
}

#[test]
fn untimed_text_fills_the_span_it_was_given() {
    // § F-14: *"Untimed text distributes across the section and is then dragged
    // into place."* ⛔ The first line starts where the section does and the last
    // ends where it ends — a sheet whose final word fell past the section is one
    // whose highlight never lights on the line a producer is watching for.
    let bar = u64::from(PPQ) * 4;
    let lines = lyrics::parse_txt("Cold iron\n\nunder the door\nand the hymn\n", bar, bar * 5);
    assert_eq!(lines.len(), 3, "a blank line became a block: {lines:?}");
    assert_eq!(lines[0].start_tick, bar);
    assert_eq!(lines[2].end_tick, bar * 5);
    for pair in lines.windows(2) {
        assert!(
            pair[0].end_tick <= pair[1].start_tick,
            "two untimed lines overlap"
        );
    }
}

#[test]
fn a_hostile_file_errors_and_never_panics() {
    // ⛔ **A `.lrc` off the internet is untrusted input**, exactly as a `.wavelyne`
    // is. Every one of these used to be a way to make a parser allocate or
    // index from a number somebody else chose.
    let map = map();

    // A file larger than anything a song's words could be.
    let huge = vec![b'x'; MAX_LYRIC_FILE_BYTES + 1];
    assert_eq!(
        lyrics::read(&huge, true, 0, 100, PPQ, &map),
        Err(LyricReadError::TooBig)
    );

    // Bytes that are not text at all.
    assert_eq!(
        lyrics::read(&[0xff, 0xfe, 0xfd], false, 0, 100, PPQ, &map),
        Err(LyricReadError::NotText)
    );

    // ⛔ Two hundred thousand lines, and the bound holds. ⚠ Built here rather
    // than committed as a fixture: a 200 000-line file in the repository is a
    // megabyte nobody would ever read.
    let many = "[00:00.10]la\n".repeat(200_000);
    let lines = lyrics::parse_lrc(&many, PPQ, &map);
    assert!(
        lines.len() <= MAX_LINES,
        "a hostile file produced {} lines",
        lines.len()
    );

    // ⛔ One line of ten megabytes, cut on a character boundary rather than
    // panicking in the middle of a code point.
    let long = format!("[00:00.00]{}\n", "é".repeat(5_000_000));
    let cut = lyrics::parse_lrc(&long, PPQ, &map);
    assert_eq!(cut.len(), 1);
    assert!(cut[0].text.len() <= MAX_LYRIC_TEXT);

    // ⛔ `[99:99.99]` is not a time, and is refused rather than placed an hour
    // into a session where nobody would ever find it.
    assert_eq!(
        lyrics::read(b"[99:99.99]Nowhere\n", true, 0, 100, PPQ, &map),
        Err(LyricReadError::Empty)
    );
}

#[test]
fn the_model_refuses_a_sheet_the_lane_could_not_draw() {
    // ⛔ **`Project::check`'s arm is not compile-enforced** — the outer match
    // ends in a `(target, value) => Err(WrongValue)` fallback — so it is asked
    // here directly, through `commit`, which is the only thing that runs it.
    let (mut project, track) = session();

    // Lines out of order: `line_at` binary-searches, so this would answer
    // nonsense rather than fail.
    let backwards = LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: track,
        name: "Backwards".to_owned(),
        lines: vec![
            lyrics::LyricLine {
                start_tick: 3840,
                end_tick: 7680,
                text: "second".to_owned(),
                syllables: Vec::new(),
            },
            lyrics::LyricLine {
                start_tick: 0,
                end_tick: 3840,
                text: "first".to_owned(),
                syllables: Vec::new(),
            },
        ],
    };
    assert!(
        project.commit(ops::set_lyrics(backwards), 3).is_err(),
        "an out-of-order sheet was accepted"
    );

    // A sheet linked to a track that is not in the project.
    let orphan = LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: TrackId::new(),
        name: "Orphan".to_owned(),
        lines: Vec::new(),
    };
    assert!(
        project.commit(ops::set_lyrics(orphan), 4).is_err(),
        "a sheet with no vocal was accepted"
    );

    // A syllable outside its own line, which is a highlight that can never
    // light.
    let stray = LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: track,
        name: "Stray".to_owned(),
        lines: vec![lyrics::LyricLine {
            start_tick: 0,
            end_tick: 960,
            text: "one".to_owned(),
            syllables: vec![lyrics::LyricSyllable {
                tick: 5_000,
                text: "one".to_owned(),
            }],
        }],
    };
    assert!(
        project.commit(ops::set_lyrics(stray), 5).is_err(),
        "a syllable outside its line was accepted"
    );
}
