/**
 * ⛔ The stage's view (TASK-371): it says why when this window has no WebGL2, and then never
 * fetches three at all (Handscore's FR-045, its `shell.spec.ts` case carried as a unit test);
 * otherwise it loads the stage only as it mounts, starts it on Wavelyne's one clock, lights it
 * by the worn theme, stands what it is told, and lets it go when it unmounts.
 *
 * ⚠ **In WebView2** — Windows' engine, which draws in 3D — throughout: the WebKit cases, where the
 * stage stands still, are `webkit.test.tsx`'s (TASK-385).
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';
import GENERATIONS from '../score/test/ipc-generations.json';
import { scoreClock } from '../score/state/transport';
import { resetPreferencesForTest, usePreferences } from '../state/preferences';
import type { StageInput } from './input';
import { useLiveStage } from './live';
import { fakeModule, standHands, told, webgl2 } from './test/fakeStage';
import {
  setFingerNumbers,
  setFretWire,
  setKeyLabels,
  setLeftHanded,
  setQuality,
  setSkinTone,
} from './settings';
import { resetViewsForTest, setView } from './views';
import { LOAD_STEPS, StageView } from './StageView';

/** The stage's door, watched: the module it hands over is a stage that keeps what it is told. */
const door = vi.hoisted(() => ({ loadStage: vi.fn() }));
vi.mock('./open', () => door);
/** The app's commands (`note_play`, `keys_held`, `midi_input_wheels`), watched. */
const backend = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(undefined),
  ),
}));
vi.mock('../lib/backend', () => backend);
/** ⚠ WebView2: an engine that draws in 3D (jsdom names itself WebKit, `lib/paints3d.ts`). */
vi.mock('../lib/paints3d', () => ({ paints3d: () => true }));

beforeEach(() => {
  told.length = 0;
  resetViewsForTest();
  useLiveStage.setState({ stage: null });
  door.loadStage.mockReset();
  backend.callBackend.mockReset();
  backend.callBackend.mockResolvedValue(undefined);
  resetPreferencesForTest();
  delete document.documentElement.dataset.theme;
  // The kit's ground, which the app's stylesheets give `<html>` (not loaded here).
  document.documentElement.style.setProperty('--color-bg', 'rgb(9, 12, 9)');
});

afterEach(() => {
  vi.restoreAllMocks();
  document.documentElement.style.removeProperty('--color-bg');
});

describe('a window without WebGL2 (FR-045)', () => {
  it('says so instead of a blank stage, and never fetches three', () => {
    webgl2(false);
    render(<StageView />);
    const fallback = screen.getByTestId('stage-fallback');
    expect(fallback).toBeVisible();
    expect(fallback).toHaveAttribute('role', 'status');
    expect(fallback).toHaveTextContent('WebGL 2');
    expect(screen.queryByTestId('stage-canvas')).toBeNull();
    expect(screen.getByTestId('stage')).toHaveAccessibleName('Stage');
    // ⛔ Nothing to draw with, so nothing loaded: the stage's chunk is never asked for.
    expect(door.loadStage).not.toHaveBeenCalled();
  });

  it('says so too when the probe said yes and the stage still could not make its context', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule(true));
    vi.spyOn(console, 'error').mockImplementation(() => {});
    render(<StageView />);
    expect(await screen.findByTestId('stage-fallback')).toHaveTextContent('WebGL 2');
    expect(screen.queryByTestId('stage-canvas')).toBeNull();
  });

  it('⛔ says so when the stage’s code could not load — tried again once — never “Loading…” forever (R1-6)', async () => {
    webgl2(true);
    door.loadStage.mockRejectedValue(new Error('Failed to fetch dynamically imported module'));
    vi.spyOn(console, 'error').mockImplementation(() => {});
    render(<StageView />);
    const fallback = await screen.findByTestId('stage-fallback');
    expect(fallback).toHaveAttribute('role', 'status');
    // ⚠ Its own words: WebGL 2 is there, the stage's code is what did not come.
    expect(fallback).toHaveTextContent('The stage could not load');
    expect(fallback).not.toHaveTextContent('WebGL 2');
    expect(screen.queryByTestId('stage-loading')).toBeNull();
    expect(door.loadStage).toHaveBeenCalledTimes(2);
  });

  it('starts the stage when the second try loads it (R1-6)', async () => {
    webgl2(true);
    door.loadStage
      .mockRejectedValueOnce(new Error('Failed to fetch dynamically imported module'))
      .mockResolvedValueOnce(fakeModule());
    vi.spyOn(console, 'error').mockImplementation(() => {});
    render(<StageView />);
    await waitFor(() => expect(told.some(([name]) => name === 'start')).toBe(true));
    expect(screen.queryByTestId('stage-fallback')).toBeNull();
  });
});

describe('a window with WebGL2', () => {
  it('loads the stage only as it mounts, and starts it on Wavelyne’s one clock', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    expect(door.loadStage).not.toHaveBeenCalled();
    const { unmount } = render(<StageView />);
    expect(screen.getByTestId('stage-canvas')).toBeInTheDocument();
    expect(screen.queryByTestId('stage-fallback')).toBeNull();
    await waitFor(() => expect(told.some(([name]) => name === 'start')).toBe(true));
    expect(door.loadStage).toHaveBeenCalledTimes(1);
    expect(told.find(([name]) => name === 'setClock')).toEqual(['setClock', scoreClock]);
    // Lit by the worn theme (dark unless `<html>` says light), at rest on the grand.
    await waitFor(() => expect(told.some(([name]) => name === 'setPiano')).toBe(true));
    expect(told.find(([name]) => name === 'setRoom')).toEqual(['setRoom', 'rgb(9, 12, 9)', 'dark']);
    expect(told.find(([name]) => name === 'setSong')).toEqual(['setSong', null]);
    expect(told.find(([name]) => name === 'setPiano')).toEqual(['setPiano', 'grand']);
    unmount();
    expect(told.at(-1)).toEqual(['dispose']);
  });

  it('lights the stage again when the theme changes', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    await waitFor(() => expect(told.some(([name]) => name === 'setRoom')).toBe(true));
    await act(async () => {
      document.documentElement.dataset.theme = 'light';
      // The attribute's observer reports on the next microtask.
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(told.filter(([name]) => name === 'setRoom').at(-1)?.[2]).toBe('light'),
    );
  });

  it('stands what its input says, and plays its song (the door TASK-372 feeds)', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    const kit: StageInput = { song: null, instrument: { kind: 'kit', leftHanded: true } };
    render(<StageView input={kit} />);
    await waitFor(() => expect(told.some(([name]) => name === 'setPads')).toBe(true));
    // ⚠ What stands, in order: the header's settings (`setLabels`, `setFingerNumbers`) are the
    // next case's.
    const settings = [
      'setRoom',
      'setLabels',
      'setFingerNumbers',
      // ⛔ TASK-377's: the next cases'.
      'setView',
      'setQuality',
      'setTone',
      // ⛔ TASK-391's: the desk's sheet (none: no song) and its pages' pace (`desk.test.tsx`).
      'setPageTurn',
      'setSheetBuilder',
      // ⛔ Phase M5's: a lesson's guides, none outside one (`lessonGuides.test.tsx`).
      'setLit',
      'setLabelFade',
      'setNeckGuide',
      'setPadsGuide',
    ];
    expect(told.filter(([name]) => name.startsWith('set') && !settings.includes(name))).toEqual([
      ['setClock', scoreClock],
      ['setReducedMotion', false],
      ['setSong', null],
      ['setKit', true, true],
      ['setPads', true],
    ]);
  });
});

describe('⛔ the pads (TASK-376)', () => {
  const layout = [45, 36, 36, 41, 39, 38, 38, 37, 46, 42, 42, 46, 49, 50, 47, 51];
  const padNotes = () =>
    told.filter(([name]) => name === 'setPadNotes').map(([, notes, style]) => [notes, style]);

  it('colours each pad by the note the bridge’s layout gives it, and again with the theme', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    const pads: StageInput = { song: null, instrument: { kind: 'pads', notes: layout } };
    render(<StageView input={pads} />);
    await waitFor(() => expect(padNotes()).toHaveLength(1));
    const [notes, style] = padNotes()[0]!;
    expect(notes).toEqual(layout);
    // ⚠ The theme's own `--pad-*` colours, read where the page's stylesheets put them.
    expect(style).toBeInstanceOf(CSSStyleDeclaration);
    await act(async () => {
      document.documentElement.dataset.theme = 'light';
      await Promise.resolve();
    });
    await waitFor(() => expect(padNotes()).toHaveLength(2));
  });

  it('colours them by the common default when the stand names no layout, and a kit not at all', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    const { rerender } = render(
      <StageView input={{ song: null, instrument: { kind: 'kit', leftHanded: false } }} />,
    );
    await waitFor(() => expect(told.some(([name]) => name === 'setPads')).toBe(true));
    expect(padNotes()).toEqual([]);
    rerender(<StageView input={{ song: null, instrument: { kind: 'pads' } }} />);
    await waitFor(() => expect(padNotes()).toHaveLength(1));
    expect(padNotes()[0]![0]).toEqual(Array.from({ length: 16 }, (_, i) => 36 + i));
  });
});

describe('⛔ the cameras, the quality and the skin (TASK-377)', () => {
  const views = () => told.filter(([name]) => name === 'setView').map(([, ...args]) => args);

  it('is the stage’s focus: its own V and Shift+V answer there', () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    // ⚠ Focusable, so a click on the stage gives it the keys (`lib/shortcuts.ts`' scope).
    expect(screen.getByTestId('stage')).toHaveAttribute('tabindex', '0');
  });

  it('cuts to the view at once, then glides to each one asked for — a cut under reduced motion', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    // ⚠ The view held while the stage was closed: cut to, never seen moving.
    await waitFor(() => expect(views()).toEqual([['front', 'reduce']]));
    act(() => setView('top'));
    expect(views().at(-1)).toEqual(['top', 'normal']);
    act(() =>
      usePreferences.getState().update({ motion: { speed: 'quick', reduce: 'followSystem' } }),
    );
    act(() => setView('leftHand'));
    expect(views().at(-1)).toEqual(['leftHand', 'quick']);
    // ⛔ Reduced motion: the camera cuts; the hands play on (nothing else is told).
    act(() => usePreferences.getState().update({ motion: { speed: 'normal', reduce: 'reduce' } }));
    act(() => setView('side'));
    expect(views().at(-1)).toEqual(['side', 'reduce']);
  });

  it('frames a hand shot the stand has not as Front', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    act(() => setView('leftHand'));
    render(<StageView input={{ song: null, instrument: { kind: 'kit', leftHanded: false } }} />);
    await waitFor(() => expect(views()).toEqual([['front', 'reduce']]));
    act(() => setView('feet'));
    expect(views().at(-1)).toEqual(['feet', 'normal']);
  });

  it('draws at the quality and in the skin tone this machine keeps, and each change', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    await waitFor(() => expect(told).toContainEqual(['setQuality', 'auto']));
    expect(told).toContainEqual(['setTone', 3]);
    act(() => setQuality('low'));
    act(() => setSkinTone(6));
    expect(told.filter(([name]) => name === 'setQuality').at(-1)).toEqual(['setQuality', 'low']);
    expect(told.filter(([name]) => name === 'setTone').at(-1)).toEqual(['setTone', 6]);
  });

  it('says so when Auto lowers the quality to keep the stage smooth', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    await waitFor(() => expect(useLiveStage.getState().stage).not.toBeNull());
    expect(screen.queryByTestId('stage-quality-lowered')).toBeNull();
    const stage = useLiveStage.getState().stage as unknown as { onQualityLowered: () => void };
    act(() => stage.onQualityLowered());
    expect(screen.getByTestId('stage-quality-lowered')).toHaveTextContent(
      'Lowered quality to keep it smooth.',
    );
    expect(screen.getByTestId('stage-quality-lowered')).toHaveAttribute('role', 'status');
  });
});

describe('⛔ the pianos’ settings (TASK-373)', () => {
  it('draws the key labels and the finger numbers this machine keeps, and each change', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    await waitFor(() => expect(told).toContainEqual(['setLabels', 'all']));
    expect(told).toContainEqual(['setFingerNumbers', false]);
    act(() => setKeyLabels('off'));
    act(() => setFingerNumbers(true));
    expect(told.filter(([name]) => name === 'setLabels').at(-1)).toEqual(['setLabels', 'off']);
    expect(told.filter(([name]) => name === 'setFingerNumbers').at(-1)).toEqual([
      'setFingerNumbers',
      true,
    ]);
  });
});

describe('⛔ the guitars’ settings (TASK-374)', () => {
  const card = GENERATIONS.instruments.find((c) => c.asset === 'electric')!;
  const guitar = { song: null, instrument: { kind: 'guitar', card } } as unknown as StageInput;
  const last = (name: string) => told.filter(([told]) => told === name).at(-1);

  it('holds the guitar as this machine’s player does, and turns it over when asked', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView input={guitar} />);
    await waitFor(() => expect(last('setGuitar')).toEqual(['setGuitar', card, false]));
    act(() => setLeftHanded(true));
    await waitFor(() => expect(last('setGuitar')).toEqual(['setGuitar', card, true]));
    // ⚠ The bridge is never asked: the hand is the player's, not the song's.
    expect(backend.callBackend).not.toHaveBeenCalled();
  });

  it('wears the neck’s own wire until one is chosen for it, then that one at once', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView input={guitar} />);
    await waitFor(() => expect(last('setFretWire')).toEqual(['setFretWire', null]));
    act(() => setFretWire('electric', { profile: 'jumbo', material: 'stainlessSteel' }));
    expect(last('setFretWire')).toEqual([
      'setFretWire',
      { profile: 'jumbo', material: 'stainlessSteel' },
    ]);
    // ⚠ Another neck's choice is that neck's: the electric's wire is not asked again.
    const asked = told.filter(([name]) => name === 'setFretWire').length;
    act(() => setFretWire('rock', { profile: 'vintage', material: 'nickelSilver' }));
    expect(told.filter(([name]) => name === 'setFretWire')).toHaveLength(asked);
  });

  it('tells a piano nothing of either', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    await waitFor(() => expect(told.some(([name]) => name === 'setPiano')).toBe(true));
    act(() => setLeftHanded(true));
    expect(told.some(([name]) => name === 'setFretWire')).toBe(false);
    expect(last('setGuitar')).toEqual(['setGuitar', null]);
  });
});

describe('⛔ live keys (TASK-381’s stage half)', () => {
  it('plays the keys under the mouse, lays what every door holds on them, and reads out the wheels', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    backend.callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'keys_held'
          ? [60, 64]
          : command === 'midi_input_wheels'
            ? { bend: 2, modulation: 0.5, pressure: 0 }
            : true,
      ),
    );
    const { rerender } = render(<StageView live />);
    await waitFor(() => expect(told).toContainEqual(['setHostPitches', [60, 64]]));
    const wheels = await screen.findByTestId('stage-wheels');
    expect(wheels).toHaveAccessibleName("The MIDI keyboard's wheels");
    expect(wheels).toHaveTextContent('Pitch bend +2 st');
    expect(wheels).toHaveTextContent('Mod wheel 50%');
    expect(wheels).not.toHaveTextContent('Pressure');
    // The mouse on a key: down on the stage at once, and through the one door.
    fireEvent.pointerDown(screen.getByTestId('stage-canvas'), {
      pointerId: 1,
      button: 0,
      clientX: 4,
      clientY: 4,
    });
    expect(told).toContainEqual(['press', 60, 100, true]);
    expect(backend.callBackend).toHaveBeenCalledWith('note_play', { note: 60, velocity: 100 });
    // ⛔ No longer live: the held key let go, the keys up, the readout gone, nothing asked.
    rerender(<StageView live={false} />);
    expect(backend.callBackend).toHaveBeenCalledWith('note_release', { note: 60 });
    expect(told.filter(([name]) => name === 'setHostPitches').at(-1)).toEqual([
      'setHostPitches',
      [],
    ]);
    expect(screen.queryByTestId('stage-wheels')).toBeNull();
    const asked = backend.callBackend.mock.calls.length;
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(backend.callBackend.mock.calls.length).toBe(asked);
  });

  it('asks nothing and plays nothing when it is not live', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    render(<StageView />);
    await waitFor(() => expect(told.some(([name]) => name === 'start')).toBe(true));
    fireEvent.pointerDown(screen.getByTestId('stage-canvas'), { pointerId: 1, button: 0 });
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(backend.callBackend).not.toHaveBeenCalled();
    expect(told.some(([name]) => name === 'press')).toBe(false);
  });
});

describe('⛔ the first opening, and the stage on screen (TASK-372)', () => {
  it('counts the code, the instrument and the hands on a determinate bar, then takes it away', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule(false, true));
    render(<StageView />);
    // ⛔ Determinate: a real progressbar with its value, from nothing loaded.
    const bar = screen.getByTestId('stage-loading-bar');
    expect(bar).toHaveAttribute('role', 'progressbar');
    expect(bar).toHaveAttribute('aria-valuenow', '0');
    expect(bar).toHaveAccessibleName('Loading the stage…');
    // The code and the instrument land; the hands are still on their way.
    await waitFor(() =>
      expect(screen.getByTestId('stage-loading-bar')).toHaveAttribute(
        'aria-valuenow',
        String(Math.round((100 * 2) / LOAD_STEPS)),
      ),
    );
    act(() => standHands());
    await waitFor(() => expect(screen.queryByTestId('stage-loading')).toBeNull());
  });

  it('is the window’s live stage while it stands, and not once it goes', async () => {
    webgl2(true);
    door.loadStage.mockResolvedValue(fakeModule());
    const { unmount } = render(<StageView />);
    await waitFor(() => expect(useLiveStage.getState().stage).not.toBeNull());
    unmount();
    expect(useLiveStage.getState().stage).toBeNull();
  });
});
