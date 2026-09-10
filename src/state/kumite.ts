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

import type { Turn } from '../bindings/Turn';
import { callBackendResult } from '../lib/backend';

/** ⛔ What the panel and the ruler read. */
export interface KumiteState {
  /** ⚠ Empty when no battle is running. Disjoint and in order when one is. */
  readonly schedule: readonly Turn[];
  /** ⚠ The last refusal from `kumite_start`, as a sentence. */
  readonly problem: string | null;
}

export const useKumite = create<KumiteState>(() => ({
  schedule: [],
  problem: null,
}));

/*
 * ⛔⛔ **THERE IS NO COUNTDOWN HERE, AND THAT IS A DECISION.**
 *
 * ⚠ A first pass carried an `endsAt` timestamp and a `markTheClock` that wrote
 * it on every `startBattle`. ▶ **Nothing ever read it** — the panel subscribes
 * to `schedule` and `problem`, and no clock element was built. A field, a
 * function and three write sites describing a UI that did not exist: this
 * project's most-recorded defect, committed inside the change that documents it.
 *
 * ⛔ **Removed rather than half-wired.** The rule a producer needs is on screen
 * already — `room.kumiteRule` says the bars decide and the clock does not — and
 * that sentence is true whether or not a countdown is ever drawn. ▶ If one is
 * added later it is display, it belongs in the component, and it still gates
 * nothing.
 */

/**
 * ⛔ **Every command answers with the whole schedule**, so there is one way the
 * store is written and no path that updates it optimistically and then drifts.
 */
async function apply(command: string, args: Record<string, unknown>): Promise<boolean> {
  const answer = await callBackendResult<Turn[]>(command, args);
  if (answer.error !== undefined) {
    useKumite.setState({ problem: answer.error });
    return false;
  }
  if (answer.value === undefined) return false;
  useKumite.setState({ schedule: answer.value, problem: null });
  return true;
}

/**
 * ⛔⛔ **BEGIN.**
 *
 * `order` is the turn order as a list of peer ids — **fixed for the whole
 * battle**, which is what makes the design convergent. `origin` is a tick,
 * passed as a string because a `u64` tick can exceed what a JSON number carries
 * exactly.
 */
export async function startBattle(
  order: readonly string[],
  origin: number,
  barsPerTurn: number,
  rounds: number,
): Promise<boolean> {
  return apply('kumite_start', {
    order: [...order],
    origin: String(origin),
    barsPerTurn,
    rounds,
  });
}

/** ⛔ **Over.** ⚠ Everything written during it stays written. */
export async function stopBattle(): Promise<void> {
  await apply('kumite_stop', {});
}

/** ⚠ Read the schedule without changing it — on opening the panel. */
export async function refreshSchedule(): Promise<void> {
  await apply('kumite_schedule', {});
}

/** ⛔ The room closed. Rust drops its battle too — see `Session::set_sharing`. */
export function forgetBattle(): void {
  useKumite.setState({ schedule: [], problem: null });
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
