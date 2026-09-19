/**
 * ⛔⛔ **THE PATTERN RACK'S STATE** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
 * FL Studio and add as many different patterns as you want and rename the rows
 * in your patterns, and add as many rows to each pattern as you want"*.
 *
 * # ⛔ ONE DOOR, AND EVERY GESTURE GOES THROUGH IT
 *
 * ⚠ `edit()` is the only way this panel changes anything, and it calls
 * `pattern_rack_edit`, which commits an `Operation`. ▶ A rack that wrote the
 * project any other way would be invisible to undo, to the crash journal, to
 * Session Rewind, to the Split Sheet and to the room — five readings of one log,
 * broken silently, and only one of them noticed.
 *
 * # ⚠ THE OPEN PATTERN IS THE PAGE'S, NOT THE PROJECT'S
 *
 * ⛔ **Which rack a producer is looking at is a SELECTION**, and
 * `state/across.ts` already records the rule: a selection is not project
 * content, it is not in the `.wavelyne`, and a peer does not have one. ▶ So it
 * lives here and is never committed.
 */

import { create } from 'zustand';

import type { PatternRackEdit } from '../bindings/PatternRackEdit';
import type { PatternRackView } from '../bindings/PatternRackView';
import type { SeamState } from '../bindings/SeamState';
import { callBackend, callBackendResult, hasBackend } from '../lib/backend';

import { absorb } from './seam';

/** What the rack draws. */
interface PatternRackStore {
  /** Every pattern and every track, or `null` before the first read. */
  view: PatternRackView | null;
  /**
   * ⛔ **Which pattern is open**, or `null` for none.
   *
   * ⚠ The page's, never the project's — see the module note.
   */
  open: string | null;
  /** Whatever the model refused, in its own words. */
  problem?: string | undefined;
}

export const usePatternRack = create<PatternRackStore>(() => ({ view: null, open: null }));

/**
 * ⛔⛔ **THE MODEL'S OWN BOUNDS, FOR THE ONE CASE NOTHING CAN BE ASKED.**
 *
 * ▶ `refreshPatternRack` below fills a view when there is no backend. It used
 * to report `maxPatterns: 0` and `maxRows: 0` — and the panel disables *New
 * pattern* on `patterns.length >= maxPatterns`, so `0 >= 0` left the button
 * **permanently disabled**. A producer pressing it saw nothing happen, with
 * nothing anywhere reporting a fault.
 *
 * ⚠ Confirmed in the browser, 2026-09-16: `pattern-add` reported
 * `disabled: true`. That is the two places this application is most often looked
 * at — `vite dev` and every Playwright screenshot — which is exactly what the
 * fallback below was written to keep honest.
 *
 * ⛔ **`patternrack.bounds.test.ts` reads these out of
 * `crates/wavelyne-project/src/pattern.rs`**, so the two cannot drift.
 */
export const MAX_PATTERNS = 512;

/** The model's row bound. See {@link MAX_PATTERNS}. */
export const MAX_ROWS = 512;

/**
 * ⛔ **Reads the rack back from the model.**
 *
 * ⚠ **The open pattern is kept if it still exists and dropped if it does not.**
 * A selection pointing at a rack somebody else deleted would leave the panel
 * drawing an empty body with a name in its header — which reads as a pattern
 * with no rows rather than as one that is gone.
 */
export async function refreshPatternRack(): Promise<void> {
  // ⛔⛔ **NO BACKEND IS AN ANSWER, NOT A WAIT.** ▶ Outside Tauri nothing will
  // ever answer `pattern_rack`, so leaving `view` at `null` parks the panel on
  // *"Reading the patterns…"* for the life of the page — a picture of nothing
  // that looks like it is working, which is exactly what `DeviceFace`'s header
  // forbids. ⚠ Found by the documentation screenshots: the shot drifted 6.7 %
  // run to run because whether that text had painted yet was a RACE.
  if (!hasBackend()) {
    usePatternRack.setState({
      view: { patterns: [], tracks: [], maxRows: MAX_ROWS, maxPatterns: MAX_PATTERNS },
      open: null,
    });
    return;
  }
  const view = await callBackend<PatternRackView>('pattern_rack');
  if (view === undefined) return;
  usePatternRack.setState((state) => {
    const stillThere = state.open !== null && view.patterns.some((one) => one.id === state.open);
    return {
      view,
      open: stillThere ? state.open : (view.patterns[0]?.id ?? null),
    };
  });
}

/** Opens a pattern. ⚠ A selection; nothing is committed. */
export function openPattern(id: string | null): void {
  usePatternRack.setState({ open: id });
}

/**
 * ⛔⛔ **THE ONLY WAY THIS PANEL CHANGES ANYTHING.**
 *
 * Answers `true` when the model took it. ⚠ A refusal is kept as `problem` and
 * shown, because every one of them is a sentence a producer can act on — *"that
 * track is already a row of this pattern"* is not an error, it is an answer.
 */
export async function editPatternRack(edit: PatternRackEdit): Promise<boolean> {
  const { value, error } = await callBackendResult<SeamState>('pattern_rack_edit', { edit });
  if (error !== undefined) {
    usePatternRack.setState({ problem: error });
    return false;
  }
  // ⛔⛔ **NO BACKEND IS NOT A SUCCESS.** ▶ Without this the function
  // cleared `problem`, absorbed `undefined` and answered **`true`** — telling a
  // caller an edit landed when nothing left the page. Every sibling store carries
  // this line; this was the one that did not. Found by `/simplify`, 2026-09-16.
  if (value === undefined) return false;
  usePatternRack.setState({ problem: undefined });
  absorb(value);
  await refreshPatternRack();
  return true;
}

/**
 * ⛔⛔ **MAKES A PATTERN AND OPENS IT**, which is the whole gesture.
 *
 * ▶ Owner, 2026-09-19: *New pattern* **"looks like it does nothing"**. It did
 * not. `addPattern` commits, and then {@link refreshPatternRack} keeps the
 * pattern that was already open — because it still exists, which is exactly
 * the condition that rule tests for. So the body of the panel did not change
 * and the only evidence a producer got was one more entry in a closed
 * dropdown. ⚠ The edit was never the broken half; the **selection** was.
 *
 * ⛔ **The new pattern is found by difference, not by position.** ▶ Taking
 * `patterns.at(-1)` would be a second, unstated claim about the order the
 * model returns patterns in — true today, uncommitted to anywhere, and silent
 * when it stops being true. The set difference asks the only question that
 * matters: which one is here now that was not here before.
 *
 * ⚠ **A refusal opens nothing.** The bound is real — `MAX_PATTERNS` — and a
 * producer who has hit it gets the model's sentence, not a moved selection.
 */
export async function addPattern(name: string): Promise<boolean> {
  const before = new Set((usePatternRack.getState().view?.patterns ?? []).map((one) => one.id));
  if (!(await editPatternRack({ kind: 'addPattern', name }))) return false;
  const made = (usePatternRack.getState().view?.patterns ?? []).find((one) => !before.has(one.id));
  // ⚠ `undefined` cannot happen against a model that took the edit, and it is
  // not worth a throw: the pattern exists either way and the chooser lists it.
  if (made !== undefined) openPattern(made.id);
  return true;
}

/**
 * ⚠ **There is deliberately no `forgetProblem`.** ▶ It was written and had ZERO
 * callers — the signature defect of this codebase, committed by the person
 * writing the note warning about it. A refusal is cleared by the next successful
 * edit, which is the only moment it stops being true.
 */

/** ⚠ Test seam — the same shape every other store here carries. */
export function resetPatternRackForTest(): void {
  usePatternRack.setState({ view: null, open: null, problem: undefined });
}
