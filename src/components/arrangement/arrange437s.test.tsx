/**
 * ⛔⛔ **THE REST OF FL STUDIO'S PLAYLIST OPERATIONS, BY FUNCTION** — TASK-437S, through the
 * arrange menu: each entry ONE edit (so one undo), or a selection; disabled while there is
 * nothing for it to act on. Coverage ids: `@arrange.select-muted`, `@arrange.select-overlapping`,
 * `@arrange.select-stacked`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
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

const { resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { resetArrangeForTest } = await import('../../state/arrange');
const { useMixer } = await import('../../state/seam');
const { ArrangeMenu } = await import('./ArrangeMenu');

function track(id: string, over: Partial<ArrangementTrack> = {}): ArrangementTrack {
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
    ...over,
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
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: 'hook',
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
    ...over,
  };
}

function menu(
  clips: ArrangementClip[],
  selection: string[] = [],
  over: Parameters<typeof emptyView>[0] = {},
): void {
  const view = emptyView({ tracks: [track('t1'), track('t2')], ...over });
  act(() => {
    useArrangement.setState({ view, clips, selection, snap: 'bar' });
  });
  render(<ArrangeMenu view={view} atTick={() => 0} />);
  act(() => {
    fireEvent.click(screen.getByTestId('arrangement-arrange'));
  });
}

function choose(id: string): void {
  act(() => {
    fireEvent.click(screen.getByTestId(`arrangement-arrange-${id}`));
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetArrangeForTest();
  setCanvasWidth(800);
  callBackend.mockClear();
  callBackendResult.mockClear();
});

afterEach(() => {
  resetArrangementForTest();
  resetArrangeForTest();
});

describe('⛔ select which', () => {
  const CLIPS = [
    clip('quiet', { muted: true }),
    clip('loud', { startTick: FIXTURE_BAR * 2 }),
    // ⚠ Overlaps `loud` by half a bar, on the same track and lane.
    clip('over', { startTick: FIXTURE_BAR * 2.5 }),
    // ⚠ Exactly on top of `twin`: stacked (and overlapping).
    clip('twin', { trackId: 't2', startTick: FIXTURE_BAR * 4 }),
    clip('twin2', { trackId: 't2', startTick: FIXTURE_BAR * 4 }),
    // ⚠ Another take lane is not in the way of the main one.
    clip('take', { startTick: FIXTURE_BAR * 2, takeLane: 1 }),
  ];

  it('⛔ selects the muted clips', () => {
    menu(CLIPS);
    choose('select-muted');
    expect(useArrangement.getState().selection).toEqual(['quiet']);
  });

  it('⛔ selects every clip that overlaps another on its lane', () => {
    menu(CLIPS);
    choose('select-overlapping');
    expect(useArrangement.getState().selection).toEqual(['loud', 'over', 'twin', 'twin2']);
  });

  it('⛔ selects the clips stacked exactly on another', () => {
    menu(CLIPS);
    choose('select-stacked');
    expect(useArrangement.getState().selection).toEqual(['twin', 'twin2']);
  });
});

/**
 * ⛔ Coverage ids: `@arrange.merge-patterns`, `@arrange.chop-transients`,
 * `@arrange.chop-regions`, `@arrange.clone-track`, `@arrange.auto-name`, `@arrange.move-track`.
 */
describe('⛔ merge, chop and the selected track', () => {
  function edits(): { do: string; [key: string]: unknown }[] {
    return callBackendResult.mock.calls
      .filter(([command]) => command === 'arrangement_edit')
      .map(([, args]) => (args as { edit: { do: string } }).edit);
  }

  it('⛔ merges the selected pattern clips of one track, one edit', () => {
    menu([clip('a'), clip('b', { startTick: FIXTURE_BAR * 2, sourceId: 'verse' })], ['a', 'b']);
    choose('merge');
    expect(edits()).toEqual([{ do: 'mergePatterns', clips: ['a', 'b'] }]);
  });

  it('⚠ merging is off for one clip, or for clips on two tracks', () => {
    menu([clip('a'), clip('b', { trackId: 't2' })], ['a', 'b']);
    expect(screen.getByTestId('arrangement-arrange-merge')).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  });

  it('⛔ chops the selected audio clips at their transients: the points asked, ONE cut sent', async () => {
    const audio = clip('vox', { content: 'audio' });
    const cuts = [
      { clip: 'vox', tick: 960, crossfadeMs: 0 },
      { clip: 'vox', tick: 1920, crossfadeMs: 0 },
    ];
    callBackendResult.mockImplementation((command: string) =>
      Promise.resolve(command === 'arrangement_chop_points' ? { value: cuts } : {}),
    );
    menu([audio, clip('pattern')], ['vox', 'pattern']);
    choose('chop-transients');
    await act(async () => {
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('arrangement_chop_points', {
      clips: ['vox'],
      by: 'transients',
    });
    expect(edits()).toEqual([{ do: 'cut', cuts }]);
    callBackendResult.mockImplementation(() => Promise.resolve({}));
  });

  it('⛔ and at the file’s regions, saying so when there are none', async () => {
    callBackendResult.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'arrangement_chop_points' ? { error: 'that file holds no regions' } : {},
      ),
    );
    menu([clip('vox', { content: 'audio' })], ['vox']);
    choose('chop-regions');
    await act(async () => {
      await Promise.resolve();
    });
    expect(callBackendResult).toHaveBeenCalledWith('arrangement_chop_points', {
      clips: ['vox'],
      by: 'regions',
    });
    expect(edits()).toEqual([]);
    expect(useArrangement.getState().problem).toBe('that file holds no regions');
    callBackendResult.mockImplementation(() => Promise.resolve({}));
  });

  it('⛔ clones, names and moves the selected track, one edit each', () => {
    act(() => {
      useMixer.setState({ selected: 't1' });
    });
    menu([clip('a')]);
    choose('clone-track');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('auto-name');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('track-down');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    choose('track-up');
    expect(edits()).toEqual([
      { do: 'cloneTrack', track: 't1' },
      { do: 'autoNameTrack', track: 't1' },
      { do: 'moveTrack', track: 't1', step: 1 },
      { do: 'moveTrack', track: 't1', step: -1 },
    ]);
  });

  it('⚠ with no track selected the track entries are off', () => {
    act(() => {
      useMixer.setState({ selected: null });
    });
    menu([clip('a')]);
    for (const id of ['clone-track', 'auto-name', 'track-up', 'track-down']) {
      expect(screen.getByTestId(`arrangement-arrange-${id}`)).toHaveAttribute(
        'aria-disabled',
        'true',
      );
    }
  });
});
