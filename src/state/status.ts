/**
 * What the status bar is currently saying.
 *
 * ⛔ **Two slots, not one, and the pointer wins.** Hovering and focusing are
 * two independent gestures that can both be live at the same moment — a
 * keyboard user tabs to the mixer button while the pointer happens to rest over
 * a splitter — and a single slot means whichever event fired last decides,
 * which produces a line that flickers between two controls and settles on the
 * wrong one. Keeping them apart means the rule is a *rule* ("the pointer is the
 * more deliberate gesture, so it wins") rather than a race.
 *
 * ⚠ **`null` is a real state and it renders as one.** Nothing hovered, nothing
 * focused, and the bar says so in the user's language rather than going blank —
 * an empty strip across the bottom of a window reads as a panel that failed to
 * draw.
 *
 * ⛔ **Nothing here is translated.** The store holds *finished* strings, put
 * there by components that already had `t()`. Storing a key and translating it
 * in the bar would need every interpolation value carried alongside it, and the
 * one thing a hint always has is a region name in it.
 */

import { create } from 'zustand';

/** Which gesture put the line there. */
export type HintSource = 'pointer' | 'focus';

interface StatusState {
  /** What the pointer is over, translated. */
  readonly pointer: string | null;
  /** What the keyboard is on, translated. */
  readonly focus: string | null;
}

export const useStatusState = create<StatusState>(() => ({ pointer: null, focus: null }));

/**
 * Publishes — or clears — one slot.
 *
 * ⚠ Written as two branches rather than a computed key. `setState` with
 * `{ [source]: hint }` types as `Partial<StatusState>` only by accident and a
 * typo'd source would compile into a third, invisible slot nothing ever reads.
 */
export function setStatusHint(source: HintSource, hint: string | null): void {
  if (source === 'pointer') useStatusState.setState({ pointer: hint });
  else useStatusState.setState({ focus: hint });
}

/** The line to draw, or `null` for the idle text. */
export function useStatusHint(): string | null {
  return useStatusState((state) => state.pointer ?? state.focus);
}

/** ⚠ Tests only — lets a case start from "nothing is hovered or focused". */
export function resetStatusForTest(): void {
  useStatusState.setState({ pointer: null, focus: null });
}
