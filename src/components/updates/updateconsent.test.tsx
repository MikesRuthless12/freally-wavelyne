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

const checkAtLaunch = vi.fn(() => Promise.resolve());
vi.mock('../../state/updates', () => ({ checkAtLaunch }));

const { usePreferences, resetPreferencesForTest } = await import('../../state/preferences');
const { UpdateConsent } = await import('./UpdateConsent');

beforeEach(() => {
  resetPreferencesForTest();
  checkAtLaunch.mockClear();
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
});
