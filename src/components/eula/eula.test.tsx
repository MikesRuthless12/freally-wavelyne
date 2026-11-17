/**
 * ⛔ **The first-run gate holds by keyboard, in every state it has** — CRB18.
 *
 * ▶ `useModalKeys` focuses the first control when the dialog OPENS, and the
 * agreement is "open" the whole time — so pressing *Decline* unmounted the
 * focused button, swapped in the declined card, and left focus on `<body>`.
 * The trap only runs on a key pressed INSIDE the dialog, so the next `Tab`
 * went straight to the titlebar behind the opaque scrim. The same happened on
 * *Read it again*. § F-27's "nothing works until Agree" held by mouse only.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { Eula } from './Eula';
import { resetPreferencesForTest } from '../../state/preferences';

vi.mock('../../lib/backend', () => ({
  hasBackend: () => false,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined, error: undefined })),
}));

beforeEach(() => {
  resetPreferencesForTest();
});

describe('the agreement keeps focus inside itself', () => {
  it('focuses the agreement text when it first appears', () => {
    render(<Eula />);
    expect(document.activeElement).toBe(screen.getByTestId('eula-text'));
  });

  it('⛔ moves focus onto "Read it again" when Decline swaps the card', () => {
    render(<Eula />);
    const decline = screen.getByTestId('eula-decline');
    decline.focus();
    fireEvent.click(decline);

    // ⚠ Where focus LANDS: the one control the declined card has — not
    // `<body>`, from which `Tab` walks into the titlebar behind the scrim.
    expect(document.activeElement).toBe(screen.getByTestId('eula-notice-action'));
  });

  it('⛔ moves focus back into the agreement on "Read it again"', () => {
    render(<Eula />);
    fireEvent.click(screen.getByTestId('eula-decline'));
    const reopen = screen.getByTestId('eula-notice-action');
    reopen.focus();
    fireEvent.click(reopen);

    expect(document.activeElement).toBe(screen.getByTestId('eula-text'));
  });
});
