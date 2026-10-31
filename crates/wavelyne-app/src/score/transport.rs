//! ⛔⛔ **`transport_get`: ONE CLOCK, AND IT IS WAVELYNE'S** — TASK-366.
//!
//! Handscore kept a clock of its own (`plugin/src/schedule.rs`: a looping
//! sequencer that played the song on stage), and its page asked it where the
//! music was about thirty times a second. ⛔ **That clock did not come in.**
//! This answers from Wavelyne's transport — what the audio thread published,
//! read once for the request — and from the project's tempo map, so the page
//! draws the music where the engine is playing it. `scripts/one-clock.test.mjs`
//! fails the tree if a second scheduler ever appears.
//!
//! # ⚠ The units, and the one conversion
//!
//! Both sides count **960 ticks a quarter note**: Handscore's PPQ was MIDI
//! Master's, and so is Wavelyne's. Wavelyne's playhead is in **subticks**,
//! 2^16 to the tick, so `tick` is the playhead divided by 2^16 — ⚠ **a fraction,
//! not a whole tick**: Handscore's page interpolates in floating point anyway,
//! and rounding here would throw the subticks away for nothing.
//!
//! # ⚠ The loop
//!
//! Handscore's loop always began at its song's first tick, so `loopTicks` alone
//! said where it wrapped. Wavelyne's brace can start anywhere, so the answer
//! carries `loopStart` beside it — ⛔ **the loop the transport is actually
//! wrapping at** (`Controls::live_loop`), not the brace as drawn: a switched-off
//! brace and a count-in both read as no loop, `loopTicks: 0`.
//!
//! # ⚠ What Handscore's answer carried that this one does not
//!
//! `hostDriven` and `rate` (a host's transport, held Rewind at eight times)
//! have no meaning on Wavelyne's own transport; the live keys, the pads, the
//! preview and the instrument come with the stage (M3); the drops are
//! Wavelyne's own. The page treats an absent `rate` as 1.

use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::timeline::tempo_at;
use serde_json::{json, Value};

use super::registry::Reading;
use super::wire::{no_args, BridgeError};

/// The answer.
pub(super) fn answer(reading: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    no_args("transport_get", args)?;
    let transport = reading.transport;
    let whole = transport.position / SUBTICKS_PER_TICK;
    // ⚠ The whole ticks and the remainder separately, so a playhead far down a
    // long session keeps its subticks: one division of a large `u64` in `f64`
    // would round them away first.
    #[allow(clippy::cast_precision_loss)]
    let tick =
        whole as f64 + (transport.position % SUBTICKS_PER_TICK) as f64 / SUBTICKS_PER_TICK as f64;
    // ⛔ **The tempo at the playhead, off the project's own map** — the map the
    // transport is playing (`timing::timing_of` hands it the same one).
    let bpm = tempo_at(whole, reading.session.project().tempo_map());
    let (loop_start, loop_ticks) = transport
        .looping
        .map_or((0, 0), |(start, end)| (start, end.saturating_sub(start)));
    Ok(json!({
        // ⚠ Rolling, which includes a count-in and a take: the music is moving.
        "playing": transport.rolling,
        "tick": tick,
        "bpm": bpm,
        "loopStart": loop_start,
        "loopTicks": loop_ticks,
        // ⛔ **The session's serial, as `arrangement_get`'s id**: it moves with
        // every change to the project and never with a read, so a new one is
        // exactly when the arrangement may have changed. A decimal string, as
        // Handscore's ids were.
        "arrangementId": reading.session.serial().to_string(),
    }))
}
