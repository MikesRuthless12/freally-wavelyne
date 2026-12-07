/**
 * ⛔ **The desk's sheets engraved a step at a time** (Phase M4's `/simplify`, EFF#6): a sheet the
 * desk waits for takes one step of its engraving at each idle moment — never the whole song in one
 * long task — none while the song plays, and the reader asking for it finishes it there and then.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { scoreClock } from '../../score/state/transport';
import type { SheetView } from '../../sheets/highlight';
import {
  engrave,
  engravedNow,
  engraveFailed,
  engraveWhenIdle,
  keepOnly,
  resetEngravingsForTest,
  useEngravings,
  type EngraveAsk,
} from './engraving';
import type { SheetEntry } from './entries';

/**
 * How much of the fake engraving has been done: three steps make a sheet. ⚠ `gate`, when set, holds
 * the engraver's door shut (`loadSheets` still loading) until it resolves.
 */
const work = vi.hoisted(() => ({ steps: 0, gate: null as Promise<void> | null }));
const view = {} as SheetView;
vi.mock('../../sheets/open', () => ({
  loadSheets: () =>
    (work.gate ?? Promise.resolve()).then(() => ({
      paperLook: () => ({
        paper: '#fff',
        ink: '#000',
        highlight: '#000',
        halo: '#000',
        playhead: '#000',
      }),
      trackInput: () => ({}),
      sheetWords: () => ({}),
      *sheetViewSteps() {
        work.steps += 1;
        yield;
        work.steps += 1;
        yield;
        work.steps += 1;
        return view;
      },
      // The whole engraving at once, as it was: every step in one task.
      sheetView: () => {
        work.steps += 3;
        return view;
      },
    })),
}));

const entry: SheetEntry = {
  id: 't',
  kind: 'track',
  trackId: 't',
  revision: 'track|s|t:1',
  tracks: [{ trackId: 't', sheet: { notes: [], family: 'keys' } as never }],
  chords: null,
  tooMany: null,
};
const ask: EngraveAsk = { entry, maps: {} as never, words: () => ({}) as never, key: 'k' };

/** The page's idle moments: jsdom has no idle callback, so each is a timer (`lib/idle.ts`). */
const idle = async (ms = 16) => {
  await vi.advanceTimersByTimeAsync(ms);
};

beforeEach(() => {
  vi.useFakeTimers();
  resetEngravingsForTest();
  work.steps = 0;
  work.gate = null;
  scoreClock.report({ playing: false, tick: 0, bpm: 120, loopTicks: 0 }, 0);
});
afterEach(() => {
  scoreClock.report({ playing: false, tick: 0, bpm: 120, loopTicks: 0 }, 0);
  vi.useRealTimers();
});

describe('⛔ the desk’s sheets, a step at a time (EFF#6)', () => {
  it('takes one step at each idle moment, and none while the song plays', async () => {
    engraveWhenIdle([ask]);
    await idle(); // its turn
    await idle(); // its first step
    expect(work.steps).toBe(1);
    expect(engravedNow('k')).toBeUndefined();
    scoreClock.report({ playing: true, tick: 0, bpm: 120, loopTicks: 0 }, 0);
    await idle(1200);
    expect(work.steps).toBe(1);
    scoreClock.report({ playing: false, tick: 0, bpm: 120, loopTicks: 0 }, 0);
    await idle(1200);
    expect(work.steps).toBe(3);
    expect(engravedNow('k')?.view).toBe(view);
  });

  it('finishes one under way at once when the reader asks for it', async () => {
    engraveWhenIdle([ask]);
    await idle();
    await idle();
    expect(work.steps).toBe(1);
    const asked = engrave(ask);
    expect(work.steps).toBe(3);
    await expect(asked.then((made) => made.view)).resolves.toBe(view);
    expect(engravedNow('k')?.view).toBe(view);
  });
});

/** The engraver's door held shut; open it with the answer. */
function doorLoading(): () => void {
  let open!: () => void;
  work.gate = new Promise<void>((resolve) => (open = resolve));
  return open;
}

/**
 * ⛔⛔ **398.2 T3 — the reader's hurry outlived its sheet, and a sheet let go still engraved.**
 *
 * ▶ `hurried` was a key set that only an engraving a step at a time cleared: the reader asking
 * twice for one engraved at once left its key there for good, so the next time that sheet waited
 * for the desk it was engraved whole in one task (EFF#6 undone). And [`keepOnly`] let go only
 * engravings whose steps had begun: one still waiting on the engraver's door engraved and landed.
 * ⚠ Watched failing: 6 steps for the desk's sheet where one was due; 3 steps and a landing for a
 * sheet already let go.
 */
describe('⛔⛔ the reader’s hurry, and a sheet let go (398.2 T3)', () => {
  it('⛔ a hurry is for the engraving the reader waits on, and goes with it', async () => {
    const open = doorLoading();
    const first = engrave(ask);
    const again = engrave(ask); // the reader asking again while the door loads
    open();
    await expect(first.then((made) => made.view)).resolves.toBe(view);
    await expect(again.then((made) => made.view)).resolves.toBe(view);
    expect(work.steps).toBe(3);
    // The sheet changed and came back: the desk engraves it a step at a time again.
    keepOnly(new Set());
    work.gate = null;
    engraveWhenIdle([ask]);
    await idle(); // its turn
    await idle(); // its first step
    expect(work.steps, 'the old hurry engraved it whole in one task').toBe(4);
    expect(engravedNow('k')).toBeUndefined();
    await idle(1200);
    expect(work.steps).toBe(6);
    expect(engravedNow('k')?.view).toBe(view);
  });

  it('⛔ the reader asking while the door loads still finishes it at once', async () => {
    const open = doorLoading();
    engraveWhenIdle([ask]);
    await idle(); // its turn: waiting on the door
    const asked = engrave(ask);
    open();
    await expect(asked.then((made) => made.view)).resolves.toBe(view);
    expect(work.steps).toBe(3);
  });

  it('⛔ one let go while the door loads is never engraved, nor landed (the desk’s)', async () => {
    const open = doorLoading();
    engraveWhenIdle([ask]);
    await idle(); // its turn: waiting on the door
    keepOnly(new Set());
    open();
    await idle(1200);
    expect(work.steps, 'a sheet let go was engraved').toBe(0);
    expect(engravedNow('k')).toBeUndefined();
    expect(engraveFailed('k')).toBeUndefined();
    expect(useEngravings.getState().landed).toBe(0);
  });

  it('⛔ one let go while the door loads is never engraved, nor landed (the reader’s)', async () => {
    const open = doorLoading();
    const asked = engrave(ask);
    keepOnly(new Set());
    open();
    await expect(asked).rejects.toThrow('let go');
    expect(work.steps, 'a sheet let go was engraved').toBe(0);
    expect(engravedNow('k')).toBeUndefined();
    expect(engraveFailed('k')).toBeUndefined();
    expect(useEngravings.getState().landed).toBe(0);
  });

  it('⚠ one kept while the door loads lands as ever', async () => {
    const open = doorLoading();
    const asked = engrave(ask);
    keepOnly(new Set(['k']));
    open();
    await expect(asked.then((made) => made.view)).resolves.toBe(view);
    expect(engravedNow('k')?.view).toBe(view);
  });
});
