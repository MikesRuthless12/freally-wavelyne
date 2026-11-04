/**
 * The latency calibration (TASK-405; Handscore's PRD FR-162) against the test's mocked bridge: the
 * two ways, each said in one line; a run's progress; its result with its spread; Keep (this
 * input's number alone) and Try again; a run refused with fewer than six of eight back; the number
 * kept for the input shown.
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/Calibrate.test.tsx` at `7949472`, its
 * in-page mock (`window.__handscore`) swapped for `score/test/ipc-mock-listen.ts`'s dispatcher.
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';
import type * as IpcModule from '../../../score/lib/ipc';
import {
  loadDevices,
  openListening,
  resetListen,
  useListen,
  watchListen,
} from '../../../score/state/listen';
import {
  MOCK_CALIBRATION_MS,
  mockListen,
  type ListenBridge,
} from '../../../score/test/ipc-mock-listen';
import { Calibrate } from './Calibrate';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

let bridge: ListenBridge;

/** Time passes (the mock's run and the page's polls with it). */
const pass = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const click = async (testId: string) => {
  act(() => {
    fireEvent.click(screen.getByTestId(testId));
  });
  await pass(10);
};

/** The dialog's input open and the calibration shown, the settings loaded and the status asked
 * for as the Listen dialog loads and asks for them. */
async function calibration() {
  await act(async () => {
    watchListen(true);
    await openListening('dialog');
    await loadDevices();
    render(<Calibrate />);
  });
  await pass(50);
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['performance', 'setTimeout', 'clearTimeout', 'Date'] });
  vi.setSystemTime(new Date('2026-10-19T12:00:00Z'));
  bridge = mockListen();
  invoke.mockImplementation(bridge.invoke);
});
afterEach(() => {
  cleanup();
  resetListen();
  invoke.mockReset();
  vi.useRealTimers();
});

describe('the latency calibration', () => {
  it('offers two ways, each said in one line, and nothing kept yet', async () => {
    await calibration();
    expect(screen.getByTestId('listen-calibrate-loop').textContent).toBe('Loop back');
    expect(screen.getByTestId('listen-calibrate-playAlong').textContent).toBe('Play along');
    const text = screen.getByTestId('listen-calibrate').textContent;
    expect(text).toContain(
      'A cable from the output to the input, or your speakers into the microphone.',
    );
    expect(text).toContain('Clap or play on each click.');
    expect(text).toContain('how long a sound takes to leave Wavelyne and come back in');
    expect(screen.getByTestId('listen-calibrate-kept').textContent).toBe(
      'Not calibrated for this input yet.',
    );
  });

  it('runs eight clicks looped back, shows the result and its spread, and keeps it for this input', async () => {
    await calibration();
    await click('listen-calibrate-loop');
    expect(bridge.calls).toContainEqual({
      command: 'listen_calibrate',
      args: { method: 'loop' },
    });
    expect(useListen.getState().status).toMatchObject({
      purpose: 'calibrate',
      kind: 'latency',
    });
    // Running: its progress, and no way to start another on top.
    await pass(MOCK_CALIBRATION_MS / 2);
    const bar = screen.getByTestId('listen-calibrate-progress');
    expect(Number(bar.getAttribute('aria-valuenow'))).toBeGreaterThan(0);
    expect(bar.getAttribute('aria-valuemax')).toBe('8');
    expect(bar.getAttribute('aria-label')).toBe('Calibrating');
    expect(screen.queryByTestId('listen-calibrate-loop')).toBeNull();

    await pass(MOCK_CALIBRATION_MS);
    const result = screen.getByTestId('listen-calibrate-result');
    expect(result.textContent).toContain('Measured: 12.5 ms');
    expect(result.textContent).toContain('Spread: 0.4 ms');
    // ⛔ Keep is the one action the result is for: its label in the accent.
    expect(screen.getByTestId('listen-calibrate-keep').dataset.primary).toBe('true');

    await click('listen-calibrate-keep');
    const keep = bridge.calls.find((c) => c.command === 'listen_calibrate_keep');
    // The learner's day: days since 1970 in this computer's time zone.
    expect(keep?.args?.today).toBeGreaterThan(20_000);
    const input = useListen.getState().status.input ?? '';
    expect(Object.keys(useListen.getState().devices?.settings.latency ?? {})).toEqual([input]);
    expect(screen.getByTestId('listen-calibrate-kept').textContent).toBe(
      'Kept for this input: 12.5 ms, looped back, on Oct 19, 2026.',
    );
    // Kept: the two ways again, for another time.
    expect(screen.queryByTestId('listen-calibrate-result')).toBeNull();
    expect(screen.getByTestId('listen-calibrate-loop')).toBeTruthy();
    expect(useListen.getState().status.latencyMs).toBe(12.5);
  });

  it('tries again the same way', async () => {
    await calibration();
    await click('listen-calibrate-playAlong');
    await pass(MOCK_CALIBRATION_MS + 100);
    bridge.hooks.listenCalibration({ ms: 30.2, spreadMs: 6.1 });
    await click('listen-calibrate-again');
    const runs = bridge.calls.filter((c) => c.command === 'listen_calibrate');
    expect(runs.map((c) => c.args)).toEqual([{ method: 'playAlong' }, { method: 'playAlong' }]);
    await pass(MOCK_CALIBRATION_MS + 100);
    expect(screen.getByTestId('listen-calibrate-result').textContent).toContain(
      'Measured: 30.2 ms',
    );
  });

  it('is refused with fewer than six of eight back, and says what to do', async () => {
    await calibration();
    bridge.hooks.listenCalibration({ found: 4 });
    await click('listen-calibrate-loop');
    await pass(MOCK_CALIBRATION_MS + 100);
    expect(screen.getByTestId('listen-calibrate-refused').textContent).toBe(
      'Only 4 of 8 clicks came back, and at least 6 are needed. Turn the sound up, check the cable or the microphone, and try again.',
    );
    expect(screen.queryByTestId('listen-calibrate-keep')).toBeNull();
    // The two ways stay, to try again.
    await click('listen-calibrate-playAlong');
    await pass(MOCK_CALIBRATION_MS + 100);
    expect(screen.getByTestId('listen-calibrate-refused').textContent).toMatch(
      /^Only 4 of 8 clicks were played along with/,
    );
  });

  it('shows the number kept for the input open now, played along', async () => {
    await calibration();
    const input = useListen.getState().status.input ?? '';
    act(() =>
      useListen.setState((s) => ({
        devices: s.devices && {
          ...s.devices,
          settings: {
            ...s.devices.settings,
            latency: { [input]: { ms: 21.3, spreadMs: 2, method: 'playAlong', day: 20_740 } },
          },
        },
      })),
    );
    expect(screen.getByTestId('listen-calibrate-kept').textContent).toBe(
      'Kept for this input: 21.3 ms, played along, on Oct 14, 2026.',
    );
  });
});
