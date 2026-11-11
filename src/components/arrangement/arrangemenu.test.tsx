/**
 * ⛔⛔ **THE ARRANGEMENT AT FL STUDIO'S PLAYLIST'S BAR** — TASK-437Q's gaps, one
 * test each, through the toolbar's arrange menu: each entry ONE edit (so one
 * undo), disabled while there is nothing for it to act on. Coverage ids:
 * `@arrange.select-copies`, `@arrange.invert-selection`, `@arrange.mute-selection`,
 * `@arrange.quantize-starts`, `@arrange.chop`, `@arrange.copy-paste`,
 * `@arrange.zoom-selection`, `@arrange.marker-jump`, `@arrange.insert-time`,
 * `@arrange.delete-time`, `@arrange.track-sizes`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({} as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, setCanvasWidth, useArrangement, visibleTickSpan } =
  await import('../../state/arrangement');
const { resetArrangeForTest } = await import('../../state/arrange');
const { ArrangeMenu } = await import('./ArrangeMenu');

function track(id: string): ArrangementTrack {
  return {
    id,
    kind: 'midi',
    name: id,
    color: 0,
    height: 80,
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

function clip(id: string, over: Partial<ArrangementClip> = {}): ArrangementClip {
  return {
    id,
    trackId: 't1',
    startTick: 0,
    lengthTicks: FIXTURE_BAR,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: true,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: 'hook',
    transposeSemis: 0,
    placements: 2,
    takeLane: 0,
    ...over,
  };
}

const CLIPS = [
  clip('a', { startTick: 100 }),
  clip('b', { startTick: FIXTURE_BAR * 2 }),
  clip('other', { startTick: FIXTURE_BAR * 4, sourceId: 'verse' }),
];

let playhead = 0;

function menu(selection: string[] = [], over: Parameters<typeof emptyView>[0] = {}): void {
  const view = emptyView({ tracks: [track('t1'), track('t2')], ...over });
  act(() => {
    useArrangement.setState({ view, clips: CLIPS, selection, snap: 'bar' });
  });
  render(<ArrangeMenu view={view} atTick={() => playhead} />);
  act(() => {
    fireEvent.click(screen.getByTestId('arrangement-arrange'));
  });
}

function choose(id: string): void {
  act(() => {
    fireEvent.click(screen.getByTestId(`arrangement-arrange-${id}`));
  });
}

function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

beforeEach(() => {
  resetArrangementForTest();
  resetArrangeForTest();
  setCanvasWidth(800);
  playhead = 0;
  callBackend.mockClear();
  callBackendResult.mockClear();
});

afterEach(() => {
  resetArrangementForTest();
  resetArrangeForTest();
});

describe('⛔ the selection', () => {
  it('⛔ selects every copy of the selected clip’s pattern', () => {
    menu(['a']);
    choose('select-copies');
    expect(useArrangement.getState().selection).toEqual(['a', 'b']);
  });

  it('⛔ inverts the selection', () => {
    menu(['a']);
    choose('invert');
    expect(useArrangement.getState().selection).toEqual(['b', 'other']);
  });

  it('⛔ mutes and unmutes the selection, one edit each', () => {
    menu(['a', 'b']);
    choose('mute');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('unmute');
    expect(edits()).toEqual([
      { do: 'setClipsMuted', clips: ['a', 'b'], muted: true },
      { do: 'setClipsMuted', clips: ['a', 'b'], muted: false },
    ]);
  });

  it('⚠ what needs a selection is disabled without one', () => {
    menu([]);
    for (const id of [
      'select-copies',
      'mute',
      'unmute',
      'quantize',
      'chop',
      'copy',
      'zoom-selection',
    ]) {
      expect(screen.getByTestId(`arrangement-arrange-${id}`)).toHaveAttribute(
        'aria-disabled',
        'true',
      );
    }
    choose('mute');
    expect(edits()).toEqual([]);
  });
});

describe('⛔ the clips', () => {
  it('⛔ snaps the selection’s starts to the grid, one edit', () => {
    menu(['a', 'b']);
    choose('quantize');
    // `b` is on the grid already, so only `a` moves.
    expect(edits()).toEqual([
      { do: 'moveClips', moves: [{ clip: 'a', track: 't1', startTick: 0 }] },
    ]);
  });

  it('⛔ chops the selection at every snap line inside it, one edit', () => {
    act(() => {
      useArrangement.setState({ clips: [clip('long', { lengthTicks: FIXTURE_BAR * 3 })] });
    });
    const view = emptyView({ tracks: [track('t1')] });
    act(() => {
      useArrangement.setState({
        view,
        clips: [clip('long', { lengthTicks: FIXTURE_BAR * 3 })],
        selection: ['long'],
        snap: 'bar',
      });
    });
    render(<ArrangeMenu view={view} atTick={() => 0} />);
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('chop');
    expect(edits()).toEqual([
      {
        do: 'cut',
        cuts: [
          { clip: 'long', tick: FIXTURE_BAR, crossfadeMs: 0 },
          { clip: 'long', tick: FIXTURE_BAR * 2, crossfadeMs: 0 },
        ],
      },
    ]);
  });

  it('⛔ copies the selection and pastes it at the playhead, its spacing kept', () => {
    menu(['a', 'b']);
    choose('copy');
    playhead = FIXTURE_BAR * 8;
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('paste');
    expect(edits()).toEqual([
      {
        do: 'copyClips',
        moves: [
          { clip: 'a', track: 't1', startTick: FIXTURE_BAR * 8 },
          { clip: 'b', track: 't1', startTick: FIXTURE_BAR * 8 + FIXTURE_BAR * 2 - 100 },
        ],
      },
    ]);
  });
});

describe('⛔ the view and time', () => {
  it('⛔ zooms to the selection', () => {
    menu(['b']);
    choose('zoom-selection');
    const { scrollTicks } = useArrangement.getState();
    expect(scrollTicks).toBeLessThanOrEqual(FIXTURE_BAR * 2);
    expect(scrollTicks + visibleTickSpan()).toBeGreaterThanOrEqual(FIXTURE_BAR * 3);
    expect(visibleTickSpan()).toBeLessThan(FIXTURE_BAR * 2);
  });

  it('⛔ jumps the playhead to the next and the previous marker', () => {
    playhead = FIXTURE_BAR;
    menu([], {
      markers: [
        { tick: 0, name: 'Intro', color: 0 },
        { tick: FIXTURE_BAR * 4, name: 'Drop', color: 0 },
      ],
    });
    choose('marker-next');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('marker-previous');
    const located = callBackend.mock.calls
      .filter(([command]) => command === 'transport_locate')
      .map(([, args]) => (args as { subticks: number }).subticks / 65536);
    expect(located).toEqual([FIXTURE_BAR * 4, 0]);
  });

  it('⛔ inserts and deletes the loop’s span of time, one edit each', () => {
    menu([], { loopSpan: { start: FIXTURE_BAR, end: FIXTURE_BAR * 3, enabled: true } });
    choose('insert-time');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('delete-time');
    expect(edits()).toEqual([
      { do: 'insertTime', at: FIXTURE_BAR, ticks: FIXTURE_BAR * 2 },
      { do: 'deleteTime', from: FIXTURE_BAR, to: FIXTURE_BAR * 3 },
    ]);
  });

  it('⚠ the time entries are disabled with no loop span', () => {
    menu([], { loopSpan: { start: 0, end: 0, enabled: false } });
    expect(screen.getByTestId('arrangement-arrange-insert-time')).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  });

  it('⛔ sizes every track at once, one edit', () => {
    menu([]);
    choose('size-large');
    expect(edits()).toEqual([{ do: 'setTracksHeight', tracks: ['t1', 't2'], height: 128 }]);
  });
});
