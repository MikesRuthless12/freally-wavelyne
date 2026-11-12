//! ⛔⛔ **READ ALOUD'S VOICE WHERE THE WEB VIEW HAS NONE** — Phase M5, TASK-404.
//!
//! `tts_speak { text, rate }` and `tts_stop`, Handscore's two commands under its names, answered
//! by the shipped bridge (`score::speech`, carried from Handscore's `plugin/src/speech.rs`): the
//! user's own Speech Dispatcher or espeak-ng on Linux, never bundled and no voice model shipped
//! (charter rule 2); refused everywhere else, where the page speaks through `speechSynthesis` —
//! and, with no program to run, the page's reader bar says no voice is installed.
//!
//! - arguments it does not take are refused as such: a text past the limit, a rate that is no
//!   number, a field it does not know, either one missing;
//! - `tts_stop` always answers;
//! - off Linux, a speech is refused with Handscore's own key (`error.speechFailed`, already in the
//!   page's catalogues) and why.

use wavelyne_app::score::Bridge;
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::template::Template;
use wavelyne_project::AuthorId;
use serde_json::{json, Value};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// One request through the shipped bridge, the whole response as JSON — and nothing committed.
fn ask(command: &str, args: Option<Value>) -> Value {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let body = match args {
        Some(args) => json!({ "id": 4, "command": command, "args": args }),
        None => json!({ "id": 4, "command": command }),
    };
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        &mut session,
        &Observed::default(),
        1,
    );
    assert!(!answer.committed, "{command} changes no project");
    serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"))
}

#[test]
fn arguments_it_does_not_take_are_refused_as_such() {
    let too_long = "a".repeat(20_001);
    for args in [
        json!({ "text": too_long, "rate": 1.0 }),
        json!({ "text": "Sit tall.", "rate": "fast" }),
        json!({ "text": "Sit tall." }),
        json!({ "rate": 1.0 }),
        json!({ "text": "Sit tall.", "rate": 1.0, "voice": "x" }),
    ] {
        let reply = ask("tts_speak", Some(args.clone()));
        assert_eq!(reply["error"]["key"], "bridge.badArgs", "{args}: {reply}");
        assert_eq!(reply["error"]["args"]["command"], "tts_speak", "{reply}");
    }
}

#[test]
fn tts_stop_always_answers() {
    let reply = ask("tts_stop", None);
    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(reply["ok"], Value::Null);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn off_linux_the_page_speaks_and_the_bridge_says_why_it_does_not() {
    let reply = ask(
        "tts_speak",
        Some(json!({ "text": "Sit tall.", "rate": 1.0 })),
    );
    assert_eq!(reply["error"]["key"], "error.speechFailed", "{reply}");
    let reason = reply["error"]["args"]["reason"]
        .as_str()
        .unwrap_or_default();
    assert!(reason.contains("speechSynthesis"), "{reply}");
}
