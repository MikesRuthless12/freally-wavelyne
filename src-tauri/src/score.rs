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

use wavelyne_app::score::{Bridge, Response};

use crate::{now_ms, reproject, with_session, Audio, Project};

/// ⛔ **The bridge, built once.** ⚠ `Bridge::shipped` copies its handler table,
/// and every one of the page's requests — the transport it polls among them —
/// used to build a fresh one. The bridge holds no state of its own, so one
/// serves them all.
static BRIDGE: std::sync::LazyLock<Bridge> = std::sync::LazyLock::new(Bridge::shipped);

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
#[tauri::command(async)]
pub(crate) fn score(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    body: String,
) -> Response {
    let (transport, ()) = audio.controls.observe(|| ());
    let answered = with_session(&project, |session| {
        BRIDGE.handle(body.as_bytes(), session, &transport, now_ms())
    });
    match answered {
        Ok(answer) => {
            if answer.committed {
                // ⚠ The page is answered either way: the edit is in the
                // project, and a mixer that could not be rebuilt says so on the
                // next seam read, as it does for every other command.
                let _ = reproject(&audio, &project);
            }
            answer.response
        }
        Err(reason) => Response::refused(body.as_bytes(), &reason),
    }
}
