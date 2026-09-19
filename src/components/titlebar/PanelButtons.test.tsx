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
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import '../../i18n';

import i18n from '../../i18n';
import { PANELS, togglePanel } from '../../state/layout';
import {
  DEFAULTS,
  resetPreferencesForTest,
  usePreferences,
  type PanelId,
} from '../../state/preferences';

import { PanelButtons } from './PanelButtons';

// ⚠ `arrangement` is a button in this row without being a `PanelId`: it is a
// centre VIEW, not a hideable region. See `CENTRE_VIEWS`.
const pressedOf = (id: PanelId | 'arrangement'): string | null =>
  screen.getByTestId(`panel-button-${id}`).getAttribute('aria-pressed');

beforeEach(async () => {
  resetPreferencesForTest();
  await i18n.changeLanguage('en');
});

describe('the panel button row', () => {
  it('draws one button per region, in the shortcut order', () => {
    render(<PanelButtons />);
    const buttons = screen.getAllByRole('button');
    // ⛔⛔ **THE ROW IS THE CENTRE'S TWO VIEWS, THEN THE HIDEABLE REGIONS,
    // THEN SETTINGS.** ▶ Owner, 2026-09-16: the rack stopped being a region
    // you hide and became one of two views that replace each other in the
    // centre, so it is drawn by the pair at the front rather than by `PANELS`.
    //
    // ⚠ Settings is a modal rather than a region and shares the row because
    // it is the last thing a user reaches for. Its `aria-pressed` means "the
    // modal is open".
    //
    // ⚠ The remaining regions keep their order, and `Mod+1…5` with it — that
    // is the whole reason the numbers are learnable, so a reorder should be a
    // decision rather than a diff nobody noticed.
    const hideable = PANELS.filter((panel) => panel.id !== 'patterns');
    expect(buttons).toHaveLength(hideable.length + 3);
    expect(buttons.map((button) => button.getAttribute('data-testid'))).toEqual([
      'panel-button-arrangement',
      'panel-button-patterns',
      ...hideable.map((panel) => `panel-button-${panel.id}`),
      'panel-button-settings',
    ]);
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
    expect(explorer.getAttribute('title')).toBe(label);
  });

  it('reports each region’s real visibility through aria-pressed', () => {
    render(<PanelButtons />);
    for (const panel of PANELS.filter((one) => one.id !== 'patterns')) {
      expect(pressedOf(panel.id), panel.id).toBe(String(DEFAULTS.panels[panel.id]));
    }
    // ⛔ **The two view buttons report the CENTRE, not a panel flag.** Exactly
    // one is lit, always — there is no state in which the centre is empty.
    expect(pressedOf('arrangement')).toBe(String(DEFAULTS.centreView === 'arrangement'));
    expect(pressedOf('patterns')).toBe(String(DEFAULTS.centreView === 'patterns'));
  });

  it('follows the region when something else changes it', () => {
    // ⛔ THE test. Nothing here touches a button: the region is toggled at the
    // source, exactly as a keyboard shortcut or a layout restore would, and the
    // row has to have noticed. A button holding its own copy passes every other
    // test in this file and fails this one.
    render(<PanelButtons />);
    expect(pressedOf('mixer')).toBe('true');

    // ⚠ `act` because the change comes from outside React. `fireEvent` wraps
    // itself; a bare store call does not, and React 19 batches the re-render
    // until the next act boundary — so without this the assertion reads the
    // previous frame and the test fails for a reason that is not the product's.
    act(() => {
      togglePanel('mixer');
    });
    expect(pressedOf('mixer')).toBe('false');

    act(() => {
      usePreferences
        .getState()
        .update({ panels: { ...DEFAULTS.panels, mixer: true, room: false } });
    });
    expect(pressedOf('mixer')).toBe('true');
    expect(pressedOf('room')).toBe('false');
  });

  it('shows and hides the region when pressed', () => {
    render(<PanelButtons />);
    fireEvent.click(screen.getByTestId('panel-button-room'));
    expect(usePreferences.getState().panels.room).toBe(false);
    expect(pressedOf('room')).toBe('false');

    fireEvent.click(screen.getByTestId('panel-button-room'));
    expect(usePreferences.getState().panels.room).toBe(true);
    expect(pressedOf('room')).toBe('true');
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
    // Without this a screen-reader user meets five unrelated toggles somewhere
    // in a banner rather than one row of panel switches.
    expect(screen.getByRole('group', { name: 'Panels' })).toBeInTheDocument();
  });
});
