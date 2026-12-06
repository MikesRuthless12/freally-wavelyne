/**
 * ⛔⛔ **THE FINAL CHECK WINDOW'S STATE** — Phase M6 (TASK-417–419; the owner's
 * answer, 2026-11-04: *"one Final check window"*, three tabs).
 *
 * ⚠ **What the backend said, kept** — the table, the masters made, the last
 * staircase and the last Spec Gate report — and the one job running, so a key
 * that starts a render cannot be pressed twice. Nothing here is the project:
 * the window changes no song (`wavelyne_app::finalcheck`).
 */

import { create } from 'zustand';

import * as api from '../finalcheck/api';
import { callBackendResult } from '../lib/backend';

import { absorb, projectMovedUnder } from './seam';

import type { FinalCheckOpen } from '../bindings/FinalCheckOpen';
import type { HearAsView } from '../bindings/HearAsView';
import type { MasterTarget } from '../bindings/MasterTarget';
import type { MastersReport } from '../bindings/MastersReport';
import type { MixReport } from '../bindings/MixReport';
import type { SeamState } from '../bindings/SeamState';
import type { SpecReport } from '../bindings/SpecReport';
import type { SpecSource } from '../bindings/SpecSource';
import type { SpecTable } from '../bindings/SpecTable';
import type { SpecTargets } from '../bindings/SpecTargets';
import type { StaircaseSettings } from '../bindings/StaircaseSettings';
import type { StaircaseView } from '../bindings/StaircaseView';

/** The window's four tabs, in the owner's order. */
// ⛔ TASK-437C: Masters first (the destinations, their table and the export), and the default.
export const FINAL_CHECK_TABS = ['masters', 'speakers', 'staircase', 'specgate'] as const;

/** One of the tabs. */
export type FinalCheckTab = (typeof FINAL_CHECK_TABS)[number];

/** The one long job that may be running. */
export type FinalCheckJob = 'masters' | 'staircase' | 'spec' | 'targets' | 'mixit' | 'land' | null;

interface FinalCheckStore {
  /** What the window opened with, kept current. */
  readonly open: FinalCheckOpen | null;
  /** The tab showing. */
  readonly tab: FinalCheckTab;
  /** The last staircase measured. */
  readonly staircase: StaircaseView | null;
  /** The last Spec Gate report. */
  readonly report: SpecReport | null;
  /** ⛔ TASK-420: what the last *Mix it for me* did. */
  readonly mix: MixReport | null;
  /**
   * ⛔ G-R7 (425.2): why the last *Mix it for me* committed nothing — the project changed while
   * it listened, or any other refusal — said where its report shows, in place of it.
   */
  readonly mixRefused: string | null;
  /** The job running. */
  readonly job: FinalCheckJob;
  /** The last refusal, said as the backend said it. */
  readonly error: string | null;
  /** The last thing done, for the status line (a key into the catalogue). */
  readonly done: string | null;
}

export const useFinalCheck = create<FinalCheckStore>(() => ({
  open: null,
  tab: 'masters',
  staircase: null,
  report: null,
  mix: null,
  mixRefused: null,
  job: null,
  error: null,
  done: null,
}));

/** Shows a tab. */
export function showFinalCheckTab(tab: FinalCheckTab): void {
  useFinalCheck.setState({ tab });
}

/**
 * Runs `job` unless another is running, keeping its refusal — as the window's `error`, or where
 * `refused` says (and clearing it there as the job starts).
 */
async function run<T>(
  job: Exclude<FinalCheckJob, null>,
  body: () => Promise<{ value?: T; error?: string }>,
  then: (value: T) => Partial<FinalCheckStore>,
  refused: (error: string | null) => Partial<FinalCheckStore> = (error) => ({ error }),
): Promise<void> {
  if (useFinalCheck.getState().job !== null) return;
  useFinalCheck.setState({ job, error: null, done: null, ...refused(null) });
  const { value, error } = await body();
  if (error !== undefined) {
    useFinalCheck.setState({ job: null, ...refused(error) });
    return;
  }
  useFinalCheck.setState({ job: null, ...(value === undefined ? {} : then(value)) });
}

/** ⛔ The window opened: everything it draws, from the backend. */
export async function loadFinalCheck(): Promise<void> {
  const { value, error } = await api.openFinalCheck();
  if (value !== undefined) useFinalCheck.setState({ open: value, error: null });
  else if (error !== undefined) useFinalCheck.setState({ error });
}

/** The open state with `change` applied, or nothing before it opened. */
function withOpen(change: (open: FinalCheckOpen) => FinalCheckOpen): Partial<FinalCheckStore> {
  const open = useFinalCheck.getState().open;
  return open === null ? {} : { open: change(open) };
}

/**
 * ⛔ HR8' (425.2): **the masters' writes, one at a time, in the order they were made** — each
 * sent once the one before it has answered, so the newest list is the one written last.
 */
let targetWrites: Promise<void> = Promise.resolve();
/** How many masters' writes are queued or on their way. */
let targetsUnanswered = 0;

/** One masters' write, its turn come. */
async function writeTargets(targets: readonly MasterTarget[]): Promise<void> {
  let answer: Awaited<ReturnType<typeof api.saveMasterTargets>> = {};
  try {
    answer = await api.saveMasterTargets(targets);
  } finally {
    targetsUnanswered -= 1;
  }
  if (answer.error !== undefined) {
    useFinalCheck.setState({ error: answer.error });
    return;
  }
  // ⛔ Only the last write's answer is drawn (the backend's, held to its ranges).
  const value = answer.value;
  if (value !== undefined && targetsUnanswered === 0) {
    useFinalCheck.setState(withOpen((o) => ({ ...o, state: value })));
  }
}

/**
 * ⛔⛔ TASK-417: **the masters the producer sets**, remembered at once — numbers they type, never
 * a platform's row (the owner's *"Numbers you set"*, 2026-12-05 night).
 */
export function setTargets(targets: readonly MasterTarget[]): Promise<void> {
  if (useFinalCheck.getState().open === null) return Promise.resolve();
  useFinalCheck.setState(withOpen((o) => ({ ...o, state: { ...o.state, targets: [...targets] } })));
  targetsUnanswered += 1;
  const write = targetWrites.then(() => writeTargets(targets));
  targetWrites = write.catch(() => undefined);
  return write;
}

/** One master changed. */
export function changeTarget(index: number, change: Partial<MasterTarget>): Promise<void> {
  const open = useFinalCheck.getState().open;
  if (open === null) return Promise.resolve();
  return setTargets(
    open.state.targets.map((each, at) => (at === index ? { ...each, ...change } : each)),
  );
}

/** A master added: a copy of the last, named for its place. */
export function addTarget(): Promise<void> {
  const open = useFinalCheck.getState().open;
  if (open === null) return Promise.resolve();
  const last = open.state.targets.at(-1);
  if (last === undefined) return Promise.resolve();
  const name = `Master ${String(open.state.targets.length + 1)}`;
  return setTargets([...open.state.targets, { ...last, name }]);
}

/** A master removed; the last one stays (there is always one). */
export function removeTarget(index: number): Promise<void> {
  const open = useFinalCheck.getState().open;
  if (open === null || open.state.targets.length <= 1) return Promise.resolve();
  return setTargets(open.state.targets.filter((_, at) => at !== index));
}

/** ⛔ TASK-417: one master per master set, exported together. */
export async function exportMasters(): Promise<void> {
  await run<MastersReport | null>('masters', api.makeMasters, (made) =>
    made === null
      ? {}
      : {
          ...withOpen((o) => ({ ...o, state: { ...o.state, masters: made } })),
          done: 'finalcheck.masters.done',
        },
  );
}

/** One press of *Mix it for me* or *Land the master*, and the mix re-read under every window. */
async function mixPress(job: 'mixit' | 'land', call: typeof api.mixItForMe): Promise<void> {
  let moved = false;
  await run<MixReport>(
    job,
    call,
    (mix) => {
      moved = true;
      return { mix, done: 'finalcheck.mixIt.done' };
    },
    (mixRefused) => ({ mixRefused }),
  );
  if (!moved) return;
  const { value } = await callBackendResult<SeamState>('mixer_state');
  absorb(value);
  projectMovedUnder();
}

/**
 * ⛔⛔ TASK-420: ***Mix it for me*** — every unlocked part's cards, each from its own part, as
 * ONE operation. ⛔ It never lands the master (the owner's *"One track at a time"*). ⛔ G-R7: a
 * refusal is said where the report shows.
 */
export function mixItForMe(): Promise<void> {
  return mixPress('mixit', api.mixItForMe);
}

/** ⛔⛔ ***Land the master*** — the whole mix on the producer's first master: its own press. */
export function landMaster(): Promise<void> {
  return mixPress('land', api.landMaster);
}

export async function hearAs(view: HearAsView): Promise<void> {
  useFinalCheck.setState(withOpen((o) => ({ ...o, hearAs: view })));
  const { value, error } = await api.setHearAs(view);
  if (value !== undefined) useFinalCheck.setState(withOpen((o) => ({ ...o, hearAs: value })));
  else if (error !== undefined) useFinalCheck.setState({ error });
}

/** ⛔ TASK-419: the staircase measured, by `settings` (remembered). */
export async function measureStaircase(settings: StaircaseSettings): Promise<void> {
  useFinalCheck.setState(withOpen((o) => ({ ...o, state: { ...o.state, staircase: settings } })));
  await run<StaircaseView>(
    'staircase',
    () => api.measureStaircase(settings),
    (view) => ({ staircase: view }),
  );
}

/** ⛔ TASK-419: a file checked against a target. */
export async function checkSpec(source: SpecSource, target: string): Promise<void> {
  await run<SpecReport | null>(
    'spec',
    () => api.checkSpec(source, target),
    (report) =>
      report === null
        ? {}
        : {
            report,
            ...withOpen((o) => ({ ...o, state: { ...o.state, specTarget: target } })),
          },
  );
}

/** The targets the backend answered, into the open state. */
function targets(next: SpecTargets): Partial<FinalCheckStore> {
  return withOpen((o) => ({ ...o, targets: next }));
}

/** ⛔ TASK-419: the edited targets, validated by the backend and kept. */
export async function saveTargets(table: SpecTable): Promise<void> {
  await run<SpecTargets>(
    'targets',
    () => api.saveSpecTargets(table),
    (next) => ({ ...targets(next), done: 'finalcheck.spec.saved' }),
  );
}

/** ⛔ TASK-419: back to the shipped targets. */
export async function resetTargets(): Promise<void> {
  await run<SpecTargets>('targets', api.resetSpecTargets, (next) => ({
    ...targets(next),
    done: 'finalcheck.spec.wasReset',
  }));
}
