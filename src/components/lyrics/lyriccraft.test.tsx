/**
 * ⛔⛔ **THE LYRIC LANE'S CHECKS, DRAWN AND WIRED** — TASK-395, FR-109.
 *
 * The lane draws what `lyrics_craft` answers — the stressed syllable, a line
 * end's rhyme, its section's scheme, the fit — each behind its toggle; its
 * split puts each syllable on its note at the ticks the fit placed (ticks are
 * the truth); a line longer than its notes is refused and says why; the flow
 * grid opens and goes away with Esc; and the Spelling switch is remembered on
 * this machine, as a preference.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { LyricCraft } from '../../bindings/LyricCraft';
import type { RappedTake } from '../../bindings/RappedTake';
import type { LyricView } from '../../bindings/LyricView';
import { resetLyricCraftForTest } from '../../lyrics/craft';
import { resetLyricWordsForTest } from '../../lyrics/words';
import { resetArrangementForTest, useArrangement } from '../../state/arrangement';
import { resetLyricsForTest, useLyrics } from '../../state/lyrics';
import { resetMetersForTest } from '../../state/meters';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { useMixer } from '../../state/seam';
import { FIXTURE_BAR, FIXTURE_PPQ } from '../../test/arrangement';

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

const TRACK = '11111111-2222-3333-4444-555555555555';
const Q = FIXTURE_PPQ;

const VIEW: LyricView = {
  track: TRACK,
  trackName: 'Lead',
  ppq: FIXTURE_PPQ,
  punch: null,
  snapshots: 0,
  lyrics: {
    id: '11111111-8888-7777-6666-555555555555',
    linkedTrackId: TRACK,
    name: 'Verse',
    lines: [
      { startTick: 0, endTick: FIXTURE_BAR, text: 'to-night the light', syllables: [] },
      {
        startTick: FIXTURE_BAR,
        endTick: FIXTURE_BAR * 2,
        text: 'deep in the night',
        syllables: [],
      },
    ],
  },
};

const CRAFT: LyricCraft = {
  track: TRACK,
  sheet: '11111111-8888-7777-6666-555555555555',
  notes: true,
  lines: [
    {
      asks: 4,
      notes: 4,
      fit: { kind: 'fits' },
      // ⚠ Off the even split on purpose: a pickup into beat two's off-beat.
      place: [0, Q + Q / 2, 2 * Q, 3 * Q],
      fitted: false,
      stressed: [1],
      rhyme: null,
      letter: 'A',
      common: [],
      broken: [],
    },
    {
      asks: 4,
      notes: 2,
      fit: { kind: 'long', by: 2 },
      place: [],
      fitted: false,
      stressed: [],
      rhyme: { kind: 'perfect', with: 0 },
      letter: 'A',
      common: [],
      broken: [],
    },
  ],
  sections: [{ first: 0, last: 1, name: null, scheme: 'AA' }],
  flow: [
    {
      bar: 0,
      cells: [
        { cell: 0, text: 'to', rhyme: null, line: 0 },
        { cell: 4, text: 'night', rhyme: null, line: 0 },
      ],
      syllables: 2,
      endsOnFour: false,
    },
  ],
  meter: [4, 4],
  pocket: { lean: 0, off: 0 },
  prosody: { percent: 100, weak: [] },
};

/** Every command the score bridge was sent, with its arguments. */
function bridged(): { command: string; args?: Record<string, unknown> }[] {
  return vi
    .mocked(callBackend)
    .mock.calls.filter(([name]) => name === 'score')
    .map(
      ([, args]) =>
        JSON.parse(String(args?.body)) as { command: string; args?: Record<string, unknown> },
    );
}

/** Every `lyrics_edit` the lane sent. */
function edits(): unknown[] {
  return vi
    .mocked(callBackendResult)
    .mock.calls.filter(([name]) => name === 'lyrics_edit')
    .map(([, args]) => args?.edit);
}

async function settle(): Promise<void> {
  await act(async () => {
    for (let flush = 0; flush < 6; flush += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  resetLyricCraftForTest();
  resetLyricWordsForTest();
  resetPreferencesForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: undefined }));
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) => {
    if (command === 'lyrics_view') return Promise.resolve(VIEW);
    if (command !== 'score') return Promise.resolve(undefined);
    const asked = JSON.parse(String(args?.body)) as { id: number; command: string };
    const ok = asked.command === 'lyrics_craft' ? CRAFT : asked.command === 'words_get' ? [] : null;
    return Promise.resolve({ id: asked.id, ok });
  });
  act(() => {
    useMixer.setState({ selected: TRACK });
  });
});

afterEach(() => {
  act(() => {
    resetLyricsForTest();
    resetLyricCraftForTest();
  });
});

describe('⛔ the checks, drawn on each line', () => {
  it('marks the stressed syllable, the rhyme, the scheme and the fit', async () => {
    render(<LyricLane />);
    await settle();
    expect(bridged().map((b) => b.command)).toContain('lyrics_craft');
    // "to-NIGHT": its second syllable carries the stress.
    expect(screen.getByTestId('lyric-syllable-0-1')).toHaveAttribute('data-stressed', 'true');
    expect(screen.getByTestId('lyric-syllable-0-0')).not.toHaveAttribute('data-stressed');
    // The section's scheme on its first line, and each line's letter.
    expect(screen.getByTestId('lyric-scheme-0').textContent).toBe('AA');
    expect(screen.getByTestId('lyric-letter-1').textContent).toBe('A');
    // ⛔ The line end's syllables in its rhyme's colour — the last word only.
    expect(screen.getByTestId('lyric-syllable-1-3')).toHaveAttribute('data-rhyme', 'perfect');
    expect(screen.getByTestId('lyric-syllable-1-0')).not.toHaveAttribute('data-rhyme');
    // The fit: four for four, and two too many — said in the title as well.
    expect(screen.getByTestId('lyric-fit-0').textContent).toBe('4/4');
    expect(screen.getByTestId('lyric-fit-1')).toHaveAttribute('data-fit', 'long');
    expect(screen.getByTestId('lyric-block-1').getAttribute('title')).toContain('2 too many');
    expect(screen.getByTestId('lyric-block-1').getAttribute('title')).toContain('Perfect rhyme');
  });

  it('⛔ hides each mark with its own toggle, pressed only while on', async () => {
    render(<LyricLane />);
    await settle();
    const stress = screen.getByTestId('lyric-stress');
    const rhymes = screen.getByTestId('lyric-rhymes');
    expect(stress).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(stress);
    expect(stress).toHaveAttribute('aria-pressed', 'false');
    expect(screen.getByTestId('lyric-syllable-0-1')).not.toHaveAttribute('data-stressed');
    fireEvent.click(rhymes);
    expect(rhymes).toHaveAttribute('aria-pressed', 'false');
    expect(screen.queryByTestId('lyric-scheme-0')).toBeNull();
    expect(screen.getByTestId('lyric-syllable-1-3')).not.toHaveAttribute('data-rhyme');
  });

  it('⛔ asks one question at a time: a burst of re-reads is one out and one owed', async () => {
    render(<LyricLane />);
    await settle();
    const asks = () => bridged().filter((b) => b.command === 'lyrics_craft').length;
    const before = asks();
    // ⚠ Five re-reads of the words, each its own render, before the first answer lands.
    for (let read = 0; read < 5; read += 1) {
      act(() => {
        useLyrics.setState({ view: { ...VIEW } });
      });
    }
    await settle();
    expect(asks() - before, '⛔ one craft analysis per re-read').toBe(2);
  });
});

describe('⛔ the split, onto the notes', () => {
  it('puts one syllable on each note, at the ticks the fit placed', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();
    const split = screen.getByTestId('lyric-split');
    expect(split).toHaveAttribute('data-on-notes', 'true');
    fireEvent.click(split);
    await settle();
    expect(edits()).toEqual([
      {
        kind: 'splitSyllables',
        line: 0,
        syllables: [
          { tick: 0, text: 'to' },
          { tick: Q + Q / 2, text: 'night ' },
          { tick: 2 * Q, text: 'the ' },
          { tick: 3 * Q, text: 'light' },
        ],
      },
    ]);
  });

  it('⛔ refuses a line longer than its notes, and says why', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-1'));
    await settle();
    const split = screen.getByTestId('lyric-split');
    expect(split).toBeDisabled();
    // ⛔ THE LAYOUT PASS: the icon's tooltip says why (the kit's `data-tip`, never `title`).
    expect(split.getAttribute('data-tip')).toBe('2 too many');
    expect(split.getAttribute('aria-label')).toBe('2 too many');
  });
});

describe('⛔ the flow grid', () => {
  it('opens on its toggle, each syllable in its sixteenth, and goes with Esc', async () => {
    render(<LyricLane />);
    await settle();
    expect(screen.queryByTestId('flow-grid')).toBeNull();
    fireEvent.click(screen.getByTestId('lyric-flow'));
    expect(screen.getByTestId('flow-grid')).toBeInTheDocument();
    expect(screen.getByTestId('flow-0-0').textContent).toBe('to');
    expect(screen.getByTestId('flow-0-4').textContent).toBe('night');
    expect(screen.getByTestId('flow-0-4')).toHaveAttribute('data-beat', 'true');
    expect(screen.getByTestId('flow-pocket').textContent).toBe('Pocket: on the grid');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.queryByTestId('flow-grid')).toBeNull();
    expect(screen.getByTestId('lyric-flow')).toHaveAttribute('aria-pressed', 'false');
  });
});

describe('⛔ Rap it: the selected take, timed against the placed syllables', () => {
  const CLIP = '99999999-2222-3333-4444-555555555555';
  const take = {
    id: CLIP,
    trackId: TRACK,
    startTick: 0,
    lengthTicks: FIXTURE_BAR,
  } as unknown as ArrangementClip;
  const RAPPED: RappedTake = {
    matched: 1,
    syllables: 2,
    heard: 1,
    lean: 25,
    off: 25,
    cells: [{ bar: 0, cell: 4, ms: 25 }],
  };

  it('waits for one take of this track to be selected, then times it and says each offset', async () => {
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(command === 'lyrics_rap' ? { value: RAPPED } : { value: undefined }),
    );
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-flow'));
    const rap = screen.getByTestId('flow-rap-it');
    expect(rap).toBeDisabled();
    // ⛔ THE LAYOUT PASS: *Rap it* is the flow grid's ONE rendered key; closing it is an icon.
    expect(rap.getAttribute('data-primary')).toBe('true');
    expect(screen.getByTestId('flow-grid').querySelectorAll('.wavelyne-hard-button')).toHaveLength(
      1,
    );
    expect(screen.getByTestId('flow-close').className).toBe('wavelyne-kit-cap');
    expect(screen.getByTestId('flow-close').getAttribute('aria-label')).toBe('Close the flow grid');
    act(() => {
      useArrangement.setState({ clips: [take], selection: [CLIP] });
    });
    await settle();
    expect(screen.getByTestId('flow-rap-it')).toBeEnabled();
    fireEvent.click(screen.getByTestId('flow-rap-it'));
    await settle();
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('lyrics_rap', {
      track: TRACK,
      clip: CLIP,
    });
    expect(screen.getByTestId('flow-rapped').textContent).toContain('1 of 2 syllables heard');
    expect(screen.getByTestId('flow-off-0-4').textContent).toBe('+25');
    expect(screen.getByTestId('flow-0-4').getAttribute('title')).toContain('25 ms late');
  });
});

describe('⛔ the Spelling switch (owner, 2026-11-02)', () => {
  it('is on in English until flipped, and the flip is remembered on this machine', async () => {
    render(<LyricLane />);
    await settle();
    const spelling = screen.getByTestId('lyric-spelling');
    expect(spelling).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(spelling);
    await settle();
    expect(spelling).toHaveAttribute('aria-pressed', 'false');
    // ⛔ A preference: per machine, and every window told (M4's `/simplify`).
    expect(usePreferences.getState().lyricSpelling).toBe(false);
    expect(bridged().map((b) => b.command)).not.toContain('lyrics_spelling_set');
  });
});
