/**
 * ⛔⛔ **SETTINGS → SHORTCUTS REFUSES A CONFLICT, EVERY WAY ONE CAN ARISE.**
 *
 * ▶ The section's own header: *"Conflicts are refused rather than resolved."*
 * `actionFor` returns the FIRST match, so two actions on one chord silently
 * makes the second unreachable. Two ways round the refusal shipped:
 *
 * - **CRB8 — Space.** `chordFromEvent` names the space bar `' '` while the table
 *   spells it `'Space'`, so the conflict check compared two different strings,
 *   passed, and bound the space bar — stealing Play/Pause — and the list then
 *   drew the new binding as a blank.
 * - **CRB14 — Reset.** `resetChord` puts the shipped chord back without asking
 *   whether somebody else has taken it since, so reset could produce exactly
 *   the conflict `setChord` exists to refuse.
 *
 * ⚠ Driven through the real preferences store and the real `lib/shortcuts`
 * matching, because the defect lived in the disagreement between the two.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import i18n from '../../i18n';
import { actionFor } from '../../lib/shortcuts';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { applySettings, useSettingsDraft } from '../../state/settingsDraft';

import { ShortcutsSection } from './ShortcutsSection';

beforeEach(() => {
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
  resetPreferencesForTest();
});

/** Presses the space bar, with whatever modifiers, on a capturing row. */
function pressSpace(target: HTMLElement, modifiers: { ctrlKey?: boolean } = {}): void {
  fireEvent.keyDown(target, { key: ' ', code: 'Space', ...modifiers });
}

describe('⛔⛔ CRB8 — the space bar is spelled the way the table spells it', () => {
  it('⛔⛔ refuses Space for another action, and names Play/Pause as its owner', () => {
    render(<ShortcutsSection />);
    const pencil = screen.getByTestId('shortcut-editor.pencil');
    fireEvent.click(pencil);
    pressSpace(pencil);

    expect(
      usePreferences.getState().shortcuts['editor.pencil'],
      'the space bar was bound to Pencil — Play/Pause just lost its key',
    ).toBeUndefined();
    expect(screen.getByTestId('shortcut-conflict').textContent).toContain(
      i18n.t('shortcuts.transport.playPause'),
    );
  });

  it('⛔ Play/Pause still answers the space bar after the attempt', () => {
    render(<ShortcutsSection />);
    const pencil = screen.getByTestId('shortcut-editor.pencil');
    fireEvent.click(pencil);
    pressSpace(pencil);

    const press = new KeyboardEvent('keydown', { key: ' ', code: 'Space' });
    expect(actionFor(press)).toBe('transport.playPause');
  });

  it('⛔ stores a modified space bar as Space, and the list can show it', async () => {
    render(<ShortcutsSection />);
    const pencil = screen.getByTestId('shortcut-editor.pencil');
    fireEvent.click(pencil);
    pressSpace(pencil, { ctrlKey: true });
    // ⚠ Bound by Apply (2026-11-17: Settings saves nothing until Apply or OK).
    await act(() => applySettings());

    // ⚠ `Mod+ ` is a chord nobody can read in the list and `parseChord` cannot
    // match — storable, displayable as a trailing `+`, and dead.
    expect(usePreferences.getState().shortcuts['editor.pencil']).toBe('Mod+Space');
    expect(screen.getByTestId('shortcut-editor.pencil').textContent).toMatch(/Space$/);
  });
});

describe('⛔⛔ CRB14 — Reset refuses the conflict it would create', () => {
  it('⛔⛔ does not put a chord back that another action has taken since', () => {
    // Pencil moved off `P`, then Fold took `P`: both legal, each on its own.
    usePreferences.getState().update({
      shortcuts: { 'editor.pencil': 'Mod+J', 'editor.fold': 'P' },
    });
    render(<ShortcutsSection />);

    fireEvent.click(screen.getByTestId('shortcut-reset-editor.pencil'));

    const shortcuts = usePreferences.getState().shortcuts;
    expect(
      shortcuts['editor.pencil'],
      'reset put Pencil back on P while Fold owns it — one of the two is now unreachable',
    ).toBe('Mod+J');
    expect(shortcuts['editor.fold']).toBe('P');
    // ⚠ The same sentence a refused capture gives, naming who has it.
    expect(screen.getByTestId('shortcut-conflict').textContent).toContain(
      i18n.t('shortcuts.editor.fold'),
    );
  });

  it('⚠ still resets when nobody has taken the chord', async () => {
    // Anti-vacuity: a reset that refused everything would pass the case above.
    usePreferences.getState().update({ shortcuts: { 'editor.pencil': 'Mod+J' } });
    render(<ShortcutsSection />);

    fireEvent.click(screen.getByTestId('shortcut-reset-editor.pencil'));
    await act(() => applySettings());

    expect(usePreferences.getState().shortcuts['editor.pencil']).toBeUndefined();
    expect(screen.queryByTestId('shortcut-conflict')).toBeNull();
  });
});
