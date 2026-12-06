/**
 * The mock's input (TASK-405; Handscore's PRD FR-157, FR-159, FR-162, FR-163): the bridge's
 * rules, held by its stand-in — closed until opened for a purpose, a lesson's input left the
 * lesson's, its arguments bounded with the bridge's refusals; the meter, the tuner, a chord and a
 * calibration as the bridge reads them; and the dispatcher a test routes `invoke` to.
 *
 * ▶ Carried from Freally Handscore's `src/lib/ipc-mock-listen.test.ts` at `7949472`. ⚠ A refusal
 * is the `BridgeRefusal` itself here (`bridge.badArgs`), where Handscore's mock threw `'badArgs'`
 * for its in-page mock to turn into it; the last `describe`, the dispatcher's, is new.
 */

import { describe, expect, it, vi } from 'vitest';

import type { ListenStatus } from '../lib/bridge-types';
import { BridgeRefusal } from '../lib/ipc';
import {
  BAD_ARGS,
  listenCommand,
  listenHooks,
  listenState,
  MOCK_CALIBRATION_MS,
  MOCK_DEVICES,
  mockListen,
  type ListenHooks,
} from './ipc-mock-listen';

const refusal = (fn: () => unknown) => {
  try {
    fn();
  } catch (error) {
    return error instanceof BridgeRefusal ? error.refusal.key : String(error);
  }
  return null;
};

describe("the mock's input (PRD FR-157)", () => {
  it('is closed until opened for a purpose, and closes on its command', () => {
    const state = listenState();
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({
      open: false,
      purpose: null,
      peak: 0,
    });
    const opened = listenCommand(state, 'listen_open', { purpose: 'tuner' });
    expect(opened).toMatchObject({ open: true, purpose: 'tuner', kind: 'tuner' });
    expect(listenCommand(state, 'listen_open', { purpose: 'lesson', kind: 'kit' })).toMatchObject({
      purpose: 'lesson',
      kind: 'kit',
    });
    expect(listenCommand(state, 'listen_close', undefined)).toMatchObject({ open: false });
    expect(listenCommand(state, 'something_else', undefined)).toBeUndefined();
  });

  it('leaves a lesson’s input the lesson’s, and closes only for the owner named', () => {
    const state = listenState();
    listenCommand(state, 'listen_open', { purpose: 'lesson', kind: 'kit' });
    // The Listen dialog, the tuner and a calibration wait for a lesson's input.
    for (const [command, args] of [
      ['listen_open', { purpose: 'dialog' }],
      ['listen_open', { purpose: 'tuner' }],
      ['listen_calibrate', { method: 'loop' }],
      ['listen_close', { purpose: 'dialog' }],
    ] as const)
      expect(listenCommand(state, command, args), command).toMatchObject({
        open: true,
        purpose: 'lesson',
        kind: 'kit',
        calibration: { state: 'idle' },
      });
    expect(listenCommand(state, 'listen_close', { purpose: 'lesson' })).toMatchObject({
      open: false,
    });
    // The dialog's own purposes are one owner's; a lesson's close leaves them be.
    listenCommand(state, 'listen_open', { purpose: 'tuner' });
    expect(listenCommand(state, 'listen_close', { purpose: 'lesson' })).toMatchObject({
      open: true,
    });
    expect(listenCommand(state, 'listen_close', { purpose: 'dialog' })).toMatchObject({
      open: false,
    });
    expect(refusal(() => listenCommand(state, 'listen_close', { purpose: 'party' }))).toBe(
      BAD_ARGS,
    );
  });

  it('keeps a course’s Listen as on or not there: switched off, the course leaves the list', () => {
    // ⛔ Found by Handscore's release-app sweep (its TASK-375B): on and off again left
    // `{ piano: false }` where nothing was — the bridge does the same.
    const state = listenState();
    listenCommand(state, 'listen_set', { courses: { piano: true } });
    const set = listenCommand(state, 'listen_set', { courses: { piano: false } }) as {
      courses: Record<string, boolean>;
    };
    expect(set.courses).toEqual({});
  });

  it('refuses what the bridge refuses', () => {
    const state = listenState();
    const bad = BAD_ARGS;
    expect(refusal(() => listenCommand(state, 'listen_open', { purpose: 'party' }))).toBe(bad);
    expect(
      refusal(() => listenCommand(state, 'listen_open', { purpose: 'dialog', kind: 'whistle' })),
    ).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_set', { a4: 470 }))).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_set', { a4: 414 }))).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_set', { loudness: 3 }))).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_set', { courses: { nothing: true } }))).toBe(
      bad,
    );
    expect(refusal(() => listenCommand(state, 'listen_set', { device: 'Nowhere' }))).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_set', { channel: 0 }))).toBe(bad);
    // Inside a host there is no device to choose (Handscore's; never Wavelyne's own bridge).
    state.sidechain = true;
    expect(
      refusal(() => listenCommand(state, 'listen_set', { device: MOCK_DEVICES[0]?.name })),
    ).toBe(bad);
    expect(listenCommand(state, 'listen_set', { a4: 442, courses: { piano: true } })).toEqual({
      device: null,
      channel: null,
      a4: 442,
      strings: null,
      courses: { piano: true },
      latency: {},
    });
    expect(refusal(() => listenCommand(state, 'listen_set', { strings: 'banjo' }))).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_calibrate', { method: 'guess' }))).toBe(bad);
    expect(refusal(() => listenCommand(state, 'listen_calibrate_keep', { today: 1 }))).toBe(bad);
  });

  it('meters a moving level while open, its silence and a clip, through the test hooks', () => {
    // The mock's meter moves on `performance.now()`.
    vi.useFakeTimers({ toFake: ['performance', 'setTimeout', 'Date'] });
    const state = listenState();
    const hooks: ListenHooks = {};
    listenHooks(hooks, state);
    listenCommand(state, 'listen_open', { purpose: 'dialog' });
    hooks.listenInput?.({ level: -12 });
    const levels = new Set<number>();
    for (let i = 0; i < 5; i++) {
      vi.advanceTimersByTime(200);
      // Linear, as the bridge sends it: −12 dBFS ± 6.
      const { peak } = listenCommand(state, 'listen_status', undefined) as { peak: number };
      expect(peak).toBeGreaterThanOrEqual(10 ** (-18 / 20));
      expect(peak).toBeLessThanOrEqual(10 ** (-6 / 20));
      levels.add(Math.round(peak * 1000));
    }
    expect(levels.size).toBeGreaterThan(1);
    hooks.listenInput?.({ clip: true });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ clip: true });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ clip: false });
    hooks.listenInput?.({ silent: true });
    vi.advanceTimersByTime(1600);
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ peak: 0 });
    expect(
      (listenCommand(state, 'listen_status', undefined) as { silentMs: number }).silentMs,
    ).toBeGreaterThanOrEqual(1500);
    expect(hooks.listenOpen?.()).toBe(true);
    vi.useRealTimers();
  });

  it('keeps injected detections only while open', () => {
    const state = listenState();
    const hooks: ListenHooks = {};
    listenHooks(hooks, state);
    hooks.listenDetect?.({ what: 'onset', tick: 0 });
    expect(state.detections).toEqual([]);
    listenCommand(state, 'listen_open', { purpose: 'lesson' });
    hooks.listenDetect?.({ what: 'note', tick: 480, midi: 60 });
    expect(state.detections).toHaveLength(1);
    listenCommand(state, 'listen_close', undefined);
    expect(state.detections).toEqual([]);
    // Inside a host: no devices to list.
    hooks.listenSidechain?.(true);
    expect(listenCommand(state, 'listen_devices', undefined)).toMatchObject({
      sidechain: true,
      devices: [],
    });
  });

  it('reads a steady tone as the tuner names it, against A4 and the strings chosen (PRD FR-163)', () => {
    const state = listenState();
    const hooks: ListenHooks = {};
    listenHooks(hooks, state);
    hooks.listenTone?.(440 * 2 ** (12 / 1200));
    // Only the tuner reads it.
    listenCommand(state, 'listen_open', { purpose: 'dialog' });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ tuner: null });
    listenCommand(state, 'listen_open', { purpose: 'tuner' });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({
      tuner: { midi: 69, cents: 12, string: null },
    });
    hooks.listenTone?.(110);
    listenCommand(state, 'listen_set', { a4: 442, strings: 'guitar' });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({
      tuner: {
        hz: 110,
        midi: 45,
        cents: -8,
        string: { strings: 'guitar', index: 1, midi: 45 },
      },
    });
    listenCommand(state, 'listen_set', { strings: 'bass' });
    expect(
      (listenCommand(state, 'listen_status', undefined) as ListenStatus).tuner?.string,
    ).toMatchObject({ strings: 'bass', index: 3, midi: 43, cents: 192 });
    hooks.listenTone?.(null);
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ tuner: null });
  });

  it('runs a calibration to its scripted result and keeps only this input’s number (PRD FR-162)', () => {
    vi.useFakeTimers({ toFake: ['performance', 'setTimeout', 'Date'] });
    const state = listenState();
    const hooks: ListenHooks = {};
    listenHooks(hooks, state);
    state.settings.latency['device:Line In (Audio Interface)#2@48000/2048'] = {
      ms: 20,
      spreadMs: 1,
      method: 'playAlong',
      day: 3,
    };
    const running = listenCommand(state, 'listen_calibrate', {
      method: 'loop',
    }) as ListenStatus;
    expect(running).toMatchObject({
      open: true,
      purpose: 'calibrate',
      kind: 'latency',
      calibration: { state: 'running', method: 'loop', of: 8 },
    });
    // Not measured yet: nothing to keep.
    expect(refusal(() => listenCommand(state, 'listen_calibrate_keep', { today: 9 }))).toBe(
      BAD_ARGS,
    );
    vi.advanceTimersByTime(MOCK_CALIBRATION_MS);
    const done = listenCommand(state, 'listen_status', undefined) as ListenStatus;
    expect(done.calibration).toEqual({
      state: 'done',
      method: 'loop',
      sent: 8,
      found: 8,
      of: 8,
      ms: 12.5,
      spreadMs: 0.4,
    });
    const settings = listenCommand(state, 'listen_calibrate_keep', { today: 20_745 }) as {
      latency: Record<string, unknown>;
    };
    expect(settings.latency).toEqual({
      'device:Line In (Audio Interface)#2@48000/2048': {
        ms: 20,
        spreadMs: 1,
        method: 'playAlong',
        day: 3,
      },
      [done.input ?? '']: { ms: 12.5, spreadMs: 0.4, method: 'loop', day: 20_745 },
    });
    const after = listenCommand(state, 'listen_status', undefined) as ListenStatus;
    expect(after.calibration.state).toBe('idle');
    expect(after.latencyMs).toBe(12.5);

    // Fewer than six of eight back: refused. Played along, it listens for onsets.
    hooks.listenCalibration?.({ found: 5 });
    expect(listenCommand(state, 'listen_calibrate', { method: 'playAlong' })).toMatchObject({
      kind: 'onsets',
    });
    vi.advanceTimersByTime(MOCK_CALIBRATION_MS);
    expect(
      (listenCommand(state, 'listen_status', undefined) as ListenStatus).calibration,
    ).toMatchObject({ state: 'refused', found: 5, ms: null });
    // Turned to another purpose, or closed, the calibration is let go.
    listenCommand(state, 'listen_calibrate', { method: 'loop' });
    listenCommand(state, 'listen_open', { purpose: 'dialog' });
    expect(
      (listenCommand(state, 'listen_status', undefined) as ListenStatus).calibration.state,
    ).toBe('idle');
    vi.useRealTimers();
  });

  it('carries the chord heard only while the dialog listens, and forgets it on closing (PRD FR-159)', () => {
    const state = listenState();
    const hooks: ListenHooks = {};
    listenHooks(hooks, state);
    listenCommand(state, 'listen_open', { purpose: 'dialog' });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ chord: null });
    // ⛔ The notes heard, from the bass up: never a chord's name (no chord named from audio, 2026-12-05).
    hooks.listenChord?.({ notes: [2, 5, 9] });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({
      chord: { notes: [2, 5, 9] },
    });
    listenCommand(state, 'listen_open', { purpose: 'lesson' });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ chord: null });
    listenCommand(state, 'listen_close', undefined);
    listenCommand(state, 'listen_open', { purpose: 'dialog' });
    expect(listenCommand(state, 'listen_status', undefined)).toMatchObject({ chord: null });
  });
});

describe('the dispatcher a test routes `invoke` to', () => {
  it('keeps every ask, answers a copy, and refuses as the bridge does, naming the command', async () => {
    const bridge = mockListen();
    const settings = await bridge.invoke<{ a4: number }>('listen_set', { a4: 441 });
    expect(settings.a4).toBe(441);
    // A copy: the reading is the test's, the state the mock's.
    settings.a4 = 466;
    expect(bridge.state.settings.a4).toBe(441);
    await bridge.invoke('listen_status');
    expect(bridge.calls).toEqual([
      { command: 'listen_set', args: { a4: 441 } },
      { command: 'listen_status' },
    ]);
    // ⚠ A command without arguments is kept without `args`, as `lib/ipc.ts` sends it.
    expect(bridge.calls[1]).not.toHaveProperty('args');

    const bad = await bridge.invoke('listen_set', { a4: 9000 }).catch((error: unknown) => error);
    expect(bad).toBeInstanceOf(BridgeRefusal);
    expect((bad as BridgeRefusal).refusal).toEqual({
      key: BAD_ARGS,
      args: { command: 'listen_set' },
    });
    const unknown = await bridge.invoke('lessons_open').catch((error: unknown) => error);
    expect((unknown as BridgeRefusal).refusal).toEqual({
      key: 'bridge.unknownCommand',
      args: { command: 'lessons_open' },
    });
  });

  it('hands the test its hooks, every one installed', () => {
    const bridge = mockListen();
    expect(Object.keys(bridge.hooks).sort()).toEqual([
      'listenCalibration',
      'listenChord',
      'listenDetect',
      'listenInput',
      'listenOpen',
      'listenSidechain',
      'listenTone',
    ]);
    void bridge.invoke('listen_open', { purpose: 'dialog' });
    expect(bridge.hooks.listenOpen()).toBe(true);
  });
});
