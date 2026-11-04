/**
 * ⛔ **The two things a producer's ATTENTION is, shared across windows** —
 * TASK-063A, FR-008.
 *
 * ⛔ **The seam carries the project; this carries where the producer is
 * looking.** Two facts are not in the project and never will be:
 *
 * 1. **Which track is selected.** The owner's requirement of 2026-08-26 —
 *    *"whatever track you select in the mixer is the track selected in the
 *    arrangement view and vice versa … so if you go to record you don't record
 *    into a track you didn't expect"* — is a claim about surfaces agreeing, and
 *    a detached mixer is a surface. Without this it held inside one window and
 *    broke the moment the mixer moved to the second display, which is the exact
 *    situation the requirement is about.
 * 2. **Which clip is open in the editor.** Double-clicking a clip has to open it
 *    in the editor — and if the editor is in another window, that is the window
 *    it has to open in.
 *
 * ⛔ **NEITHER BELONGS IN THE `.wavelyne`.** A selection is not a property of the
 * song: saving it would make opening a project on another machine change what
 * that machine is looking at.
 *
 * ⛔ **It crosses as a COUNTER on the meter snapshot, not as an event.** A Tauri
 * event needs `core:event:allow-listen`, which would be this product's first
 * capability grant — and `src-tauri/src/main.rs` argues at length for keeping
 * that surface at nothing. ⚠ The event version was written, wired, tested and
 * green, and did nothing at all in the BUILT application. Found by driving the
 * shipped binary at Phase Gate 5, which is the only thing that could have seen
 * it. See `lib/meterBridge.ts`'s `Signals`.
 */

import { callBackend } from '../lib/backend';
import type { Attention } from '../bindings/Attention';
import type { OpenedClip } from '../bindings/OpenedClip';

export type { Attention, OpenedClip };

/**
 * ⛔ Tells every other window where the producer is looking. ⚠ The selection and the clip only:
 * a lesson's lyric ask rides the same attention and is Rust's to keep (`lyric_lane_ask`).
 */
export async function shareAttention(
  attention: Pick<Attention, 'selected' | 'clip'>,
): Promise<void> {
  await callBackend('set_attention', {
    selected: attention.selected,
    clip: attention.clip,
  });
}

/** ⛔ Where the producer is looking, for a window that saw the counter move. */
export async function readAttention(): Promise<Attention | undefined> {
  return callBackend<Attention>('attention');
}
