/**
 * ⛔⛔ **THE DRAG COURIER** — TASK-049.
 *
 * ⛔ **Every failure here is a silent one.** A serial that is fetched per frame
 * is sixty round trips a second nobody sees; a drop taken on every frame is
 * sixty copies of a loop; a drag over another window acted on by this one lands
 * a file at coordinates measured from somebody else's corner. None throws, and
 * none shows up in a typecheck.
 *
 * ⚠ **It drives `absorb` rather than the poller**, because that is the exact
 * function the poller calls — a test that wrote the module's state directly
 * would go green the day the subscription broke, which is the class of defect
 * this project keeps finding.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { DROP_DROPPED, DROP_NONE, DROP_OVER, type MeterSnapshot } from '../lib/meterBridge';

import { absorb, dragNow, resetDropForTest, takeDrop, watchDrops, windowLabel } from './drop';

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  // ⚠ **A mock must describe the WHOLE module.** Without this the meter poller's
  // `readMeters` throws asynchronously, which vitest reports as an unhandled
  // rejection long after the test that caused it has passed.
  hasBackend: vi.fn(() => false),
}));

const { callBackendResult } = await import('../lib/backend');

/** One snapshot, with only the fields this module reads set to anything. */
function snapshot(signals: Partial<MeterSnapshot['signals']>): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: { position: 0, state: 'stopped', xruns: 0, seconds: 0, countIn: 0 },
    signals: {
      seam: 0,
      attention: 0,
      panels: 0,
      dropSerial: 0,
      dropState: DROP_NONE,
      dropX: 0,
      dropY: 0,
      convertState: 0,
      convertPermille: 0,

      ...signals,
    },
  };
}

/** Answers `drop_candidates` with one window's worth of files. */
function offering(window: string, names: readonly string[]): void {
  vi.mocked(callBackendResult).mockImplementation((command: string) =>
    Promise.resolve(
      command === 'drop_candidates'
        ? {
            value: {
              window,
              files: names.map((name) => ({
                name,
                kind: name.endsWith('.mid') ? 'midi' : 'audio',
              })),
            },
          }
        : { value: undefined },
    ),
  );
}

/** Lets the candidate fetch land. */
const settle = async (): Promise<void> => {
  await new Promise((done) => {
    setTimeout(done, 0);
  });
};

beforeEach(() => {
  resetDropForTest();
  vi.mocked(callBackendResult).mockClear();
  offering('main', ['Kick.wav']);
});

describe('the drag courier', () => {
  it('⛔ asks WHAT is being dragged once, however far it moves', async () => {
    // ⛔⛔ **The serial moves when the files change; the position moves at
    // pointer rate.** A fetch per position is sixty round trips a second for an
    // answer that cannot have changed — and `invoke` is a queue, so under load
    // they arrive late and in a batch.
    watchDrops(undefined);
    absorb(snapshot({ dropSerial: 1, dropState: DROP_OVER, dropX: 10, dropY: 10 }));
    await settle();

    for (let step = 0; step < 30; step += 1) {
      absorb(snapshot({ dropSerial: 1, dropState: DROP_OVER, dropX: 10 + step, dropY: 20 }));
    }
    await settle();

    const asks = vi
      .mocked(callBackendResult)
      .mock.calls.filter(([command]) => command === 'drop_candidates');
    expect(asks).toHaveLength(1);
    // ⚠ And the position is still current, which is the whole point of it
    // riding the snapshot rather than a command.
    expect(dragNow()?.x).toBe(39);
  });

  it('carries the file names through to the canvas', async () => {
    offering('main', ['Kick.wav', 'Verse.mid']);
    watchDrops(undefined);
    absorb(snapshot({ dropSerial: 4, dropState: DROP_OVER, dropX: 5, dropY: 5 }));
    await settle();
    absorb(snapshot({ dropSerial: 4, dropState: DROP_OVER, dropX: 6, dropY: 5 }));

    expect(dragNow()?.files.map((file) => file.name)).toEqual(['Kick.wav', 'Verse.mid']);
    expect(dragNow()?.files[1]?.kind).toBe('midi');
  });

  it('⛔⛔ takes a drop EXACTLY ONCE', async () => {
    // ⚠ The frame loop runs sixty times a second and a drop is one event.
    // Without the edge the import is asked for on every frame until the state
    // changes, and a producer gets sixty copies of their loop.
    watchDrops(undefined);
    absorb(snapshot({ dropSerial: 2, dropState: DROP_OVER, dropX: 30, dropY: 40 }));
    await settle();
    absorb(snapshot({ dropSerial: 3, dropState: DROP_DROPPED, dropX: 31, dropY: 41 }));
    await settle();

    const first = takeDrop();
    expect(first?.x).toBe(31);
    expect(first?.y).toBe(41);
    expect(takeDrop()).toBeNull();
    // ⚠ And the hover is over: a drag that has been released is not still in
    // flight, so the target must stop being drawn.
    expect(dragNow()).toBeNull();
  });

  it('⛔⛔ ignores a drag over ANOTHER window', async () => {
    // ⛔ The arrangement is detachable and one snapshot serves every window. A
    // drop over the mixer's own window acted on by the arrangement's would land
    // a file at coordinates measured from a different corner.
    offering('panel-mixer', ['Kick.wav']);
    watchDrops(undefined);
    absorb(snapshot({ dropSerial: 7, dropState: DROP_OVER, dropX: 10, dropY: 10 }));
    await settle();
    absorb(snapshot({ dropSerial: 7, dropState: DROP_OVER, dropX: 11, dropY: 10 }));

    expect(dragNow()).toBeNull();

    absorb(snapshot({ dropSerial: 8, dropState: DROP_DROPPED, dropX: 11, dropY: 10 }));
    await settle();
    expect(takeDrop()).toBeNull();
  });

  it('a detached arrangement takes its OWN drags', async () => {
    offering('panel-arrangement', ['Kick.wav']);
    watchDrops('arrangement');
    absorb(snapshot({ dropSerial: 9, dropState: DROP_OVER, dropX: 12, dropY: 13 }));
    await settle();
    absorb(snapshot({ dropSerial: 9, dropState: DROP_OVER, dropX: 12, dropY: 13 }));

    expect(dragNow()?.x).toBe(12);
  });

  it('forgets the drag when it leaves', async () => {
    watchDrops(undefined);
    absorb(snapshot({ dropSerial: 5, dropState: DROP_OVER, dropX: 10, dropY: 10 }));
    await settle();
    absorb(snapshot({ dropSerial: 6, dropState: DROP_NONE }));

    expect(dragNow()).toBeNull();
    expect(takeDrop()).toBeNull();
  });

  it('⛔ a slow answer about a drag that has gone does not resurrect it', async () => {
    // ⚠ The fetch is a round trip and a drag can be released during it. Without
    // the serial check the files would arrive after the drop that used them.
    watchDrops(undefined);
    absorb(snapshot({ dropSerial: 1, dropState: DROP_OVER, dropX: 10, dropY: 10 }));
    absorb(snapshot({ dropSerial: 2, dropState: DROP_NONE }));
    await settle();

    expect(dragNow()).toBeNull();
  });

  it('names this window the way Tauri does', () => {
    // ⚠ `window::PANEL_PREFIX`. A label that did not match would make every
    // drag look like somebody else's.
    expect(windowLabel(undefined)).toBe('main');
    expect(windowLabel('arrangement')).toBe('panel-arrangement');
  });
});
