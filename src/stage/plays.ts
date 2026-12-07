/**
 * ⛔⛔ **WHETHER THE STAGE ANIMATES WHILE A SONG PLAYS** — TASK-398F (owner, 2026-11-02, answering
 * M3's `Live-To-Do.md` row: *"the stage on macOS and Linux"*).
 *
 * The fleet's WebKit rule (`lib/paints3d.ts`) answers "3D only in Chromium": WebKitGTK can draw
 * WebGL on the processor (Mesa's llvmpipe) while naming itself a GPU, and a stage animating there
 * held a whole page at 11–14 frames a second. ▶ **macOS's WebKit (WKWebView) always has a real
 * GPU**, so the owner's answer is: **the stage plays on macOS, and stands still on Linux.**
 *
 * ⚠ **Only the stage's animation is widened here.** `paints3d()` still answers every other
 * question the rule asks — the stage's focus ring drawn by its own canvas (`StageView`'s rule 2),
 * every CSS 3D plane — because those are about how WebKit *composites*, which a GPU does not fix.
 * And macOS without 3D compositing (no GPU at all: a VM) stands still like any other.
 */

import { composites3d, heldFlat, isMacWebKit, paints3d } from '../lib/paints3d';

/**
 * ⛔ Whether the stage may draw a frame for every moment of a song, or stand still. ⚠ The rule's
 * parts are `lib/paints3d.ts`' own — one WebKit sniff and one compositing query in the fleet.
 */
export function stagePlays(): boolean {
  if (paints3d()) return true;
  return !heldFlat() && isMacWebKit() && composites3d();
}
