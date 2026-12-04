//! ⛔⛔ **EVERY ONE OF HANDSCORE'S COMMANDS HAS A FATE, AND NOT ONE GENERATION
//! COMMAND IS ANSWERED** — TASK-351.
//!
//! ▶ Handscore's page sends 176 command names. The bridge answers a handful in
//! Phase M2 and refuses the rest, and each refusal is a decision written down in
//! `crates/wavelyne-app/src/score/commands.json` with its reason. ⛔ A name the
//! map forgot would be refused as *unknown* — indistinguishable on the page
//! from a typo — so the map is held here to Handscore's own list, kept as a
//! checked-in copy (`handscore-commands.txt`) because Handscore's repository
//! leaves at phase ME.
//!
//! ⛔⛔ **No generator is built into Wavelyne** (owner, 2026-10-28): MIDI Master
//! is the generator, and it ships beside Wavelyne as a plugin. A `never` row
//! the registry answered would be the generator coming back in through the
//! side door, so that is a failure here, by name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use wavelyne_app::score::{self, Bridge, Fate};

// ⚠ Workspace dependencies this test does not use.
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
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// Handscore's `COMMANDS`, as the checked-in copy lists them.
fn handscore() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/score/handscore-commands.txt");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| {
            panic!("the copy of Handscore's command list is checked in: {error}")
        })
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_copy_is_handscores_whole_list() {
    let names = handscore();
    let unique: BTreeSet<&String> = names.iter().collect();
    // ⚠ The count Handscore's `COMMANDS` had at 7949472, so a copy cut short
    // in an edit cannot pass as the whole list.
    assert_eq!(names.len(), 176, "Handscore answered 176 commands");
    assert_eq!(unique.len(), names.len(), "a name is listed twice");
}

#[test]
fn every_handscore_command_has_a_fate_and_a_reason() {
    let names: BTreeSet<String> = handscore().into_iter().collect();
    let mapped: BTreeSet<String> = score::map().iter().map(|row| row.name.clone()).collect();

    let missing: Vec<&String> = names.difference(&mapped).collect();
    assert!(
        missing.is_empty(),
        "{} of Handscore's commands have no fate in commands.json: {missing:?}",
        missing.len()
    );
    // ⛔ A row Handscore never had is Wavelyne's own, and says so (TASK-372's
    // `stage_get`) — and a row that says so is not one of Handscore's.
    let own: BTreeSet<String> = score::map()
        .iter()
        .filter(|row| !row.handscore)
        .map(|row| row.name.clone())
        .collect();
    let strangers: Vec<&String> = mapped.difference(&names).collect();
    let unmarked: Vec<&&String> = strangers
        .iter()
        .filter(|name| !own.contains(**name))
        .collect();
    assert!(
        unmarked.is_empty(),
        "commands.json names commands Handscore never had, not marked `\"handscore\": false`: {unmarked:?}"
    );
    let misnamed: Vec<&String> = own.intersection(&names).collect();
    assert!(
        misnamed.is_empty(),
        "Handscore's own commands marked `\"handscore\": false`: {misnamed:?}"
    );
    assert!(
        own.contains("stage_get"),
        "the stage's own command is Wavelyne's: {own:?}"
    );
    assert_eq!(
        mapped.len(),
        score::map().len(),
        "a command has more than one row"
    );
    for row in score::map() {
        assert!(
            !row.reason.trim().is_empty(),
            "{} says no reason for its fate",
            row.name
        );
    }
}

#[test]
fn no_generation_command_is_registered() {
    let bridge = Bridge::shipped();
    for handler in bridge.answers() {
        let row = score::row(handler.name)
            .unwrap_or_else(|| panic!("{} is answered and has no row in the map", handler.name));
        assert!(
            row.fate.may_answer(),
            "⛔ {} is answered, and its fate is {:?}: {}",
            handler.name,
            row.fate,
            row.reason
        );
    }
    // ⛔ And by name, so a row moved out of `never` cannot carry its command in:
    // these ARE the generator, whatever the map says of them.
    for generator in [
        "generate",
        "reroll_part",
        "redream",
        "roster_search",
        "roster_entry",
        "drums_add",
        "flip",
        "song_new",
        "song_fill",
        "song_reroll",
        "song_redream",
    ] {
        assert!(
            bridge.answers().all(|handler| handler.name != generator),
            "⛔ the generator's {generator} is answered"
        );
        assert_eq!(
            score::row(generator).map(|row| row.fate),
            Some(Fate::Never),
            "{generator} is generation, and its fate must say never"
        );
    }
}

#[test]
fn the_registry_answers_exactly_the_rows_marked_answered() {
    let answered: BTreeMap<&str, Option<bool>> = score::map()
        .iter()
        .filter(|row| row.answered)
        .map(|row| (row.name.as_str(), row.mutates))
        .collect();
    let bridge = Bridge::shipped();
    let registered: BTreeMap<&str, bool> = bridge
        .answers()
        .map(|handler| (handler.name, handler.mutates()))
        .collect();

    let marked: BTreeSet<&str> = answered.keys().copied().collect();
    let handled: BTreeSet<&str> = registered.keys().copied().collect();
    assert_eq!(
        marked, handled,
        "the map's answered rows and the registry's handlers are different sets"
    );
    for (name, mutates) in &answered {
        // ⛔ A mutation is one `Operation`, and the handler's KIND is what
        // makes it so — the map saying otherwise is a mutation with no commit.
        assert_eq!(
            *mutates,
            Some(registered[name]),
            "{name}: the map says mutates {mutates:?}, the handler says {}",
            registered[name]
        );
    }
}

#[test]
fn an_answered_row_is_of_a_fate_that_may_be_answered() {
    for row in score::map().iter().filter(|row| row.answered) {
        assert!(
            row.fate.may_answer(),
            "{} is marked answered and its fate is {:?}",
            row.name,
            row.fate
        );
    }
}
