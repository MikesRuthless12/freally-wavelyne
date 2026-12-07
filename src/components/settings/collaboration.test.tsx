/**
 * ⛔⛔ **SETTINGS → COLLABORATION — A SECOND STUN SERVER COULD NOT BE TYPED.**
 *
 * ▶ § F-07 makes the server list *"user-substitutable in Settings"*. The box
 * was controlled by `asLines(asList(text))` — the stored list, re-joined — and
 * `asList` drops empty lines. So the instant `Enter` made the empty second line,
 * that keystroke was normalised away: the caret jumped back to the end of the
 * first server, and there was no way to start a second one short of pasting.
 *
 * ⚠ Driven through the real preferences store, because the defect was the
 * round trip through it.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import '../../i18n';

import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { applySettings, useSettingsDraft } from '../../state/settingsDraft';

import { CollaborationSection } from './CollaborationSection';

beforeEach(() => {
  resetPreferencesForTest();
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
});

describe('⛔⛔ the STUN server list', () => {
  /**
   * ⛔ TASK-LEGAL1 (2026-12-04): asking a STUN server tells it this computer's public address,
   * and the defaults are Google's. Said beside the setting, as the EULA says it.
   */
  it('says whose the default servers are, and what asking one tells them', () => {
    render(<CollaborationSection />);
    const hint = screen.getByTestId('stun-whose');
    expect(hint).toHaveTextContent("Google's public STUN servers");
    expect(hint).toHaveTextContent('public IP address');
  });

  // ⚠ The list is staged and written by Apply (2026-11-17: Settings saves nothing until Apply).
  it('⛔⛔ keeps the new line Enter makes, so a second server can be typed', async () => {
    render(<CollaborationSection />);
    const box = screen.getByTestId<HTMLTextAreaElement>('stun-servers');
    fireEvent.focus(box);

    fireEvent.change(box, { target: { value: 'stun:one.example:3478\n' } });
    expect(box.value, 'Enter was swallowed — the second line never appeared').toBe(
      'stun:one.example:3478\n',
    );

    fireEvent.change(box, { target: { value: 'stun:one.example:3478\nstun:two.example:3478' } });
    fireEvent.blur(box);
    await act(() => applySettings());

    expect(usePreferences.getState().collaboration.stun).toEqual([
      'stun:one.example:3478',
      'stun:two.example:3478',
    ]);
  });

  it('⚠ tidies the list when the producer leaves the box, not while they type', async () => {
    render(<CollaborationSection />);
    const box = screen.getByTestId<HTMLTextAreaElement>('stun-servers');
    fireEvent.focus(box);

    fireEvent.change(box, {
      target: { value: '  stun:one.example:3478 \n\n stun:two.example:3478 ' },
    });
    fireEvent.blur(box);

    expect(box.value).toBe('stun:one.example:3478\nstun:two.example:3478');
    await act(() => applySettings());
    expect(usePreferences.getState().collaboration.stun).toEqual([
      'stun:one.example:3478',
      'stun:two.example:3478',
    ]);
  });

  it('⚠ follows the stored list when it changes while nobody is typing', () => {
    render(<CollaborationSection />);
    const box = screen.getByTestId<HTMLTextAreaElement>('stun-servers');
    const { collaboration, update } = usePreferences.getState();
    fireEvent.focus(box);
    fireEvent.blur(box);

    // A reset from elsewhere must reach the box, not be hidden behind a draft.
    act(() => {
      update({ collaboration: { ...collaboration, stun: ['stun:reset.example:3478'] } });
    });
    expect(screen.getByTestId<HTMLTextAreaElement>('stun-servers').value).toBe(
      'stun:reset.example:3478',
    );
  });
});
