/**
 * ⛔ **Whether a stock device's panel is drawn by the look** — TASK-679C, TASK-992: every one
 * that draws no face of its own (`ownControls.ts`), and the two whose own face the look
 * replaced (Wavelyne Reverb, Wavelyne Delay: `layouts.ts`'s `LOOKS`). ⚠ No React: asked by
 * the rack and tested without mounting anything.
 */

import { OWN_CONTROLS } from '../ownControls';

import { LOOKS } from './layouts';

export function wearsTheLook(typeId: string): boolean {
  return LOOKS[typeId] !== undefined || !OWN_CONTROLS.has(typeId);
}
