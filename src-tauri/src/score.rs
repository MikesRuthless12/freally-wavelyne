//! ⛔⛔ **FREALLY HANDSCORE'S BRIDGE, BEHIND ONE TAURI COMMAND** — TASK-351.
//!
//! Handscore's page POSTed every command to its plugin's `/__rpc` as one
//! envelope, `{ id, command, args }`. ⛔ **The envelope still travels whole**:
//! the page hands it to this one command, which forwards it to
//! `wavelyne_app::score::Bridge` and gives back the bridge's own answer. So
//! not one of Handscore's command names changes, and the page's stores come
//! over as they were — only `src/score/lib/ipc.ts` learnt a new road.
//!
//! ⚠ **One command, not one per Handscore command**, and that is the point: the
//! roster here gains one entry however many of Handscore's commands come in,
//! and `scripts/check-commands.mjs` counts the bridge's answered set — from the
//! command map and the registry — as the page's reachable set on its own.
//!
//! ⛔ **It always answers with a `Response`**, never a rejection: a refusal is
//! `{ id, error }` in the page's catalog words, exactly as Handscore's was, so
//! the page has one way to learn of one.

use wavelyne_app::score::{Bridge, Cue, Response};
use wavelyne_audio::engine::Controls;

use crate::{
    ask_transport, capture_plugin_states, now_ms, reproject, sync_hosted_devices, with_session,
    Audio, Plugins, Project,
};

/// ⛔ **The bridge, built once.** ⚠ `Bridge::shipped` copies its handler table,
/// and every one of the page's requests — the transport it polls among them —
/// used to build a fresh one. The bridge holds no state of its own, so one
/// serves them all.
///
/// ⛔ **And it holds the lessons' desk** (Phase M5): while a lesson is open, the
/// producer's project is parked in it — see [`leave_lesson`].
pub(crate) static BRIDGE: std::sync::LazyLock<Bridge> = std::sync::LazyLock::new(Bridge::shipped);

/// ⛔ **One request from Handscore's page, answered** — the envelope as text,
/// the bridge's response back.
///
/// ⚠ **The transport is read first and outside the session's lock**: it is the
/// engine's atomics (`Controls::observe`, one consistent reading), and holding
/// the session while it spins for a block would make every other command wait
/// on the audio thread. ⛔ A committed gesture then has the engine re-read the
/// project, as every other committing command does through `reproject`.
///
/// ⛔ **`async`: never the UI thread.** A request takes the session's lock,
/// and `arrangement_get` and `song_craft` build and grade the whole stage
/// under it — work the window would otherwise stop drawing for.
///
/// ⛔⛔ **A lesson swaps the project and moves the transport** (Phase M5): a
/// swap (`replaced`) has the plugins follow the project now in the window, as
/// every door that replaces the project does; then the engine re-reads it; then
/// the lesson's transport cues are applied, in order.
///
/// ⛔⛔ **And entering one captures every hosted plugin's state first** (425.2,
/// AR9). ▶ Entering parks the producer's project, and the swap lets its plugins
/// go asking nothing of them — so the parked project held their state as of
/// the last save, and every tweak made in a plugin's own editor since was gone
/// when the lesson ended and they were loaded again. ⚠ The pull every door that
/// takes plugins away makes (`capture_plugin_states`), before the session is
/// locked: it is a round trip per plugin.
#[tauri::command(async)]
pub(crate) fn score(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    body: String,
) -> Response {
    if BRIDGE.enters_a_lesson(body.as_bytes()) {
        capture_plugin_states(&project, &plugins);
    }
    let (transport, ()) = audio.controls.observe(|| ());
    let answered = with_session(&project, |session| {
        BRIDGE.handle(body.as_bytes(), session, &transport, now_ms())
    });
    match answered {
        Ok(answer) => {
            if answer.replaced {
                sync_hosted_devices(&app, true);
            }
            if answer.committed || answer.replaced {
                // ⚠ The page is answered either way: the edit is in the
                // project, and a mixer that could not be rebuilt says so on the
                // next seam read, as it does for every other command.
                let _ = reproject(&audio, &project);
            }
            for cue in &answer.cues {
                // ⛔ TASK-679D: through the one door that wakes the playback
                // worker (`ask_transport`).
                match *cue {
                    Cue::Stop => ask_transport(&audio, Controls::stop),
                    Cue::Locate(subticks) => {
                        ask_transport(&audio, |transport| transport.locate(subticks));
                    }
                    Cue::Play => ask_transport(&audio, Controls::play),
                }
            }
            answer.response
        }
        Err(reason) => Response::refused(body.as_bytes(), &reason),
    }
}

/// ⛔⛔ **THE PRODUCER'S PROJECT PUT BACK, IF A LESSON HAS IT** — Phase M5
/// (TASK-401, owner 2026-11-04: *the producer's project is parked, and swapped
/// back*).
///
/// ⚠ **Every door that replaces the project, shares it or quits calls this
/// first** — New, Open, Open read-only, a room's snapshot either way, quitting
/// — so a project is never opened over the parked one, a room never receives
/// the lesson's, and the unsaved-changes rules that follow are about the
/// producer's own project. Answers whether it swapped; when it did, the
/// transport stops, the plugins follow and the engine re-reads.
pub(crate) fn leave_lesson(
    app: &tauri::AppHandle,
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
) -> bool {
    let left = with_session(project, |session| BRIDGE.leave_lesson(session)).unwrap_or(false);
    if left {
        ask_transport(audio, Controls::stop);
        sync_hosted_devices(app, true);
        let _ = reproject(audio, project);
    }
    left
}
