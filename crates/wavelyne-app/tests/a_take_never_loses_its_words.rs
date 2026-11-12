//! ⛔⛔ **REWRITING A VERSE DOES NOT REWRITE HISTORY** — TASK-118, § F-14.
//!
//! § F-14 names three things the Lyric Lane must never do, and this file holds
//! the second: *"Never lose the lyric a take was cut against — the snapshot is
//! part of the take."*
//!
//! ⛔ **A single mutable sheet breaks that silently, which is why it is here.**
//! A producer sings four takes to a verse and then fixes a line. With one sheet
//! edited in place, all four takes now claim to have been sung to words that did
//! not exist when they were recorded — and **nothing anywhere says so**, because
//! the snapshot id still resolves to a sheet. So the first edit after a take
//! lands forks: `wavelyne_app::lyrics::sheet_for_edit` mints a new id and leaves
//! the old sheet where it is, and `Project::lyrics_for` answers the newest.
//!
//! ▶ **Watch it go red**: delete the `if project.snapshots_of(sheet.id) > 0`
//! branch from `sheet_for_edit` in `crates/wavelyne-app/src/lyrics.rs`, so every
//! edit writes back into the same id. [`a_rewrite_does_not_reach_a_take_already_sung`]
//! then finds the take's words changed under it.
//!
//! ⚠ It also holds the seam's other two claims, because both are places a whole
//! correct mechanism could sit with nothing driving it: [`view`] fills the punch
//! range from the RECORDER's own `punch_span`, and every [`LyricEdit`] becomes a
//! gesture that `Project::commit` actually accepts.

use wavelyne_app::lyrics::{self, LyricEdit};
use wavelyne_project::lyrics::LyricTrack;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AuthorId, ClipId, TrackId};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const BAR: u64 = 3840;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> wavelyne_project::op::Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

fn session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Lyrics", 0);
    let track = Track::new(TrackKind::Audio, "Lead vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    (project, id)
}

/// Runs one edit through the seam and commits whatever it built.
fn edit(project: &mut Project, track: TrackId, edit: &LyricEdit, at: i64) {
    let gesture = match lyrics::gesture(project, &track.to_string(), edit) {
        Ok(gesture) => gesture,
        Err(why) => panic!("the seam refused {edit:?}: {why}"),
    };
    commit(project, gesture, at);
}

fn source() -> AudioSource {
    let mut sha256 = [0_u8; 32];
    for (index, slot) in sha256.iter_mut().enumerate() {
        *slot = (index as u8).wrapping_mul(11).wrapping_add(5);
    }
    AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "Vocal take".to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000 * 8,
        peaks_chunk: None,
        sha256,
        need: None,
        recorded: true,
    }
}

fn take(project: &mut Project, track: TrackId, at: i64) -> ClipId {
    let operation = commit(
        project,
        ops::record_take(project, source(), track, 0, BAR * 4, "Take"),
        at,
    );
    for held in &operation.edits {
        if let wavelyne_project::Value::Clip(clip) = &held.after {
            return clip.id;
        }
    }
    panic!("the take carried no clip");
}

/// The words a take says it was sung to.
fn words_of(project: &Project, clip: ClipId) -> Option<String> {
    let snapshot = project.clip(clip)?.lyric_snapshot?;
    project
        .lyric_track(snapshot)
        .map(|found| lines_of(found).join(" / "))
}

fn lines_of(sheet: &LyricTrack) -> Vec<String> {
    sheet.lines.iter().map(|line| line.text.clone()).collect()
}

#[test]
fn a_rewrite_does_not_reach_a_take_already_sung() {
    // ⛔⛔ **THE ASSERTION § F-14 EXISTS FOR.**
    let (mut project, track) = session();
    edit(
        &mut project,
        track,
        &LyricEdit::Link {
            name: "Verse".to_owned(),
        },
        2,
    );
    edit(
        &mut project,
        track,
        &LyricEdit::AddLine {
            start_tick: 0,
            end_tick: BAR * 4,
            text: "cold iron under the door".to_owned(),
        },
        3,
    );

    let sung = take(&mut project, track, 4);
    assert_eq!(
        words_of(&project, sung).as_deref(),
        Some("cold iron under the door"),
        "the take landed without the words on screen"
    );

    // The producer fixes the line the next morning.
    edit(
        &mut project,
        track,
        &LyricEdit::SetLine {
            line: 0,
            text: "warm iron under the door".to_owned(),
        },
        5,
    );

    // ⛔ The lane draws the new words…
    let current = match project.lyrics_for(track) {
        Some(sheet) => lines_of(sheet),
        None => panic!("the track lost its words"),
    };
    assert_eq!(current, vec!["warm iron under the door".to_owned()]);

    // ⛔⛔ …and the take still says what it was sung to.
    assert_eq!(
        words_of(&project, sung).as_deref(),
        Some("cold iron under the door"),
        "the rewrite reached back into a take that was already sung"
    );
}

#[test]
fn a_second_edit_before_the_next_take_does_not_fork_again() {
    // ⚠ **One fork per generation of takes, not one per keystroke.** A producer
    // typing a verse must not make a sheet per character, and the fresh sheet has
    // no snapshots until the next take lands.
    let (mut project, track) = session();
    edit(
        &mut project,
        track,
        &LyricEdit::Link {
            name: "Verse".to_owned(),
        },
        2,
    );
    edit(
        &mut project,
        track,
        &LyricEdit::AddLine {
            start_tick: 0,
            end_tick: BAR * 4,
            text: "one".to_owned(),
        },
        3,
    );
    take(&mut project, track, 4);

    let before = project.lyrics().len();
    for (index, text) in ["two", "three", "four"].iter().enumerate() {
        edit(
            &mut project,
            track,
            &LyricEdit::SetLine {
                line: 0,
                text: (*text).to_owned(),
            },
            5 + index as i64,
        );
    }
    assert_eq!(
        project.lyrics().len(),
        before + 1,
        "three edits made more than one fork"
    );
}

#[test]
fn the_punch_the_prompter_jumps_to_is_the_recorders_own() {
    // ⛔ § F-14: *"arming a punch range scrolls the prompter to that range's
    // first line."* ⛔ **From `mixer::punch_span`, the SAME function
    // `sync_punch` hands `Arm::set_punch`** — so the place the words jump to and
    // the range the recorder physically cannot write outside are one answer.
    let (mut project, track) = session();
    let view = match lyrics::view(&project, &track.to_string()) {
        Ok(view) => view,
        Err(why) => panic!("the view refused: {why}"),
    };
    assert_eq!(view.punch, None, "a punch appeared with nothing drawn");
    assert_eq!(view.track_name, "Lead vocal");
    assert_eq!(view.lyrics, None);

    // A drawn blank span is what a punch is.
    commit(
        &mut project,
        ops::add_clip(ops::blank_clip(track, BAR * 2, BAR * 2, "Punch")),
        2,
    );
    let view = match lyrics::view(&project, &track.to_string()) {
        Ok(view) => view,
        Err(why) => panic!("the view refused: {why}"),
    };
    let wanted = wavelyne_app::mixer::punch_span(&project, track, 0);
    assert_eq!(
        view.punch.map(|span| (span.from_tick, span.to_tick)),
        wanted,
        "the prompter and the recorder disagree about where the punch is"
    );
    assert_eq!(wanted, Some((BAR * 2, BAR * 4)));
}

#[test]
fn a_line_dropped_exactly_on_another_lines_start_lands_rather_than_being_refused() {
    // ⛔⛔ CRAPP11 — **equal starts.** `reorder` shortened the earlier of two
    // lines to end where the next began, which for two lines starting on the
    // SAME tick is no room at all: it made a one-tick line that still overlapped,
    // and `Project::check` refused the whole drag.
    let (mut project, track) = session();
    edit(
        &mut project,
        track,
        &LyricEdit::Link {
            name: "Verse".to_owned(),
        },
        2,
    );
    for (at, (start, text)) in [(0, "first"), (BAR, "second")].into_iter().enumerate() {
        edit(
            &mut project,
            track,
            &LyricEdit::AddLine {
                start_tick: start,
                end_tick: start + BAR,
                text: text.to_owned(),
            },
            3 + at as i64,
        );
    }
    // The second line, dragged onto the first one's start.
    let gesture = lyrics::gesture(
        &project,
        &track.to_string(),
        &LyricEdit::MoveLine {
            line: 1,
            start_tick: 0,
            end_tick: BAR,
        },
    )
    .unwrap_or_else(|why| panic!("the seam refused the drag: {why}"));
    // ⚠ Review of 2026-09-25 (item 6): the line after `first` is exactly where
    // `second` came from, so under the rule below this drop changes nothing —
    // `Ok(None)`, an empty gesture, which is not a refusal. (This asserted
    // `Ok(Some(_))`, which only the squashing rule could produce.)
    if let Err(refused) = project.commit(gesture, 9) {
        panic!("⛔ a drop on another line's start was refused: {refused:?}");
    }
    let sheet = match project.lyrics_for(track) {
        Some(sheet) => sheet.clone(),
        None => panic!("the track lost its words"),
    };
    assert!(wavelyne_project::lyrics::is_valid(&sheet));
    assert_eq!(sheet.lines.len(), 2, "a line was lost");
    // ⛔⛔ Review of 2026-09-25 (item 6): this used to accept the dragged line at
    // tick 1 — which it only reached by squashing the line it landed on to ONE
    // tick, gone from the prompter. ⚠ The rule now: a line dropped exactly on
    // another's start lands directly AFTER that line, and the line it landed on
    // is not touched. Here that is where it came from.
    let landed_on = sheet
        .lines
        .iter()
        .find(|line| line.text == "first")
        .expect("the line it landed on");
    assert_eq!(
        (landed_on.start_tick, landed_on.end_tick),
        (0, BAR),
        "⛔ the line it landed on was squashed"
    );
    let dragged = sheet
        .lines
        .iter()
        .find(|line| line.text == "second")
        .expect("the dragged line");
    assert_eq!(
        (dragged.start_tick, dragged.end_tick),
        (BAR, BAR * 2),
        "the dragged line did not land after the line it was dropped on"
    );
}

/// Lines — the first carrying two syllables when it has room for them — and
/// one line moved, by the same seam the lane's drag uses.
fn drop_line(lines: &[(u64, u64, &str)], line: u32, start_tick: u64, end_tick: u64) -> LyricTrack {
    let (mut project, track) = session();
    edit(
        &mut project,
        track,
        &LyricEdit::Link {
            name: "Verse".to_owned(),
        },
        2,
    );
    for (at, (start, end, text)) in lines.iter().enumerate() {
        edit(
            &mut project,
            track,
            &LyricEdit::AddLine {
                start_tick: *start,
                end_tick: *end,
                text: (*text).to_owned(),
            },
            3 + at as i64,
        );
    }
    if lines[0].1 - lines[0].0 >= 2 {
        edit(
            &mut project,
            track,
            &LyricEdit::SplitSyllables {
                line: 0,
                syllables: vec![
                    wavelyne_project::lyrics::LyricSyllable {
                        tick: lines[0].0,
                        text: "ver".to_owned(),
                    },
                    wavelyne_project::lyrics::LyricSyllable {
                        tick: lines[0].0 + (lines[0].1 - lines[0].0) / 2,
                        text: "ses".to_owned(),
                    },
                ],
            },
            20,
        );
    }
    let gesture = lyrics::gesture(
        &project,
        &track.to_string(),
        &LyricEdit::MoveLine {
            line,
            start_tick,
            end_tick,
        },
    )
    .unwrap_or_else(|why| panic!("the seam refused the drag: {why}"));
    match project.commit(gesture, 21) {
        Ok(Some(_)) => {}
        other => panic!("⛔ the drop was refused: {other:?}"),
    }
    match project.lyrics_for(track) {
        Some(sheet) => sheet.clone(),
        None => panic!("the track lost its words"),
    }
}

fn line<'a>(sheet: &'a LyricTrack, text: &str) -> &'a wavelyne_project::lyrics::LyricLine {
    match sheet.lines.iter().find(|line| line.text == text) {
        Some(found) => found,
        None => panic!("⛔ the line {text:?} was lost: {:?}", sheet.lines),
    }
}

#[test]
fn a_line_dropped_on_another_lines_start_leaves_that_line_and_its_words_alone() {
    // ⛔⛔ Review of 2026-09-25 (item 6): the line landed on was shortened to
    // ONE tick — its second syllable deleted with the part that was cut — and
    // vanished from the prompter.
    let sheet = drop_line(
        &[
            (0, BAR, "first"),
            (BAR * 2, BAR * 3, "second"),
            (BAR * 4, BAR * 5, "third"),
        ],
        2,
        0,
        BAR,
    );
    assert!(wavelyne_project::lyrics::is_valid(&sheet));
    let first = line(&sheet, "first");
    assert_eq!(
        (first.start_tick, first.end_tick),
        (0, BAR),
        "⛔ the line it landed on was squashed to {}..{}",
        first.start_tick,
        first.end_tick
    );
    assert_eq!(
        first.syllables.len(),
        2,
        "⛔ the line it landed on lost its words: {:?}",
        first.syllables
    );
    // ⚠ The dropped line lands directly after it, keeping its own length.
    let third = line(&sheet, "third");
    assert_eq!((third.start_tick, third.end_tick), (BAR, BAR * 2));
    let second = line(&sheet, "second");
    assert_eq!((second.start_tick, second.end_tick), (BAR * 2, BAR * 3));
}

#[test]
fn a_drop_on_a_start_never_moves_a_line_nobody_touched() {
    // ⛔⛔ Review of 2026-09-25 (item 6): a line starting one tick after the one
    // landed on was BUMPED a tick by the tie-break — a line the producer never
    // touched, moved.
    let sheet = drop_line(
        &[
            (0, 1, "first"),
            (1, BAR, "neighbour"),
            (BAR * 4, BAR * 5, "dropped"),
        ],
        2,
        0,
        BAR,
    );
    assert!(wavelyne_project::lyrics::is_valid(&sheet));
    let first = line(&sheet, "first");
    assert_eq!((first.start_tick, first.end_tick), (0, 1));
    let neighbour = line(&sheet, "neighbour");
    assert_eq!(
        (neighbour.start_tick, neighbour.end_tick),
        (1, BAR),
        "⛔ a line nobody touched was moved"
    );
    // ⚠ After the first line is the neighbour's start, so after THAT one.
    let dropped = line(&sheet, "dropped");
    assert_eq!((dropped.start_tick, dropped.end_tick), (BAR, BAR * 2));
}

#[test]
fn every_edit_the_lane_can_make_becomes_an_operation_the_model_accepts() {
    // ⛔ **Every variant, driven through the real `commit`.** A `LyricEdit` arm
    // that built a gesture `Project::check` refuses would look exactly like one
    // that works — and `check`'s lyric arm is NOT compile-enforced, because the
    // outer match ends in a `(target, value) => Err(WrongValue)` fallback.
    let (mut project, track) = session();
    let name = track.to_string();

    edit(
        &mut project,
        track,
        &LyricEdit::Link {
            name: "Verse A".to_owned(),
        },
        2,
    );
    edit(
        &mut project,
        track,
        &LyricEdit::AddLine {
            start_tick: 0,
            end_tick: BAR,
            text: "first".to_owned(),
        },
        3,
    );
    edit(
        &mut project,
        track,
        &LyricEdit::AddLine {
            start_tick: BAR,
            end_tick: BAR * 2,
            text: "second".to_owned(),
        },
        4,
    );
    edit(
        &mut project,
        track,
        &LyricEdit::SetLine {
            line: 1,
            text: "second, again".to_owned(),
        },
        5,
    );
    edit(
        &mut project,
        track,
        &LyricEdit::SplitSyllables {
            line: 0,
            syllables: vec![
                wavelyne_project::lyrics::LyricSyllable {
                    tick: 0,
                    text: "fir".to_owned(),
                },
                wavelyne_project::lyrics::LyricSyllable {
                    tick: 480,
                    text: "st".to_owned(),
                },
            ],
        },
        6,
    );
    // ⛔ A drag past the next line REORDERS rather than being refused — and the
    // syllables move with it, or `check` would reject the whole gesture for a
    // highlight that fell outside its own line.
    edit(
        &mut project,
        track,
        &LyricEdit::MoveLine {
            line: 0,
            start_tick: BAR * 3,
            end_tick: BAR * 4,
        },
        7,
    );
    let sheet = match project.lyrics_for(track) {
        Some(sheet) => sheet.clone(),
        None => panic!("the track lost its words"),
    };
    assert_eq!(lines_of(&sheet), vec!["second, again", "first"]);
    for line in &sheet.lines {
        for syllable in &line.syllables {
            assert!(
                syllable.tick >= line.start_tick && syllable.tick < line.end_tick,
                "a syllable was left behind by the drag"
            );
        }
    }

    // A whole-sheet replace, the shape an import commits.
    let lines = match lyrics::read(&project, b"[00:00.00]imported\n", "words.lrc", 0, BAR) {
        Ok(lines) => lines,
        Err(why) => panic!("the reader refused: {why}"),
    };
    edit(&mut project, track, &LyricEdit::Replace { lines }, 8);
    assert_eq!(
        project.lyrics_for(track).map(lines_of),
        Some(vec!["imported".to_owned()])
    );

    edit(&mut project, track, &LyricEdit::RemoveLine { line: 0 }, 9);
    assert_eq!(project.lyrics_for(track).map(lines_of), Some(Vec::new()));

    // ⛔ And the snapshot, both ways round.
    let clip = ops::blank_clip(track, 0, BAR, "Punch");
    let clip_id = clip.id;
    commit(&mut project, ops::add_clip(clip), 10);
    let sheet_id = match project.lyrics_for(track) {
        Some(sheet) => sheet.id,
        None => panic!("the track lost its words"),
    };
    edit(
        &mut project,
        track,
        &LyricEdit::SetSnapshot {
            clip: clip_id.to_string(),
            lyrics: Some(sheet_id.to_string()),
        },
        11,
    );
    assert_eq!(
        project.clip(clip_id).and_then(|found| found.lyric_snapshot),
        Some(sheet_id)
    );

    // ⛔ **The delete guard is a real refusal, not a comment.** § F-14: never
    // lose the lyric a take was cut against.
    let refused = lyrics::gesture(&project, &name, &LyricEdit::Unlink { confirmed: false });
    assert!(
        refused.is_err(),
        "a sheet a take points at was deleted without a word"
    );
    edit(
        &mut project,
        track,
        &LyricEdit::Unlink { confirmed: true },
        12,
    );
    assert_eq!(project.lyrics_for(track), None);
}

#[test]
fn the_seam_refuses_what_the_page_could_have_made_up() {
    // ⛔ **A page can hand a command any string.** Every one of these is a
    // refusal with a sentence rather than a panic or a silent no-op.
    let (project, track) = session();
    assert!(lyrics::view(&project, "not-a-uuid").is_err());
    assert!(lyrics::view(&project, &TrackId::new().to_string()).is_err());
    assert!(lyrics::gesture(
        &project,
        &track.to_string(),
        &LyricEdit::SetLine {
            line: 0,
            text: "nothing to edit".to_owned(),
        }
    )
    .is_err());

    let path = "C:\\Users\\somebody\\Documents\\words.lrc";
    // ⚠ A real-looking Windows path with a username, because the thing being
    // asserted is that the NAME chooses the parser and the path is never kept.
    assert!(lyrics::read(&project, b"[00:00.00]hello\n", path, 0, BAR).is_ok());
    assert!(lyrics::read(&project, &[0xff, 0xfe], "words.txt", 0, BAR).is_err());
}
