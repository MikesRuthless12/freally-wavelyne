/**
 * ⛔⛔ **THE READER** — Phase M4, TASK-394 (PRD FR-108; the app leg's `@sheets.reader`,
 * `@sheets.page-turns`, `@sheets.highlights`, `@sheets.navigator`), and TASK-395's lead sheet.
 *
 * On the real engraver (`loadSheets`, VexFlow in jsdom: the pages blank, the map the map):
 *
 * - **the keys**: 1–9 open the tray's first nine sheets, the full score first, only while the
 *   Sheets panel shows; the same number again, or Esc, goes back;
 * - ⛔ **the note lit at a tick is the one sounding** — the stage's rule, the mixer's ear — and a
 *   full score lights each track's own note, never another's with the same id;
 * - **the pages turn by themselves while the song plays**: the reader moves to the playhead's page;
 * - **the section navigator**: the rehearsal marks as buttons, each moving the playhead there;
 * - **the lead sheet**: the Lyric Lane's key opens the panel and the reader on it, and a track
 *   with no notes says why.
 */
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type * as NotesBridge from '../../lib/notesBridge';

const { callBackend, callBackendResult, invoke } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({ value: null }),
  ),
  invoke: vi.fn(() => Promise.reject(new Error('no backend'))),
}));

vi.mock('../../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));
vi.mock('../../score/lib/ipc', () => ({ invoke }));
// ⛔⛔ Step 4: what the engine says it is playing (`meter://localhost/notes`), set by each test.
const engine = vi.hoisted(() => ({
  says: { playing: new Set<number>(), rings: [] as { started: number; last: number }[] },
}));
vi.mock('../../lib/notesBridge', async (importOriginal) => ({
  ...(await importOriginal<typeof NotesBridge>()),
  readHeard: () => Promise.resolve(engine.says),
}));

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { PlayedNote } from '../../bindings/score';
import { useShortcuts } from '../../lib/useShortcuts';
import type { SongMaps, TrackSheet } from '../../score/lib/bridge-types';
import { scoreClock } from '../../score/state/transport';
import { resetSheetsForTest, useSheetsData } from '../../sheets/data';
import { SheetView } from '../../sheets/highlight';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { useMixer } from '../../state/seam';
import { resetEngravingsForTest } from './engraving';
import { openLeadSheet, resetSheetReaderForTest, useSheetReader } from './reader';
import { SheetsPanel } from './SheetsPanel';

const VOX = '11111111-1111-4111-8111-111111111111';
const BASS = '22222222-2222-4222-8222-222222222222';
const AUDIO = '33333333-3333-4333-8333-333333333333';

const BAR = 3840;

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [
    { tick: 0, name: 'Intro' },
    { tick: 4 * BAR, name: 'Verse' },
  ] as SongMaps['markers'],
};

const note = (id: number, startTick: number, lenTicks: number, pitch: number): PlayedNote => ({
  id,
  startTick,
  lenTicks,
  pitch,
  vel: 90,
  slideTo: null,
  slideMs: null,
});

/** A melody of eight bars: quarters, a held half over them, a chord. */
const MELODY = [
  ...Array.from({ length: 32 }, (_, i) => note(i, i * 960, 960, 64 + (i % 5))),
  note(32, 1920, 1920, 72),
  note(33, 5 * BAR, 960, 76),
];
/** A bass a bar a note — its ids from 0 too, as `sheets_get` numbers every track's. */
const BASS_NOTES = Array.from({ length: 8 }, (_, i) => note(i, i * BAR, BAR, 40 + (i % 3)));

/** The tag the engine plays a track's note under, in the test: each track its own thousand. */
const tagOf = (base: number, id: number) => base + id + 1;
const VOX_TAGS = 0;
const BASS_TAGS = 1000;

const sheet = (
  name: string,
  notes: PlayedNote[],
  more: Partial<TrackSheet> = {},
  base = VOX_TAGS,
): TrackSheet => ({
  name,
  tags: notes.map((n) => [n.startTick, n.pitch, tagOf(base, n.id)] as [number, number, number]),
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes,
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
  ...more,
});

function project(vox: PlayedNote[] = MELODY): void {
  useSheetsData.setState({
    song: { revision: 's1', maps: MAPS },
    tracks: [
      { trackId: VOX, revision: 'r1', sheet: sheet('Vox', vox), tooMany: null },
      {
        trackId: BASS,
        revision: 'r2',
        sheet: sheet('Bass', BASS_NOTES, { plays: 'bass', symbols: [[0, 'C']] }, BASS_TAGS),
        tooMany: null,
      },
    ],
  });
}

/** The mixer's ear: which tracks it hears (`ChannelStrip.audible`). */
function hearing(heard: Record<string, boolean>): void {
  useMixer.setState({
    loaded: true,
    strips: Object.entries(heard).map(
      ([trackId, audible]) => ({ trackId, audible }) as unknown as ChannelStrip,
    ),
  });
}

/** Where the reader scrolled to. */
const scrolled = vi.fn();

/** The frames the reader asked for, run by hand. */
let frames: FrameRequestCallback[] = [];
const frame = () => {
  const due = frames;
  frames = [];
  act(() => {
    for (const run of due) run(performance.now());
  });
};

/** The panel, the app's one dispatcher, and somewhere else the focus can be. */
function Window() {
  useShortcuts(true);
  return (
    <>
      <button type="button" data-testid="elsewhere">
        elsewhere
      </button>
      <SheetsPanel />
    </>
  );
}

const sheetsShown = (shown: boolean) =>
  usePreferences.setState({ panels: { ...usePreferences.getState().panels, sheets: shown } });

const press = (key: string, target: Element = screen.getByTestId('elsewhere')) =>
  fireEvent.keyDown(target, { key, code: /^[0-9]$/.test(key) ? `Digit${key}` : key });

/** The reader on its sheet, engraved and laid out. */
async function reading(): Promise<HTMLElement> {
  await waitFor(() => expect(screen.getByTestId('sheets-reader-page-0')).toBeTruthy(), {
    timeout: 10_000,
  });
  frame();
  frame();
  return screen.getByTestId('sheets-reader');
}

/**
 * ⛔⛔ **The engine says it is playing `tags`** (and each ring started `rings`), while the song
 * plays: the reader asks, the answer arrives, and the next frame draws it.
 */
async function playing(tags: number[], rings: { started: number; last: number }[] = []) {
  engine.says = { playing: new Set(tags), rings };
  scoreClock.report({ playing: true, tick: 0, bpm: 120, loopTicks: 0 }, performance.now());
  frame();
  await act(async () => {
    await new Promise((done) => setTimeout(done, 0));
  });
  frame();
}

const lit = (reader: HTMLElement) =>
  (reader.dataset.lit ?? '')
    .split(',')
    .filter((id) => id !== '')
    .map(Number);

beforeEach(() => {
  resetSheetsForTest();
  resetSheetReaderForTest();
  resetEngravingsForTest();
  resetPreferencesForTest();
  callBackend.mockClear();
  callBackendResult.mockClear();
  useMixer.setState({ strips: [], loaded: false });
  frames = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
    frames.push(run);
    return frames.length;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
  // ⚠ jsdom has no layout and no 2D context: the reader is given a size, the pages stay blank.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(1000);
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(800);
  // ⚠ jsdom scrolls nothing: the reader's turns are recorded instead.
  HTMLElement.prototype.scrollTo = scrolled;
  scrolled.mockClear();
  scoreClock.jumpTo(0, performance.now());
  scoreClock.report({ playing: false, tick: 0, bpm: 120, loopTicks: 0 }, performance.now());
  engine.says = { playing: new Set(), rings: [] };
});

afterEach(() => {
  vi.restoreAllMocks();
  delete (HTMLElement.prototype as Partial<HTMLElement>).scrollTo;
});

describe('⛔ the reader’s keys: 1–9 and Esc, while the Sheets panel shows (TASK-394)', () => {
  it('opens the tray’s sheets by number, the full score first — the same number again goes back', () => {
    project();
    sheetsShown(true);
    render(<Window />);
    press('1');
    expect(useSheetReader.getState().open).toBe('score');
    press('3');
    expect(useSheetReader.getState().open).toBe(BASS);
    press('3');
    expect(useSheetReader.getState().open).toBeNull();
    // ⚠ A number the tray has no sheet for is left alone.
    press('7');
    expect(useSheetReader.getState().open).toBeNull();
  });

  it('⛔ does nothing while the Sheets panel is hidden', () => {
    project();
    sheetsShown(false);
    render(<Window />);
    press('2');
    expect(useSheetReader.getState().open).toBeNull();
  });

  it('⛔ Esc goes back to the desk from the reader, which holds the focus', async () => {
    project();
    sheetsShown(true);
    render(<Window />);
    press('2');
    const reader = await reading();
    expect(document.activeElement).toBe(reader);
    press('Escape', reader);
    expect(useSheetReader.getState().open).toBeNull();
    expect(screen.getByTestId('sheets-desk')).toBeTruthy();
  });

  it('a desk card opens its sheet, and the back key returns', async () => {
    project();
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-card-${VOX}`));
    await reading();
    fireEvent.click(screen.getByTestId('sheets-reader-back'));
    expect(useSheetReader.getState().open).toBeNull();
  });
});

describe('⛔⛔ the notes underlined are the ones the engine plays (step 4, @sheets.highlights)', () => {
  // ⛔ The owner's "Follow the played notes" and "Underline the note" (2026-12-06; Avid US
  // 7,790,975 B2): the reader holds no clock — it underlines what the engine says it is playing.
  it('underlines exactly the notes the engine says it is playing on a track’s sheet', async () => {
    project();
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    const reader = await reading();
    for (const ids of [[0], [2, 32], [5], [33], []]) {
      await playing(ids.map((id) => tagOf(VOX_TAGS, id)));
      expect(lit(reader), `playing ${ids.join(',')}`).toEqual(ids);
    }
  });

  it('⛔ a playhead alone underlines nothing: no tick is ever looked up', async () => {
    // ⚠ Watched red on the old reader, which lit the notes under the clock's tick.
    project();
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    const reader = await reading();
    scoreClock.jumpTo(1920, performance.now());
    await playing([]);
    expect(lit(reader)).toEqual([]);
  });

  it('underlines nothing of a track the mixer does not hear', async () => {
    project();
    hearing({ [VOX]: false, [BASS]: true });
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    const reader = await reading();
    await playing([tagOf(VOX_TAGS, 2), tagOf(VOX_TAGS, 32)]);
    expect(lit(reader)).toEqual([]);
  });

  it('⛔ underlines each track’s own note on the full score — never another’s with the same id', async () => {
    project();
    hearing({ [VOX]: true, [BASS]: true });
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId('sheets-open-score'));
    const reader = await reading();
    // The bass's note 1 is the score's 35: the melody's ids 0–33 come first.
    await playing([tagOf(BASS_TAGS, 1)]);
    expect(lit(reader)).toEqual([MELODY.length + 1]);
    await playing([tagOf(VOX_TAGS, 1)]);
    expect(lit(reader)).toEqual([1]);
  });
});

describe('⛔ the reader rests while nothing moves (EFF#3)', () => {
  it('draws nothing again while the engine says the same and the mixer hears the same', async () => {
    project();
    hearing({ [VOX]: true, [BASS]: true });
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    const reader = await reading();
    await playing([tagOf(VOX_TAGS, 2)]);
    expect(lit(reader)).toEqual([2]);
    // Stopped: nothing sounds, and nothing is asked.
    scoreClock.report({ playing: false, tick: 0, bpm: 120, loopTicks: 0 }, performance.now());
    frame();
    expect(lit(reader)).toEqual([]);
    const draw = vi.spyOn(SheetView.prototype, 'draw');
    frame();
    frame();
    expect(draw).not.toHaveBeenCalled();
    // ⚠ A fader moving is a new strip list with the same ear: still nothing to draw.
    hearing({ [VOX]: true, [BASS]: true });
    frame();
    expect(draw).not.toHaveBeenCalled();
    // The ear changing is news.
    hearing({ [VOX]: false, [BASS]: true });
    frame();
    expect(draw).toHaveBeenCalled();
    // And so is a new reading from the engine.
    hearing({ [VOX]: true, [BASS]: true });
    draw.mockClear();
    await playing([tagOf(VOX_TAGS, 3), tagOf(VOX_TAGS, 32)]);
    expect(draw).toHaveBeenCalled();
    expect(lit(reader)).toEqual([3, 32]);
  });
});

describe('⛔ the pages turn by themselves while the song plays (step 4, @sheets.page-turns)', () => {
  it('stands at the page of the last note the engine started', async () => {
    // Forty-eight bars of eighths: pages enough to turn.
    const long = Array.from({ length: 48 * 8 }, (_, i) => note(i, i * 480, 480, 60 + (i % 12)));
    project(long);
    // ⚠ jsdom lays nothing out: each page a page lower than the last.
    vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (
      this: HTMLElement,
    ) {
      return Number(this.dataset.page ?? 0) * 1400;
    });
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    const reader = await reading();
    const pages = screen.getAllByTestId(/^sheets-reader-page-\d+$/).length;
    expect(pages, 'the sheet runs to more than one page').toBeGreaterThan(1);
    expect(reader.dataset.page).toBe('0');
    // ⚠ The first reading is where the counts stand; then the engine starts notes.
    await playing([], [{ started: 0, last: 0 }]);
    await playing([tagOf(VOX_TAGS, 0)], [{ started: 1, last: tagOf(VOX_TAGS, 0) }]);
    expect(reader.dataset.page).toBe('0');
    const far = long.length - 1;
    await playing([tagOf(VOX_TAGS, far)], [{ started: 2, last: tagOf(VOX_TAGS, far) }]);
    expect(Number(reader.dataset.page)).toBe(pages - 1);
    expect(screen.getByTestId('sheets-reader-page').textContent).toBe(`Page ${pages} of ${pages}`);
    expect(scrolled).toHaveBeenCalled();
    const last = scrolled.mock.calls.at(-1)![0] as { top: number };
    expect(last.top).toBeGreaterThan((pages - 1) * 1400 - 800);
  });
});

describe('⛔ the section navigator (TASK-394, @sheets.navigator)', () => {
  // ⛔ THE LAYOUT PASS (TASK-437I): the marks were a row of keys; they are ONE icon that opens
  // its menu of every section (an action each: the playhead goes there), and the section the
  // playhead is in is said beside it — not a key lit among keys.
  it('lists the rehearsal marks in a menu, and moves the playhead to the one chosen', async () => {
    project();
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    await reading();
    const nav = screen.getByRole('navigation', { name: 'Sections' });
    const opener = screen.getByTestId('sheets-section');
    expect(nav.contains(opener)).toBe(true);
    expect(opener.className).toBe('wavelyne-kit-cap');
    expect(opener.getAttribute('aria-haspopup')).toBe('menu');
    expect(opener.getAttribute('aria-label')).toBe('Go to a section');
    act(() => {
      fireEvent.click(opener);
    });
    // Each mark, and the bar it begins on (what the old key's tooltip said).
    const marks = screen.getAllByRole('menuitem').map((item) => item.textContent);
    expect(marks).toEqual(['IntroBar 1', 'VerseBar 5']);
    act(() => {
      fireEvent.click(screen.getByTestId('sheets-section-1'));
    });
    // ⛔ The transport goes there (in subticks), and the reader draws it at once.
    expect(callBackend).toHaveBeenCalledWith('transport_locate', { subticks: 4 * BAR * 65536 });
    expect(Math.round(scoreClock.tick(performance.now()))).toBe(4 * BAR);
    frame();
    expect(screen.getByTestId('sheets-section-now').textContent).toBe('Verse');
    // ⛔ The section the playhead is already in can be chosen again: back to its start.
    act(() => {
      fireEvent.click(opener);
    });
    act(() => {
      fireEvent.click(screen.getByTestId('sheets-section-1'));
    });
    expect(
      callBackend.mock.calls.filter(([command]) => command === 'transport_locate'),
    ).toHaveLength(2);
  });

  it('⛔ the reader’s bar keeps no long key: back and the sections are icons', async () => {
    project();
    render(<SheetsPanel />);
    fireEvent.click(screen.getByTestId(`sheets-open-${VOX}`));
    const reader = await reading();
    const back = screen.getByTestId('sheets-reader-back');
    expect(back.className).toBe('wavelyne-kit-cap');
    expect(back.getAttribute('aria-label')).toBe('Back to every sheet (Esc)');
    expect(back.getAttribute('data-tip')).toBe('Back to every sheet (Esc)');
    expect(back.hasAttribute('title')).toBe(false);
    expect(reader.querySelector('.wavelyne-hard-button')).toBeNull();
    expect(screen.getByTestId('sheets-reader-page').textContent).toMatch(/^Page 1 of \d+$/);
  });
});

describe('⛔ the lead sheet (TASK-395, @lyrics.lead-sheet)', () => {
  it('opens the panel and the reader on the track’s lead sheet, the chords said', async () => {
    project();
    sheetsShown(false);
    render(<SheetsPanel />);
    act(() => {
      openLeadSheet(VOX);
    });
    expect(usePreferences.getState().panels.sheets).toBe(true);
    const reader = await reading();
    expect(reader.getAttribute('aria-label')).toBe('Lead sheet · Vox');
    // The melody strikes no chords: the bass's, named.
    expect(reader.textContent).toContain('Chords from Bass');
    await playing([tagOf(VOX_TAGS, 2)]);
    expect(lit(reader)).toEqual([2]);
  });

  it('⛔ says why a track with no notes has no lead sheet', async () => {
    project();
    render(<SheetsPanel />);
    act(() => {
      openLeadSheet(AUDIO);
    });
    expect((await screen.findByTestId('sheets-reader-why')).textContent).toContain('no notes');
  });
});
