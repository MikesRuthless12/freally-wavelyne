/**
 * What the status bar is currently saying.
 *
 * ⛔ **Two slots, not one, and the gesture that MOVED LAST wins.** Hovering and
 * focusing are two independent gestures that can both be live at the same
 * moment — a keyboard user tabs to the close button while the pointer happens
 * to rest in the mixer — so a single slot would let whichever event fired last
 * overwrite the other and the line would flicker between two controls. Keeping
 * them apart makes the precedence a *rule* rather than a race.
 *
 * ⛔ **The rule used to be "the pointer always wins", and Phase 4 made that
 * premise false.** It was defensible while a resting pointer usually resolved
 * to *nothing*: regions carried `data-hint` on their header alone, so a mouse
 * lying in a panel answered `null` and the keyboard came through. TASK-045I put
 * the hint on the whole region — correctly, because the bar has to say what a
 * region is for from anywhere inside it — and from that moment a **stationary**
 * pointer almost always resolves to something. "The pointer wins" then meant a
 * mouse abandoned mid-screen silenced the keyboard for the rest of the session,
 * which is blank for exactly the people Wavelyne's full-keyboard commitment is for.
 *
 * ⚠ **Recency is the honest rule and it is right in both directions.** Mouse
 * resting in the mixer, then tab to Close → the keyboard moved last, so it
 * answers. Keyboard on Close, then move the mouse onto Play → the pointer moved
 * last, so it answers. ⛔ It is **not** flicker-prone: the two slots still
 * exist, so an event on one never overwrites the other's content — recency only
 * decides which is *read*.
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
  /**
   * ⛔ **When this gesture last moved**, as a monotonic count.
   *
   * ⚠ A counter rather than `Date.now()`. Two writes inside one millisecond are
   * ordinary — a `focusout` and a `focusin` land in the same tick — and a clock
   * that cannot separate them makes the precedence a coin toss. It is also the
   * same reason the operation log is ordered by a Lamport stamp and never by a
   * timestamp: a wall clock is not monotonic.
   */
  readonly at: number;
}

/**
 * The monotonic counter behind [[Where.at]].
 *
 * ⚠ Module scope: there is exactly one status bar, and a counter per store
 * instance would restart at zero in a test and make the first comparison after
 * a reset meaningless.
 */
let moved = 0;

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
  moved += 1;
  const where: Where | null = hint === null && region === null ? null : { hint, region, at: moved };
  if (source === 'pointer') useStatusState.setState({ pointer: where });
  else useStatusState.setState({ focus: where });
}

/**
 * The two slots, most recently moved first.
 *
 * ⚠ A plain tuple rather than a sort: there are exactly two, and a sort over
 * two elements is a comparator to get wrong.
 */
function byRecency(state: StatusState): readonly (Where | null)[] {
  const pointerAt = state.pointer?.at ?? -1;
  const focusAt = state.focus?.at ?? -1;
  return pointerAt >= focusAt ? [state.pointer, state.focus] : [state.focus, state.pointer];
}

/**
 * The line to draw, or `null` for the idle text.
 *
 * ⛔ **Precedence is per FIELD, not per slot, and the difference is a bug that
 * shipped for one gate.** Resolving the whole slot first — take the recent one,
 * then read its hint — looks equivalent and is not: a pointer resting inside a
 * region **with no hint under it** stores `{ hint: null, region: 'Mixer' }`,
 * which is a non-null slot. It would win, its hint would be `null`, and the
 * other gesture's hint would be **silenced** — so tabbing to a control said
 * nothing whenever the mouse happened to be lying in a panel.
 *
 * ⚠ So: **most recent first, then the first non-null hint.** Both halves are
 * load-bearing and each was a real defect on its own.
 *
 * ⚠ **Selectors return primitives, never a fresh object.** One building
 * `{ hint, region }` returns a new reference every render, which zustand reads
 * as a change and re-renders for ever.
 */
export function useStatusHint(): string | null {
  return useStatusState((state) => {
    const [first, second] = byRecency(state);
    return first?.hint ?? second?.hint ?? null;
  });
}

/**
 * Which region the pointer or keyboard is inside, or `null`.
 *
 * ⛔ **The question a status bar is most often asked is "where am I"**, and
 * this one could not answer it: `data-hint` lived on a region's header alone,
 * so standing anywhere in the mixer produced an empty line.
 *
 * ⚠ Same rule as the hint: most recently moved first, then the first non-null
 * answer. A pointer that is over a control with a hint but *outside* every
 * region must not blank the region the keyboard is in.
 */
export function useStatusRegion(): string | null {
  return useStatusState((state) => {
    const [first, second] = byRecency(state);
    return first?.region ?? second?.region ?? null;
  });
}

/** ⚠ Tests only — lets a case start from "nothing is hovered or focused". */
export function resetStatusForTest(): void {
  useStatusState.setState({ pointer: null, focus: null });
}

/**
 * ⚠ Tests only — the counter, so a case can assert about recency without
 * depending on how many writes ran before it.
 */
export function movesForTest(): number {
  return moved;
}
