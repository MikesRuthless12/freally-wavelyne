/**
 * ⛔⛔ **THE LYRIC LANE'S *LEAD SHEET* KEY** — TASK-395 (owner, 2026-11-02: the Lyric Lane is the
 * lyrics' home, and the sheets show the same words under the notes; coverage `@lyrics.lead-sheet`).
 *
 * The key on the lane's row, for the track its words are linked to: it shows the Sheets panel and
 * opens the reader on that track's lead sheet — its melody, its words, the chords over them — and
 * a track with no notes (a recorded vocal) says why there instead.
 */
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

const { callBackend, callBackendResult, invoke } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<unknown>(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
  invoke: vi.fn(() => Promise.reject(new Error('no backend'))),
}));

vi.mock('../../lib/backend', () => ({ callBackend, callBackendResult, hasBackend: () => false }));
vi.mock('../../score/lib/ipc', () => ({ invoke }));

import type { LyricView } from '../../bindings/LyricView';
import type { PlayedNote } from '../../bindings/score';
import type { SongMaps } from '../../score/lib/bridge-types';
import { resetSheetsForTest, useSheetsData } from '../../sheets/data';
import { resetArrangementForTest } from '../../state/arrangement';
import { resetLyricsForTest } from '../../state/lyrics';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { useMixer } from '../../state/seam';
import { LyricLane } from '../lyrics/LyricLane';
import { resetEngravingsForTest } from './engraving';
import { leadId } from './entries';
import { resetSheetReaderForTest, useSheetReader } from './reader';
import { SheetsPanel } from './SheetsPanel';

const VOX = '11111111-2222-3333-4444-555555555555';

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [],
};

const NOTES: PlayedNote[] = Array.from({ length: 8 }, (_, i) => ({
  id: i,
  startTick: i * 960,
  lenTicks: 960,
  pitch: 62 + (i % 4),
  vel: 90,
  slideTo: null,
  slideMs: null,
}));

const VIEW: LyricView = {
  track: VOX,
  trackName: 'Lead vocal',
  ppq: 960,
  punch: null,
  snapshots: 0,
  lyrics: {
    id: '11111111-8888-7777-6666-555555555555',
    linkedTrackId: VOX,
    name: 'Verse A',
    lines: [{ startTick: 0, endTick: 7680, text: 'Ma-ry had a lit-tle lamb', syllables: [] }],
  },
};

async function settle(): Promise<void> {
  await act(async () => {
    for (let flush = 0; flush < 4; flush += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetSheetsForTest();
  resetSheetReaderForTest();
  resetEngravingsForTest();
  resetPreferencesForTest();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'lyrics_view' ? VIEW : undefined),
  );
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(1000);
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(800);
  act(() => {
    useMixer.setState({ selected: VOX });
  });
});

describe('⛔ the Lyric Lane’s Lead sheet key (TASK-395)', () => {
  it('shows the Sheets panel and opens the reader on the track’s lead sheet', async () => {
    useSheetsData.setState({
      song: { revision: 's1', maps: MAPS },
      tracks: [
        {
          trackId: VOX,
          revision: 'r1',
          sheet: {
            name: 'Lead vocal',
            family: 'keys',
            plays: 'melody',
            strings: 0,
            notes: NOTES,
            fretted: null,
            frets: [],
            strokes: [],
            kit: null,
            symbols: [[0, 'Dm']],
            lyrics: VIEW.lyrics,
          },
          tooMany: null,
        },
      ],
    });
    usePreferences.setState({ panels: { ...usePreferences.getState().panels, sheets: false } });
    render(
      <>
        <LyricLane />
        <SheetsPanel />
      </>,
    );
    await settle();
    const key = screen.getByTestId('lyric-lead-sheet');
    expect(key.getAttribute('aria-label')).toBe('Lead sheet');
    fireEvent.click(key);
    expect(usePreferences.getState().panels.sheets).toBe(true);
    expect(useSheetReader.getState().open).toBe(leadId(VOX));
    const reader = await waitFor(() => screen.getByTestId('sheets-reader-page-0'), {
      timeout: 10_000,
    });
    expect(reader.closest('[data-testid="sheets-reader"]')?.getAttribute('aria-label')).toBe(
      'Lead sheet · Lead vocal',
    );
    // Its own chords over it, said.
    expect(screen.getByTestId('sheets-reader').textContent).toContain("Chords: the track's own");
  });

  it('⛔ says why a track with no notes has no lead sheet', async () => {
    useSheetsData.setState({ song: { revision: 's1', maps: MAPS }, tracks: [] });
    render(
      <>
        <LyricLane />
        <SheetsPanel />
      </>,
    );
    await settle();
    fireEvent.click(screen.getByTestId('lyric-lead-sheet'));
    expect((await screen.findByTestId('sheets-reader-why')).textContent).toBe(
      'This track has no notes to set as a lead sheet. Choose a MIDI track that plays the melody.',
    );
  });
});
