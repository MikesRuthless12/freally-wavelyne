/**
 * Live listening, the page's side (TASK-405; Handscore's PRD FR-157, FR-162, FR-163, FR-165):
 * the light read from the bridge's own status, the status asked for while the input is open (the
 * bridge's watchdog fed) and quicker while the Listen dialog shows its meter; whose input it is
 * left to the bridge; a take's settling waited out; A4, the strings and a calibration kept.
 *
 * ▶ Carried from Freally Handscore's `src/state/listen.test.ts` at `7949472`. ⚠ Handscore's
 * `said` (its session's toast) is Wavelyne's `problem`, so its mock went and the last `describe`
 * is new: a refusal kept, and let go by the next answer.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { localDay } from '../../lessons/lessonClock';
import type { ListenSettings, ListenStatus } from '../lib/bridge-types';
import type * as IpcModule from '../lib/ipc';
import { BridgeRefusal, UNAVAILABLE } from '../lib/ipc';
import {
  CLOSED,
  IDLE_POLL_MS,
  POLL_MS,
  calibrate,
  chooseInput,
  clearListenClip,
  clearListenProblem,
  closeListening,
  keepCalibration,
  lessonInputClosed,
  lessonInputOpened,
  loadDevices,
  openListening,
  refreshListen,
  resetListen,
  startListen,
  tune,
  untilSettled,
  useListen,
  watchListen,
} from './listen';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

const opened = (over: Partial<ListenStatus> = {}): ListenStatus => ({
  ...CLOSED,
  open: true,
  purpose: 'dialog',
  kind: 'notes',
  peak: 0.125,
  input: 'device:Microphone#all@48000/512',
  latencyMs: 0,
  ...over,
});

const asked = (command: string) => invoke.mock.calls.filter(([c]) => c === command).length;

/** The Listen dialog's own purposes: its input, the tuner, a calibration. */
const DIALOG: readonly (string | null)[] = ['dialog', 'tuner', 'calibrate'];
const owner = (purpose: string | null) => (DIALOG.includes(purpose) ? 'dialog' : purpose);

/** A bridge whose input opens and closes as it is told — and, as the bridge decides, a dialog's
 * open leaves a lesson's input alone, and a close names whose input it closes. */
function bridge(start: ListenStatus = CLOSED) {
  let status = start;
  invoke.mockImplementation(async (command: string, args?: unknown) => {
    if (command === 'listen_open') {
      const { purpose, kind } = args as { purpose: ListenStatus['purpose']; kind?: string };
      if (!(status.open && status.purpose === 'lesson' && purpose !== 'lesson'))
        status = opened({ purpose, kind: (kind ?? 'notes') as ListenStatus['kind'] });
    }
    if (command === 'listen_close') {
      const purpose = (args as { purpose?: string } | undefined)?.purpose;
      if (purpose === undefined || owner(purpose) === owner(status.purpose)) status = CLOSED;
    }
    return Promise.resolve(status);
  });
  return { close: () => (status = CLOSED) };
}

afterEach(() => {
  invoke.mockReset();
  vi.useRealTimers();
  resetListen();
});

describe('live listening, the page’s side (PRD FR-157, FR-165)', () => {
  it('is closed until the bridge says otherwise, and a refusal reads as closed', async () => {
    expect(useListen.getState().status.open).toBe(false);
    invoke.mockRejectedValue(new BridgeRefusal({ key: UNAVAILABLE }));
    await refreshListen();
    expect(useListen.getState().status).toEqual(CLOSED);
    // ⚠ The status poll is never the news: a refused ask reads as closed, and says nothing.
    expect(useListen.getState().problem).toBeNull();
  });

  it('asks for the status while the input is open — the watchdog fed — and stops when it closes', async () => {
    vi.useFakeTimers();
    const b = bridge();
    expect(await openListening('dialog')).toBe(true);
    expect(useListen.getState().status.open).toBe(true);
    expect(useListen.getState().wanted).toBe('dialog');
    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS * 5 + 10);
    const polls = asked('listen_status');
    // Well inside the bridge's 3 s watchdog.
    expect(polls).toBeGreaterThanOrEqual(5);
    // The bridge closed it (its watchdog, the window): the light follows, the asking stops.
    b.close();
    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS * 2);
    expect(useListen.getState().status.open).toBe(false);
    const after = asked('listen_status');
    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS * 10);
    expect(asked('listen_status')).toBe(after);
  });

  it('asks quicker while the Listen dialog shows its meter', async () => {
    vi.useFakeTimers();
    bridge();
    await openListening('dialog');
    watchListen(true);
    // The ask already waiting when the dialog came up comes first.
    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS);
    let before = asked('listen_status');
    await vi.advanceTimersByTimeAsync(POLL_MS * 10 + 10);
    expect(asked('listen_status') - before).toBeGreaterThanOrEqual(10);
    watchListen(false);
    await vi.advanceTimersByTimeAsync(POLL_MS);
    before = asked('listen_status');
    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS * 2 + 10);
    expect(asked('listen_status') - before).toBe(2);
  });

  it('leaves whose input it is to the bridge: the dialog’s close keeps a lesson’s', async () => {
    vi.useFakeTimers();
    bridge();
    await openListening('lesson', 'kit');
    expect(useListen.getState().status.kind).toBe('kit');
    // The dialog shows a lesson's input, and leaves it open on closing.
    await openListening('dialog');
    expect(useListen.getState().status.purpose).toBe('lesson');
    expect(useListen.getState().wanted).toBe('lesson');
    await closeListening('dialog');
    expect(invoke).toHaveBeenCalledWith('listen_close', { purpose: 'dialog' });
    expect(useListen.getState().status.open).toBe(true);
    await closeListening();
    expect(invoke).toHaveBeenLastCalledWith('listen_close');
    expect(useListen.getState().status.open).toBe(false);
    expect(useListen.getState().wanted).toBe(null);
  });

  it('opens for the dialog and closes with it', async () => {
    vi.useFakeTimers();
    bridge();
    await openListening('dialog');
    expect(invoke).toHaveBeenCalledWith('listen_open', { purpose: 'dialog' });
    await closeListening('dialog');
    expect(asked('listen_close')).toBe(1);
    expect(useListen.getState().status.open).toBe(false);
  });

  it('reads the light when the bridge opens or closes a lesson’s input', async () => {
    invoke.mockResolvedValue(opened({ purpose: 'lesson' }));
    lessonInputOpened();
    expect(useListen.getState().wanted).toBe('lesson');
    await vi.waitFor(() => expect(useListen.getState().status.open).toBe(true));
    invoke.mockResolvedValue(CLOSED);
    lessonInputClosed();
    expect(useListen.getState().wanted).toBe(null);
    await vi.waitFor(() => expect(useListen.getState().status.open).toBe(false));
  });

  it('asks again until a take heard has settled, unless it is no longer wanted', async () => {
    vi.useFakeTimers();
    let asks = 0;
    invoke.mockImplementation(() =>
      Promise.resolve(++asks < 3 ? { settling: 100 } : { judged: true }),
    );
    const settled = untilSettled<{ judged: boolean }>('lessons_take_stop', { today: 1 });
    await vi.advanceTimersByTimeAsync(250);
    expect(await settled).toEqual({ judged: true });
    expect(asks).toBe(3);
    expect(invoke).toHaveBeenCalledWith('lessons_take_stop', { today: 1 });
    asks = 0;
    const halted = untilSettled('lessons_take_stop', undefined, () => false);
    await vi.advanceTimersByTimeAsync(150);
    expect(await halted).toBeNull();
    expect(asks).toBe(1);
  });

  it('closes an input the page finds open that nobody on it asked for', async () => {
    vi.useFakeTimers();
    bridge(opened({ purpose: 'lesson' }));
    await startListen();
    expect(asked('listen_close')).toBe(1);
    expect(useListen.getState().status.open).toBe(false);
  });

  it('holds a clip until the light is pressed', async () => {
    vi.useFakeTimers();
    let status = opened({ clip: true });
    invoke.mockImplementation(() => Promise.resolve(status));
    await refreshListen();
    expect(useListen.getState().clipped).toBe(true);
    status = opened({ clip: false });
    await refreshListen();
    expect(useListen.getState().clipped).toBe(true);
    clearListenClip();
    expect(useListen.getState().clipped).toBe(false);
    // Closed, there is nothing to have clipped.
    status = CLOSED;
    await refreshListen();
    expect(useListen.getState().clipped).toBe(false);
  });
});

const SETTINGS: ListenSettings = {
  device: null,
  channel: null,
  a4: 440,
  strings: null,
  courses: {},
  latency: {},
};

describe('the tuner and the calibration, the page’s side (PRD FR-162, FR-163)', () => {
  it('opens the tuner for itself, as the bridge allows', async () => {
    vi.useFakeTimers();
    bridge();
    await openListening('tuner', 'tuner');
    expect(invoke).toHaveBeenCalledWith('listen_open', { purpose: 'tuner', kind: 'tuner' });
    expect(useListen.getState().status.kind).toBe('tuner');
    // Coming back to the dialog's input from the tuner opens it for the dialog again.
    await openListening('dialog');
    expect(useListen.getState().status.purpose).toBe('dialog');
    // A lesson's input is the lesson's: the tuner waits.
    await openListening('lesson', 'notes');
    await openListening('tuner', 'tuner');
    expect(useListen.getState().status.purpose).toBe('lesson');
  });

  it('closes, with the dialog, what the dialog opened — itself, the tuner, a calibration', async () => {
    vi.useFakeTimers();
    bridge();
    for (const purpose of ['dialog', 'tuner', 'calibrate'] as const) {
      await openListening(purpose);
      await closeListening('dialog');
      expect(useListen.getState().status.open, purpose).toBe(false);
    }
    expect(asked('listen_close')).toBe(3);
  });

  it('sends A4 and the strings, and keeps the settings they answer with', async () => {
    let settings = SETTINGS;
    invoke.mockImplementation((command: string, args?: unknown) => {
      if (command === 'listen_set') settings = { ...settings, ...(args as object) };
      if (command === 'listen_devices')
        return Promise.resolve({ sidechain: false, devices: [], settings });
      return Promise.resolve(settings);
    });
    useListen.setState({ devices: { sidechain: false, devices: [], settings } });
    await tune({ a4: 442 });
    expect(invoke).toHaveBeenCalledWith('listen_set', { a4: 442 });
    await tune({ strings: 'bass' });
    expect(invoke).toHaveBeenCalledWith('listen_set', { strings: 'bass' });
    expect(useListen.getState().devices?.settings).toMatchObject({ a4: 442, strings: 'bass' });
    // The input chosen the same way: a device and its channel, in one ask.
    await chooseInput('Line In', 2);
    expect(invoke).toHaveBeenLastCalledWith('listen_set', { device: 'Line In', channel: 2 });
    expect(useListen.getState().devices?.settings).toMatchObject({ device: 'Line In', channel: 2 });
  });

  it('asks for a calibration and keeps it, with the learner’s day', async () => {
    vi.useFakeTimers();
    const input = 'device:Microphone#all@48000/512';
    const kept = {
      ...SETTINGS,
      latency: { [input]: { ms: 12.5, spreadMs: 0.4, method: 'loop', day: 1 } },
    } satisfies ListenSettings;
    let status = opened();
    invoke.mockImplementation((command: string) => {
      if (command === 'listen_calibrate')
        status = opened({
          purpose: 'calibrate',
          kind: 'latency',
          calibration: { ...CLOSED.calibration, state: 'running', method: 'loop' },
        });
      if (command === 'listen_calibrate_keep') {
        status = opened({ purpose: 'calibrate', kind: 'latency', latencyMs: 12.5 });
        return Promise.resolve(kept);
      }
      return Promise.resolve(status);
    });
    useListen.setState({ devices: { sidechain: false, devices: [], settings: SETTINGS } });
    await calibrate('loop');
    expect(invoke).toHaveBeenCalledWith('listen_calibrate', { method: 'loop' });
    expect(useListen.getState().wanted).toBe('calibrate');
    expect(useListen.getState().status.calibration.state).toBe('running');
    await keepCalibration();
    expect(invoke).toHaveBeenCalledWith('listen_calibrate_keep', {
      today: localDay(new Date()),
    });
    expect(useListen.getState().devices?.settings.latency).toEqual(kept.latency);
    // The status asked again at once: the kept latency is the input's now.
    expect(useListen.getState().status.latencyMs).toBe(12.5);
  });
});

describe('a refusal, kept for the page to say (Handscore’s toast)', () => {
  it('keeps the bridge’s own refusal, and the next answer lets it go', async () => {
    invoke.mockRejectedValue(new BridgeRefusal({ key: 'bridge.badArgs', args: { command: 'x' } }));
    await tune({ a4: 500 });
    expect(useListen.getState().problem).toEqual({
      key: 'bridge.badArgs',
      args: { command: 'x' },
    });
    invoke.mockResolvedValue({ sidechain: false, devices: [], settings: SETTINGS });
    await loadDevices();
    expect(useListen.getState().problem).toBeNull();
  });

  it('says nothing answered when the road itself failed, naming the command', async () => {
    invoke.mockRejectedValue(new Error('the IPC went away'));
    await calibrate('playAlong');
    expect(useListen.getState().problem).toEqual({
      key: UNAVAILABLE,
      args: { command: 'listen_calibrate' },
    });
    clearListenProblem();
    expect(useListen.getState().problem).toBeNull();
  });

  it('lets go of what it wanted when an open is refused, and says so', async () => {
    invoke.mockRejectedValue(new BridgeRefusal({ key: UNAVAILABLE, args: { command: 'score' } }));
    expect(await openListening('dialog')).toBe(false);
    expect(useListen.getState().wanted).toBeNull();
    expect(useListen.getState().problem?.key).toBe(UNAVAILABLE);
    await closeListening('dialog');
    await keepCalibration();
    await chooseInput(null, null);
    expect(useListen.getState().problem?.key).toBe(UNAVAILABLE);
    expect(useListen.getState().status.open).toBe(false);
  });

  it('lets a take’s refusal through to its caller', async () => {
    invoke.mockRejectedValue(new BridgeRefusal({ key: 'lessons.noTake' }));
    await expect(untilSettled('lessons_take_stop')).rejects.toBeInstanceOf(BridgeRefusal);
    expect(useListen.getState().problem).toBeNull();
  });
});
