/**
 * ⛔ **The Lyric Lane's own gestures, one defect each** — the code-review pass of
 * 2026-09-24 (CRB4, CRB9, CRB-other).
 *
 * ⚠ `lyricwiring.test.tsx` proves the lane has a caller and that each button
 * reaches the one door; this file proves the doors are knocked on only when they
 * should be — a line nobody changed, a sheet the producer is no longer looking
 * at — and that the blocks sit under the ticks they belong to in Arabic.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { LyricView } from '../../bindings/LyricView';
import { resetArrangementForTest, useArrangement } from '../../state/arrangement';
import { resetLyricsForTest } from '../../state/lyrics';
import { resetMetersForTest } from '../../state/meters';
import { useMixer } from '../../state/seam';
import { FIXTURE_BAR, FIXTURE_PPQ } from '../../test/arrangement';
import { tickToX } from '../arrangement/layout';

import { LyricLane } from './LyricLane';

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

const TRACK_A = '11111111-2222-3333-4444-555555555555';
const TRACK_B = '11111111-2222-3333-4444-666666666666';

/** A sheet on `track`, two lines a bar apart, with `snapshots` takes cut against it. */
function sheet(track: string, snapshots = 0): LyricView {
  return {
    track,
    trackName: track === TRACK_A ? 'Lead vocal' : 'Harmony',
    ppq: FIXTURE_PPQ,
    punch: null,
    snapshots,
    lyrics: {
      id: `${track.slice(0, 8)}-8888-7777-6666-555555555555`,
      linkedTrackId: track,
      name: track === TRACK_A ? 'Verse A' : 'Verse B',
      lines: [
        {
          startTick: 0,
          endTick: FIXTURE_BAR,
          text: track === TRACK_A ? 'cold iron under doors' : 'salt on the window',
          // ⚠ Timed syllables: what a `setLine` would wipe.
          syllables: [
            { tick: 0, text: 'cold ' },
            { tick: FIXTURE_PPQ, text: 'iron ' },
          ],
        },
        {
          startTick: FIXTURE_BAR * 2,
          endTick: FIXTURE_BAR * 3,
          text: 'the second line',
          syllables: [],
        },
      ],
    },
  };
}

let views: Record<string, LyricView> = {};

/** Every `lyrics_edit` the lane sent. */
function edits(): { kind?: string; text?: string; line?: number }[] {
  return vi
    .mocked(callBackendResult)
    .mock.calls.filter(([name]) => name === 'lyrics_edit')
    .map(([, args]) => args?.edit as { kind?: string; text?: string; line?: number });
}

async function settle(): Promise<void> {
  await act(async () => {
    for (let flush = 0; flush < 4; flush += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  views = { [TRACK_A]: sheet(TRACK_A), [TRACK_B]: sheet(TRACK_B) };
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) =>
    Promise.resolve(command === 'lyrics_view' ? views[String(args?.track)] : undefined),
  );
  act(() => {
    useMixer.setState({ selected: TRACK_A });
  });
});

afterEach(() => {
  document.documentElement.removeAttribute('dir');
  act(() => {
    resetLyricsForTest();
  });
});

describe('the line editor', () => {
  /**
   * ⛔⛔ **CRB4 — TABBING THROUGH A LINE WIPED ITS TIMING.**
   *
   * ▶ `onBlur` always sent `setLine`, and Rust's `SetLine` clears the line's
   * syllables — so clicking a block and tabbing past its words, changing
   * nothing, threw away every syllable a producer had placed, added an undo
   * step, and sent the edit to the room.
   */
  it('⛔ sends nothing when the words did not change', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();

    const field = screen.getByTestId('lyric-line-text');
    fireEvent.focus(field);
    fireEvent.blur(field);
    await settle();
    expect(edits(), 'a blur with nothing changed wiped the line').toEqual([]);
  });

  it('⚠ and still sends the words when they did', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();

    const field = screen.getByTestId('lyric-line-text');
    fireEvent.change(field, { target: { value: 'cold iron under floors' } });
    fireEvent.blur(field);
    await settle();
    expect(edits()).toEqual([{ kind: 'setLine', line: 0, text: 'cold iron under floors' }]);
  });
});

/**
 * ⛔⛔ **A TRACK CHANGE IS A DIFFERENT SHEET, AND THE LANE FORGOT THAT.**
 *
 * ▶ `confirming` and `editing` were per-lane state that outlived the sheet they
 * were about. Arm *Remove* on vocal A, select vocal B, press once — and B's
 * sheet, with takes cut against it, was deleted with one press.
 */
describe('selecting another track', () => {
  it('⛔⛔ does not carry an armed Remove over to the other sheet', async () => {
    views = { [TRACK_A]: sheet(TRACK_A, 3), [TRACK_B]: sheet(TRACK_B, 3) };
    render(<LyricLane />);
    await settle();

    fireEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    expect(edits()).toEqual([]);

    act(() => {
      useMixer.setState({ selected: TRACK_B });
    });
    await settle();
    expect(screen.getByTestId('lyric-block-0').textContent).toBe('salt on the window');

    fireEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    expect(edits(), "one press deleted the other track's words").toEqual([]);
  });

  it('⛔ closes the line editor that was open on the other sheet', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-1'));
    await settle();
    expect(screen.getByTestId('lyric-line-text')).toBeInTheDocument();

    act(() => {
      useMixer.setState({ selected: TRACK_B });
    });
    await settle();
    expect(
      screen.queryByTestId('lyric-line-text'),
      "the editor stayed open over the other track's line",
    ).toBeNull();
  });
});

/**
 * ⛔ **CRB9 — THE BLOCKS WERE MIRRORED IN ARABIC.**
 *
 * ▶ `tickToX` measures from the LEFT edge — the timeline runs left to right in
 * every language — and the block was placed with `inset-inline-start`, which is
 * the RIGHT edge under `dir="rtl"`. Every line sat at the mirror image of its
 * tick.
 */
describe('in a right-to-left language', () => {
  it('⛔ places a block by its physical left, where its tick is', async () => {
    document.documentElement.setAttribute('dir', 'rtl');
    act(() => {
      useArrangement.setState({ scrollTicks: 0, pixelsPerTick: 0.05 });
    });
    render(<LyricLane />);
    await settle();
    const block = screen.getByTestId('lyric-block-1');
    expect(block.style.left).toBe(`${tickToX(FIXTURE_BAR * 2, 0, 0.05)}px`);
    expect(block.style.getPropertyValue('inset-inline-start')).toBe('');
  });
});
