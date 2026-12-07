/**
 * ⛔⛔ **A SHARE DIALOG REOPENED MUST NOT SHOW THE LAST SESSION'S ANSWER.**
 *
 * ▶ `openTimelapse` and `openSessionCard` both re-read on open — but the store
 * keeps the previous `plan` / `facts` until the new reply lands, and both
 * dialogs drew whatever the store held. So reopening showed the frame count
 * and chapters of the session it was LAST opened on, with Export enabled over
 * them; and the card drew the last session's tempo and key onto the canvas,
 * where one press of Save wrote that stale PNG to disk.
 *
 * ⚠ The backend is held open on purpose: the defect lives in the window
 * between the dialog appearing and the reply arriving, and a mock that answered
 * at once would close that window before any assertion could look into it.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { SessionCardFacts } from '../../bindings/SessionCardFacts';
import type { TimelapsePlan } from '../../bindings/TimelapsePlan';

/** A reply the test decides when to deliver. */
interface Pending {
  resolve: (value: unknown) => void;
}

const pending: Pending[] = [];

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));
vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const { closeTimelapse, openTimelapse, resetTimelapseForTest } =
  await import('../../state/timelapse');
const { closeSessionCard, openSessionCard, resetSessionCardForTest } =
  await import('../../state/sessionCard');
const { Timelapse } = await import('./Timelapse');
const { SessionCard } = await import('./SessionCard');

beforeEach(() => {
  pending.length = 0;
  callBackend.mockImplementation(
    () =>
      new Promise((resolve) => {
        pending.push({ resolve });
      }),
  );
});

afterEach(() => {
  resetTimelapseForTest();
  resetSessionCardForTest();
  vi.restoreAllMocks();
});

/** Delivers the oldest outstanding reply. */
async function answer(value: unknown): Promise<void> {
  const next = pending.shift();
  if (next === undefined) throw new Error('nothing was asked of the backend');
  await act(async () => {
    next.resolve(value);
    await Promise.resolve();
  });
}

function plan(frames: number): TimelapsePlan {
  return {
    frames,
    operations: 10,
    sessionMs: 60_000,
    width: 640,
    height: 360,
    exportable: true,
    chapters: [{ cause: 'sessionStart', atMs: 0, through: 0, lamport: 1 }],
  };
}

describe('⛔⛔ the timelapse dialog, reopened', () => {
  it('⛔⛔ does not show the previous session’s plan while the new one is read', async () => {
    render(<Timelapse />);

    act(() => {
      void openTimelapse();
    });
    await answer(plan(180));
    expect(screen.getByTestId('timelapse-frames').textContent).toContain('180');

    act(() => {
      closeTimelapse();
    });
    act(() => {
      void openTimelapse();
    });

    // ⛔ The reply for THIS opening has not arrived. What is on screen must not
    // be the last one's answer, and Export must not be offered over it.
    expect(
      screen.queryByTestId('timelapse-frames'),
      'the dialog reopened on the previous session’s frame count',
    ).toBeNull();
    expect(screen.getByTestId('timelapse-export')).toBeDisabled();

    await answer(plan(90));
    expect(screen.getByTestId('timelapse-frames').textContent).toContain('90');
    expect(screen.getByTestId('timelapse-export')).not.toBeDisabled();
  });
});

/** A 2D context that records what was painted — jsdom has no canvas at all. */
function recordCanvas(): string[] {
  const painted: string[] = [];
  const context = {
    fillStyle: '',
    font: '',
    globalAlpha: 1,
    textAlign: 'left',
    textBaseline: 'alphabetic',
    direction: 'inherit',
    fillRect: () => undefined,
    fillText: (text: string) => {
      painted.push(text);
    },
    measureText: (text: string) => ({ width: text.length * 10 }),
  };
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () => context as unknown as CanvasRenderingContext2D,
  );
  return painted;
}

function facts(bpm: number): SessionCardFacts {
  return { bpm, scaleRoot: 0, scaleKind: 'major', seconds: 60, shape: [], tracks: 2, clips: 3 };
}

describe('⛔⛔ the session card, reopened', () => {
  it('⛔⛔ does not draw — or offer to save — the previous session’s card', async () => {
    const painted = recordCanvas();
    render(<SessionCard />);

    act(() => {
      void openSessionCard();
    });
    await answer(facts(137));
    expect(painted.join(' | ')).toContain('137');

    act(() => {
      closeSessionCard();
    });
    painted.length = 0;
    act(() => {
      void openSessionCard();
    });

    expect(
      painted.join(' | '),
      'the reopened card was drawn with the previous session’s tempo',
    ).not.toContain('137');
    // ⛔ A Save here wrote the stale — or blank — canvas to disk.
    expect(screen.getByTestId('session-card-save')).toBeDisabled();
    expect(screen.getByTestId('session-card-copy')).toBeDisabled();

    await answer(facts(92));
    expect(painted.join(' | ')).toContain('92');
    expect(screen.getByTestId('session-card-save')).not.toBeDisabled();
  });

  it('⛔ does not reopen on the last opening’s Copy refusal', async () => {
    recordCanvas();
    // ⚠ jsdom implements neither `toBlob` nor an image clipboard, which is
    // exactly the refusal Copy reports.
    vi.spyOn(HTMLCanvasElement.prototype, 'toBlob').mockImplementation(function (
      this: HTMLCanvasElement,
      callback: BlobCallback,
    ) {
      callback(new Blob(['png']));
    });
    render(<SessionCard />);

    act(() => {
      void openSessionCard();
    });
    await answer(facts(120));
    fireEvent.click(screen.getByTestId('session-card-copy'));
    expect(screen.getByTestId('session-card-copy-refused')).toBeTruthy();

    act(() => {
      closeSessionCard();
    });
    act(() => {
      void openSessionCard();
    });
    await answer(facts(120));

    expect(
      screen.queryByTestId('session-card-copy-refused'),
      'a refusal from the previous opening greeted this one',
    ).toBeNull();
  });
});
