/**
 * ⛔⛔ **THE DRUM MACHINE'S BLOCK, KEPT PER DEVICE AND DRAWN ONLY ON ITS FACE**
 * — F3P-3, M3's closeout round three (2026-10-31).
 *
 * ▶ Every read set the face to the device it read: a gesture's own re-read on
 * machine A (a file put on a pad, then the pads read again) that landed after
 * the face had moved to machine B moved the face back to A and drew A's block
 * on B's face — and the next knob turned there showed A's pads while writing
 * B's. ⚠ Only the face moves the face (`showPads`); every other read is kept
 * for its device and drawn only while the face shows it.
 */
import { isDeepStrictEqual } from 'node:util';

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { DrumPads } from '../bindings/DrumPads';

vi.mock('../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

import { callBackend, callBackendResult } from '../lib/backend';

import {
  EMPTY,
  flushPads,
  freshPad,
  loadPads,
  padGesture,
  padIn,
  resetDrumPadsForTest,
  setPads,
  setPadsSoon,
  showPads,
  useDrumPads,
  withPad,
} from './drumPads';

const A = withPad(EMPTY, 0, (pad) => ({ ...pad, tune: 5 }));
const B = withPad(EMPTY, 0, (pad) => ({ ...pad, tune: -7 }));

beforeEach(() => {
  resetDrumPadsForTest();
  useDrumPads.setState({ device: undefined, pads: EMPTY, refusal: undefined });
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) =>
    Promise.resolve(
      (command === 'drum_pads_get' ? (args?.device === 'dev-a' ? A : B) : undefined) as never,
    ),
  );
  vi.mocked(callBackendResult).mockImplementation(() =>
    Promise.resolve({ value: undefined } as never),
  );
});

/** A gesture on `dev-a` — a file going onto a pad, then its re-read — held until `land()`. */
function heldGestureOnA(): { gesture: Promise<void>; land: () => void } {
  let land: () => void = () => undefined;
  const gesture = padGesture('dev-a', async () => {
    await new Promise<void>((resolve) => {
      land = resolve;
    });
    await loadPads('track-a', 'dev-a');
  });
  return { gesture, land: () => land() };
}

it('⛔ a gesture on machine A that lands after the face moved to B never draws A on B', async () => {
  await showPads('track-a', 'dev-a');
  const { gesture, land } = heldGestureOnA();
  // ⚠ The face moves to machine B.
  await showPads('track-b', 'dev-b');
  expect(useDrumPads.getState().device).toBe('dev-b');
  land();
  await gesture;
  expect(useDrumPads.getState().device, 'A drawn over the face showing B').toBe('dev-b');
  expect(useDrumPads.getState().pads, "A's block on B's face").toEqual(B);
});

/**
 * ⛔⛔ **A WRITE BUILT ON A BLOCK THE MACHINE NO LONGER HOLDS IS REFUSED, AND
 * THE CHANGE PUT ON THE NEW ONE** — F4-1, M3's closeout round four
 * (2026-10-31).
 *
 * ▶ A knob coming to rest between an undo and the face's read of it (or as a
 * peer's edit landed) wrote its change on the block from before: the undone
 * tune came straight back. ⚠ `drum_pads_set` now carries the block the change
 * was put on (`basedOn`) and answers `{ moved: true }` when the machine holds
 * another — quietly. The page reads the block again and sends the change ONCE
 * more, on that; moved again, it gives the change up and shows the machine's
 * block — never a loop.
 */
describe('⛔ the pads write is compare-and-set (F4-1)', () => {
  /** Pad 1 tuned up five semitones — the edit an undo takes back. */
  const TUNED = withPad(EMPTY, 0, (pad) => ({ ...pad, tune: 5 }));
  /** The knob's turn: pad 1 panned right. */
  const PAN = (block: DrumPads): DrumPads => withPad(block, 0, (pad) => ({ ...pad, pan: 0.5 }));
  /** What the machine holds. */
  let machine: DrumPads = TUNED;
  /** Every `drum_pads_set` sent. */
  let sets: { basedOn?: DrumPads; pads: DrumPads }[] = [];
  /** Moves the machine's block under every write: a peer editing on and on. */
  let restless = false;

  beforeEach(() => {
    machine = TUNED;
    sets = [];
    restless = false;
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'drum_pads_get' ? machine : undefined) as never),
    );
    // ⚠ The backend's half, as `drumpads::set_pads_over` decides it — and,
    // with no `basedOn`, the old write that took whatever it was sent.
    vi.mocked(callBackendResult).mockImplementation(
      (command: string, args?: Record<string, unknown>) => {
        if (command !== 'drum_pads_set') return Promise.resolve({ value: undefined } as never);
        const sent = args as { basedOn?: DrumPads; pads: DrumPads };
        sets.push(sent);
        if (restless) {
          machine = withPad(machine, 9, (pad) => ({ ...pad, tune: pad.tune + 1 }));
          return Promise.resolve({ value: { moved: true } } as never);
        }
        if (sent.basedOn !== undefined && !isDeepStrictEqual(sent.basedOn, machine)) {
          return Promise.resolve({ value: { moved: true } } as never);
        }
        machine = sent.pads;
        return Promise.resolve({ value: undefined } as never);
      },
    );
  });

  it('⛔ a knob at rest across an undo the face has not read never writes the undone tune back', async () => {
    await showPads('track-a', 'dev-a');
    setPadsSoon('track-a', 'dev-a', PAN);
    // ⚠ Ctrl+Z took the tune back; the face's follow read has not been asked yet.
    machine = EMPTY;
    await flushPads('dev-a');
    expect(padIn(machine, 0)?.tune, '⛔⛔ the undone tune was written back').toBe(0);
    expect(padIn(machine, 0)?.pan, 'the turn in the hand was lost').toBe(0.5);
    expect(sets, 'the change was not sent once more, on the new block').toHaveLength(2);
    expect(sets[1]?.basedOn, 'the second write was not built on the block read').toEqual(EMPTY);
    expect(useDrumPads.getState().pads, 'the face does not show what the machine holds').toEqual(
      machine,
    );
    expect(useDrumPads.getState().refusal, '"moved" is quiet, never a banner').toBeUndefined();
  });

  it('⛔ moved again: the change is given up, the machine’s block shown — never a loop', async () => {
    await showPads('track-a', 'dev-a');
    setPadsSoon('track-a', 'dev-a', PAN);
    restless = true;
    await flushPads('dev-a');
    expect(sets, 'a "moved" change was not sent exactly once more').toHaveLength(2);
    expect(useDrumPads.getState().pads, 'the face shows a block the machine never took').toEqual(
      machine,
    );
    expect(useDrumPads.getState().refusal, '"moved" is quiet, never a banner').toBeUndefined();
  });

  it('⛔ a write built on the block the machine holds lands at once', async () => {
    await showPads('track-a', 'dev-a');
    setPadsSoon('track-a', 'dev-a', PAN);
    await flushPads('dev-a');
    expect(sets).toHaveLength(1);
    expect(sets[0]?.basedOn).toEqual(TUNED);
    expect(machine).toEqual(PAN(TUNED));
  });
});

it('⛔ a knob on B after that is drawn on B and written to B', async () => {
  await showPads('track-a', 'dev-a');
  const { gesture, land } = heldGestureOnA();
  await showPads('track-b', 'dev-b');
  land();
  await gesture;
  const written: unknown[] = [];
  vi.mocked(callBackendResult).mockImplementation(
    (command: string, args?: Record<string, unknown>) => {
      if (command === 'drum_pads_set') written.push(args);
      return Promise.resolve({ value: undefined } as never);
    },
  );
  setPadsSoon('track-b', 'dev-b', (block) => withPad(block, 0, (pad) => ({ ...pad, pan: 0.5 })));
  expect(useDrumPads.getState().device, 'the face draws A while the knob turns on B').toBe('dev-b');
  await flushPads('dev-b');
  expect(written).toEqual([
    {
      track: 'track-b',
      device: 'dev-b',
      // ⚠ F4-1: and built on B's block, which the machine checks.
      basedOn: B,
      pads: withPad(B, 0, (pad) => ({ ...pad, pan: 0.5 })),
    },
  ]);
});

/**
 * ⛔⛔ **A CHANGE THAT CHANGES NOTHING WRITES NOTHING, WHEREVER ITS PAD SITS IN
 * THE BLOCK** — R6C-5, M3's closeout round six (2026-10-31).
 *
 * ▶ R5C-4's check compared the two blocks pad by pad, in the order each kept
 * its pads — and `withPad` puts the pad it edits LAST. So a switch already
 * where the click put it, or a knob turned and brought back, on any pad but
 * the block's last was written, and Rust's `set_pads` committed it: a press of
 * Ctrl+Z spent on nothing. ⚠ Compared as the machine compares (`as_played`):
 * the pads in pad order.
 */
describe('⛔⛔ a change that changes nothing writes nothing (R6C-5)', () => {
  /** Pad 1's round robin on, pad 6 tuned — kept in pad order, as the machine reads it. */
  const SHAPED: DrumPads = {
    version: 1,
    pads: [
      { ...freshPad(0), roundRobin: true },
      { ...freshPad(5), tune: 3 },
    ],
  };
  /** Every block `drum_pads_set` was sent. */
  let sets: DrumPads[] = [];

  beforeEach(() => {
    sets = [];
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve((command === 'drum_pads_get' ? SHAPED : undefined) as never),
    );
    vi.mocked(callBackendResult).mockImplementation(
      (command: string, args?: Record<string, unknown>) => {
        if (command === 'drum_pads_set') sets.push(args?.pads as DrumPads);
        return Promise.resolve({ value: undefined } as never);
      },
    );
  });

  /** Each block sent, as the order its pads were in. */
  const order = (): number[][] => sets.map((block) => block.pads.map((pad) => pad.pad));

  it('⛔⛔ a switch already where the click puts it, on a pad that is not the block’s last, writes nothing', async () => {
    await showPads('track-a', 'dev-a');
    // The click — drawn from before an undo — says "on", and it is on.
    await setPads('track-a', 'dev-a', (block) =>
      withPad(block, 0, (pad) => ({ ...pad, roundRobin: true })),
    );
    expect(order(), '⛔⛔ a change that changed nothing was written as an undo step').toEqual([]);
    expect(useDrumPads.getState().pads, 'the face no longer shows the machine’s block').toEqual(
      SHAPED,
    );
  });

  it('⛔⛔ a knob turned and brought back writes nothing', async () => {
    await showPads('track-a', 'dev-a');
    setPadsSoon('track-a', 'dev-a', (block) =>
      withPad(block, 0, (pad) => ({ ...pad, tune: pad.tune + 2 })),
    );
    setPadsSoon('track-a', 'dev-a', (block) =>
      withPad(block, 0, (pad) => ({ ...pad, tune: pad.tune - 2 })),
    );
    await flushPads('dev-a');
    expect(order(), '⛔⛔ a knob brought back where it was wrote an undo step').toEqual([]);
  });

  it('⚠ a change that does change the block is still written, once', async () => {
    await showPads('track-a', 'dev-a');
    await setPads('track-a', 'dev-a', (block) =>
      withPad(block, 0, (pad) => ({ ...pad, roundRobin: false })),
    );
    expect(sets, 'a real change was not written').toHaveLength(1);
    expect(padIn(sets[0] ?? EMPTY, 0)?.roundRobin).toBe(false);
    expect(padIn(sets[0] ?? EMPTY, 5)?.tune).toBe(3);
  });
});
