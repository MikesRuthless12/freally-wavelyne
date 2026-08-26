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

/**
 * One gesture's answer: what it is over, and what it is **inside**.
 *
 * ⚠ The two travel together so a slot is one write, but they are **resolved
 * independently** — see `useStatusHint` and `useStatusRegion` for why that is
 * not a detail.
 */
interface Where {
  /** What is under it, translated. `null` when it is over nothing named. */
  readonly hint: string | null;
  /** Which region it is inside, translated. */
  readonly region: string | null;
}

interface StatusState {
  /** Where the pointer is, or `null` when it is nowhere. */
  readonly pointer: Where | null;
  /** Where the keyboard is, or `null`. */
  readonly focus: Where | null;
}

export const useStatusState = create<StatusState>(() => ({ pointer: null, focus: null }));

/**
 * Publishes — or clears — one slot.
 *
 * ⚠ Written as two branches rather than a computed key. `setState` with
 * `{ [source]: hint }` types as `Partial<StatusState>` only by accident and a
 * typo'd source would compile into a third, invisible slot nothing ever reads.
 */
export function setStatusHint(
  source: HintSource,
  hint: string | null,
  region: string | null,
): void {
  // ⚠ Both null is "nowhere", which must clear the slot rather than store an
  // empty answer — otherwise the pointer would keep out-ranking the keyboard
  // long after it had left everything.
  const where: Where | null = hint === null && region === null ? null : { hint, region };
  if (source === 'pointer') useStatusState.setState({ pointer: where });
  else useStatusState.setState({ focus: where });
}

/**
 * The line to draw, or `null` for the idle text.
 *
 * ⛔ **Precedence is per FIELD, not per slot, and the difference is a bug I
 * shipped for one gate.** Resolving the whole slot first — `pointer ?? focus`,
 * then read its hint — looks equivalent and is not: a pointer resting inside a
 * region **with no hint under it** now stores `{ hint: null, region: 'Mixer' }`,
 * which is a non-null slot. It would win, its hint would be `null`, and the
 * keyboard's hint would be **silenced** — so tabbing to a control said nothing
 * whenever the mouse happened to be lying in a panel. Before the region existed
 * that slot was simply `null` and the keyboard came through.
 *
 * ⚠ **Selectors return primitives, never a fresh object.** One building
 * `{ hint, region }` returns a new reference every render, which zustand reads
 * as a change and re-renders for ever.
 */
export function useStatusHint(): string | null {
  return useStatusState((state) => state.pointer?.hint ?? state.focus?.hint ?? null);
}

/**
 * Which region the pointer or keyboard is inside, or `null`.
 *
 * ⛔ **The question a status bar is most often asked is "where am I"**, and
 * this one could not answer it: `data-hint` lived on a region's header alone,
 * so standing anywhere in the mixer produced an empty line.
 *
 * ⚠ Same per-field rule as the hint: the pointer answers when it is inside
 * something, and the keyboard answers when it is not.
 */
export function useStatusRegion(): string | null {
  return useStatusState((state) => state.pointer?.region ?? state.focus?.region ?? null);
}

/** ⚠ Tests only — lets a case start from "nothing is hovered or focused". */
export function resetStatusForTest(): void {
  useStatusState.setState({ pointer: null, focus: null });
}
