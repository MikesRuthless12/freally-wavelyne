/**
 * ⛔⛔ **THE STAGE'S MUSIC DESK STANDS THE FOLLOWED TRACK'S SHEET** — Phase M4, TASK-391
 * (`LEFT-FOR-M4.md` step 2; the owner, 2026-11-02: *the stage's music desk shows the same sheets*).
 *
 * `StageView` hands the stage a sheet builder (`Stage.setSheetBuilder`) for the song it plays —
 * engraved behind the engraver's own door, in the song's maps, with the track's words — and the
 * page-turn pace (`Stage.setPageTurn`): 400 ms a half at the normal pace, a cut at Reduce. The
 * builder's sheet lights exactly the notes the stage plays: its heads are the song's note ids.
 */

import { render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';
import PASSAGES from '../../crates/wavelyne-score/tests/page/ipc-fixtures.json';
import type { SongMaps } from '../score/lib/bridge-types';
import { scoreClock } from '../score/state/transport';
import { resetSheetsForTest, useDeskSheets } from '../sheets/data';
import type { SheetView } from '../sheets/highlight';
import { resetPreferencesForTest } from '../state/preferences';
import type { StageInput, StageSong } from './input';
import { calls, fakeModule, told, webgl2 } from './test/fakeStage';
import { resetViewsForTest } from './views';

import { StageView } from './StageView';

const door = vi.hoisted(() => ({ loadStage: vi.fn() }));
vi.mock('./open', () => door);
const backend = vi.hoisted(() => ({
  callBackend: vi.fn((): Promise<unknown> => Promise.resolve(undefined)),
}));
vi.mock('../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  hasBackend: () => false,
  callBackend: backend.callBackend,
}));
vi.mock('../lib/paints3d', () => ({ paints3d: () => true }));
const motion = vi.hoisted(() => ({ reduced: false }));
vi.mock('../state/motion', () => ({ useReducedMotion: () => motion.reduced }));

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Desk Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [{ tick: 0, name: 'Verse', color: 0 }],
};

/** The scale passage: one part of notes, a keyboard's plan. */
const song = () => structuredClone(PASSAGES.find((p) => p.id === 'scale')!) as unknown as StageSong;

beforeEach(() => {
  told.length = 0;
  motion.reduced = false;
  resetViewsForTest();
  resetSheetsForTest();
  resetPreferencesForTest();
  door.loadStage.mockReset();
  backend.callBackend.mockReset();
  backend.callBackend.mockResolvedValue(undefined);
  document.documentElement.style.setProperty('--color-bg', 'rgb(9, 12, 9)');
});

afterEach(() => {
  vi.restoreAllMocks();
  document.documentElement.style.removeProperty('--color-bg');
});

describe('⛔⛔ the music desk (TASK-391)', () => {
  it('stands the followed track’s sheet, its heads the notes the stage plays, and turns at the motion’s pace', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    const played = song();
    useDeskSheets.setState({ song: { revision: '1', maps: MAPS }, tracks: [] });
    const input: StageInput = { song: played, instrument: { kind: 'piano', piano: 'grand' } };
    const { rerender } = render(<StageView input={input} track="Keys" trackId="t1" />);
    await waitFor(
      () =>
        expect(calls('setSheetBuilder').some(([build]) => typeof build === 'function')).toBe(true),
      { timeout: 15_000 },
    );
    expect(calls('setPageTurn').at(-1)).toEqual([400]);
    const [build, key] = calls('setSheetBuilder')
      .filter(([made]) => typeof made === 'function')
      .at(-1)!;
    expect(typeof key).toBe('string');
    const sheets = (build as (height: number) => Map<string, SheetView>)(1024);
    expect([...sheets.keys()]).toEqual([played.arrangement.parts[0]!.kind]);
    const view = [...sheets.values()][0]!;
    for (const note of played.arrangement.parts[0]!.notes)
      expect(view.engraved.heads.get(note.id), `${note.id}`).toBeDefined();
    // ⛔ What the stage plays at a tick is what the sheet lights.
    const first = played.arrangement.parts[0]!.notes[0]!;
    view.draw(first.startTick, new Set([first.id]));
    expect(view.highlighted()).toEqual([first.id]);
    // Reduce: the page cuts.
    motion.reduced = true;
    rerender(<StageView input={input} track="Keys" trackId="t1" />);
    await waitFor(() => expect(calls('setPageTurn').at(-1)).toEqual([0]));
  }, 30_000);

  it('stands no sheet with no song, or no maps yet', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(
      <StageView
        input={{ song: null, instrument: { kind: 'piano', piano: 'grand' } }}
        trackId="t1"
      />,
    );
    await waitFor(() => expect(calls('setSheetBuilder').length).toBeGreaterThan(0));
    expect(calls('setSheetBuilder').every(([build]) => build === null)).toBe(true);
  });

  it('⛔ engraves a new song at an idle moment with the song still, the old sheet standing till then — a fader none (EFF#4, EFF#17)', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    const played = song();
    useDeskSheets.setState({ song: { revision: '1', maps: MAPS }, tracks: [] });
    const input: StageInput = { song: played, instrument: { kind: 'piano', piano: 'grand' } };
    const builders = () =>
      calls('setSheetBuilder').filter(([build]) => typeof build === 'function');
    const at = (playing: boolean) =>
      scoreClock.report({ playing, tick: 0, bpm: 120, loopTicks: 0 }, performance.now());
    const { rerender } = render(<StageView input={input} track="Keys" trackId="t1" />);
    await waitFor(() => expect(builders()).toHaveLength(1), { timeout: 15_000 });
    try {
      // A fader: the same song answered again — nothing engraved, nothing handed.
      rerender(
        <StageView input={{ ...input, song: structuredClone(played) }} track="Keys" trackId="t1" />,
      );
      await new Promise((resolve) => setTimeout(resolve, 50));
      expect(builders()).toHaveLength(1);
      // An edit while the song plays: the old sheet stands until it stops.
      at(true);
      const edited = structuredClone(played);
      edited.arrangement.id = `${played.arrangement.id}-edited`;
      edited.arrangement.parts[0]!.notes[0]!.pitch += 1;
      rerender(<StageView input={{ ...input, song: edited }} track="Keys" trackId="t1" />);
      await new Promise((resolve) => setTimeout(resolve, 800));
      expect(builders()).toHaveLength(1);
      at(false);
      await waitFor(() => expect(builders()).toHaveLength(2), { timeout: 5_000 });
      expect(builders()[1]![1]).not.toBe(builders()[0]![1]);
    } finally {
      at(false);
    }
  }, 30_000);
});
