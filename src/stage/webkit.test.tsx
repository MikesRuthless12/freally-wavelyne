/**
 * ⛔⛔ **THE STAGE UNDER WEBKIT'S RULES** — Phase M3, TASK-385 (PRD FR-104 and § 8.10; the fleet's
 * *THE WEBKIT LEG*, owner 2026-10-24). macOS (WKWebView) and Linux (WebKitGTK) run this interface
 * in WebKit, which no Windows test reaches; each rule the fleet learned there is pinned here:
 *
 * 1. **Where the engine cannot composite in 3D (`paints3d()`), the stage stands still and says
 *    why** — a frame for each change, never one for the music's every moment, the camera cut as
 *    reduced motion cuts it, and a word on the stage saying so.
 * 2. **A focus ring the engine would paint off its element is drawn by the element's own canvas.**
 *    The stage's ring is an inset outline over its WebGL canvas, and WebKit paints it *under* that
 *    canvas: 0 of its 2,784 pixels on 2026-10-31 (`lib/paints3d.ts`). So there the canvas draws it
 *    (`Stage.setFocusRing`), in the theme's focus colour.
 * 3. **Keyboard focus is told by the press**, never by `:focus-visible` inside a focus handler,
 *    which WebKit has not set yet when the focus event runs.
 *
 * ⚠ The engine is mocked: jsdom names itself `AppleWebKit` and matches no media query, so it reads
 * as WebKit unless a case says it is WebView2. `lib/paints3d.test.ts` holds the engine's answer.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';
import { resetPreferencesForTest } from '../state/preferences';
import { isTestFile, walk } from '../test/files';
import { useLiveStage } from './live';
import { calls, fakeModule, told, webgl2 } from './test/fakeStage';
import { resetViewsForTest, setView } from './views';
import { StageView } from './StageView';

/** The stage's door, watched: the module it hands over is a stage that keeps what it is told. */
const door = vi.hoisted(() => ({ loadStage: vi.fn() }));
vi.mock('./open', () => door);
vi.mock('../lib/backend', () => ({ callBackend: vi.fn(() => Promise.resolve(undefined)) }));
/** Whether this engine can be trusted to draw in 3D: WebKit (`false`) unless a case says not. */
const engine = vi.hoisted(() => ({ paints3d: vi.fn(() => false) }));
// ⚠ The rule's other parts are the real ones (`stage/plays.ts` asks them when this answers no).
vi.mock('../lib/paints3d', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  ...engine,
}));

/** The focus colour each theme's stylesheet gives `<html>` (not loaded here). */
const FOCUS = { dark: 'rgb(1, 2, 3)', light: 'rgb(4, 5, 6)' };

beforeEach(() => {
  told.length = 0;
  resetViewsForTest();
  resetPreferencesForTest();
  useLiveStage.setState({ stage: null });
  door.loadStage.mockReset();
  door.loadStage.mockResolvedValue(fakeModule());
  engine.paints3d.mockReturnValue(false);
  webgl2(true);
  document.documentElement.style.setProperty('--color-bg', 'rgb(9, 12, 9)');
  document.documentElement.style.setProperty('--color-focus', FOCUS.dark);
});

afterEach(() => {
  vi.restoreAllMocks();
  document.documentElement.style.removeProperty('--color-bg');
  document.documentElement.style.removeProperty('--color-focus');
});

/** The rings the canvas was asked to draw, `null` for none. */
const rings = () => calls('setFocusRing').map(([colour]) => colour);

/** The stage, standing (its section wears the canvas's ring once its context is made). */
async function standing(): Promise<HTMLElement> {
  await waitFor(() => expect(calls('start')).toHaveLength(1));
  return screen.getByTestId('stage');
}

describe('⛔ rule 1: where the engine cannot composite in 3D, the stage stands still and says why', () => {
  it('stands still — as reduced motion shows it, the camera cut — and says why on the stage', async () => {
    render(<StageView />);
    const stage = await standing();
    await waitFor(() => expect(calls('setStill')).toEqual([[true]]));
    expect(calls('setReducedMotion').at(-1)).toEqual([true]);
    act(() => setView('top'));
    expect(calls('setView').at(-1)).toEqual(['top', 'reduce']);
    const why = screen.getByTestId('stage-still');
    expect(why).toBeVisible();
    expect(why).toHaveTextContent('Standing still to keep the app smooth');
    // ⚠ The stage's description too, so a screen reader meeting the stage hears it.
    expect(stage).toHaveAccessibleDescription(expect.stringContaining(why.textContent ?? '?'));
    // ⚠ Not a live region: it says how the stage is, never that something changed.
    expect(why).not.toHaveAttribute('role');
    expect(why).not.toHaveAttribute('aria-live');
  });

  it('plays on where it can (WebView2): never still, no word, the camera gliding', async () => {
    engine.paints3d.mockReturnValue(true);
    render(<StageView />);
    await standing();
    await waitFor(() => expect(calls('setView')).toEqual([['front', 'reduce']]));
    act(() => setView('top'));
    expect(calls('setView').at(-1)).toEqual(['top', 'normal']);
    expect(calls('setStill')).toEqual([]);
    expect(calls('setReducedMotion')).toEqual([[false]]);
    expect(screen.queryByTestId('stage-still')).toBeNull();
  });

  it('plays on in macOS’s WebKit (TASK-398F), while the canvas still draws its ring', async () => {
    // ⛔ Owner, 2026-11-02: the stage plays on macOS and stands still on Linux. WKWebView always
    // has a real GPU; how WebKit composites the ring is unchanged, so rule 2 still holds there.
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(
      'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)',
    );
    vi.stubGlobal('matchMedia', (query: string) => ({
      matches: query === '(-webkit-transform-3d)',
      addEventListener: () => {},
      removeEventListener: () => {},
    }));
    try {
      render(<StageView />);
      const stage = await standing();
      await waitFor(() => expect(calls('setView')).toEqual([['front', 'reduce']]));
      act(() => setView('top'));
      expect(calls('setView').at(-1)).toEqual(['top', 'normal']);
      expect(calls('setStill')).toEqual([]);
      expect(screen.queryByTestId('stage-still')).toBeNull();
      expect(stage).toHaveAttribute('data-ring', 'canvas');
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('asks the engine once: it does not change under an open window', async () => {
    const { rerender } = render(<StageView />);
    await standing();
    const asked = engine.paints3d.mock.calls.length;
    rerender(<StageView live />);
    act(() => setView('side'));
    expect(engine.paints3d.mock.calls.length).toBe(asked);
  });
});

describe('⛔ rule 2: a ring the engine would paint off its element is drawn by its own canvas', () => {
  it('draws the stage’s ring in its canvas, in the theme’s focus colour, and none once it goes', async () => {
    const user = userEvent.setup();
    render(
      <>
        <button type="button">Before</button>
        <StageView />
      </>,
    );
    const stage = await standing();
    await waitFor(() => expect(stage).toHaveAttribute('data-ring', 'canvas'));
    expect(rings().filter((colour) => colour !== null)).toEqual([]);
    await user.click(screen.getByRole('button', { name: 'Before' }));
    await user.tab();
    expect(stage).toHaveFocus();
    expect(rings().at(-1)).toBe(FOCUS.dark);
    // The theme changes under the focused stage: its ring in the new theme's colour.
    await act(async () => {
      document.documentElement.style.setProperty('--color-focus', FOCUS.light);
      document.documentElement.dataset.theme = 'light';
      await Promise.resolve();
    });
    await waitFor(() => expect(rings().at(-1)).toBe(FOCUS.light));
    await user.tab();
    expect(stage).not.toHaveFocus();
    expect(rings().at(-1)).toBeNull();
  });

  it('leaves the ring to the page where the engine paints it right (WebView2)', async () => {
    engine.paints3d.mockReturnValue(true);
    const user = userEvent.setup();
    render(<StageView />);
    const stage = await standing();
    await user.tab();
    expect(stage).toHaveFocus();
    expect(stage).not.toHaveAttribute('data-ring');
    expect(calls('setFocusRing')).toEqual([]);
  });

  it('switches the page’s ring off only where the canvas draws it', () => {
    const css = readFileSync(join(__dirname, 'stage.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    // The kit's ring, inset, wherever the canvas does not draw one…
    expect(css).toMatch(
      /\.wavelyne-stage:focus-visible\s*\{[^}]*outline:\s*2px solid var\(--color-focus\)/,
    );
    // …and none of the page's where it does, so the two never stack.
    expect(css).toMatch(
      /\.wavelyne-stage\[data-ring='canvas'\]:focus-visible\s*\{[^}]*outline:\s*none/,
    );
  });
});

describe('⛔ rule 3: keyboard focus is told by the press, never by `:focus-visible`', () => {
  it('rings the stage for the keyboard’s focus, never for a press’s', async () => {
    const asked = vi.spyOn(Element.prototype, 'matches');
    render(<StageView />);
    const stage = await standing();
    await waitFor(() => expect(stage).toHaveAttribute('data-ring', 'canvas'));
    // A press on the stage gives it the focus, and no ring.
    fireEvent.pointerDown(screen.getByTestId('stage-canvas'), { pointerId: 1, button: 0 });
    act(() => stage.focus());
    fireEvent.click(screen.getByTestId('stage-canvas'));
    expect(rings().filter((colour) => colour !== null)).toEqual([]);
    act(() => stage.blur());
    // Focus with no press before it is the keyboard's.
    act(() => stage.focus());
    expect(rings().at(-1)).toBe(FOCUS.dark);
    // ⛔ And never by asking `:focus-visible`, which WebKit has not set when the focus event runs.
    expect(asked.mock.calls.filter(([query]) => String(query).includes('focus-visible'))).toEqual(
      [],
    );
  });

  it('lets a press that moved no focus leave the next keyboard focus its ring', async () => {
    render(<StageView />);
    const stage = await standing();
    await waitFor(() => expect(stage).toHaveAttribute('data-ring', 'canvas'));
    // A press on the stage already focused moves no focus…
    act(() => stage.focus());
    expect(rings().at(-1)).toBe(FOCUS.dark);
    fireEvent.pointerDown(screen.getByTestId('stage-canvas'), { pointerId: 1, button: 0 });
    fireEvent.click(screen.getByTestId('stage-canvas'));
    expect(rings().at(-1)).toBe(FOCUS.dark);
    // …and one whose focus never came (a drag off the stage) is let go as it ends.
    act(() => stage.blur());
    fireEvent.pointerDown(screen.getByTestId('stage-canvas'), { pointerId: 2, button: 0 });
    fireEvent.pointerCancel(screen.getByTestId('stage-canvas'), { pointerId: 2 });
    act(() => stage.focus());
    expect(rings().at(-1)).toBe(FOCUS.dark);
  });

  it('is asked by no script in the interface: `:focus-visible` belongs to stylesheets', () => {
    // ⚠ Comments are not asked anything: this file's own rule is written in them.
    const code = (file: string) =>
      readFileSync(file, 'utf8')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/^\s*\/\/.*$/gm, '');
    const asking = walk(join(__dirname, '..'))
      .filter((file) => /\.tsx?$/.test(file) && !isTestFile(file))
      .filter((file) => code(file).includes('focus-visible'));
    expect(asking).toEqual([]);
  });
});
