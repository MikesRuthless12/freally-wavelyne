/**
 * ⛔ The sheets' data following the project (Phase M4, TASK-391): every MIDI track that holds a
 * note, in the arrangement's order, each its sheet; what the page holds named and never sent
 * again; one `sheets_get` out and at most one owed; asked again when `transport_get` names
 * another arrangement, for as long as a sheet is on screen.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { SheetsAnswer, SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { useScoreTransport } from '../score/state/transport';
import type * as TransportModule from '../score/state/transport';
import {
  absorb,
  questionOf,
  refreshSheets,
  resetSheetsForTest,
  useDeskSheets,
  useSheetsData,
  watchDeskSheet,
  watchSheets,
} from './data';

const ipc = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('../score/lib/ipc', () => ipc);
/** The feeds of the transport into the one clock, as they start and stop. */
const feeds = vi.hoisted(() => ({ started: 0, stopped: 0 }));
vi.mock('../score/state/transport', async (importOriginal) => ({
  ...(await importOriginal<typeof TransportModule>()),
  followTransport: () => {
    feeds.started += 1;
    return () => {
      feeds.stopped += 1;
    };
  },
}));
vi.mock('../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  hasBackend: () => false,
  callBackend: () => Promise.resolve(undefined),
}));

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [],
};

const sheet = (name: string): TrackSheet => ({
  name,
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes: [{ id: 0, startTick: 0, lenTicks: 960, pitch: 60, vel: 90, slideTo: null, slideMs: null }],
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
});

const answer = (
  tracks: SheetsAnswer['tracks'],
  maps: SongMaps | null = MAPS,
  revision = 's1',
  stamp = 'p1',
): SheetsAnswer => ({ song: { revision, maps }, tracks, stamp });

const asked = (): unknown[] =>
  (ipc.invoke.mock.calls as [string, unknown][])
    .filter(([c]) => c === 'sheets_get')
    .map(([, q]) => q);

beforeEach(() => {
  resetSheetsForTest();
  ipc.invoke.mockReset();
  feeds.started = 0;
  feeds.stopped = 0;
});
afterEach(() => vi.useRealTimers());

describe('the sheets’ data (TASK-391)', () => {
  it('keeps what the page holds when it is named, takes what is new, in the answer’s order', () => {
    const held = absorb(
      { song: null, tracks: [] },
      answer([
        { trackId: 'a', revision: '1', sheet: sheet('A') },
        { trackId: 'b', revision: '1', sheet: sheet('B') },
      ]),
    );
    expect(held.tracks.map((t) => t.sheet?.name)).toEqual(['A', 'B']);
    const kept = held.tracks[1];
    const next = absorb(
      held,
      answer(
        [
          { trackId: 'b', revision: '1', sheet: null },
          { trackId: 'c', revision: '1', sheet: sheet('C') },
          { trackId: 'w', revision: '9', sheet: null, tooMany: { notes: 5000, most: 4096 } },
        ],
        null,
      ),
    );
    // ⛔ b by name — the very object held; a gone (it holds no note now); c new; w past the bound.
    expect(next.tracks.map((t) => t.trackId)).toEqual(['b', 'c', 'w']);
    expect(next.tracks[0]).toBe(kept);
    expect(next.tracks[2]!.tooMany).toEqual({ notes: 5000, most: 4096 });
    expect(next.song).toBe(held.song);
  });

  it('names what it holds when it asks', () => {
    expect(questionOf({ song: null, tracks: [] })).toEqual({ known: {} });
    const held = absorb(
      { song: null, tracks: [] },
      answer([{ trackId: 'a', revision: '7', sheet: sheet('A') }]),
    );
    expect(questionOf(held)).toEqual({ known: { a: '7' }, songKnown: 's1', stampKnown: 'p1' });
  });

  it('⛔ sends the answer’s stamp back, and keeps every track an unchanged project names (EFF#1)', async () => {
    ipc.invoke.mockResolvedValueOnce(
      answer([
        { trackId: 'a', revision: '1', sheet: sheet('A') },
        { trackId: 'w', revision: '9', sheet: null, tooMany: { notes: 5000, most: 4096 } },
      ]),
    );
    await refreshSheets();
    const held = useSheetsData.getState().tracks;
    // Nothing changed since: the bridge names each known track only, no note read.
    ipc.invoke.mockResolvedValueOnce(
      answer(
        [
          { trackId: 'a', revision: '1', sheet: null },
          { trackId: 'w', revision: '9', sheet: null },
        ],
        null,
      ),
    );
    await refreshSheets();
    expect(asked()[1]).toEqual({ known: { a: '1', w: '9' }, songKnown: 's1', stampKnown: 'p1' });
    // ⛔ Kept as held — the sheet, and the bound's word (named only is not past the bound).
    expect(useSheetsData.getState().tracks).toEqual(held);
    expect(useSheetsData.getState().tracks[0]).toBe(held[0]);
    expect(useSheetsData.getState().tracks[1]!.tooMany).toEqual({ notes: 5000, most: 4096 });
    expect(ipc.invoke).toHaveBeenCalledTimes(2);
  });

  it('asks once at a time, and once more for what changed while it was out', async () => {
    let release: (value: SheetsAnswer) => void = () => undefined;
    ipc.invoke.mockImplementation(
      () => new Promise<SheetsAnswer>((resolve) => (release = resolve)),
    );
    const first = refreshSheets();
    void refreshSheets();
    void refreshSheets();
    expect(ipc.invoke).toHaveBeenCalledTimes(1);
    release(answer([{ trackId: 'a', revision: '1', sheet: sheet('A') }]));
    await vi.waitFor(() => expect(ipc.invoke).toHaveBeenCalledTimes(2));
    expect(ipc.invoke.mock.calls[1]).toEqual([
      'sheets_get',
      { known: { a: '1' }, songKnown: 's1', stampKnown: 'p1' },
    ]);
    release(answer([{ trackId: 'a', revision: '1', sheet: null }], null));
    await first;
    expect(useSheetsData.getState().tracks.map((t) => t.sheet?.name)).toEqual(['A']);
  });

  it('keeps what it had when nothing answers (a browser render)', async () => {
    useSheetsData.setState(
      absorb(
        { song: null, tracks: [] },
        answer([{ trackId: 'a', revision: '1', sheet: sheet('A') }]),
      ),
    );
    ipc.invoke.mockRejectedValue(new Error('bridge.unavailable'));
    await refreshSheets();
    expect(useSheetsData.getState().tracks).toHaveLength(1);
  });

  it('follows the project while watched: a new arrangement, a new question', async () => {
    ipc.invoke.mockImplementation((command: string) =>
      Promise.resolve(command === 'sheets_get' ? answer([]) : null),
    );
    const stop = watchSheets();
    await vi.waitFor(() =>
      expect(ipc.invoke.mock.calls.filter(([c]) => c === 'sheets_get')).toHaveLength(1),
    );
    const state = (arrangementId: string) => ({
      state: { playing: false, tick: 0, bpm: 120, loopStart: 0, loopTicks: 0, arrangementId },
    });
    useScoreTransport.setState(state('1'));
    await vi.waitFor(() =>
      expect(ipc.invoke.mock.calls.filter(([c]) => c === 'sheets_get')).toHaveLength(2),
    );
    stop();
    useScoreTransport.setState(state('2'));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(ipc.invoke.mock.calls.filter(([c]) => c === 'sheets_get')).toHaveLength(2);
  });

  it('⛔ asks for the stage’s desk its own track alone, into its own slot (ALT#6, EFF#2)', async () => {
    ipc.invoke.mockImplementation((_: string, question: { trackIds?: string[] }) =>
      Promise.resolve(
        answer(
          (question.trackIds ?? ['a', 'b']).map((id) => ({
            trackId: id,
            revision: '1',
            sheet: sheet(id.toUpperCase()),
          })),
        ),
      ),
    );
    const stop = watchDeskSheet('b');
    await vi.waitFor(() => expect(useDeskSheets.getState().tracks).toHaveLength(1));
    expect(asked()).toEqual([{ known: {}, trackIds: ['b'] }]);
    expect(useDeskSheets.getState().tracks[0]!.sheet?.name).toBe('B');
    expect(useDeskSheets.getState().song?.maps).toEqual(MAPS);
    // ⛔ The panel's slot is not the desk's: nothing asked for it, nothing put in it.
    expect(useSheetsData.getState().tracks).toEqual([]);
    stop();
    // Another track: asked for under its own id; the one before let go as the answer lands.
    const next = watchDeskSheet('c');
    await vi.waitFor(() => expect(useDeskSheets.getState().tracks[0]?.trackId).toBe('c'));
    expect(asked()[1]).toEqual({
      known: { b: '1' },
      songKnown: 's1',
      stampKnown: 'p1',
      trackIds: ['c'],
    });
    expect(useDeskSheets.getState().tracks.map((t) => t.trackId)).toEqual(['c']);
    next();
  });

  it('⛔ drops a desk answer for the track it no longer follows', async () => {
    let release: (value: SheetsAnswer) => void = () => undefined;
    ipc.invoke.mockImplementationOnce(
      () => new Promise<SheetsAnswer>((resolve) => (release = resolve)),
    );
    ipc.invoke.mockResolvedValue(answer([{ trackId: 'c', revision: '1', sheet: sheet('C') }]));
    const stop = watchDeskSheet('b');
    stop();
    const next = watchDeskSheet('c');
    release(answer([{ trackId: 'b', revision: '1', sheet: sheet('B') }]));
    await vi.waitFor(() => expect(useDeskSheets.getState().tracks[0]?.trackId).toBe('c'));
    expect(useDeskSheets.getState().tracks.map((t) => t.trackId)).toEqual(['c']);
    next();
  });

  it('⛔ feeds the one clock once, however many watch (EFF#2)', () => {
    ipc.invoke.mockResolvedValue(answer([]));
    const panel = watchSheets();
    const desk = watchDeskSheet('a');
    expect(feeds.started).toBe(1);
    panel();
    expect(feeds.stopped).toBe(0);
    desk();
    expect(feeds.stopped).toBe(1);
  });
});
