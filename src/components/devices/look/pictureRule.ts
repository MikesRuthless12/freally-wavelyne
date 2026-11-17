/**
 * ⛔⛔ **ONE RULE FOR WHICH PICTURE A STOCK DEVICE DRAWS** — TASK-679C and TASK-990 to 992 (the
 * owner, 2026-11-16: *"now can you have the rest of my stock plugins look that good? and can you
 * create the face and UI cards of all of them"*).
 *
 * The picture is the device, from the engine's own answer — so which answer is asked for is
 * decided by what the device is, in one place, for its card and its face alike:
 *
 * - **an instrument** draws the note it plays (`note_view`);
 * - **an audio effect** draws the picture it declares where its engine answers one — a curve over
 *   frequency, a transfer, its levels (`shape_view`) — **else its own answer to a hit**
 *   (`time_view`): an effect whose declared picture is live (a scope, a stereo field, a spectrum),
 *   that declares none, or whose engine cannot measure its own alone (a ducker's levels need a
 *   key) still draws;
 * - **a note device** draws what it does to a played phrase (`phrase_view`, TASK-679L);
 * - and a hosted plugin's picture is its vendor's window.
 *
 * ⚠ No React and no component, so the rule is tested alone and a card asks it without loading a
 * face. Whether a declared picture has anything to draw is the ENGINE's word
 * (`DeviceShapeView.drawn`), never worked out here a second way.
 */

import type { Visual } from '../../../bindings/Visual';

/**
 * What a stock device is asked for first: its note, its declared shape, its hit, its phrase, or
 * nothing.
 */
export type PictureAsked = 'note' | 'shape' | 'time' | 'phrase' | 'none';

/** The pictures of what a device DOES, measured by its panel: asked as `shape_view`. */
const SHAPES: ReadonlySet<Visual> = new Set<Visual>(['eqCurve', 'transferCurve', 'gainReduction']);

/**
 * ⛔ **What `typeId` is asked for first.** `domain` is the card's (`note`, `instrument`, `audio`);
 * `visual` the picture the device declares (`Face.visual`). ⚠ `shape` may still end as the
 * device's hit, when the engine says its declared picture has nothing to draw (`DevicePicture`).
 */
export function pictureAsked(
  typeId: string | undefined,
  domain: string,
  visual: Visual,
): PictureAsked {
  if (typeId === undefined) return 'none';
  if (domain === 'instrument') return 'note';
  if (domain === 'note') return 'phrase';
  if (domain !== 'audio') return 'none';
  return SHAPES.has(visual) ? 'shape' : 'time';
}

/**
 * ⛔ **Whether a stock card draws a picture** — asked by the card for its layout and by
 * `CardPicture` for the drawing, so the two cannot disagree.
 */
export function cardIsPictured(
  typeId: string | undefined,
  domain: string,
  visual: Visual,
): boolean {
  return pictureAsked(typeId, domain, visual) !== 'none';
}
