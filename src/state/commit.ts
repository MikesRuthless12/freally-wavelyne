/**
 * ⛔ **A gesture that answers with the whole seam: posted, refused, or landed.**
 *
 * ▶ `/simplify`, 2026-09-24. *Invoke, keep the refusal, absorb* was written out
 * at fourteen call sites, and the copies had drifted — some clear the refusal on
 * success and some never do, some take "no backend" as a success. ⛔ This is the
 * shape for a caller whose semantics are **exactly** these; one that differs
 * keeps its own body until the difference is decided on purpose, rather than
 * having it decided for it by a refactor.
 *
 * # ⛔⛔ THE RULE FOR A REFUSAL — decided on purpose, code review 2026-09-24
 *
 * **A refusal is shown until a gesture on the same surface that was SENT AFTER
 * it succeeds, or until the producer dismisses it.** Nothing else clears it:
 *
 * - ⛔ **Not a stale success.** A press sent BEFORE the refused one, answering
 *   after it, used to wipe the sentence about the press that failed — it
 *   flashed and was gone.
 * - ⛔ **Not `absorb`.** `mixer` and `arrangement` had no clear of their own;
 *   `absorb` did it for them on ANY newer answer — a peer's edit, another
 *   window's, a re-read — none of which is this producer's gesture succeeding.
 *   `absorb` clears no refusal any more.
 * - ⚠ **Not "no backend"** (`undefined`, `vite dev`, Playwright): nothing left
 *   the page. **Not a cancelled dialog** (`null`): the producer changed their
 *   mind. Both clear nothing, raise nothing, and answer `false` — so the
 *   caller's follow-up (a re-read, revealing the rack) does not run either.
 *
 * ⚠ **Its own module rather than a function in `seam.ts`**, so a test that stubs
 * `./seam` down to `absorb` still drives the real round trip and the real
 * refusal. Three suites stub it exactly that way.
 */

import type { SeamState } from '../bindings/SeamState';
import { callBackendResult } from '../lib/backend';

import { absorb } from './seam';

/** Where a caller shows a refusal — its sentence, or `undefined` to clear it. */
export type Refuse = (problem: string | undefined) => void;

/** ⚠ Every gesture's place in line, in the order it was SENT. */
let sent = 0;

/**
 * ⛔ **Which gesture last decided each surface's refusal**, by its place in
 * line.
 *
 * ⚠ **Keyed by the `refuse` function**, so a caller that wants the ordering
 * passes the SAME function every time — a module-level one. A fresh arrow per
 * call has nothing earlier to compare with and falls back to *every answer
 * writes*, which is the rule this replaced and is never worse than it.
 */
const decided = new WeakMap<Refuse, number>();

/**
 * ⛔ **Posts `command` and lands its answer.** Answers `true` when the model
 * took it.
 *
 * `refuse` is where this caller shows a refusal: called with the backend's own
 * sentence when the command refused, and with `undefined` when it succeeded —
 * before the answer lands — **but only when this gesture is newer than the one
 * that last decided the slot**. See the module note for the whole rule.
 */
export async function commitSeam(
  command: string,
  args: Record<string, unknown> | undefined,
  refuse: Refuse,
): Promise<boolean> {
  const place = ++sent;
  const { value, error } = await callBackendResult<SeamState | null>(command, args);
  // ⛔ **The newest gesture owns the slot.** An older one — refused or landed —
  // answering after a newer one has spoken says nothing about what is true now.
  const newest = place > (decided.get(refuse) ?? 0);
  if (error !== undefined) {
    if (newest) {
      decided.set(refuse, place);
      refuse(error);
    }
    return false;
  }
  if (value === undefined || value === null) return false;
  if (newest) {
    decided.set(refuse, place);
    refuse(undefined);
  }
  absorb(value);
  return true;
}
