/**
 * ⛔⛔ **THE SESSION CARD'S KEYBOARD CONTRACT** — the gate for a defect that
 * shipped, and that 153 green e2e tests did not see.
 *
 * `SessionCard.tsx` called `useModalKeys(open, closeSessionCard)` and **threw
 * the return value away**, so neither the `ref` nor the `onKeyDown` was ever
 * attached to the dialog. Found on 2026-09-09 by driving the shipped binary:
 *
 * - `Esc` did nothing, with focus on the card's own Close button.
 * - Focus never entered the dialog when it opened.
 * - `Tab` walked the chrome **behind the scrim** — five presses reached
 *   `window-close`, one `Enter` from closing the application with a modal up.
 *
 * ⚠ **Why no existing test could catch it.** `sessioncard.test.ts` asserts over
 * the drawn canvas, which was always right; the e2e suite never pressed `Esc`
 * on this dialog. The defect is in the *binding*, which is invisible to both.
 *
 * ⛔ **This asserts on BEHAVIOUR, not on the source.** A test that grepped for
 * `keys.onKeyDown` would be the vacuous shape this repository keeps recording —
 * it would pass on a binding that was present and wrong.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { closeSessionCard, openSessionCard, useSessionCard } from '../../state/sessionCard';

import { focusableIn } from '../motion/useModal';

import { SessionCard } from './SessionCard';

afterEach(() => {
  closeSessionCard();
  vi.restoreAllMocks();
});

/** Opens the card with facts on it, the way `Ctrl+Shift+C` does. */
function openWithFacts() {
  useSessionCard.setState({
    open: true,
    facts: {
      bpm: 120,
      scaleRoot: 0,
      scaleKind: 'major',
      seconds: 0,
      shape: [],
      tracks: 4,
      clips: 0,
    },
    includeRoomCode: false,
    problem: undefined,
    saved: false,
  });
}

describe('the session card is a modal, and behaves like one', () => {
  it('⛔⛔ closes on Escape', () => {
    openWithFacts();
    render(<SessionCard />);

    expect(screen.getByTestId('session-card')).toBeInTheDocument();

    // ⚠ On the dialog, which is where a modal's key handler lives. Before the
    // fix this did nothing at all, from anywhere.
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });

    expect(useSessionCard.getState().open).toBe(false);
  });

  it('⛔ still closes on its Close button', () => {
    openWithFacts();
    render(<SessionCard />);

    fireEvent.click(screen.getByTestId('session-card-close'));

    expect(useSessionCard.getState().open).toBe(false);
  });

  it('⛔⛔ traps Tab inside the dialog rather than letting it reach the chrome behind', () => {
    openWithFacts();
    render(<SessionCard />);

    const dialog = screen.getByRole('dialog');
    // ⛔ The `ref` is what makes the trap possible: `useModalKeys` reads the
    // focusable children off it. Unbound, `Tab` fell through to the titlebar.
    // ⚠ **`focusableIn`, not a selector of my own.** A hand-written one counted
    // the room-code checkbox, which is DISABLED with no room open — and
    // `focusableIn` excludes it on purpose, because parking focus on a control
    // that cannot be pressed is not a trap, it is a dead end. The test and the
    // code have to mean the same thing by "focusable" or the gate measures the
    // difference between two definitions.
    const focusable = focusableIn(dialog);
    expect(focusable.length).toBeGreaterThan(0);

    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    expect(first).toBeDefined();
    expect(last).toBeDefined();
    last?.focus();
    fireEvent.keyDown(dialog, { key: 'Tab' });

    // ⛔⛔ **THE WRAP, not "still inside".** Asserting `dialog.contains(...)`
    // was un-failable: with no handler bound, focus simply does not move, so it
    // is still on `last` — still inside the dialog — and the test passed over
    // the exact defect it was written for. Watched red on 2026-09-09 only after
    // it was changed to name where focus must LAND.
    expect(document.activeElement).toBe(first);
  });

  it('⛔ TASK-437I: Save is its one rendered key; Copy an icon beside it, Close an icon in its bar', () => {
    openWithFacts();
    render(<SessionCard />);
    const keys = screen.getByRole('dialog').querySelectorAll('.wavelyne-hard-button');
    expect([...keys].map((key) => key.getAttribute('data-testid'))).toEqual(['session-card-save']);
    expect(screen.getByTestId('session-card-copy')).toHaveClass('wavelyne-kit-cap');
    // ⚠ This file renders without the catalogues: a name is its key.
    expect(screen.getByTestId('session-card-copy')).toHaveAccessibleName('sessionCard.copy');
    const close = screen.getByTestId('session-card-close');
    expect(close).toHaveClass('wavelyne-kit-cap');
    expect(close.closest('header')).not.toBeNull();
  });

  it('⚠ the three actions are real buttons, not bare text', () => {
    openWithFacts();
    render(<SessionCard />);

    // ⛔ They carried NO class at all and rendered as unstyled text against the
    // dialog's edge. Owner, 2026-09-09: *"the Save/Copy/Close need to be actual
    // buttons"*.
    for (const id of ['session-card-save', 'session-card-copy', 'session-card-close']) {
      const button = screen.getByTestId(id);
      expect(button.tagName).toBe('BUTTON');
      expect(button.className).not.toBe('');
    }
  });

  it('⚠ the dialog is sized by its content, not by the settings shell', () => {
    openWithFacts();
    render(<SessionCard />);

    // ⛔ `.wavelyne-modal` alone is `height: min(620px, 100%)` — right for Settings,
    // which fills it, and a third of dead white space around this card.
    const dialog = screen.getByRole('dialog');
    expect(dialog.className).toContain('wavelyne-modal-card');
  });
});

describe('the card opens through the store the shortcut uses', () => {
  it('openSessionCard marks it open', () => {
    void openSessionCard();
    expect(useSessionCard.getState().open).toBe(true);
  });
});
