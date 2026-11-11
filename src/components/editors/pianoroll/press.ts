/**
 * ⛔⛔ **WHAT A PRESS ON THE ROLL MEANS — SELECT, DRAW AND ERASE, ALL THREE ALWAYS** —
 * TASK-437E (the owner, 2026-11-04: *"the "Select, Erase, and Draw" for the notes should
 * happen no matter what"*; his answer: *all three, always*).
 *
 * A pure table, so every tool × every button is one line of a test:
 *
 * | press | means |
 * |---|---|
 * | right-click / right-drag, anywhere | erase what it crosses (`sweep`) |
 * | Shift + right-click | nothing — kept for a note menu (the roll had none) |
 * | left on a note | move it; its edges resize it (`grab`) — Erase erases it, Mute mutes it, Slice cuts it |
 * | middle on a note | move it (FR-021's middle-drag) |
 * | Ctrl + left-drag on empty grid | a selection box (`box`; Shift adds) |
 * | left on empty grid | a click draws a note; a DRAG is the tool's: draw, box, sweep, paint, mute, slice |
 * | left on the keyboard down the left | every note of that pitch chosen (`keys`; Shift adds) |
 *
 * ⚠ The tool chooses only what a plain left-drag on EMPTY grid does — and, for the
 * Erase, Mute and Slice tools, what a left press on a note does (their whole meaning is
 * the note). ⛔ TASK-437R added Paint, Mute and Slice (FL Studio's, by function) and the
 * keyboard's press.
 */

import type { RollTool } from '../../../state/editor';

/** What a plain left-drag on empty grid does under each tool. */
export type EmptyDrag = 'draw' | 'box' | 'sweep' | 'paint' | 'mute';

/** What a press is, before anything has moved. */
export type Press =
  | { readonly kind: 'grab' }
  | { readonly kind: 'erase-note' }
  | { readonly kind: 'mute-note' }
  | { readonly kind: 'slice' }
  | { readonly kind: 'sweep' }
  | { readonly kind: 'box' }
  | { readonly kind: 'keys' }
  | { readonly kind: 'empty'; readonly drag: EmptyDrag }
  | { readonly kind: 'none' };

const DRAG_OF: Readonly<Record<Exclude<RollTool, 'slice'>, EmptyDrag>> = {
  select: 'box',
  draw: 'draw',
  paint: 'paint',
  erase: 'sweep',
  mute: 'mute',
};

export function pressOf(
  tool: RollTool,
  onNote: boolean,
  button: number,
  keys: { readonly mod: boolean; readonly shift: boolean },
  onKeys = false,
): Press {
  if (button === 2) return keys.shift ? { kind: 'none' } : { kind: 'sweep' };
  if (button === 1) return onNote ? { kind: 'grab' } : { kind: 'none' };
  if (button !== 0) return { kind: 'none' };
  // ⛔ TASK-437R: the keyboard is not the grid — a press there never draws.
  if (onKeys) return { kind: 'keys' };
  if (onNote && !keys.mod) {
    if (tool === 'erase') return { kind: 'erase-note' };
    if (tool === 'mute') return { kind: 'mute-note' };
    if (tool === 'slice') return { kind: 'slice' };
  }
  if (onNote) return { kind: 'grab' };
  if (keys.mod) return { kind: 'box' };
  // ⚠ Slice cuts from empty grid too: a line drawn across the notes.
  if (tool === 'slice') return { kind: 'slice' };
  return { kind: 'empty', drag: DRAG_OF[tool] };
}
