/**
 * ⛔⛔ **THE FINAL CHECK WINDOW'S WRITES LAND IN THE ORDER THEY WERE MADE** — 425.2 (HR8').
 *
 * ▶ The destinations' command runs off the window's thread since HR8, so two quick ticks could
 * reach the store out of order: the older full list written last, a tick lost — on disk and on
 * the page. And an answer landing while a later tick was still on its way put the page back to
 * the older list, so a third tick made in that moment was made from a list that had lost one.
 * ⚠ The stand-in backend here answers in whatever order a test releases it, as a pool of threads
 * may.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { addTarget, removeTarget, resetTargets, saveTargets, useFinalCheck } from './finalcheck';

import type { FinalCheckOpen } from '../bindings/FinalCheckOpen';
import type { FinalCheckState } from '../bindings/FinalCheckState';
import type { MasterTarget } from '../bindings/MasterTarget';
import type { SpecTable } from '../bindings/SpecTable';

const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

/** What the stand-in backend has stored — the list its last write to run left. */
let stored: string[] = [];

const MASTER: MasterTarget = {
  name: 'Master',
  lufs: -14,
  ceilingDbtp: -1,
  toleranceLu: 1,
  format: { format: 'wav', sampleRate: 48_000, depth: 24, dither: false },
};

const named = (names: readonly string[]): MasterTarget[] =>
  names.map((name) => ({ ...MASTER, name }));
/** The writes sent and not yet run, oldest first: each runs, and answers, when released. */
let waiting: (() => void)[] = [];

function state(names: string[]): FinalCheckState {
  return {
    targets: named(names),
    staircase: {
      intro: -17,
      verse: -15,
      preChorus: -14.5,
      chorus: -13,
      bridge: -15,
      outro: -17,
      other: -15,
      tolerance: 2,
      margin: 1,
    },
    masters: null,
    specTarget: null,
  };
}

function opened(): FinalCheckOpen {
  const row = (id: string) => ({ id }) as unknown as FinalCheckOpen['destinations'][number];
  return {
    state: state(['Master']),
    destinations: [row('spotify'), row('cd'), row('vinyl')],
    tableUpdated: '2026-11-04',
    targets: {
      table: { schema: 1, tableVersion: '', targets: [] },
      refused: null,
      unverified: [],
      edited: false,
    },
    hearAs: { speaker: 'flat', flat: false },
  } as unknown as FinalCheckOpen;
}

/** Everything queued behind a promise gets its turn. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 8; turn += 1) {
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
}

/** What the page shows ticked. */
function ticked(): readonly string[] | undefined {
  return useFinalCheck.getState().open?.state.targets.map((each) => each.name);
}

beforeEach(() => {
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  stored = [];
  waiting = [];
  useFinalCheck.setState({
    open: opened(),
    tab: 'speakers',
    staircase: null,
    report: null,
    mix: null,
    mixRefused: null,
    job: null,
    error: null,
    done: null,
  });
  invoke.mockReset();
  invoke.mockImplementation((command: string, args?: unknown) => {
    if (command === 'finalcheck_targets') {
      const ids = (args as { targets: MasterTarget[] }).targets.map((each) => each.name);
      return new Promise((resolve) => {
        waiting.push(() => {
          stored = ids;
          resolve(state(ids));
        });
      });
    }
    if (command === 'finalcheck_spec_targets_save' || command === 'finalcheck_spec_targets_reset') {
      return new Promise((resolve) => {
        waiting.push(() => {
          resolve(opened().targets);
        });
      });
    }
    return Promise.reject(new Error(`unexpected ${command}`));
  });
});

describe("⛔ HR8' (425.2): the masters, written one at a time", () => {
  it('two quick additions answered newest first: the store and the page keep both', async () => {
    const first = addTarget();
    const second = addTarget();
    await settle();
    // ⚠ The newest write waiting is run first, each time.
    while (waiting.length > 0) {
      waiting.pop()?.();
      await settle();
    }
    await Promise.all([first, second]);
    expect(stored).toEqual(['Master', 'Master 2', 'Master 3']);
    expect(ticked()).toEqual(['Master', 'Master 2', 'Master 3']);
  });

  it('a removal made while an earlier answer lands is made from the list the page showed', async () => {
    const first = addTarget();
    const second = addTarget();
    await settle();
    waiting.shift()?.();
    await settle();
    expect(ticked()).toEqual(['Master', 'Master 2', 'Master 3']);
    const third = removeTarget(1);
    while (waiting.length > 0) {
      waiting.shift()?.();
      await settle();
    }
    await Promise.all([first, second, third]);
    expect(stored).toEqual(['Master', 'Master 3']);
    expect(ticked()).toEqual(['Master', 'Master 3']);
  });

  it('⛔⛔ the masters sent are numbers the producer set, never a platform ("Numbers you set")', async () => {
    const adding = addTarget();
    await settle();
    while (waiting.length > 0) {
      waiting.shift()?.();
      await settle();
    }
    await adding;
    const sent = invoke.mock.calls.filter(([command]) => command === 'finalcheck_targets');
    expect(sent.length).toBeGreaterThan(0);
    expect(JSON.stringify(sent)).not.toMatch(/spotify|cd|vinyl|destinations/i);
  });

  it('the last master stays: there is always one', async () => {
    await removeTarget(0);
    expect(ticked()).toEqual(['Master']);
    expect(invoke.mock.calls.filter(([command]) => command === 'finalcheck_targets')).toEqual([]);
  });

  it('the Spec Gate keeps one write at a time: Reset pressed while Save is on its way sends nothing', async () => {
    const table: SpecTable = opened().targets.table;
    const saving = saveTargets(table);
    const resetting = resetTargets();
    await settle();
    expect(invoke.mock.calls.map(([command]) => command)).toEqual(['finalcheck_spec_targets_save']);
    while (waiting.length > 0) {
      waiting.shift()?.();
      await settle();
    }
    await Promise.all([saving, resetting]);
    expect(useFinalCheck.getState().done).toBe('finalcheck.spec.saved');
  });
});
