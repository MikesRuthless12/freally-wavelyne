/**
 * ⛔⛔ **HEARING A NOTE YOU PRESSED IN THE ROLL** — B5-7.
 *
 * ▶ **Owner, 2026-09-16:** *"when you click a 'midi note' in the piano roll that
 * it plays that clip until you let up or until the end of the note if you hold
 * on to it with left click after it has already been drawn in"*, then *"but if
 * you start dragging the note up or down, can you ensure that it doesn't play
 * the midi note … or stops playing the midi note"*.
 *
 * # ⛔⛔ AT MOST ONE NOTE IS EVER SOUNDING, AND THAT IS THE WHOLE MODULE
 *
 * ⚠ Everything here exists to make *"a press can never leave a note hanging"*
 * structural rather than a rule each caller remembers. ▶ There are **four** ways
 * a press ends and only one of them is the pointer coming up: the note's own
 * length elapses, the gesture becomes a drag, the pointer is cancelled by the
 * OS, or the panel unmounts. Each of them calls the same [[silence]], and
 * [[sound]] silences whatever was sounding before it starts anything new — so
 * even a lost release costs one stuck note rather than one per press.
 *
 * ⛔ **The note off names a PITCH, not a note id.** The pitch is the one the
 * model said it started — an edit between the press and the release (a
 * transpose, a delete) would otherwise silence a different pitch and leave the
 * sounding one hanging.
 *
 * ⚠ **Module state rather than a zustand store, and the reason is precedent
 * rather than rendering.** ▶ An earlier draft of this note claimed a store would
 * re-render the roll on every press; that is not true — zustand only notifies
 * components that subscribe to the slice, and none would. The real reason is
 * that `state/preview.ts` already holds exactly this shape for exactly this
 * problem: a module-level ticket plus a `reset…ForTest` hatch, guarding against
 * a slow answer landing after a faster later one. ⚠ Nothing on screen depends on
 * whether a note is sounding, so there is nothing for a store to publish.
 */

import type { Auditioned } from '../bindings/Auditioned';
import { callBackendResult } from '../lib/backend';

/** What is sounding, or `null`. */
let sounding: { readonly clip: string; readonly pitch: number } | null = null;

/** The timer that ends it at the note's own length. */
let until: ReturnType<typeof setTimeout> | null = null;

/**
 * ⛔ **Which press the answer belongs to.**
 *
 * ⚠ `editor_note_on` is a round trip, and a producer can press, release and
 * press again inside one. ▶ Without this, the FIRST press's answer could arrive
 * after the second had already started and register itself as what is sounding —
 * so the second release would silence the first note's pitch and the second
 * would hang. Each press takes a ticket; a stale answer is dropped.
 */
let ticket = 0;

/**
 * ⛔ **Sounds one already-drawn note through its own track's instrument.**
 *
 * ⚠ It answers nothing: the roll has no use for a promise, and awaiting one at
 * a pointer-down would make the press feel late.
 */
export function sound(clip: string, note: string): void {
  // ⛔ **Whatever was sounding stops first**, always. Two notes from one pointer
  // is a producer holding a chord they did not play.
  silence();
  const mine = ++ticket;

  void callBackendResult<Auditioned>('editor_note_on', { clip, note }).then(({ value }) => {
    // ⚠ Nothing started, so there is nothing to stop.
    if (value === undefined) return;
    // ⚠ A newer press has already happened, or this one was released while the
    // round trip was in flight.
    //
    // ⛔⛔ **AND IT IS ONLY STOPPED WHEN NOTHING ELSE IS HOLDING THAT PITCH.**
    // ▶ `editor_note_off` is addressed by PITCH on the track's channel — it does
    // not know which press it belongs to. So clicking a note, releasing, and
    // clicking the SAME note again before the first round trip answered would
    // have had the first press's cleanup silence the note now being held: the
    // producer hears nothing on the second press.
    if (mine !== ticket) {
      if (sounding?.pitch !== value.pitch || sounding.clip !== clip) {
        void stop(clip, value.pitch);
      }
      return;
    }
    sounding = { clip, pitch: value.pitch };
    // ⛔ *"or until the end of the note"* — the length the MODEL measured,
    // through the project's tempo map. See `editor::audition`.
    until = setTimeout(() => {
      silence();
    }, value.holdMs);
  });
}

/**
 * ⛔ **Stops whatever is sounding** — the release, the drag, the cancel, the
 * unmount and the note's own end all arrive here.
 *
 * ⚠ Safe to call when nothing is sounding, which is most of the time: a caller
 * that had to ask first would be a caller that can forget to.
 */
export function silence(): void {
  // ⛔ **The ticket moves even when nothing is sounding yet.** A release that
  // beats the round trip must still cancel it, or the answer lands afterwards
  // and starts a note nobody is holding.
  ticket += 1;
  if (until !== null) {
    clearTimeout(until);
    until = null;
  }
  const held = sounding;
  sounding = null;
  if (held !== null) void stop(held.clip, held.pitch);
}

/** ⚠ Split out so every path sends exactly the same message. */
async function stop(clip: string, pitch: number): Promise<void> {
  await callBackendResult<boolean>('editor_note_off', { clip, pitch });
}

/** ⚠ Tests only. */
export function resetAuditionForTest(): void {
  if (until !== null) clearTimeout(until);
  until = null;
  sounding = null;
  // ⚠ **Advanced, not zeroed.** ▶ Zeroing lets a `sound()` whose round trip was
  // still in flight when a test ended have its answer ACCEPTED by the next one,
  // registering the previous test's clip as sounding and arming a timer.
  ticket += 1;
}

/** ⚠ Tests only — what is sounding, if anything. */
export function soundingForTest(): { readonly clip: string; readonly pitch: number } | null {
  return sounding;
}
