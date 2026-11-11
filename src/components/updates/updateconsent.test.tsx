/**
 * ⛔⛔ **NOTHING IS CONTACTED BEFORE SOMEBODY ANSWERS** — charter rule 3, § F-32.
 *
 * ▶ The dialog exists so that the About page's *"no automatic connections of any
 * kind"* stays literally true while a producer still meets the update prompt at
 * launch. ⚠ That claim rests on two things these assert: the question is asked
 * before anything is switched on, and **"no" is recorded** rather than merely
 * dismissed — a refusal that is not written down is a question asked again at
 * every launch until the producer gives in.
 */

import { render, screen, fireEvent } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

/**
 * ⚠ One ordered log for the two things CRB7 is about: the preferences write
 * reaching the backend, and the launch check being asked for.
 */
const order: string[] = [];

const checkAtLaunch = vi.fn(() => {
  order.push('checkAtLaunch');
  return Promise.resolve();
});
vi.mock('../../state/updates', () => ({ checkAtLaunch }));

// ⚠ A backend, so the preferences write is a command this test can see arrive —
// which is the thing Rust's `may_check` reads the flag back from.
const callBackend = vi.fn((command: string, args?: Record<string, unknown>) => {
  order.push(command === 'preferences_write' ? `write ${String(args?.document)}` : command);
  return Promise.resolve(undefined);
});
vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const { usePreferences, resetPreferencesForTest } = await import('../../state/preferences');
const { UpdateConsent } = await import('./UpdateConsent');

beforeEach(() => {
  resetPreferencesForTest();
  checkAtLaunch.mockClear();
  callBackend.mockClear();
  order.length = 0;
});

afterEach(() => {
  resetPreferencesForTest();
});

describe('UpdateConsent', () => {
  /**
   * ⛔ A fresh install has never been asked, so the question is put — and the
   * stored flag is still off while it is on screen.
   */
  it('asks on a fresh install, with nothing switched on yet', () => {
    render(<UpdateConsent />);
    expect(screen.getByTestId('update-consent')).toBeTruthy();
    expect(usePreferences.getState().updateCheckAtLaunch).toBe(false);
    expect(checkAtLaunch).not.toHaveBeenCalled();
  });

  it('never asks again once it has been answered', () => {
    usePreferences.getState().update({ updateCheckAsked: true });
    render(<UpdateConsent />);
    expect(screen.queryByTestId('update-consent')).toBeNull();
  });

  it('switches the launch check on and runs it when the producer says yes', () => {
    render(<UpdateConsent />);
    fireEvent.click(screen.getByTestId('update-consent-yes'));

    expect(usePreferences.getState().updateCheckAtLaunch).toBe(true);
    expect(usePreferences.getState().updateCheckAsked).toBe(true);
    // ⚠ The launch they consented to is this one, not the next one.
    expect(checkAtLaunch).toHaveBeenCalledTimes(1);
  });

  /**
   * ⛔⛔ **THE ONE THAT MATTERS MOST.** "No" must leave the flag off AND record
   * that the question was put. Writing only the first would re-ask for ever.
   */
  it('records a refusal rather than just closing', () => {
    render(<UpdateConsent />);
    fireEvent.click(screen.getByTestId('update-consent-no'));

    expect(usePreferences.getState().updateCheckAtLaunch).toBe(false);
    expect(usePreferences.getState().updateCheckAsked).toBe(true);
    expect(checkAtLaunch).not.toHaveBeenCalled();
  });

  // ⚠ The basis on which the question can be answered at all.
  it('says what would be sent', () => {
    render(<UpdateConsent />);
    const body = screen.getByTestId('update-consent-body').textContent ?? '';
    expect(body).toMatch(/sends? nothing|send nothing/i);
  });

  /**
   * ⛔⛔ **CRB7 — THE CHECK THE PRODUCER CONSENTED TO WAS REFUSED.** Rust's
   * `may_check` reads the stored document, and `update()` only schedules that
   * write for 250 ms later — so the check fired straight after it met a flag
   * that was still off on disk, answered `refused`, and the producer who had
   * just said yes saw nothing at all.
   */
  it('⛔⛔ sends the consent to disk BEFORE asking for the check', () => {
    render(<UpdateConsent />);
    fireEvent.click(screen.getByTestId('update-consent-yes'));

    const check = order.indexOf('checkAtLaunch');
    const write = order.findIndex((entry) => entry.startsWith('write '));
    expect(check, 'the check was never asked for').toBeGreaterThanOrEqual(0);
    expect(
      write,
      'no preferences write had reached the backend when the check ran',
    ).toBeGreaterThanOrEqual(0);
    expect(write, 'the check ran ahead of the write Rust reads the flag from').toBeLessThan(check);
    // ⚠ And the write carries the flag, not merely *a* write.
    const written = JSON.parse(order[write]?.slice('write '.length) ?? '{}') as {
      updateCheckAtLaunch?: unknown;
    };
    expect(written.updateCheckAtLaunch).toBe(true);
  });
});

/**
 * ⛔⛔ **SB4 — A MODAL OWES ITS KEYBOARD CONTRACT.** It hand-rolled half of
 * `useModalKeys`: it focused itself, but it trapped nothing and stopped
 * nothing, so `Space` over the question started playback behind it and `Tab`
 * walked out into the titlebar.
 */
describe('UpdateConsent is a modal, and behaves like one', () => {
  it('⛔ puts focus on the first answer when it opens', () => {
    render(<UpdateConsent />);
    // ⛔ Where focus LANDS. The old version focused the dialog box itself, which
    // is inside the dialog too — "contains" would have passed over it.
    expect(document.activeElement).toBe(screen.getByTestId('update-consent-yes'));
  });

  it('⛔⛔ wraps Tab from the last answer back to the first', () => {
    render(<UpdateConsent />);
    const no = screen.getByTestId('update-consent-no');
    no.focus();
    fireEvent.keyDown(no, { key: 'Tab' });
    expect(document.activeElement).toBe(screen.getByTestId('update-consent-yes'));
  });

  it('⛔⛔ does not let Space reach the application behind it', () => {
    const behind = vi.fn();
    window.addEventListener('keydown', behind);
    try {
      render(<UpdateConsent />);
      fireEvent.keyDown(screen.getByTestId('update-consent-yes'), { key: ' ', code: 'Space' });
      expect(
        behind,
        'Space reached the window — the transport would have started',
      ).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', behind);
    }
  });

  it('⚠ has no Escape — "no" is an answer that has to be given, not dodged', () => {
    render(<UpdateConsent />);
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    expect(screen.getByTestId('update-consent')).toBeTruthy();
    expect(usePreferences.getState().updateCheckAsked).toBe(false);
  });
});

describe('⛔ THE LAYOUT PASS (TASK-437I) — one rendered key, the other answer worded', () => {
  it('Yes is the ONE rendered key, No a text button, both still answers', () => {
    render(<UpdateConsent />);
    const yes = screen.getByTestId('update-consent-yes');
    expect(Array.from(document.querySelectorAll('.wavelyne-hard-button'))).toEqual([yes]);
    expect(yes).toHaveAttribute('data-primary', 'true');
    const no = screen.getByTestId('update-consent-no');
    expect(no).toHaveClass('wavelyne-textbutton');
    fireEvent.click(no);
    expect(usePreferences.getState().updateCheckAsked).toBe(true);
    expect(usePreferences.getState().updateCheckAtLaunch).toBe(false);
  });
});
