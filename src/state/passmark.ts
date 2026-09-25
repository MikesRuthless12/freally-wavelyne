/**
 * ⛔⛔ **WHERE THIS PASS OF PLAYBACK BEGAN — THE SPACE BAR'S RETURN POINT.**
 *
 * ▶ SS5, 2026-09-24: `markPass` was built, gated and **called by nothing**, so a
 * ruler scrub during playback was silently undone by the next `Space`. Its one
 * caller had to be `arrangement.ts`'s `locateTick` — and `transport.ts` already
 * imports `arrangement.ts`, so the obvious one-line wiring was an import cycle.
 *
 * ⛔ **So the mark lives here, in a module that imports nothing.** Both sides
 * import it; neither imports the other for it. See `state/seam.ts`'s header for
 * why this codebase does not lean on a cycle that "happens to work".
 *
 * ⚠ The rules for *when* the mark is taken are `transport.ts`'s — see its
 * `play`, `togglePlayback` and `stopAndReturn`. This module only holds it.
 */

/**
 * ⛔⛔ **WHERE THIS PASS OF PLAYBACK BEGAN, IN SUBTICKS** — or `null` for no
 * pass yet.
 *
 * ▶ **Owner's report, 2026-09-05:** *"pressing 'Spacebar' should also be a
 * 'Stop' button as well, not just play"* — and, choosing between the two
 * conventions, *"or you can do it however commercial DAW's do it, if Spacebar
 * goes back to the beginning of where they started, then that is fine too and
 * then pressing spacebar again can start it from where it first started last
 * time."* The second is what is built: it is what Ableton and Logic do, and the
 * owner said it is fine.
 *
 * ⛔ **The engine will not do this on its own.** `Controls::stop` posts a
 * request and nothing else, so the return is a `transport_locate` issued
 * **after** the stop, from `transport.ts`'s `stopAndReturn`.
 *
 * ⛔⛔ **AND IT BELONGS TO THE SPACE BAR ALONE** — see `togglePlayback`. ▶
 * Owner's requirement, 2026-08-27, written into
 * `wavelyne_audio::transport::Transport::press_stop`: *"once stops, twice goes
 * home. The first press leaves the playhead where it stopped."* Putting the
 * return inside `stop()` — which the Stop button, `SessionRewind` and
 * Record-as-Stop all call — reversed that requirement for every one of them.
 *
 * ⛔ **It is NOT an "a pass is in flight" flag.** It was, and keying it on
 * module state rather than on what the engine published broke two real
 * sessions: a `play()` the engine never acted on froze the mark at wherever the
 * playhead happened to be, and a device that dropped out mid-pass stopped the
 * transport with no `stop()` of ours to clear it. [[beginPass]] re-takes it
 * whenever **the engine** says it is not already playing, so it cannot go stale.
 */
let startedFrom: number | null = null;

/**
 * ⛔ **Whether [[startedFrom]] is where the producer PUT the playhead**, rather
 * than where the engine last said it had got to.
 *
 * ⛔ **The hand beats the poll.** A locate is in the atomic the instant it is
 * posted, but the position only changes once the audio callback has consumed it
 * and published — one frame with a device open, and up to a **whole second** in
 * a window running on the `audio_status` poll alone. ⚠ Cleared by the pass that
 * consumes it, so it is one answer to one gesture and never a mode.
 */
let placedByHand = false;

/**
 * ⛔⛔ **THE PLAYHEAD WAS MOVED; THIS PASS NOW STARTS THERE.**
 *
 * ⛔ **Every gesture that locates the playhead calls this**, through one
 * function: `arrangement.ts`'s `locateTick` — the ruler's click, every
 * pointer-move of a scrub drag, a click on the timeline and a lyric line's jump.
 * In Ableton and Logic a timeline click during playback becomes the new return
 * point; without this the producer who scrubs to the chorus at bar 40 is thrown
 * back to bar 9 by the next `Space`.
 *
 * ⚠ **In subticks**, like `transport_locate` itself — `locateTick` takes ticks
 * and multiplies, so it marks what it *sent*, not what it was given. An
 * unconverted tick is 65 536 times too small, which `spacebarreturn.test.ts`
 * asserts an exact subtick value to catch.
 */
export function markPass(subticks: number): void {
  startedFrom = Math.max(0, Math.round(subticks));
  placedByHand = true;
}

/**
 * ⛔ **A pass is starting**: take the mark from the engine's playhead unless the
 * producer put it somewhere since, and consume the hand's mark either way.
 *
 * ⚠ `rolling` is whether the ENGINE says it is already playing — pressing Play
 * while it plays must not move the mark, because the pass began where it began.
 */
export function beginPass(rolling: boolean, playhead: () => number | null): void {
  if (!rolling && !placedByHand) startedFrom = playhead();
  placedByHand = false;
}

/** Where the current pass began, or `null` — the space bar's return point. */
export function passStart(): number | null {
  return startedFrom;
}

/** ⚠ Tests only — through `resetTransportForTest`. */
export function resetPassForTest(): void {
  startedFrom = null;
  placedByHand = false;
}
