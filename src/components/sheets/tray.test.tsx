/**
 * ⛔⛔ **THE SHEET TRAY, EVERY CONTROL SWEPT TO ITS BACKEND CALL** — Phase M4, TASK-393 (PRD FR-107,
 * § 8.11; the app leg's `@sheets.tray`, `@sheets.drag`).
 *
 * The panel's top band: the full score's chip first (*Drag all* its grip), then a chip per MIDI
 * track that holds notes, in the arrangement's order — each its M and S (the track's own mixer
 * mute and solo), its Lock (the track's lock, TASK-393A), its drag grip (Wavelyne's drag-out,
 * MIDI); the Audio ↔ MIDI slider (TASK-393B); the PDF and Print keys. *Empty:* no MIDI track to
 * engrave. *Error:* a track past the bound names why.
 */
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

const { callBackend, callBackendResult, invoke, pdf } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn((command: string, _args?: Record<string, unknown>) => {
    if (command === 'drag_status') return Promise.resolve({ value: { state: 'ready' } });
    if (command === 'drag_start') return Promise.resolve({ value: 'copied' });
    return Promise.resolve({ value: null });
  }),
  // ⚠ No Rust: `sheets_get` refused, so the store keeps what the test put in it.
  invoke: vi.fn(() => Promise.reject(new Error('no backend'))),
  pdf: {
    exportSheetsPdf: vi.fn(() => Promise.resolve('saved' as const)),
    printSheets: vi.fn(() => Promise.resolve()),
  },
}));

vi.mock('../../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));
vi.mock('../../score/lib/ipc', () => ({ invoke }));
vi.mock('../../pdf/export', () => pdf);

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { PlayedNote } from '../../bindings/score';
import { usePdfJob } from '../../pdf/job';
import type { SongMaps, TrackSheet } from '../../score/lib/bridge-types';
import { resetSheetsForTest, useSheetsData } from '../../sheets/data';
import { resetDragOutForTest, useDragOut } from '../../state/dragout';
import { useArrangement } from '../../state/seam';
import { emptyView } from '../../test/arrangement';
import { resetEngravingsForTest } from './engraving';
import { resetSheetReaderForTest, useSheetReader } from './reader';
import { SheetsPanel } from './SheetsPanel';

const VOX = '11111111-1111-4111-8111-111111111111';
const KEYS = '22222222-2222-4222-8222-222222222222';
const BIG = '33333333-3333-4333-8333-333333333333';

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [],
};

const notes = (count: number): PlayedNote[] =>
  Array.from({ length: count }, (_, i) => ({
    id: i,
    startTick: i * 960,
    lenTicks: 960,
    pitch: 60 + (i % 7),
    vel: 90,
    slideTo: null,
    slideMs: null,
  }));

const sheet = (name: string): TrackSheet => ({
  name,
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes: notes(8),
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols: [],
  lyrics: null,
});

function track(id: string, name: string, more: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id,
    kind: 'midi',
    name,
    color: 0x00c8_5a5a,
    height: 96,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: true,
    clipCount: 1,
    drumKit: false,
    comp: [],
    ...more,
  };
}

const called = (command: string) =>
  callBackendResult.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

/** The project: two tracks with notes, one past the bound. */
function project(locked = false, balance?: number): void {
  useSheetsData.setState({
    song: { revision: 's1', maps: MAPS },
    tracks: [
      { trackId: VOX, revision: 'r1', sheet: sheet('Vox'), tooMany: null },
      { trackId: KEYS, revision: 'r2', sheet: sheet('Keys'), tooMany: null },
      { trackId: BIG, revision: 'r3', sheet: null, tooMany: { notes: 9000, most: 4096 } },
    ],
  });
  useArrangement.setState({
    view: {
      ...emptyView({
        tracks: [
          track(VOX, 'Vox', { locked }),
          track(KEYS, 'Keys', { soloed: true, muted: true }),
          track(BIG, 'Big'),
        ],
      }),
      ...(balance === undefined ? {} : { audioMidiBalance: balance }),
    },
  });
}

beforeEach(() => {
  resetSheetsForTest();
  resetSheetReaderForTest();
  resetEngravingsForTest();
  resetDragOutForTest();
  useDragOut.setState({ supported: true });
  callBackend.mockClear();
  callBackendResult.mockClear();
  pdf.exportSheetsPdf.mockClear();
  pdf.printSheets.mockClear();
  usePdfJob.setState({ busy: null, done: 0, total: 0, said: null });
  // ⚠ jsdom draws nothing: no 2D context, so a drag's picture is `null` (a plain cursor).
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
});

describe('⛔ the tray’s order (TASK-393)', () => {
  it('is the full score first, then each track in the arrangement’s order, numbered as its key', () => {
    project();
    render(<SheetsPanel />);
    const tray = screen.getByTestId('sheets-tray');
    const chips = [...tray.querySelectorAll('[data-testid^="sheets-chip-"]')].map((c) =>
      c.getAttribute('data-testid'),
    );
    expect(chips).toEqual([
      'sheets-chip-score',
      `sheets-chip-${VOX}`,
      `sheets-chip-${KEYS}`,
      `sheets-chip-${BIG}`,
    ]);
    expect(screen.getByTestId('sheets-open-score').textContent).toBe('1Full score');
    expect(screen.getByTestId(`sheets-open-${KEYS}`).textContent).toBe('3Keys');
    expect(useSheetReader.getState().order).toEqual(['score', VOX, KEYS, BIG]);
  });

  it('⛔ names why a track past the bound has no sheet (Error)', () => {
    project();
    render(<SheetsPanel />);
    expect(screen.getByTestId(`sheets-too-many-${BIG}`).textContent).toContain('9000');
    expect(screen.getByTestId(`sheets-chip-${BIG}`).dataset.tooMany).toBe('true');
    expect(screen.getByTestId(`sheets-card-${BIG}`).textContent).toContain('4096');
  });

  it('⛔ says there is no MIDI track to engrave (Empty)', () => {
    useSheetsData.setState({ song: { revision: 's1', maps: MAPS }, tracks: [] });
    render(<SheetsPanel />);
    expect(screen.getByTestId('sheets-empty').textContent).toContain('No MIDI track to engrave');
    expect(screen.queryByTestId('sheets-tray')).toBeNull();
  });
});

describe('⛔ every chip control reaches the backend (TASK-393, @sheets.tray)', () => {
  it('M is the track’s own mixer mute, both ways', () => {
    project();
    render(<SheetsPanel />);
    const vox = screen.getByTestId(`sheets-mute-${VOX}`);
    const keys = screen.getByTestId(`sheets-mute-${KEYS}`);
    expect(vox.getAttribute('aria-pressed')).toBe('false');
    expect(keys.getAttribute('aria-pressed')).toBe('true');
    act(() => {
      fireEvent.click(vox);
      fireEvent.click(keys);
    });
    expect(called('mixer_set_mute')).toEqual([
      { track: VOX, mute: true },
      { track: KEYS, mute: false },
    ]);
  });

  it('S is the track’s own mixer solo — Ctrl-click beside the others', () => {
    project();
    render(<SheetsPanel />);
    expect(screen.getByTestId(`sheets-solo-${KEYS}`).getAttribute('aria-pressed')).toBe('true');
    act(() => {
      fireEvent.click(screen.getByTestId(`sheets-solo-${VOX}`));
      fireEvent.click(screen.getByTestId(`sheets-solo-${VOX}`), { ctrlKey: true });
    });
    expect(called('mixer_press_solo')).toEqual([
      { track: VOX, additive: false },
      { track: VOX, additive: true },
    ]);
  });

  it('⛔ Lock is the track’s lock (TASK-393A), both ways, and shows it', () => {
    project();
    const { unmount } = render(<SheetsPanel />);
    const lock = screen.getByTestId(`sheets-lock-${VOX}`);
    expect(lock.getAttribute('aria-pressed')).toBe('false');
    act(() => {
      fireEvent.click(lock);
    });
    unmount();
    project(true);
    render(<SheetsPanel />);
    expect(screen.getByTestId(`sheets-lock-${VOX}`).getAttribute('aria-pressed')).toBe('true');
    act(() => {
      fireEvent.click(screen.getByTestId(`sheets-lock-${VOX}`));
    });
    expect(called('arrangement_edit')).toEqual([
      { edit: { do: 'setTrackLocked', track: VOX, locked: true } },
      { edit: { do: 'setTrackLocked', track: VOX, locked: false } },
    ]);
  });

  it('⛔ the Audio ↔ MIDI slider moves the project’s balance (TASK-393B), end to end', async () => {
    project(false, 0.4);
    render(<SheetsPanel />);
    const slider = screen.getByTestId<HTMLInputElement>('sheets-balance-slider');
    expect(slider.value).toBe('0.4');
    expect(slider.getAttribute('aria-valuetext')).toBe('Audio 60%, MIDI 100%');
    for (const value of ['-1', '1', '0']) {
      act(() => {
        fireEvent.change(slider, { target: { value } });
      });
      await waitFor(() =>
        expect(called('arrangement_edit').at(-1)).toEqual({
          edit: { do: 'setAudioMidiBalance', balance: Number(value) },
        }),
      );
    }
  });

  it('the name opens its sheet in the reader — again, back to the desk', () => {
    project();
    render(<SheetsPanel />);
    const name = screen.getByTestId(`sheets-open-${KEYS}`);
    fireEvent.click(name);
    expect(useSheetReader.getState().open).toBe(KEYS);
    expect(screen.getByTestId(`sheets-open-${KEYS}`).getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId(`sheets-open-${KEYS}`));
    expect(useSheetReader.getState().open).toBeNull();
    fireEvent.click(screen.getByTestId('sheets-open-score'));
    expect(useSheetReader.getState().open).toBe('score');
  });

  it('⛔ PDF and Print are small icons, named, with their tooltips — no long key (TASK-437I)', () => {
    project();
    render(<SheetsPanel />);
    const pdfKey = screen.getByTestId('sheets-pdf');
    const printKey = screen.getByTestId('sheets-print');
    for (const [key, name] of [
      [pdfKey, 'Export to PDF'],
      [printKey, 'Print every sheet'],
    ] as const) {
      expect(key.className).toBe('wavelyne-kit-cap');
      expect(key.getAttribute('aria-label')).toBe(name);
      expect(key.getAttribute('data-tip')).toBe(name);
      expect(key.hasAttribute('title')).toBe(false);
    }
    // ⛔ The panel is for reading: it keeps no rendered key at all.
    expect(screen.getByTestId('sheets-panel').querySelector('.wavelyne-hard-button')).toBeNull();
    // The chip's M, S and Lock stay the hardware set's LED keys.
    expect(screen.getByTestId(`sheets-mute-${VOX}`).className).toBe('wavelyne-hard-toggle');
  });

  it('the PDF and Print keys call the PDF’s two doors', async () => {
    project();
    render(<SheetsPanel />);
    act(() => {
      fireEvent.click(screen.getByTestId('sheets-pdf'));
    });
    expect(pdf.exportSheetsPdf).toHaveBeenCalledTimes(1);
    act(() => {
      fireEvent.click(screen.getByTestId('sheets-print'));
    });
    expect(pdf.printSheets).toHaveBeenCalledTimes(1);
    // ⛔ What it came to is said once, by the job's own line (`PdfStatus`) — never a second note.
    await Promise.resolve();
    expect(screen.queryByTestId('sheets-pdf-saved')).toBeNull();
  });

  it('⛔ the PDF and Print keys wait while a PDF or a print is being made — the menu’s too', () => {
    project();
    // A print the File menu started: the tray did not press it, the job store says so.
    usePdfJob.setState({ busy: 'print' });
    render(<SheetsPanel />);
    const keys = () =>
      ['sheets-pdf', 'sheets-print'].map((id) => screen.getByTestId<HTMLButtonElement>(id));
    expect(keys().map((key) => key.disabled)).toEqual([true, true]);
    // ⛔ Disabled says why, in its tooltip (THE LAYOUT PASS).
    expect(screen.getByTestId('sheets-pdf').getAttribute('data-tip')).toBe(
      'Export to PDF — Getting the sheets ready to print…',
    );
    act(() => {
      fireEvent.click(screen.getByTestId('sheets-pdf'));
    });
    expect(pdf.exportSheetsPdf).not.toHaveBeenCalled();
    act(() => {
      usePdfJob.setState({ busy: null });
    });
    expect(keys().map((key) => key.disabled)).toEqual([false, false]);
    act(() => {
      usePdfJob.setState({ busy: 'pdf' });
    });
    expect(keys().map((key) => key.disabled)).toEqual([true, true]);
  });
});

describe('⛔ the drag grips: the track’s MIDI out of the window (TASK-393, @sheets.drag)', () => {
  /** Press, travel past the threshold, and hold. */
  function dragFrom(grip: HTMLElement): void {
    act(() => {
      fireEvent.pointerDown(grip, { button: 0, clientX: 10, clientY: 10, pointerId: 1 });
      fireEvent.pointerMove(grip, { clientX: 40, clientY: 10, pointerId: 1 });
    });
  }

  it('a track’s grip drags that track as MIDI', async () => {
    project();
    render(<SheetsPanel />);
    dragFrom(screen.getByTestId(`sheets-grip-${KEYS}`));
    await waitFor(() =>
      expect(called('drag_prepare')).toEqual([{ tracks: [KEYS], whole: false, format: 'midi' }]),
    );
    fireEvent.pointerUp(screen.getByTestId(`sheets-grip-${KEYS}`), { pointerId: 1 });
  });

  it('Drag all drags every sheet’s track as MIDI', async () => {
    project();
    render(<SheetsPanel />);
    dragFrom(screen.getByTestId('sheets-drag-all'));
    await waitFor(() =>
      expect(called('drag_prepare')).toEqual([
        { tracks: [VOX, KEYS], whole: false, format: 'midi' },
      ]),
    );
  });

  it('a click picks the track (green), and a picked grip carries the others with it', async () => {
    project();
    render(<SheetsPanel />);
    const vox = screen.getByTestId(`sheets-grip-${VOX}`);
    fireEvent.click(vox);
    fireEvent.click(screen.getByTestId(`sheets-grip-${KEYS}`));
    expect(vox.getAttribute('aria-pressed')).toBe('true');
    expect(useDragOut.getState().picked).toEqual([VOX, KEYS]);
    dragFrom(vox);
    await waitFor(() =>
      expect(called('drag_prepare')).toEqual([
        { tracks: [VOX, KEYS], whole: false, format: 'midi' },
      ]),
    );
    // Two MIDI files, or one holding both while Ctrl is held: the shell is told the choice.
    await waitFor(() =>
      expect(called('drag_start')).toEqual([
        {
          preview: null,
          told: {
            plain: 'A MIDI file per part (2)',
            stacked: 'One MIDI file holding every part',
          },
        },
      ]),
    );
    fireEvent.pointerUp(vox, { pointerId: 1 });
  });

  it('⛔ counts the MIDI files the drop lands as: a picked audio or empty track adds none', async () => {
    // ⚠ Watched red with the grip's own copy of the gesture, which counted every picked track
    // (three files, so Ctrl offered a choice the drop does not have) — the arrangement's
    // `filesOf` counts what Rust writes: a MIDI track with something on it.
    const AUDIO = '44444444-4444-4444-8444-444444444444';
    const EMPTY = '55555555-5555-4555-8555-555555555555';
    project();
    const view = useArrangement.getState().view!;
    useArrangement.setState({
      view: {
        ...view,
        tracks: [
          ...view.tracks,
          track(AUDIO, 'Take', { kind: 'audio' }),
          track(EMPTY, 'Empty', { clipCount: 0 }),
        ],
      },
    });
    // Picked in the arrangement beside the Vox: neither lands as a MIDI file.
    useDragOut.setState({ picked: [VOX, AUDIO, EMPTY] });
    render(<SheetsPanel />);
    const vox = screen.getByTestId(`sheets-grip-${VOX}`);
    dragFrom(vox);
    await waitFor(() =>
      expect(called('drag_prepare')).toEqual([
        { tracks: [VOX, AUDIO, EMPTY], whole: false, format: 'midi' },
      ]),
    );
    // One MIDI file: Ctrl has nothing to choose between, so the shell is told nothing.
    await waitFor(() => expect(called('drag_start')).toEqual([{ preview: null, told: null }]));
    fireEvent.pointerUp(vox, { pointerId: 1 });
  });

  it('⚠ draws no grip where this build has no drag source', () => {
    project();
    useDragOut.setState({ supported: false });
    render(<SheetsPanel />);
    expect(screen.queryByTestId(`sheets-grip-${VOX}`)).toBeNull();
    expect(screen.queryByTestId('sheets-drag-all')).toBeNull();
  });
});
