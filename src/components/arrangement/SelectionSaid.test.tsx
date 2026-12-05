// ⛔ TASK-1343 (accessibility, really good): the arrangement says what is selected, so a producer on
// a screen reader hears the clip a key moved to, not only "Timeline".
import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { useArrangement } from '../../state/arrangement';
import { emptyView, FIXTURE_PPQ } from '../../test/arrangement';
import { SelectionSaid } from './SelectionSaid';
import { selectionSaid } from './selectionWords';

const BAR = FIXTURE_PPQ * 4;

function track(id: string, name: string): ArrangementTrack {
  return {
    id,
    kind: 'audio',
    name,
    color: 0,
    height: 60,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 1,
    drumKit: false,
    comp: [],
  };
}

function clip(id: string, trackId: string, startTick: number, name: string): ArrangementClip {
  return {
    id,
    trackId,
    startTick,
    lengthTicks: BAR,
    contentOffsetTicks: 0,
    name,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: '',
    sourceId: '',
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

const VIEW = emptyView({ tracks: [track('t1', 'Vocal'), track('t2', 'Drums')] });
const CLIPS = [clip('c1', 't1', 4 * BAR, 'Verse take'), clip('c2', 't2', 0, 'Beat')];

describe('⛔ what the arrangement says is selected (TASK-1343)', () => {
  afterEach(() => useArrangement.setState({ view: undefined, clips: [], selection: [] }));

  it('says nothing is selected', () => {
    expect(selectionSaid(VIEW, CLIPS, [])).toEqual({ key: 'arrangement.said.none' });
  });

  it('says one clip by its name, its track and its bar (counted from one)', () => {
    expect(selectionSaid(VIEW, CLIPS, ['c1'])).toEqual({
      key: 'arrangement.said.one',
      params: { name: 'Verse take', track: 'Vocal', bar: 5 },
    });
  });

  it('says how many when there are several', () => {
    expect(selectionSaid(VIEW, CLIPS, ['c1', 'c2'])).toEqual({
      key: 'arrangement.said.many',
      params: { count: 2 },
    });
  });

  it('says one is selected when that clip is not drawn in this window', () => {
    expect(selectionSaid(VIEW, CLIPS, ['far-away'])).toEqual({
      key: 'arrangement.said.oneElsewhere',
    });
  });

  it('is a polite live line a screen reader hears, and nobody sees', () => {
    useArrangement.setState({ view: VIEW, clips: CLIPS, selection: ['c2'] });
    render(<SelectionSaid />);
    const line = screen.getByTestId('arrangement-selection-said');
    expect(line.tagName).toBe('OUTPUT');
    expect(line).toHaveClass('wavelyne-visually-hidden');
    expect(line).toHaveTextContent('Beat on Drums, bar 1');
  });
});
