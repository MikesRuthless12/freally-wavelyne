/**
 * ⛔⛔ **HANDSCORE'S INTAKE, THE PAGE'S HALF** — TASK-362.
 *
 * ▶ A file from the explorer goes to Rust with the playhead's tick and the
 * tracks' names in the producer's language; the job is followed until it ends;
 * a `done` answer is the project's and the arrangement is told; Cancel lets it
 * go and nothing after it is shown. And what it says — the parts, what it could
 * not hear, a refusal naming the format — is worded here, in every language.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../i18n';
import { CATALOGUE_CODES } from '../i18n';
import { useMeterState } from './meters';
import {
  cancelIntake,
  importBrowsed,
  importClip,
  importPicked,
  INTAKE_POLL_MS,
  partNames,
  refusalLine,
  resetIntakeForTest,
  saidLines,
  stepLine,
  useIntake,
} from './intake';

import type { IntakeRefusal } from '../bindings/IntakeRefusal';
import type { IntakeSaid } from '../bindings/IntakeSaid';
import type { IntakeWhy } from '../bindings/IntakeWhy';
import type * as Arrangement from './arrangement';

const { callBackend, callBackendResult, projectChanged } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
  projectChanged: vi.fn((_seam?: unknown) => Promise.resolve()),
}));

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

vi.mock('./arrangement', async (original) => ({
  ...(await original<typeof Arrangement>()),
  projectChanged,
}));

const t = i18n.t.bind(i18n);

const ROW = { name: 'Hook.wav', path: 'C:\\Samples\\Hook.wav', kind: 'audio' } as const;

const SAID: IntakeSaid = {
  name: 'Hook',
  found: ['melody', 'chords', 'bass'],
  notHeard: [],
  drumsLeftOut: false,
  vocalLeftAlone: false,
  truncatedFrom: null,
  readBpm: null,
  projectBpm: 120,
  matches: [],
  tracks: 3,
};

/** The answers `intake_poll` gives, in turn. */
function polls(...answers: unknown[]): void {
  callBackendResult.mockImplementation((command: string) => {
    if (command === 'intake_browsed' || command === 'intake_pick' || command === 'intake_clip') {
      return Promise.resolve({ value: { state: 'running', job: 7, name: 'Hook.wav' } });
    }
    if (command === 'intake_poll') {
      return Promise.resolve({ value: answers.length > 1 ? answers.shift() : answers[0] });
    }
    return Promise.resolve({ value: undefined });
  });
}

/** One poll's worth of time, and the promises it starts. */
async function tick(): Promise<void> {
  await vi.advanceTimersByTimeAsync(INTAKE_POLL_MS);
}

beforeEach(async () => {
  vi.useFakeTimers();
  resetIntakeForTest();
  callBackend.mockClear();
  callBackendResult.mockReset();
  projectChanged.mockClear();
  useMeterState.setState({ snapshot: null });
  await i18n.changeLanguage('en');
});

afterEach(() => {
  vi.useRealTimers();
});

describe('⛔ an import is asked for, followed and landed', () => {
  it('⛔⛔ sends the explorer row, the playhead and the tracks’ names in the producer’s language', async () => {
    polls({ state: 'idle' });
    useMeterState.setState({
      snapshot: { transport: { position: 1920 * 65_536 + 12 } } as never,
    });
    await importBrowsed(ROW);
    expect(callBackendResult).toHaveBeenCalledWith('intake_browsed', {
      path: ROW.path,
      atTick: 1920,
      names: { melody: 'Melody', counter: 'Counter', chords: 'Chords', bass: 'Bassline' },
    });
    expect(useIntake.getState().running).toEqual({
      name: 'Hook.wav',
      step: 'reading',
      percent: 0,
    });

    // ⚠ The names are the producer's own words, not English ones.
    await i18n.changeLanguage('de');
    await importBrowsed(ROW);
    const sent = callBackendResult.mock.calls.at(-1)?.[1] as { names: Record<string, string> };
    expect(sent.names.melody).toBe('Melodie');
  });

  it('never sends a folder', async () => {
    await importBrowsed({ name: 'Loops', path: 'C:\\Samples\\Loops', kind: 'folder' });
    expect(callBackendResult).not.toHaveBeenCalled();
  });

  it('⛔ follows the job’s own figure, then lands it and tells the arrangement', async () => {
    const seam = { serial: 4 };
    polls(
      { state: 'running', job: 7, step: 'decoding', permille: 100, name: 'Hook.wav' },
      { state: 'running', job: 7, step: 'hearing', permille: 300, name: 'Hook.wav' },
      { state: 'done', job: 7, said: SAID, seam },
    );
    await importBrowsed(ROW);
    await tick();
    expect(useIntake.getState().running).toMatchObject({ step: 'decoding', percent: 10 });
    await tick();
    expect(useIntake.getState().running).toMatchObject({ step: 'hearing', percent: 30 });
    await tick();
    expect(projectChanged).toHaveBeenCalledWith(seam);
    expect(useIntake.getState().running).toBeNull();
    expect(useIntake.getState().answer).toEqual({ said: SAID });
    // ⚠ Asked no more once it has ended.
    const asked = callBackendResult.mock.calls.length;
    await tick();
    expect(callBackendResult.mock.calls.length).toBe(asked);
  });

  it('⛔ a finished job never wipes the bar of the job started after it', async () => {
    // ▶ Review, 2026-10-30 (C-7): A's poll found it done and awaited the
    // arrangement; meanwhile B began and drew its bar; then A's poll went on
    // and wrote `running: null` over B's, and A's result in its place.
    let release = (): void => {};
    projectChanged.mockImplementationOnce(
      () =>
        new Promise<void>((settle) => {
          release = settle;
        }),
    );
    polls({ state: 'done', job: 7, said: SAID, seam: { serial: 4 } });
    await importBrowsed(ROW);
    await tick();
    expect(projectChanged).toHaveBeenCalledTimes(1);
    // ⚠ B starts while A's poll is still waiting on the arrangement.
    callBackendResult.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'intake_browsed'
          ? { value: { state: 'running', job: 8, name: 'B.wav' } }
          : { value: { state: 'running', job: 8, step: 'reading', permille: 0, name: 'B.wav' } },
      ),
    );
    await importBrowsed({ ...ROW, name: 'B.wav', path: 'C:\\Samples\\B.wav' });
    expect(useIntake.getState().running?.name).toBe('B.wav');
    release();
    await vi.advanceTimersByTimeAsync(0);
    expect(useIntake.getState().running?.name).toBe('B.wav');
  });

  it('⛔ says a refusal at once, without a bar, and asks nothing after it', async () => {
    const refused: IntakeRefusal = { why: 'unsupported', format: 'WMA', detail: '' };
    callBackendResult.mockResolvedValue({ value: { state: 'refused', refused } });
    await importBrowsed(ROW);
    expect(useIntake.getState().running).toBeNull();
    expect(useIntake.getState().answer).toEqual({ refused });
    await tick();
    expect(callBackendResult).toHaveBeenCalledTimes(1);
  });

  it('a refusal the job meets is said when the poll finds it', async () => {
    const refused: IntakeRefusal = { why: 'nothingFound', format: 'WAV', detail: '' };
    polls({ state: 'failed', job: 7, refused });
    await importBrowsed(ROW);
    await tick();
    expect(useIntake.getState().running).toBeNull();
    expect(useIntake.getState().answer).toEqual({ refused });
    expect(projectChanged).not.toHaveBeenCalled();
  });

  it('⛔⛔ Cancel lets it go: Rust is told, and nothing after it is shown', async () => {
    let answer: (value: { value: unknown }) => void = () => {};
    callBackendResult.mockImplementation((command: string) => {
      if (command === 'intake_browsed') {
        return Promise.resolve({ value: { state: 'running', job: 7, name: 'Hook.wav' } });
      }
      // ⚠ A poll already on its way when Cancel is pressed.
      return new Promise((resolve) => {
        answer = resolve;
      });
    });
    await importBrowsed(ROW);
    await tick();
    await cancelIntake();
    expect(callBackend).toHaveBeenCalledWith('intake_cancel');
    expect(useIntake.getState().running).toBeNull();
    answer({
      value: { state: 'running', job: 7, step: 'hearing', permille: 300, name: 'Hook.wav' },
    });
    await tick();
    expect(useIntake.getState().running).toBeNull();
    expect(
      callBackendResult.mock.calls.filter(([command]) => command === 'intake_poll'),
    ).toHaveLength(1);
  });

  it('⛔ parts that landed as Cancel was pressed are said, not hidden', async () => {
    // ▶ The review of M2's review fixes (2026-10-30): a poll already on its way
    // came back `done` — Rust had committed the parts — after Cancel, and the
    // page dropped the answer, so new tracks appeared with nothing to say why.
    let answer: (value: { value: unknown }) => void = () => {};
    callBackendResult.mockImplementation((command: string) => {
      if (command === 'intake_browsed') {
        return Promise.resolve({ value: { state: 'running', job: 7, name: 'Hook.wav' } });
      }
      return new Promise((resolve) => {
        answer = resolve;
      });
    });
    await importBrowsed(ROW);
    await tick();
    await cancelIntake();
    answer({ value: { state: 'done', job: 7, said: SAID, seam: { serial: 9 } } });
    await vi.advanceTimersByTimeAsync(0);
    expect(projectChanged).toHaveBeenCalled();
    expect(useIntake.getState().answer).toEqual({ said: SAID });
  });

  it('the picker’s door takes no path, and a closed picker says nothing', async () => {
    callBackendResult.mockResolvedValue({ value: { state: 'cancelled' } });
    await importPicked();
    const [command, args] = callBackendResult.mock.calls[0] ?? [];
    expect(command).toBe('intake_pick');
    expect(args).not.toHaveProperty('path');
    expect(useIntake.getState()).toMatchObject({ running: null, answer: null });
  });

  it('⛔⛔ the clip’s door sends the clip’s id — never a path, never the playhead — and follows the job to its landing', async () => {
    const seam = { serial: 9 };
    polls(
      { state: 'running', job: 7, step: 'hearing', permille: 300, name: 'Hook.wav' },
      { state: 'done', job: 7, said: SAID, seam },
    );
    // ⚠ A playhead somewhere else: the parts land at the clip's start, which
    // Rust reads from the project, so the playhead is never sent.
    useMeterState.setState({
      snapshot: { transport: { position: 1920 * 65_536 } } as never,
    });
    await importClip('clip-7');
    expect(callBackendResult).toHaveBeenCalledWith('intake_clip', {
      clip: 'clip-7',
      names: { melody: 'Melody', counter: 'Counter', chords: 'Chords', bass: 'Bassline' },
    });
    expect(useIntake.getState().running).toEqual({
      name: 'Hook.wav',
      step: 'reading',
      percent: 0,
    });
    await tick();
    expect(useIntake.getState().running).toMatchObject({ step: 'hearing', percent: 30 });
    await tick();
    expect(projectChanged).toHaveBeenCalledWith(seam);
    expect(useIntake.getState().answer).toEqual({ said: SAID });
  });

  it('a clip the seam refuses is said at once, by name, without a bar', async () => {
    const refused: IntakeRefusal = { why: 'unreadable', format: '', detail: '' };
    callBackendResult.mockResolvedValue({ value: { state: 'refused', refused } });
    await importClip('clip-7');
    expect(useIntake.getState()).toMatchObject({ running: null, answer: { refused } });
    expect(refusalLine(refused, t)).toBe('That file could not be read.');
  });
});

describe('⛔ what it says', () => {
  it('⛔⛔ names the parts it found, what it could not hear, and why anything is not there', () => {
    const lines = saidLines(
      {
        ...SAID,
        found: ['melody', 'bass'],
        notHeard: ['chords'],
        drumsLeftOut: true,
        truncatedFrom: 48,
        readBpm: 92.5,
        matches: [
          { song: 'Ode to Joy', parts: ['melody'] },
          { song: null, parts: ['bass'] },
        ],
      },
      t,
    );
    expect(lines).toEqual([
      'Melody and Bassline found.',
      'Not heard: Chords.',
      'The drums were left out.',
      'That file is 48 bars long — its first 32 came in.',
      'Read at 92.5 BPM; the project plays at 120 BPM.',
      'Matches Ode to Joy: Melody.',
      'Matches a well-known melody: Bassline.',
    ]);
    expect(saidLines({ ...SAID, found: ['bass'], vocalLeftAlone: true }, t)).toContain(
      'The vocal was left alone — no melody track.',
    );
  });

  it('⛔ a refusal names the file’s format', () => {
    const line = (why: IntakeWhy, format = 'OGG') => refusalLine({ why, format, detail: '' }, t);
    expect(line('unsupported', 'WMA')).toContain('WMA');
    expect(line('undecodable')).toContain('OGG');
    expect(line('codec')).toContain('OGG');
    expect(line('unsupported', '')).not.toContain('{{');
    expect(
      refusalLine({ why: 'notLanded', format: '', detail: 'the project is read-only' }, t),
    ).toBe('the project is read-only');
    expect(line('letGo')).toBe('');
  });

  it('⛔⛔ every line resolves, in every language, with its names filled in', async () => {
    const every: IntakeWhy[] = [
      'unsupported',
      'undecodable',
      'codec',
      'tooLong',
      'tooLarge',
      'silent',
      'nothingFound',
      'nothingHeard',
      'vocalOnly',
      'tooMuch',
      'unreadable',
      'notLocal',
      'outside',
      'replaced',
    ];
    const full: IntakeSaid = {
      ...SAID,
      notHeard: ['chords'],
      drumsLeftOut: true,
      vocalLeftAlone: true,
      truncatedFrom: 40,
      readBpm: 90,
      matches: [
        { song: 'Ode to Joy', parts: ['melody'] },
        { song: null, parts: ['bass'] },
      ],
    };
    for (const code of CATALOGUE_CODES) {
      await i18n.changeLanguage(code);
      const all = [
        ...every.map((why) => refusalLine({ why, format: 'MP3', detail: '' }, t)),
        refusalLine({ why: 'unsupported', format: '', detail: '' }, t),
        ...saidLines(full, t, code),
        stepLine('reading', 'Hook.wav', t),
        stepLine('decoding', 'Hook.wav', t),
        stepLine('hearing', 'Hook.wav', t),
        ...Object.values(partNames(t)),
        t('intake.action'),
        t('intake.menu'),
        t('intake.pick'),
        t('intake.pickHint'),
      ];
      for (const said of all) {
        expect(said, code).not.toBe('');
        expect(said, `${code}: ${said}`).not.toMatch(/\{\{|intake\.|import\.|tabs\./);
      }
    }
  });
});
