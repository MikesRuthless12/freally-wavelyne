/**
 * ⛔⛔ **THE LYRIC LANE HAS A CALLER** — TASK-118.
 *
 * ▶ **This project's signature defect, sixteen instances deep**: a correct
 * mechanism with nothing calling it. The whole of Phase 9 shipped unreachable
 * because `contentFor('room')` was written and never mounted — a registered,
 * gated Tauri command with nothing on the page invoking it — and every other
 * gate stayed green over it.
 *
 * ⛔ **So this renders `<Arrangement />`, the real production component, and not
 * `<LyricLane />`.** It presses the button a producer presses, and asserts that
 * `callBackend` was called with the literal string `'lyrics_view'`. ⛔ **A test
 * is not a caller**, and neither is an import statement.
 *
 * ▶ **Watch it go red**: delete the `{showLyrics && …<LyricLane />…}` block from
 * `Arrangement.tsx`. The toggle still renders and still flips its own state;
 * `getByTestId('lyric-lane')` throws and no `'lyrics_view'` call is recorded.
 *
 * ⚠ Same shape and same naming as `arrangement/dropwiring.test.tsx` and
 * `arrangement/convertwiring.test.tsx`, which exist for the same reason.
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { resetArrangementForTest, setCanvasWidth, useArrangement } from '../../state/arrangement';
import { resetLyricsForTest } from '../../state/lyrics';
import { resetMetersForTest } from '../../state/meters';
import { useMixer } from '../../state/seam';

import { Arrangement } from '../arrangement/Arrangement';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { ArrangementView } from '../../bindings/ArrangementView';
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
const BAR = PPQ * 4;
const TRACK = '11111111-2222-3333-4444-555555555555';

function track(): ArrangementTrack {
  return {
    id: TRACK,
    kind: 'audio',
    name: 'Lead vocal',
    color: 0,
    height: 100,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
  };
}

function view(): ArrangementView {
  return {
    tracks: [track()],
    lengthTicks: BAR * 40,
    contentEndTicks: BAR * 40,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: 0, metronome: false, scale: { root: 0, kind: 'major' }, seed: 0 },
    lengthSeconds: 80,
  };
}

function lyrics(): LyricView {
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
      lines: [{ startTick: 0, endTick: BAR, text: 'cold iron under doors', syllables: [] }],
    },
  };
}

/** What a command was asked, if it was asked at all. */
function asked(command: string): Record<string, unknown> | undefined {
  const call = vi.mocked(callBackend).mock.calls.find(([name]) => name === command);
  return call?.[1];
}

function askedWithResult(command: string): Record<string, unknown> | undefined {
  const call = vi.mocked(callBackendResult).mock.calls.find(([name]) => name === command);
  return call?.[1];
}

/** Lets the pending reads land. */
async function settle(): Promise<void> {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'lyrics_view' ? lyrics() : undefined),
  );
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: undefined }));
  act(() => {
    useArrangement.setState({ view: view() });
    useMixer.setState({ selected: TRACK });
  });
  setCanvasWidth(800);
});

afterEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
});

describe('the lyrics toggle in the arrangement toolbar', () => {
  it('⛔⛔ mounts the lane and makes it read the words', async () => {
    render(<Arrangement />);
    await settle();

    // ⚠ Not drawn until it is asked for — a producer who is not writing words
    // should not lose a strip of timeline to them.
    expect(screen.queryByTestId('lyric-lane')).toBeNull();
    expect(asked('lyrics_view')).toBeUndefined();

    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();

    expect(screen.getByTestId('lyric-lane')).toBeTruthy();
    expect(asked('lyrics_view'), 'the lane was mounted but never read anything').toEqual({
      track: TRACK,
    });
    // ⛔ **And the words actually reached the page, not just the store.** The
    // block strip rather than the prompter line: nothing has published a
    // playhead in this test, so nothing is lit — which is the honest answer, and
    // `lyricsync.test.tsx` is where the lit word is asserted.
    expect(screen.getByTestId('lyric-block-0').textContent).toBe('cold iron under doors');
  });

  it('⛔ says which way it is set, without being pressed to find out', async () => {
    render(<Arrangement />);
    await settle();
    const toggle = screen.getByTestId('arrangement-lyrics');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    await userEvent.click(toggle);
    await settle();
    expect(toggle.getAttribute('aria-pressed')).toBe('true');
    // ⚠ And it is labelled. The file's own convention: a bare glyph with only an
    // aria-label costs a sighted producer the feature.
    expect(toggle.getAttribute('title')).toBeTruthy();
    expect(toggle.getAttribute('aria-label')).toBeTruthy();
  });

  it('⛔ the import button reaches the native picker command', async () => {
    render(<Arrangement />);
    await settle();
    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();

    await userEvent.click(screen.getByTestId('lyric-import'));
    await settle();

    const args = askedWithResult('lyrics_import');
    expect(args, 'the import button reached nothing').toBeDefined();
    expect(args?.track).toBe(TRACK);
    // ⛔ **No path.** A page can hand a command any string; it cannot pick a file
    // for somebody, so the picker is the command's own.
    expect(Object.keys(args ?? {})).not.toContain('path');
  });

  it('⛔ nudging a line reaches the one door as a moveLine', async () => {
    // ⛔ § F-14's *"dragged into place"*, as far as it is built: the nudge is
    // the affordance, and without a caller `LyricEdit::MoveLine` would be a
    // correct arm nothing could ever select.
    render(<Arrangement />);
    await settle();
    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();

    // Selecting a line is what opens the per-line controls.
    await userEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();
    await userEvent.click(screen.getByTestId('lyric-nudge-on'));
    await settle();

    const args = askedWithResult('lyrics_edit');
    expect(args, 'the nudge reached nothing').toBeDefined();
    const change = args?.edit as { kind?: string; startTick?: number } | undefined;
    expect(change?.kind).toBe('moveLine');
    expect(change?.startTick).toBe(BAR);
  });

  it('⛔⛔ removing the whole sheet asks twice when takes point at it', async () => {
    // § F-14: *"Never lose the lyric a take was cut against."* One press arms,
    // the second sends — and the FIRST press must send nothing at all.
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve(command === 'lyrics_view' ? { ...lyrics(), snapshots: 3 } : undefined),
    );
    render(<Arrangement />);
    await settle();
    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();

    await userEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    expect(askedWithResult('lyrics_edit'), 'one press deleted the words').toBeUndefined();

    await userEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    const change = askedWithResult('lyrics_edit')?.edit as
      { kind?: string; confirmed?: boolean } | undefined;
    expect(change?.kind).toBe('unlink');
    expect(change?.confirmed).toBe(true);
  });

  it('⛔ an edit gesture reaches the one door', async () => {
    render(<Arrangement />);
    await settle();
    await userEvent.click(screen.getByTestId('arrangement-lyrics'));
    await settle();

    await userEvent.click(screen.getByTestId('lyric-add-line'));
    await settle();

    const args = askedWithResult('lyrics_edit');
    expect(args, 'adding a line reached nothing').toBeDefined();
    expect(args?.track).toBe(TRACK);
    expect((args?.edit as { kind?: string } | undefined)?.kind).toBe('addLine');
  });
});
