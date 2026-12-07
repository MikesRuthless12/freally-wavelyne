/**
 * § F-34's central claim, as a test: **the button IS the state.**
 *
 * ⛔ The failure this guards against is a button that keeps its own `useState`
 * copy of "am I lit?" and sets both it and the region. That works perfectly
 * until anything else changes the region — a keyboard shortcut, a layout
 * restore, a collapse because the window got too small — and then the lit row
 * and the actual layout disagree, with no way for the user to tell which is
 * lying. So the assertions here drive the *store* and check the *buttons*,
 * never the other way round.
 *
 * ⛔⛔ **Since TASK-398B the state has two homes.** A docked panel is lit while
 * the frame draws it; a panel that lives in a window of its own is lit while
 * that window shows — Rust's answer, the panel mask — and pressing it opens or
 * hides the window.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

const asked: { name: string; args: Record<string, unknown> }[] = [];

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

import i18n from '../../i18n';
import { PANELS, togglePanel, useViewport } from '../../state/layout';
import { resetPanelsForTest, usePanels } from '../../state/panels';
import {
  DEFAULTS,
  resetPreferencesForTest,
  usePreferences,
  type PanelId,
} from '../../state/preferences';

import { PanelButtons } from './PanelButtons';

const pressedOf = (id: PanelId): string | null =>
  screen.getByTestId(`panel-button-${id}`).getAttribute('aria-pressed');

beforeEach(async () => {
  asked.length = 0;
  resetPreferencesForTest();
  resetPanelsForTest();
  useViewport.getState().setWidth(1920);
  await i18n.changeLanguage('en');
});

describe('the panel button row', () => {
  it('draws one button per panel, in the shortcut order, then Settings', () => {
    render(<PanelButtons />);
    const buttons = screen.getAllByRole('button');
    // ⛔⛔ **EVERY PANEL, THE RACK AMONG THEM, AND NO ARRANGEMENT BUTTON** —
    // TASK-398B/C. ▶ From 2026-09-16 the row began with a radio pair that
    // swapped the centre between the arrangement and the rack; the rack docks
    // above the arrangement now, so it is a toggle like the rest, and the
    // timeline has no hide to toggle.
    //
    // ⚠ The order is `Mod+1…8` — that is the whole reason the numbers are
    // learnable, so a reorder should be a decision rather than a diff nobody
    // noticed.
    expect(buttons.map((button) => button.getAttribute('data-testid'))).toEqual([
      ...PANELS.map((panel) => `panel-button-${panel.id}`),
      'panel-button-settings',
    ]);
    expect(screen.queryByTestId('panel-button-arrangement')).toBeNull();
  });

  it('names the region and its shortcut in the accessible name', () => {
    render(<PanelButtons />);
    const explorer = screen.getByTestId('panel-button-explorer');
    const label = explorer.getAttribute('aria-label') ?? '';
    // ⛔ A glyph with no name is a puzzle; a glyph whose name omits the
    // shortcut is a shortcut nobody discovers.
    expect(label).toContain('File Explorer');
    expect(label).toMatch(/(Ctrl\+1|⌘1)/);
    // The tooltip says the same thing. Two different strings for one button is
    // two things to translate and one of them gets missed.
    // ⚠ The kit's tooltip says it (THE LAYOUT PASS, TASK-437I), never the browser's own.
    expect(explorer.getAttribute('data-tip')).toBe(label);
    expect(explorer).not.toHaveAttribute('title');
  });

  it('⛔⛔ each is the kit’s icon toggle: a flush cap, its glyph, and an LED pip (TASK-437I)', () => {
    render(<PanelButtons />);
    for (const id of [...PANELS.map((panel) => panel.id), 'settings']) {
      const button = screen.getByTestId(`panel-button-${id}`);
      expect(button, id).toHaveClass('wavelyne-kit-cap');
      expect(button, id).toHaveAttribute('data-size', 'sm');
      expect(button.querySelector('.wavelyne-kit-pip'), id).not.toBeNull();
      expect(button.querySelector('[data-glyph]'), id).not.toBeNull();
    }
  });

  it('⛔ the Sheets have a button of their own: its glyph, its name, Mod+7 (TASK-390)', () => {
    render(<PanelButtons />);
    const sheets = screen.getByTestId('panel-button-sheets');
    expect(sheets.getAttribute('aria-label')).toMatch(/^Sheets · (Ctrl\+7|⌘7)$/);
    expect(sheets.querySelector('[data-glyph="sheets"]')).not.toBeNull();
    // ⚠ Hidden by default, so unlit.
    expect(pressedOf('sheets')).toBe('false');
    expect(sheets.getAttribute('data-hint')).toBe('Show or hide Sheets. Ctrl+7');
  });

  it('⛔ the Lessons have a button of their own: its glyph, its name, Mod+8 (TASK-401)', () => {
    render(<PanelButtons />);
    const lessons = screen.getByTestId('panel-button-lessons');
    expect(lessons.getAttribute('aria-label')).toMatch(/^Lessons · (Ctrl\+8|⌘8)$/);
    expect(lessons.querySelector('[data-glyph="lessons"]')).not.toBeNull();
    // ⚠ Hidden by default (TASK-400: *"hidden by default"*), so unlit — and last in the row.
    expect(pressedOf('lessons')).toBe('false');
    // ⚠ The eighth: the Final check window (Phase M6) is the ninth.
    expect(PANELS[7]?.id).toBe('lessons');
    expect(lessons.getAttribute('data-hint')).toBe('Show or hide Lessons. Ctrl+8');
    // ⛔ The button IS the state: pressed, it shows the panel docked and lights.
    fireEvent.click(lessons);
    expect(usePreferences.getState().panels.lessons).toBe(true);
    expect(pressedOf('lessons')).toBe('true');
    // ⚠ Never a window: the press asked Rust for nothing.
    expect(asked.filter((call) => call.name.startsWith('panel_'))).toEqual([]);
  });

  it('⛔ the first run lights the rack and nothing else', () => {
    // ▶ The main window opens clean (TASK-398B): the rack docked, the four
    // windows hidden until toggled, the stage, the sheets and the lessons hidden.
    render(<PanelButtons />);
    for (const panel of PANELS) {
      expect(pressedOf(panel.id), panel.id).toBe(String(panel.id === 'patterns'));
    }
  });

  it('⛔⛔ a panel in its own window is lit while the window shows, from Rust’s answer', () => {
    render(<PanelButtons />);
    expect(pressedOf('mixer')).toBe('false');
    act(() => {
      usePanels.setState((state) => ({ away: { ...state.away, mixer: true } }));
    });
    expect(pressedOf('mixer')).toBe('true');
    // ⚠ Its window's own ✕ hid it: the mask says so, and the button goes out.
    act(() => {
      usePanels.setState((state) => ({ away: { ...state.away, mixer: false } }));
    });
    expect(pressedOf('mixer')).toBe('false');
  });

  it('⛔ pressing a window’s button opens its window — never a docked copy', () => {
    render(<PanelButtons />);
    fireEvent.click(screen.getByTestId('panel-button-room'));
    expect(asked.find((call) => call.name === 'panel_detach')?.args).toEqual({ region: 'room' });
    expect(usePreferences.getState().panels.room).toBe(DEFAULTS.panels.room);
  });

  it('follows the region when something else changes it', () => {
    // ⛔ THE test. Nothing here touches a button: the region is toggled at the
    // source, exactly as a keyboard shortcut or a layout restore would, and the
    // row has to have noticed. A button holding its own copy passes every other
    // test in this file and fails this one.
    render(<PanelButtons />);
    expect(pressedOf('patterns')).toBe('true');

    // ⚠ `act` because the change comes from outside React. `fireEvent` wraps
    // itself; a bare store call does not, and React 19 batches the re-render
    // until the next act boundary — so without this the assertion reads the
    // previous frame and the test fails for a reason that is not the product's.
    act(() => {
      togglePanel('patterns');
    });
    expect(pressedOf('patterns')).toBe('false');

    act(() => {
      usePreferences
        .getState()
        .update({ panels: { ...DEFAULTS.panels, patterns: true, stage: true } });
    });
    expect(pressedOf('patterns')).toBe('true');
    expect(pressedOf('stage')).toBe('true');
  });

  it('shows and hides a docked region when pressed', () => {
    render(<PanelButtons />);
    fireEvent.click(screen.getByTestId('panel-button-patterns'));
    expect(usePreferences.getState().panels.patterns).toBe(false);
    expect(pressedOf('patterns')).toBe('false');

    fireEvent.click(screen.getByTestId('panel-button-patterns'));
    expect(usePreferences.getState().panels.patterns).toBe(true);
    expect(pressedOf('patterns')).toBe('true');
  });

  it('translates the region names', async () => {
    render(<PanelButtons />);
    // ⚠ `act` for the same reason as above — i18next's language change reaches
    // React through a subscription, not through an event handler.
    await act(async () => {
      await i18n.changeLanguage('ja');
    });
    const label = screen.getByTestId('panel-button-mixer').getAttribute('aria-label') ?? '';
    expect(label).toContain('ミキサー');
    expect(label).not.toContain('Mixer');
  });

  it('groups the row and names the group', () => {
    render(<PanelButtons />);
    // Without this a screen-reader user meets unrelated toggles somewhere in a
    // banner rather than one row of panel switches.
    expect(screen.getByRole('group', { name: 'Panels' })).toBeInTheDocument();
  });
});
