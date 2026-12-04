//! ⛔⛔ **A PATTERN DRAWS EVERY STEP IT PLAYS** — R5A-6 and R5B-6, the M3
//! closeout's fifth review round (387.2, 2026-10-31).
//!
//! ▶ A row draws at most `MAX_STEPS` steps, and `shape_of` cut the steps
//! there while the pattern's LENGTH stayed whatever its bars said. ⚠ Sixteen
//! bars of sixteenths is 256 steps in 4/4 — the most a row draws — and 320
//! once the song's metre becomes 5/4: the rack drew 256 steps over a loop of
//! 320, so the last three bars and a quarter played and could not be seen or
//! edited. A peer's or a file's pattern of sixteen bars of thirty-seconds
//! (512 steps) arrived the same way, and *New pattern like…* copied the bars
//! without asking. ⛔ A pattern is as long as the steps it draws: its bars are
//! cut to the whole bars that fit, and `steps × step_ticks == length_ticks`.

use wavelyne_app::patternrack::{self, shape_of, PatternRackEdit};
use wavelyne_project::pattern::{Pattern, MAX_STEPS};
use wavelyne_project::project::{Project, TimeSigMark};
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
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
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// Commits a gesture, or says why not.
fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// A rack gesture, committed.
fn rack(project: &mut Project, edit: &PatternRackEdit, at: i64) {
    match patternrack::gesture(project, AuthorId::nil(), edit) {
        Ok(gesture) => commit(project, gesture, at),
        Err(refused) => panic!("the rack refused it: {refused}"),
    }
}

/// The pattern named `name`.
fn pattern_named(project: &Project, name: &str) -> Pattern {
    match project.patterns().iter().find(|found| found.name == name) {
        Some(found) => found.clone(),
        None => panic!("there is no pattern called {name}"),
    }
}

/// The song's metre, from bar 1.
fn in_metre(project: &mut Project, numerator: u8, denominator: u8, at: i64) {
    commit(
        project,
        ops::set_time_sig_map(vec![TimeSigMark {
            tick: 0,
            numerator,
            denominator,
        }]),
        at,
    );
}

/// ▶ A song in 4/4 with a MIDI track and a pattern *Hook*, sixteen bars of
/// sixteenths — the longest a row draws — then the song's metre set to 5/4.
fn a_long_hook_then_five_four() -> Project {
    let mut song = Project::new(AuthorId::nil(), "Song", 0);
    commit(
        &mut song,
        ops::add_track(Track::new(TrackKind::Midi, "Keys")),
        1,
    );
    rack(
        &mut song,
        &PatternRackEdit::AddPattern {
            name: "Hook".to_owned(),
            like: None,
        },
        2,
    );
    let hook = pattern_named(&song, "Hook").id;
    rack(
        &mut song,
        &PatternRackEdit::SetShape {
            pattern: hook.to_string(),
            bars: 16,
            grid: 16,
        },
        3,
    );
    in_metre(&mut song, 5, 4, 4);
    song
}

/// Asserts `pattern` draws every step it plays, in `song`.
fn draws_what_it_plays(song: &Project, pattern: &Pattern, what: &str) {
    let shape = shape_of(song, pattern);
    assert!(
        shape.steps <= MAX_STEPS,
        "⛔ {what}: {} steps, and a row draws at most {MAX_STEPS}",
        shape.steps
    );
    assert_eq!(
        u64::from(shape.steps) * shape.step_ticks,
        shape.length_ticks,
        "⛔⛔ {what}: {} bars of {} ticks play {} ticks, and the {} steps drawn cover {} — the \
         rest plays where nobody can see or edit it",
        shape.bars,
        shape.bar_ticks,
        shape.length_ticks,
        shape.steps,
        u64::from(shape.steps) * shape.step_ticks
    );
}

/// ⛔⛔ **SIXTEEN BARS OF SIXTEENTHS, ONCE THE SONG IS IN 5/4, PLAYS WHAT IT
/// DRAWS.**
#[test]
fn a_sixteen_bar_pattern_in_five_four_is_as_long_as_it_draws() {
    let song = a_long_hook_then_five_four();
    draws_what_it_plays(&song, &pattern_named(&song, "Hook"), "Hook in 5/4");
}

/// ⛔⛔ **A NEW PATTERN LIKE IT DOES TOO** — *New pattern like…* copied the
/// bars and the grid without asking whether they could be drawn.
#[test]
fn a_pattern_made_like_a_long_one_in_five_four_is_as_long_as_it_draws() {
    let mut song = a_long_hook_then_five_four();
    let hook = pattern_named(&song, "Hook").id;
    rack(
        &mut song,
        &PatternRackEdit::AddPattern {
            name: "Hook 2".to_owned(),
            like: Some(hook.to_string()),
        },
        5,
    );
    draws_what_it_plays(
        &song,
        &pattern_named(&song, "Hook 2"),
        "a pattern like Hook",
    );
}

/// ⛔ **A PEER'S OR A FILE'S SIXTEEN BARS OF THIRTY-SECONDS** — 512 steps in
/// 4/4, which `pattern::is_valid` passes: it cannot know the metre the
/// pattern will be counted in, so the drawing rule is `shape_of`'s.
#[test]
fn a_pattern_of_more_steps_than_a_row_draws_plays_only_what_it_draws() {
    let mut song = Project::new(AuthorId::nil(), "Song", 0);
    let mut long = Pattern::new("Long");
    long.bars = 16;
    long.grid = 32;
    assert!(
        wavelyne_project::pattern::is_valid(&long),
        "the fixture is a pattern a peer or a file may send"
    );
    commit(&mut song, ops::add_pattern(long.clone()), 1);
    draws_what_it_plays(
        &song,
        &pattern_named(&song, "Long"),
        "16 bars of 1/32 in 4/4",
    );
}
