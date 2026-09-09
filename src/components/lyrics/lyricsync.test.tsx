/**
 * ⛔⛔ **THE PROMPTER IS DRIVEN BY THE PLAYHEAD, NEVER BY A TIMER** — TASK-118,
 * § F-14.
 *
 * § F-14, verbatim: *"Never let the prompter lag the transport. It is driven by
 * the same tick source as the playhead, never by a timer."*
 *
 * ⛔ **The tempting gate here is `expect(source).toContain('playheadNow')`.** It
 * would match the import line and go green over a lane driven by
 * `setInterval` — this project has shipped five gates that matched their own
 * text. So this file installs **fake timers and never advances them**, publishes
 * two real snapshots through `publishSnapshot` — the exported function in
 * `state/meters.ts` that exists precisely so a test can drive the path the
 * poller drives — and asserts the *rendered* highlight moved between them.
 *
 * ▶ **Watch it go red**: replace the `onSnapshot(...)` subscription in
 * `LyricLane.tsx` with `setInterval(() => …, 16)`. The timers never run, the
 * highlight never moves, and [`the highlight follows the published position`]
 * fails on its second assertion.
 *
 * ⛔ It also asserts the *rendered* word rather than a stored `activeSyllable` —
 * there is no such field in the model and there must never be one (Build
 * Philosophy § 5).
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { MeterSnapshot } from '../../lib/meterBridge';
import { SUBTICKS_PER_TICK, resetArrangementForTest } from '../../state/arrangement';
import { resetLyricsForTest } from '../../state/lyrics';
import { publishSnapshot, resetMetersForTest } from '../../state/meters';
import { useMixer } from '../../state/seam';

import { LyricLane } from './LyricLane';

import type { LyricView } from '../../bindings/LyricView';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<unknown>(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const PPQ = 960;
const TRACK = '11111111-2222-3333-4444-555555555555';

/**
 * One line of four syllables, a beat apart.
 *
 * ⚠ Real words rather than `a b c d`: the assertions read the rendered text, and
 * a fixture of single letters would pass over a lane that drew the wrong span
 * and happened to line up.
 */
function view(): LyricView {
  return {
    track: TRACK,
    trackName: 'Lead vocal',
    ppq: PPQ,
    punch: null,
    snapshots: 0,
    lyrics: {
      id: '99999999-8888-7777-6666-555555555555',
      linkedTrackId: TRACK,
      name: 'Verse A',
      lines: [
        {
          startTick: 0,
          endTick: PPQ * 4,
          text: 'cold iron under doors',
          syllables: [
            { tick: 0, text: 'cold ' },
            { tick: PPQ, text: 'iron ' },
            { tick: PPQ * 2, text: 'under ' },
            { tick: PPQ * 3, text: 'doors' },
          ],
        },
      ],
    },
  };
}

function snapshot(ticks: number): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: {
      position: ticks * SUBTICKS_PER_TICK,
      state: 'playing',
      xruns: 0,
      seconds: 0,
      countIn: 0,
    },
    signals: {
      seam: 0,
      attention: 0,
      panels: 0,
      dropSerial: 0,
      dropState: 0,
      dropX: 0,
      dropY: 0,
      convertState: 0,
      convertPermille: 0,
    },
  };
}

beforeEach(() => {
  // ⛔⛔ **FAKE TIMERS, INSTALLED AND NEVER ADVANCED.** This is the whole gate: a
  // lane that grew a `setInterval` cannot move a highlight under them.
  vi.useFakeTimers();
  resetLyricsForTest();
  resetMetersForTest();
  resetArrangementForTest();
  vi.mocked(callBackend).mockClear();
  // ⛔ **The real store path, not `useLyrics.setState`.** A test that wrote the
  // store directly would go green the day the lane's own read broke — which is
  // exactly the class of bug this project keeps finding. The lane calls
  // `refreshLyrics`, which calls `lyrics_view`, and this is what answers it.
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'lyrics_view' ? view() : undefined),
  );
  act(() => {
    useMixer.setState({ selected: TRACK });
  });
});

afterEach(() => {
  vi.useRealTimers();
  resetLyricsForTest();
  resetMetersForTest();
});

/**
 * Mounts the lane and lets its first read settle.
 *
 * ⚠ `refreshLyrics` resolves after the render, so without this every case
 * updates state outside `act` and React says so on stderr. ⛔ The pending
 * promise is flushed with a **microtask**, not a timer — the fake timers above
 * are never advanced and must never need to be.
 */
async function mount(): Promise<void> {
  // ⚠ Inside `act`, and flushed twice: one microtask for the `callBackend`
  // promise, one for the `setState` the store makes when it lands. ⛔ A
  // MICROTASK, never a timer — the fake timers above are never advanced and
  // must never need to be, or this file would stop being the anti-timer gate.
  await act(async () => {
    render(<LyricLane />);
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('the lyric lane', () => {
  it('⛔⛔ lights the syllable the published playhead is on, and moves when it moves', async () => {
    await mount();

    act(() => {
      publishSnapshot(snapshot(PPQ + 10));
    });
    expect(screen.getByTestId('lyric-syllable-active').textContent).toBe('iron ');

    // ⛔ **The second publish is the assertion that a timer cannot satisfy.**
    act(() => {
      publishSnapshot(snapshot(PPQ * 3 + 5));
    });
    expect(screen.getByTestId('lyric-syllable-active').textContent).toBe('doors');
  });

  it('⛔ lights a syllable on its own exact tick, not the one before it', async () => {
    // ⚠ Every boundary a `.lrc` produces is an exact one, and `<` instead of
    // `<=` is one syllable behind at every single one of them.
    await mount();
    act(() => {
      publishSnapshot(snapshot(PPQ * 2));
    });
    expect(screen.getByTestId('lyric-syllable-active').textContent).toBe('under ');
  });

  it('⛔ lights nothing at all past the end of the line', async () => {
    // A prompter that kept the last word lit through the outro is a prompter
    // telling the singer to sing.
    await mount();
    act(() => {
      publishSnapshot(snapshot(PPQ * 8));
    });
    expect(screen.queryByTestId('lyric-syllable-active')).toBeNull();
    expect(screen.getByTestId('lyric-prompter').textContent).not.toBe('');
  });

  it('⛔ asks the seam for the selected track and nothing else', async () => {
    await mount();
    const asked = vi.mocked(callBackend).mock.calls.find(([command]) => command === 'lyrics_view');
    expect(asked, 'the lane never read any words').toBeDefined();
    expect(asked?.[1]).toEqual({ track: TRACK });
  });
});
