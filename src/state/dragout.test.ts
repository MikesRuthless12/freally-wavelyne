/**
 * ⛔⛔ **THE GESTURE OF A DRAG OUT OF THE DAW** — TASK-367.
 *
 * ▶ The page runs the press; Rust renders and `freally-drag` drags. What can
 * go wrong on this side is the order: a release before the files are ready
 * that still starts the OS drag drops them wherever the cursor happens to be,
 * and a click that prepares a drag and never cancels it leaves the next drag
 * starting from the wrong files. These drive `beginDrag` through a backend
 * that answers as Rust does.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn(
    (_command: string, _args?: Record<string, unknown>) =>
      Promise.resolve({ value: undefined }) as Promise<{ value?: unknown; error?: string }>,
  ),
}));

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));

import {
  beginDrag,
  loadDragSupport,
  resetDragOutForTest,
  subjectFor,
  togglePicked,
  useDragOut,
  type Gesture,
} from './dragout';

const TRACK_A = '11111111-1111-4111-8111-111111111111';
const TRACK_B = '22222222-2222-4222-8222-222222222222';
const TRACK_C = '33333333-3333-4333-8333-333333333333';

/** What Rust answers, command by command; `drag_status` walks `statuses`. */
function backend(statuses: unknown[], onStatus?: () => void): void {
  let polled = 0;
  callBackendResult.mockImplementation((command: string) => {
    if (command === 'drag_status') {
      onStatus?.();
      const status = statuses[Math.min(polled, statuses.length - 1)];
      polled += 1;
      return Promise.resolve({ value: status });
    }
    if (command === 'drag_start') return Promise.resolve({ value: 'copied' });
    return Promise.resolve({ value: null });
  });
}

const commands = (): string[] => [
  ...callBackendResult.mock.calls.map(([command]) => command),
  ...callBackend.mock.calls.map(([command]) => command),
];

const gesture = (overrides: Partial<Gesture> = {}): Gesture => ({
  held: true,
  moved: false,
  preview: null,
  told: null,
  ...overrides,
});

beforeEach(() => {
  resetDragOutForTest();
  useDragOut.setState({ supported: true });
  callBackend.mockClear();
  callBackendResult.mockClear();
});

describe('⛔ a drag out of the DAW', () => {
  it('⛔⛔ a press let go of before it became a drag is cancelled, and never started', async () => {
    const press = gesture();
    // ⚠ The files are ready at once — and the producer lets go during the poll.
    backend([{ state: 'ready' }], () => {
      press.held = false;
    });

    await beginDrag({ whole: false, tracks: [TRACK_A] }, 'midi', press);

    expect(commands()).toContain('drag_cancel');
    expect(commands()).not.toContain('drag_start');
    expect(useDragOut.getState().phase).toBe('idle');
  });

  it('⛔⛔ a drag let go of DURING the poll that found it ready is not started', async () => {
    // ▶ The check at the top of the loop reads `held` before a round trip; a
    // producer who let go during it would fall straight through to
    // `drag_start` without the second look after the await.
    const press = gesture({ moved: true });
    backend([{ state: 'ready' }], () => {
      press.held = false;
    });

    await beginDrag({ whole: false, tracks: [TRACK_A] }, 'audio', press);

    expect(commands()).not.toContain('drag_start');
    expect(commands()).toContain('drag_cancel');
  });

  it('⛔ a press past the threshold starts the drag once the files are written, with its picture and its words', async () => {
    const preview = { width: 1, height: 1, rgba: 'AAAAAA==' };
    const told = { plain: 'two files', stacked: 'one file' };
    const press = gesture({ moved: true, preview, told });
    backend([{ state: 'preparing', done: 0.5 }, { state: 'ready' }]);

    await beginDrag({ whole: true }, 'audio', press);

    const prepare = callBackendResult.mock.calls.find(([command]) => command === 'drag_prepare');
    // ⚠ The command's own argument names, as `drag_prepare` in `main.rs` reads them.
    expect(prepare?.[1]).toEqual({ tracks: [], whole: true, format: 'audio' });
    const start = callBackendResult.mock.calls.find(([command]) => command === 'drag_start');
    expect(start?.[1]).toEqual({ preview, told });
    // ⚠ Started only after the poll said ready, never before it.
    const order = callBackendResult.mock.calls.map(([command]) => command);
    expect(order.lastIndexOf('drag_status')).toBeLessThan(order.indexOf('drag_start'));
    expect(useDragOut.getState().phase).toBe('idle');
  });

  it('⛔ a render Rust refused is kept as the sentence the bar shows', async () => {
    backend([
      { state: 'failed', reason: 'none of these tracks hold notes, so there is no MIDI to drag' },
    ]);

    await beginDrag({ whole: false, tracks: [TRACK_A] }, 'midi', gesture({ moved: true }));

    expect(useDragOut.getState().phase).toBe('failed');
    expect(useDragOut.getState().problem).toMatch(/no MIDI to drag/);
    expect(commands()).not.toContain('drag_start');
  });

  it('⛔ a refused prepare is a sentence too, and nothing is polled', async () => {
    callBackendResult.mockImplementation(() =>
      Promise.resolve({ error: 'that track is not in this project' }),
    );

    await beginDrag({ whole: false, tracks: [TRACK_A] }, 'audio', gesture({ moved: true }));

    expect(useDragOut.getState().problem).toBe('that track is not in this project');
    expect(commands()).not.toContain('drag_status');
  });

  it('⛔ a build with no drag source asks for nothing', async () => {
    useDragOut.setState({ supported: false });
    backend([{ state: 'ready' }]);

    await beginDrag({ whole: true }, 'midi', gesture({ moved: true }));

    expect(commands()).toEqual([]);
  });

  it('⚠ whether there is a drag source is Rust’s answer, not a guess', async () => {
    useDragOut.setState({ supported: false });
    callBackend.mockImplementationOnce(() => Promise.resolve(true));

    await loadDragSupport();

    expect(callBackend).toHaveBeenCalledWith('drag_supported');
    expect(useDragOut.getState().supported).toBe(true);
  });
});

describe('⛔ which tracks a handle picks up', () => {
  it('a handle that is not picked takes its own track alone', () => {
    togglePicked(TRACK_B);
    expect(subjectFor(TRACK_A, [TRACK_A, TRACK_B])).toEqual({ whole: false, tracks: [TRACK_A] });
  });

  it('a picked handle takes every picked track still in the arrangement', () => {
    togglePicked(TRACK_A);
    togglePicked(TRACK_B);
    togglePicked(TRACK_C);
    // ⚠ C went away — an undo, a peer's edit — so it is not sent to be refused.
    expect(subjectFor(TRACK_B, [TRACK_A, TRACK_B])).toEqual({
      whole: false,
      tracks: [TRACK_A, TRACK_B],
    });
  });

  it('a second click puts a track back', () => {
    togglePicked(TRACK_A);
    togglePicked(TRACK_A);
    expect(useDragOut.getState().picked).toEqual([]);
  });
});
