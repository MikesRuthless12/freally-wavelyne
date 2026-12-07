//! # ⛔⛔ Freally Handscore's bridge, behind one Tauri command — TASK-351
//!
//! Handscore's page talked to its plugin through one seam: `invoke(command,
//! args)` POSTed `{ id, command, args }` to `/__rpc`, and `Bridge::handle`
//! answered `{ id, ok }` or `{ id, error }`. ⛔ **That seam came over whole and
//! only its transport changed**: the page now sends the same envelope through
//! the one Tauri command `score` (`src-tauri/src/score.rs`), and this module
//! answers it — so not one command name on the page changes, and its stores
//! come over as they were.
//!
//! # What answers, and what does not
//!
//! - **The command map** ([`map`], `commands.json`) gives each of Handscore's
//!   176 commands its fate, with a reason: answered now, with a later view, ⛔
//!   **never** (generation — MIDI Master's, which ships with Wavelyne), already
//!   Wavelyne's own, or a host's.
//! - **The registry** ([`Bridge`]) answers exactly the map's answered rows and
//!   refuses the rest with Handscore's own `bridge.unknownCommand`, naming the
//!   command's fate. ⛔ **Every mutation is one `Operation`**: a handler that
//!   changes the project only plans a gesture, and the bridge commits it.
//! - **Re-pointed, not ported**: Handscore's handlers read the plugin's own
//!   song, clock and audio; these read Wavelyne's session, its transport
//!   (TASK-366: one clock) and its tempo map.
//! - ⛔ **The hit-readiness grade reads any arrangement** (TASK-364,
//!   [`grade`]): its markers as the sections, the stage's parts ([`stage`]),
//!   its lyric sheet — an analysis, never a generation, so a read.
//!
//! ⚠ **No `tauri` here**, as for the rest of this crate: the bridge is tested
//! without a window (`tests/the_score_bridge_*.rs`, `tests/a_score_edit_is_one_operation.rs`).

mod app_info;
mod grade;
// ⛔⛔ The lessons (Phase M5, TASK-401 to TASK-408): the desk behind
// Handscore's `lessons_*`, `classics_*` and `song_version*` commands.
pub mod lessons;
// ⛔⛔ Live listening through Wavelyne's input (TASK-405): Handscore's
// `listen_*` commands, the engine's listening tap heard off the audio thread.
pub mod listen;
// ⛔ The Lyric Lane's checks, `lyrics_craft` (TASK-395).
mod lyrics;
mod map;
mod registry;
mod sheets;
// ⛔ Read Aloud's voice on Linux, `tts_speak` / `tts_stop` (TASK-404): the user's own speech
// program, never bundled.
mod speech;
mod stage;
/// ⛔ Step 4: the tags the sheet gives its notes, read by the worker's test that plays them.
#[cfg(test)]
pub(crate) use stage::tags_on;
mod transport;
mod wire;
// ⛔ The producer's own words, `words_get` / `words_add` (TASK-395).
mod words;

pub use lessons::{Cue, Desk, Ears, Lesson};
pub use map::{map, row, Fate, Row};
pub use registry::{
    Answer, Bridge, Gesture, Handler, Kind, LessonFn, PlanFn, ReadFn, Reading, ReplyFn,
};
// ⛔ Read Aloud's voice stopped — what the application calls on its way out, so an
// espeak-ng reading never outlives Wavelyne (425.2).
pub use speech::stop_for_good as stop_speaking;
pub use wire::{keys, BridgeError, Response, MAX_BODY_BYTES};
