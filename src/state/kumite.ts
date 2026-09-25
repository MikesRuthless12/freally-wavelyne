/**
 * ⛔⛔ **KUMITE — A BATTLE IS A SET OF WINDOWS** — TASK-114, § F-01.
 *
 * # ⛔⛔ THE COUNTDOWN ON SCREEN DOES NOT GATE ANYTHING
 *
 * ⚠ **This is the single most important sentence in the feature.** § F-01 models
 * `turnStartedAtTick` / `turnEndsAtTick` and says *"the host's clock is the
 * clock"*. ⛔ There is no shared clock in this product — no RTT measurement
 * anywhere in `lib/room/`, no transport sync — and more decisively, **a wall
 * clock cannot be the enforcement boundary**: `Sync::admit` has to be a pure
 * function of the operation bytes, or two machines reach opposite verdicts on
 * the same input and the projects diverge silently.
 *
 * ▶ So every turn owns a **disjoint stretch of the timeline**, fixed when the
 * battle starts. *"Whose turn it is"* and *"inside their range"* are the same
 * question.
 *
 * ⚠ **What that buys, stated so nobody re-adds the clock later:** stalling a
 * countdown buys nothing, because it never gates a write. Never yielding is
 * unreachable, because there is nothing to yield. Claiming the turn is
 * impossible, because nothing is claimed. ✅ Two machines whose clocks disagree
 * would see countdowns differing by the one-way latency and lose no edit.
 *
 * # ⛔ NOTHING HERE ENFORCES ANYTHING
 *
 * Every refusal happens in `wavelyne_project::kumite`, reached from `Sync::admit`.
 * ▶ A check on this side would be a second, looser opinion than the one that is
 * enforced — see `state/takeover.ts` for the same rule and the same reason.
 */

import { create } from 'zustand';

import type { SeamState } from '../bindings/SeamState';
import { callBackendResult } from '../lib/backend';

/*
 * ⛔⛔ **THE BATTLE IS PROJECT STATE NOW, AND THIS STORE DOES NOT HOLD IT** —
 * CRB5, RC review of 2026-09-24.
 *
 * ▶ This store kept the schedule `kumite_start` answered on THE MACHINE THAT
 * PRESSED START, and nowhere else: every other machine had no battle at all, so
 * a peer's clip in somebody else's bars landed there and the room disagreed
 * about the arrangement for good — and any machine that did build a turn order
 * built its own from its own roster, in its own order.
 *
 * ⛔ **The battle is an operation now** (`ops::open_battle`), so it reaches
 * every machine the way a fader move does, and it arrives in every answer the
 * seam gives as `ArrangementView.battle` — the ONE turn order, read by the panel
 * from `useArrangement`. ⚠ What is left here is the one thing that is this
 * window's own: the sentence about the last press that did not work.
 */

/** ⛔ What the panel reads besides the battle itself. */
export interface KumiteState {
  /** ⚠ The last refusal from `kumite_start` or `kumite_stop`, as a sentence. */
  readonly problem: string | null;
}

export const useKumite = create<KumiteState>(() => ({
  problem: null,
}));

/**
 * ⛔ **Where a battle command's answer lands** — the seam, registered by
 * `state/seam.ts`'s neighbours rather than imported, for the reason
 * `state/room.ts` gives: this module must not import the seam's graph.
 */
let absorbAnswer: ((state: SeamState) => void) | null = null;

/** ⚠ Registered by `components/room/Kumite.tsx`'s module, which may import the seam. */
export function whenBattleAnswers(absorb: (state: SeamState) => void): void {
  absorbAnswer = absorb;
}

/** ⛔ One command, one answer: the whole seam, or a sentence. */
async function apply(command: string, args: Record<string, unknown>): Promise<boolean> {
  const answer = await callBackendResult<SeamState>(command, args);
  if (answer.error !== undefined) {
    useKumite.setState({ problem: answer.error });
    return false;
  }
  if (answer.value === undefined) return false;
  useKumite.setState({ problem: null });
  absorbAnswer?.(answer.value);
  return true;
}

/**
 * ⛔⛔ **BEGIN — FOR THE WHOLE ROOM.**
 *
 * `order` is the turn order as a list of peer ids — **fixed for the whole
 * battle**, which is what makes the design convergent — and `me` is this
 * machine's own, so Rust can seat this producer as themselves. Every other peer
 * is seated by the author they introduced themselves as. `origin` is a tick,
 * passed as a string because a `u64` tick can exceed what a JSON number carries
 * exactly.
 */
export async function startBattle(
  order: readonly string[],
  me: string,
  origin: number,
  barsPerTurn: number,
  rounds: number,
): Promise<boolean> {
  return apply('kumite_start', {
    order: [...order],
    me,
    origin: String(origin),
    barsPerTurn,
    rounds,
  });
}

/** ⛔ **Over — for everybody.** ⚠ Only its host may end a running battle. */
export async function stopBattle(): Promise<void> {
  await apply('kumite_stop', {});
}

/** ⛔ The room closed: the sentence about it goes too. */
export function forgetBattle(): void {
  useKumite.setState({ problem: null });
}

/*
 * ⛔⛔ **AND THERE IS NO `holderAt` HELPER, FOR THE SAME REASON.**
 *
 * ⚠ A `holderAt(schedule, tick)` was written for a turn band on the arrangement
 * ruler. ▶ **That band was never built**, so the function had no caller outside
 * its own test — and a test that drives a helper nothing uses measures the
 * helper, not the product.
 *
 * ▶ The day the ruler wants it, it is four lines: find the window whose
 * `fromTick <= tick < toTick`. ⛔ `null` there must mean **free**, not forbidden
 * — a battle claims a stretch of the timeline, never the song — which is the one
 * thing worth writing down in advance.
 */
