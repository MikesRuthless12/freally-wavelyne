/**
 * ⛔ **Between two lines, the prompter stays where the song is** — CRB-other,
 * code-review pass of 2026-09-24.
 *
 * ▶ `litAt` answers `-1` in the gap between two lines — correctly: nothing is
 * being sung. ⛔ But the stage positioned its column at `Math.max(focus, 0)`, so
 * every instrumental break threw a vocalist's prompter back to the FIRST line of
 * the song, and it jumped forward again when the next line began. On a second
 * display two metres away that is the words vanishing mid-song.
 *
 * ⚠ **Nothing is lit in a gap, and that does not change.** Only where the column
 * sits: on the last line the playhead has passed.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { LyricLine } from '../../bindings/LyricLine';
import type { LyricView } from '../../bindings/LyricView';
import type { MeterSnapshot } from '../../lib/meterBridge';
import { SUBTICKS_PER_TICK } from '../../state/arrangement';
import { resetLyricsForTest } from '../../state/lyrics';
import { publishSnapshot, resetMetersForTest } from '../../state/meters';
import { resetPreferencesForTest } from '../../state/preferences';
import { useMixer } from '../../state/seam';
import { idleSnapshot } from '../../test/snapshot';

import { PrompterView } from './PrompterView';
import { litAt } from './highlight';

const PPQ = 960;
const BAR = PPQ * 4;
const TRACK = '11111111-2222-3333-4444-555555555555';

/** Six lines, one bar each, with a bar of silence after every one. */
const LINES: LyricLine[] = Array.from({ length: 6 }, (_, index) => ({
  startTick: index * BAR * 2,
  endTick: index * BAR * 2 + BAR,
  text: `line number ${index}`,
  syllables: [],
}));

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
      lines: LINES,
    },
  };
}

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string) =>
    Promise.resolve(name === 'lyrics_view' ? view() : undefined),
  ),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

function at(ticks: number): MeterSnapshot {
  return idleSnapshot(
    {},
    {
      transport: {
        position: ticks * SUBTICKS_PER_TICK,
        state: 'playing',
        xruns: 0,
        seconds: 0,
        countIn: 0,
      },
    },
  );
}

beforeEach(() => {
  resetPreferencesForTest();
  resetMetersForTest();
  resetLyricsForTest();
  act(() => {
    useMixer.setState({ selected: TRACK });
  });
});

afterEach(() => {
  act(() => {
    resetMetersForTest();
    resetLyricsForTest();
  });
});

describe('litAt', () => {
  it('⛔ names the last line passed, in a gap as well as inside a line', () => {
    // Inside line 3: sung, and passed.
    expect(litAt(LINES, 3 * BAR * 2 + 10)).toEqual({ line: 3, syllable: -1, passed: 3 });
    // The bar of silence after line 3: nothing sung, line 3 still the last passed.
    expect(litAt(LINES, 3 * BAR * 2 + BAR + 10)).toEqual({ line: -1, syllable: -1, passed: 3 });
    // Before the first line: nothing passed yet.
    expect(litAt(LINES.slice(1), 10)).toEqual({ line: -1, syllable: -1, passed: -1 });
    // After the last: the last one.
    expect(litAt(LINES, 100 * BAR).passed).toBe(5);
  });
});

describe('the stage in a gap between lines', () => {
  it('⛔⛔ stays on the line just sung rather than jumping back to the first', async () => {
    await act(async () => {
      render(<PrompterView mode="window" />);
      for (let flush = 0; flush < 4; flush += 1) await Promise.resolve();
    });

    act(() => {
      publishSnapshot(at(4 * BAR * 2 + 10));
    });
    // Inside line 4: it is current, and the column is on it.
    expect(screen.getByTestId('prompter-line').textContent).toBe('line number 4');

    act(() => {
      publishSnapshot(at(4 * BAR * 2 + BAR + 10));
    });
    // ⚠ Nothing is lit in the gap …
    expect(screen.queryByTestId('prompter-line')).toBeNull();
    // ⛔ … but the column did not go back to the top of the song.
    const shown = screen.getAllByTestId('prompter-line-context').map((line) => line.textContent);
    expect(shown, 'the stage jumped to the first line in a gap').toContain('line number 4');
    expect(shown).not.toContain('line number 0');
    expect(screen.getByTestId('prompter-view').style.getPropertyValue('--prompter-at')).toBe('2');
  });
});
