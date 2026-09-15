/**
 * ⛔⛔ **The Session Timelapse's store** — TASK-120, FR-060, § F-25.
 *
 * ⛔ **There is no `capturing` flag here, and there must never be one.** The
 * owner's answer to Q5 on 2026-09-09 voided the capture loop entirely: every
 * frame is rebuilt from the operation log at the moment the producer exports,
 * so there is nothing to arm, nothing to leave running and nothing to show a
 * recording dot for. § F-25's titlebar toggle describes a mechanism that does
 * not exist. See `crates/wavelyne-app/src/timelapse.rs`.
 *
 * ⚠ **The plan is read from the backend, never computed here.** Deriving the
 * chapters means replaying the whole log, which is Rust's job — and a second
 * derivation on the page would be a second answer that could disagree with the
 * picture that actually gets written.
 */

import { create } from 'zustand';

import type { TimelapseOptions } from '../bindings/TimelapseOptions';
import type { TimelapsePlan } from '../bindings/TimelapsePlan';
import type { TimelapseReport } from '../bindings/TimelapseReport';
import { callBackend, callBackendResult } from '../lib/backend';

/**
 * ⛔ **The defaults, and they match `TimelapseOptions::default` in Rust.**
 *
 * ⚠ Two places name them, which is trap 30 — so `the_timelapse_defaults_agree`
 * in `timelapse_export.rs` holds them to each other rather than trusting that
 * whoever changes one remembers the other.
 */
export const DEFAULT_OPTIONS: TimelapseOptions = {
  seconds: 15,
  fps: 12,
  size: 'small',
  includeChapters: true,
};

interface TimelapseStore {
  /** Whether the dialog is up. */
  open: boolean;
  /** What the backend last planned, or `null` before the first read. */
  plan: TimelapsePlan | null;
  /** What the producer asked for. */
  options: TimelapseOptions;
  /**
   * ⛔ **Whether a replay is running.**
   *
   * ⚠ Not "capturing" — see the header. This is true only while the export is
   * writing, and a long session genuinely takes seconds, so a button with no
   * busy state would read as one that did nothing.
   */
  working: boolean;
  /** What was written, once something was. */
  report: TimelapseReport | null;
  /** Whatever the export refused, in its own words. */
  problem?: string | undefined;
}

export const useTimelapse = create<TimelapseStore>(() => ({
  open: false,
  plan: null,
  options: DEFAULT_OPTIONS,
  working: false,
  report: null,
}));

/** Test seam. */
export function resetTimelapseForTest(): void {
  // ⚠ The serial too, or a test's stale reply lands in the next one.
  planSerial = 0;
  useTimelapse.setState({
    open: false,
    plan: null,
    options: DEFAULT_OPTIONS,
    working: false,
    report: null,
    problem: undefined,
  });
}

/**
 * ⛔ **Opens the dialog and asks for the plan.** The one entry point.
 *
 * ⚠ The options reset every time. A producer who exported a two-minute
 * timelapse last week and presses this expecting a quick one is owed the
 * default, not last week's answer — and nothing here is persisted, so an
 * unreset store would be the only place that remembered.
 */
export async function openTimelapse(): Promise<void> {
  useTimelapse.setState({
    open: true,
    options: DEFAULT_OPTIONS,
    working: false,
    report: null,
    problem: undefined,
  });
  await readPlan(DEFAULT_OPTIONS);
}

/** Closes it. */
export function closeTimelapse(): void {
  useTimelapse.setState({ open: false });
}

/**
 * Changes what the producer asked for, and re-reads the plan.
 *
 * ⚠ **The plan is re-read because the frame count is in it**, and the frame
 * count is what the dialog promises. Computing it on the page from `seconds ×
 * fps` would drift from `TimelapseOptions::frames`, which also clamps against
 * `MAX_FRAMES` — so the dialog would say 3 600 and the file would hold 1 800.
 */
export async function setTimelapseOptions(change: Partial<TimelapseOptions>): Promise<void> {
  const options = { ...useTimelapse.getState().options, ...change };
  useTimelapse.setState({ options, report: null, problem: undefined });
  await readPlan(options);
}

/**
 * ⛔ **Which plan request is the current one.**
 *
 * ▶ Found by `/code-review`: every option change fires a `timelapse_plan` that
 * replays the whole operation log, and the replies were applied unconditionally.
 * On a long session a producer changing Length and then Rate within a second got
 * the SLOWER first reply landing last — so the dialog's frame count, and the
 * `exportable` flag the Export button reads, described the **previous** options.
 *
 * ⚠ Module state rather than store state: nothing renders it, and a serial in
 * the store would redraw the dialog on every request.
 */
let planSerial = 0;

async function readPlan(options: TimelapseOptions): Promise<void> {
  planSerial += 1;
  const mine = planSerial;
  const plan = await callBackend<TimelapsePlan>('timelapse_plan', { options });
  // ⛔ **A reply that has been overtaken is dropped, not applied.**
  if (mine !== planSerial) return;
  useTimelapse.setState({ plan: plan ?? null });
}

/**
 * ⛔ **Writes it.**
 *
 * ⚠ `labels` are the chapter names **already translated**, in the plan's own
 * order. Rust has no locale, and the sidecar is the one output a human reads as
 * words rather than as a picture.
 */
export async function exportTimelapse(labels: readonly string[]): Promise<void> {
  const { options } = useTimelapse.getState();
  useTimelapse.setState({ working: true, report: null, problem: undefined });
  const { value, error } = await callBackendResult<TimelapseReport | null>('timelapse_export', {
    options,
    labels: [...labels],
  });
  if (error !== undefined) {
    useTimelapse.setState({ working: false, problem: error, report: null });
    return;
  }
  // ⚠ `null` is a cancelled picker, which is not a failure and must not be
  // reported as one; `undefined` is no backend at all. Neither is a report.
  useTimelapse.setState({
    working: false,
    report: value ?? null,
    problem: undefined,
  });
}
