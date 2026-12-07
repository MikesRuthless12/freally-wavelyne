/**
 * ⛔⛔ **A COALESCED TASK CAN BE PUT BACK TO NOTHING IN FLIGHT** — `/code-review`,
 * 2026-10-28.
 *
 * ▶ `resetSeamForTest` cleared the follow's `running` and `owed` by hand before
 * they moved into `lib/coalesced.ts`, where nothing could reach them: a run one
 * test left pending was still "in flight" in the next, and swallowed its call as
 * owed. ⚠ `state/clipwindow.follow.test.ts` holds the two reset helpers to it;
 * this holds the reset itself.
 */

import { describe, expect, it, vi } from 'vitest';

import { coalesced } from './coalesced';

/** Lets every settled promise run its continuation. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
}

describe('a coalesced task, reset', () => {
  it('⛔ a run left pending does not swallow the call after a reset', () => {
    const task = vi.fn(() => new Promise<void>(() => undefined));
    const once = coalesced(task);

    void once.run();
    once.reset();
    void once.run();

    expect(task, 'the run left pending swallowed the call after the reset').toHaveBeenCalledTimes(
      2,
    );
  });

  it('⚠ the run from before a reset, settling late, leaves the one after it in flight', async () => {
    // ▶ The stale run's own clean-up must not clear the state of the run
    // started after the reset, or the next call starts a second run beside it.
    const finish: (() => void)[] = [];
    const task = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          finish.push(resolve);
        }),
    );
    const once = coalesced(task);

    void once.run();
    once.reset();
    const after = once.run();
    finish.shift()?.();
    await settle();

    void once.run();
    expect(
      task,
      'the stale run cleared the new one, and a second ran beside it',
    ).toHaveBeenCalledTimes(2);

    // ⚠ And the call it took as owed still runs, once the run in flight is done.
    finish.shift()?.();
    await settle();
    expect(task).toHaveBeenCalledTimes(3);
    finish.shift()?.();
    await after;
  });
});

describe('⛔⛔ waiting for a coalesced task without owing it a run — TASK-368A', () => {
  // ▶ A door that changed the project waits for the clip read the change
  // already started. `run()` is the wrong way to wait: called while a run is
  // out, it OWES one more, so every such wait was a second clip read.

  it('⛔ `idle` waits for the run out, and starts nothing', async () => {
    const finish: (() => void)[] = [];
    const task = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          finish.push(resolve);
        }),
    );
    const once = coalesced(task);

    void once.run();
    let waited = false;
    const wait = once.idle().then(() => {
      waited = true;
    });
    await settle();
    expect(waited, 'idle settled while the run was still out').toBe(false);

    finish.shift()?.();
    await wait;
    expect(task, 'waiting for the run owed it another').toHaveBeenCalledTimes(1);
  });

  it('⚠ `idle` waits for what the run out owes, too', async () => {
    // ⚠ A call that landed while the run was out is part of what is in flight:
    // the change it brought is seen only once the owed run is done.
    const finish: (() => void)[] = [];
    const task = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          finish.push(resolve);
        }),
    );
    const once = coalesced(task);

    void once.run();
    void once.run();
    let waited = false;
    const wait = once.idle().then(() => {
      waited = true;
    });
    finish.shift()?.();
    await settle();
    expect(waited, 'idle settled before the owed run had happened').toBe(false);

    finish.shift()?.();
    await wait;
    expect(task).toHaveBeenCalledTimes(2);
  });

  it('⚠ with nothing out, `idle` settles at once', async () => {
    const task = vi.fn(() => Promise.resolve());
    const once = coalesced(task);
    await once.idle();
    expect(task).not.toHaveBeenCalled();
  });
});
