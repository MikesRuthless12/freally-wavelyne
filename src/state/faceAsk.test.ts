/**
 * ⛔⛔ **ONE ASK PER QUESTION** — TASK-679D: `state/faceAsk.ts`, the one reader behind every
 * face's own figures. Its pacing on the faces' loop is held hook by hook in
 * `components/devices/readings.pace.test.tsx`; this holds what it shares and what it tells.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { callBackend } from '../lib/backend';
import { pass, startFacesClock, stopFacesClock } from '../test/facesClock';
import { faceAsksForTest, resetFaceAsks, watchAnswer } from './faceAsk';
import { resetFaces } from './faces';
import { resetPanelsForTest } from './panels';

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

/** What the backend answers, by command. */
let answers: Record<string, unknown> = {};

const asked = (command: string) =>
  vi.mocked(callBackend).mock.calls.filter(([name]) => name === command).length;

beforeEach(() => {
  answers = {};
  resetPanelsForTest();
  startFacesClock();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answers[command] as never),
  );
});

afterEach(() => {
  resetFaceAsks();
  resetFaces();
  vi.clearAllMocks();
  stopFacesClock();
});

describe('⛔ what a watcher hears', () => {
  it('⛔ hears an answer once, however often it is given again', async () => {
    answers.view = { level: -12 };
    const heard: unknown[] = [];
    watchAnswer('view', { device: 'd' }, 100, (answer) => heard.push(answer));
    await pass(1_000);
    expect(asked('view')).toBeGreaterThan(3);
    expect(heard).toEqual([{ level: -12 }]);
    // ⚠ A change is heard, and only the change.
    answers.view = { level: -6 };
    await pass(1_500);
    expect(heard).toEqual([{ level: -12 }, { level: -6 }]);
  });

  it('hears nothing where the backend answers nothing, and `null` where it answers none', async () => {
    const heard: unknown[] = [];
    watchAnswer('view', {}, 100, (answer) => heard.push(answer));
    await pass(500);
    // ⚠ `undefined`: no backend behind the page.
    expect(heard).toEqual([]);
    answers.view = null;
    await pass(1_500);
    expect(heard).toEqual([null]);
  });

  it('⛔ a late watcher hears the last answer at once, and the same object', async () => {
    answers.view = [1, 2, 3];
    const first: unknown[] = [];
    watchAnswer('view', {}, 100, (answer) => first.push(answer));
    await pass(300);
    const before = asked('view');
    const late: unknown[] = [];
    watchAnswer('view', {}, 100, (answer) => late.push(answer));
    expect(late).toEqual([[1, 2, 3]]);
    expect(late[0]).toBe(first[0]);
    // ⚠ Told from what is known: no ask of its own.
    expect(asked('view')).toBe(before);
  });

  it('⛔ a watcher that asks for each answer hears the same one again', async () => {
    answers.view = [0.5];
    const changes: unknown[] = [];
    const each: unknown[] = [];
    watchAnswer('view', {}, 100, (answer) => changes.push(answer));
    watchAnswer('view', {}, 100, (answer) => each.push(answer), { each: true });
    await pass(1_000);
    expect(changes).toHaveLength(1);
    expect(each.length).toBeGreaterThan(3);
    // ⚠ One object throughout: a selector over it sees nothing new.
    expect(new Set(each).size).toBe(1);
  });
});

describe('⛔ what is shared', () => {
  it('⛔ one question is one ask, and other arguments are another question', async () => {
    let turn = 0;
    vi.mocked(callBackend).mockImplementation(() => {
      turn += 1;
      return Promise.resolve([turn] as never);
    });
    watchAnswer('view', { device: 'a' }, 100, () => undefined);
    watchAnswer('view', { device: 'a' }, 100, () => undefined);
    watchAnswer('view', { device: 'b' }, 100, () => undefined);
    expect(faceAsksForTest()).toBe(2);
    await pass(1_000);
    const before = vi.mocked(callBackend).mock.calls.length;
    await pass(1_000);
    const busy = vi.mocked(callBackend).mock.calls.length - before;
    // ⚠ Two questions at ten a second, not three.
    expect(busy).toBeLessThanOrEqual(22);
    expect(busy).toBeGreaterThanOrEqual(14);
  });

  it('⛔ the fastest watcher sets the rate, and its going gives the rate back', async () => {
    let turn = 0;
    vi.mocked(callBackend).mockImplementation(() => {
      turn += 1;
      return Promise.resolve([turn] as never);
    });
    watchAnswer('view', {}, 200, () => undefined);
    const faster = watchAnswer('view', {}, 50, () => undefined);
    await pass(500);
    let before = vi.mocked(callBackend).mock.calls.length;
    await pass(1_000);
    const fast = vi.mocked(callBackend).mock.calls.length - before;
    expect(fast).toBeGreaterThanOrEqual(15);
    faster();
    await pass(500);
    before = vi.mocked(callBackend).mock.calls.length;
    await pass(1_000);
    const slow = vi.mocked(callBackend).mock.calls.length - before;
    expect(slow).toBeLessThanOrEqual(6);
    expect(slow).toBeGreaterThanOrEqual(4);
  });

  it('⛔ the last watcher to go ends the ask, and holds nothing', async () => {
    answers.view = [1];
    const one = watchAnswer('view', {}, 100, () => undefined);
    const two = watchAnswer('view', {}, 100, () => undefined);
    await pass(300);
    one();
    expect(faceAsksForTest()).toBe(1);
    two();
    expect(faceAsksForTest()).toBe(0);
    const before = asked('view');
    await pass(2_000);
    expect(asked('view')).toBe(before);
    // ⚠ Let go twice, it lets go once.
    two();
    expect(faceAsksForTest()).toBe(0);
  });
});

describe('⛔ an ask on its way', () => {
  it('⛔ is not asked again until it lands', async () => {
    let land: (answer: unknown) => void = () => undefined;
    vi.mocked(callBackend).mockImplementation(
      () =>
        new Promise((resolve) => {
          land = resolve;
        }),
    );
    const heard: unknown[] = [];
    watchAnswer('view', {}, 100, (answer) => heard.push(answer));
    await pass(1_000);
    // ⚠ A slow backend is asked once, not ten times over.
    expect(asked('view')).toBe(1);
    land([7]);
    await pass(100);
    expect(heard).toEqual([[7]]);
    // ⚠ Landed, it is asked again: within the second a still session waits.
    await pass(1_200);
    expect(asked('view')).toBeGreaterThan(1);
  });

  it('an answer that lands after everyone went is told to no one', async () => {
    let land: (answer: unknown) => void = () => undefined;
    vi.mocked(callBackend).mockImplementation(
      () =>
        new Promise((resolve) => {
          land = resolve;
        }),
    );
    const heard: unknown[] = [];
    const stop = watchAnswer('view', {}, 100, (answer) => heard.push(answer));
    await pass(50);
    stop();
    land([7]);
    await pass(100);
    expect(heard).toEqual([]);
  });
});
