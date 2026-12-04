//! ⛔⛔ **A MUTATION THROUGH HANDSCORE'S BRIDGE IS ONE UNDOABLE `Operation`** —
//! TASK-351.
//!
//! ▶ Handscore's handlers wrote the plugin's own state where they stood. Here
//! the project is Wavelyne's, and Build Philosophy § 4 holds: every mutation is
//! an `Operation`. The registry makes it structural — a mutating handler only
//! PLANS a gesture over a read-only view, and the bridge commits it through
//! `Session::commit` — and this is the test that the structure holds.
//!
//! ⚠ **None of Phase M2's own commands mutates** (`app_info`, `transport_get`,
//! `arrangement_get` all read), so the handler under test is planted here, as a
//! later phase's will be: the harness proves the path before anything rides it.

use serde_json::{json, Value};
use wavelyne_app::score::{keys, Bridge, BridgeError, Gesture, Handler, Reading};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AuthorId};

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

/// A tempo change, planned from the page's arguments.
fn plan_tempo(_: &Reading<'_>, args: Option<&Value>) -> Result<Gesture, BridgeError> {
    let bpm = args
        .and_then(|args| args.get("bpm"))
        .and_then(Value::as_f64)
        .filter(|bpm| bpm.is_finite())
        .ok_or_else(|| BridgeError::bad_args("tempo_set"))?;
    Ok(ops::set_tempo(bpm))
}

/// The tempo as the project now holds it.
fn tempo_reply(reading: &Reading<'_>) -> Value {
    json!({ "bpm": reading.session.project().tempo() })
}

fn bridge() -> Bridge {
    Bridge::shipped().with(Handler::mutate("tempo_set", plan_tempo, tempo_reply))
}

fn send(session: &mut Session, args: &Value) -> (Value, bool) {
    let body = json!({ "id": 2, "command": "tempo_set", "args": args }).to_string();
    let answer = bridge().handle(body.as_bytes(), session, &Observed::default(), 5);
    (
        serde_json::to_value(answer.response)
            .unwrap_or_else(|error| panic!("a response is JSON: {error}")),
        answer.committed,
    )
}

#[test]
fn a_mutation_lands_as_one_operation_and_one_undo_takes_it_back() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let before = session.project().tempo();
    let logged = session.project().log().len();
    let serial = session.serial();

    let (reply, committed) = send(&mut session, &json!({ "bpm": 87.0 }));
    assert_eq!(reply, json!({ "id": 2, "ok": { "bpm": 87.0 } }));
    assert!(
        committed,
        "the bridge says it committed, so the engine re-reads"
    );

    // ⛔ ONE operation: in the log, and in the producer's undo.
    assert_eq!(
        session.project().log().len(),
        logged + 1,
        "exactly one operation"
    );
    assert!(session.summary().can_undo, "it is the producer's to undo");
    assert_ne!(session.serial(), serial, "every window hears it");

    session.undo(6).expect("the undo applies");
    assert_eq!(session.project().tempo(), before, "one undo puts it back");
}

#[test]
fn a_plan_the_bridge_refuses_commits_nothing() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let logged = session.project().log().len();
    let (reply, committed) = send(&mut session, &json!({ "bpm": "fast" }));
    assert_eq!(reply["error"]["key"], keys::BAD_ARGS);
    assert!(!committed);
    assert_eq!(
        session.project().log().len(),
        logged,
        "nothing reached the log"
    );
}

#[test]
fn a_gesture_the_project_refuses_is_refused_whole() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let logged = session.project().log().len();
    // ⚠ Past the project's tempo range: the project, not the plan, says no.
    let (reply, committed) = send(&mut session, &json!({ "bpm": 1.0e6 }));
    assert!(!committed);
    assert_eq!(
        session.project().log().len(),
        logged,
        "nothing reached the log"
    );
    // ⛔ The session's own sentence, under the bridge's key, naming the command.
    assert_eq!(reply["id"], 2);
    assert_eq!(reply["error"]["key"], keys::REFUSED, "{reply}");
    assert_eq!(reply["error"]["args"]["command"], "tempo_set");
    assert!(
        reply["error"]["args"]["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "the refusal says why: {reply}"
    );
}

#[test]
fn a_read_never_commits() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let logged = session.project().log().len();
    for command in ["app_info", "transport_get", "arrangement_get"] {
        let body = json!({ "id": 3, "command": command }).to_string();
        let answer = bridge().handle(body.as_bytes(), &mut session, &Observed::default(), 7);
        assert!(!answer.committed, "{command} committed");
    }
    assert_eq!(session.project().log().len(), logged);
}
