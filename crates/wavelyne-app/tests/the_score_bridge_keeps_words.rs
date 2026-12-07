//! ⛔⛔ **THE PRODUCER'S OWN WORDS, THROUGH HANDSCORE'S OWN TWO COMMANDS** —
//! TASK-395, FR-109.
//!
//! `words_get` and `words_add` are answered by the shipped bridge, under the
//! names Handscore's page sends, from `words.json` in this machine's data
//! folder — never from the project: a kept word changes nothing a project, its
//! undo or a room holds. ⚠ **One test in this file, on purpose**: it points
//! the data folder at a scratch directory through the environment, which is
//! the process's, and a second test running beside it would share it.

use serde_json::{json, Value};
use wavelyne_app::score::{keys, Bridge};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::template::Template;
use wavelyne_project::AuthorId;

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// One request through the shipped bridge: the whole response, and whether it
/// committed anything.
fn ask(session: &mut Session, body: &Value) -> (Value, bool) {
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        session,
        &Observed::default(),
        1,
    );
    let reply = serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    (reply, answer.committed)
}

#[test]
fn a_kept_word_is_this_machines_and_never_the_projects() {
    // ⛔ This machine's data folder, pointed at a scratch one for the test:
    // every variable `store::data_dir` reads, on every operating system.
    let scratch = std::env::temp_dir().join(format!("wavelyne-kept-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).expect("a scratch folder");
    for key in ["APPDATA", "HOME", "XDG_DATA_HOME"] {
        std::env::set_var(key, &scratch);
    }
    let folder = wavelyne_app::store::data_dir().expect("the scratch data folder");
    assert!(folder.starts_with(&scratch), "{folder:?}");

    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let revision = session.project().clone();

    let (empty, _) = ask(&mut session, &json!({ "id": 1, "command": "words_get" }));
    assert_eq!(empty["ok"], json!([]), "nothing kept yet: {empty}");

    let (kept, committed) = ask(
        &mut session,
        &json!({ "id": 2, "command": "words_add", "args": { "word": "Skrrt" } }),
    );
    assert_eq!(kept["ok"], json!(["skrrt"]), "{kept}");
    assert!(!committed, "⛔ a kept word is no operation on the project");
    assert_eq!(
        session.project(),
        &revision,
        "⛔ the project is exactly as it was"
    );
    assert!(
        folder.join("words.json").is_file(),
        "kept in words.json, in the data folder"
    );

    // ⛔ Only a word: a phrase, a syllable mark or a path is refused.
    for bad in ["two words", "la-la", "..\\evil", "../evil"] {
        let (refused, _) = ask(
            &mut session,
            &json!({ "id": 3, "command": "words_add", "args": { "word": bad } }),
        );
        assert_eq!(
            refused["error"]["key"],
            keys::BAD_ARGS,
            "{bad:?}: {refused}"
        );
    }
    // ⛔ And never a path or anything else the command does not take.
    for args in [
        json!({ "word": "ok", "path": "C:\\elsewhere\\words.json" }),
        json!({}),
        json!("skrrt"),
    ] {
        let (refused, _) = ask(
            &mut session,
            &json!({ "id": 4, "command": "words_add", "args": args }),
        );
        assert_eq!(refused["error"]["key"], keys::BAD_ARGS, "{refused}");
    }
    let (refused, _) = ask(
        &mut session,
        &json!({ "id": 5, "command": "words_get", "args": {} }),
    );
    assert_eq!(refused["error"]["key"], keys::BAD_ARGS, "{refused}");

    // Read again, as another window reads it.
    let (listed, _) = ask(&mut session, &json!({ "id": 6, "command": "words_get" }));
    assert_eq!(listed["ok"], json!(["skrrt"]), "{listed}");

    // ⛔⛔ The Spelling switch (owner, 2026-11-02: remembered per machine) is
    // one of this machine's preferences (`lyricSpelling`, `preferences.json`,
    // synced to every window) — never a file and a pair of commands of its own
    // (ALT#4). Neither is answered, and nothing is written for it.
    for (id, body) in [
        (7, json!({ "id": 7, "command": "lyrics_spelling_get" })),
        (
            8,
            json!({ "id": 8, "command": "lyrics_spelling_set", "args": { "on": false } }),
        ),
    ] {
        let (refused, committed) = ask(&mut session, &body);
        assert_eq!(
            refused["error"]["key"],
            keys::UNKNOWN_COMMAND,
            "#{id}: {refused}"
        );
        assert!(!committed);
    }
    assert!(
        !folder.join("lyrics.json").exists(),
        "⛔ a second settings file beside the preferences"
    );
    assert_eq!(session.project(), &revision, "⛔ the project is as it was");

    let _ = std::fs::remove_dir_all(&scratch);
}
