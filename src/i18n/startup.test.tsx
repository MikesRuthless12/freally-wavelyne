/**
 * Which language Wavelyne opens in, and whether the choice survives quitting.
 *
 * ⛔ **Two defects this file exists for, both found by review rather than by a
 * test.** `initialLocale` was given a `stored` parameter and a doc comment
 * stating the precedence rule — and nothing ever passed it, so the rule was
 * really enforced by a line in `main.tsx` that skipped the validation. And the
 * footer's picker changed the language without persisting it, so which of
 * Wavelyne's two pickers a user happened to reach decided whether their language
 * came back.
 *
 * ⚠ **There is only one picker now** — the footer went on 2026-08-25 and
 * Settings → Language is the whole of it. The second defect is therefore
 * unreachable by construction, which is a better fix than the test was. The
 * assertion stays, pointed at the surviving control: *persisting* is the part
 * that has to keep being true, and it is a property of that component rather
 * than of there having been two.
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import '.';

import { LanguageSection } from '../components/settings/LanguageSection';
import { resetPreferencesForTest, usePreferences } from '../state/preferences';
import { applySettings } from '../state/settingsDraft';

import { initialLocale } from '.';
import { DEFAULT_LOCALE } from './locales';

beforeEach(() => {
  resetPreferencesForTest();
});

describe('the language Wavelyne opens in', () => {
  it('honours a stored choice over the machine', () => {
    // ⚠ Somebody who went looking for the picker meant it. Falling back to the
    // OS language next launch is exactly what sends them looking again.
    expect(initialLocale('ja')).toBe('ja');
  });

  it('⛔ falls back to English for a stored language Wavelyne does not ship', () => {
    // ⛔ THE test. A corrupted or hand-edited preferences file, or a locale
    // dropped in a later version. Handing it straight to i18next leaves the
    // interface in the fallback language with `lang` and `dir` set to a code
    // that means nothing — and `dir` is how Arabic renders at all.
    expect(initialLocale('kl')).toBe(DEFAULT_LOCALE);
    expect(initialLocale('not-a-language')).toBe(DEFAULT_LOCALE);
    expect(initialLocale('')).toBe(DEFAULT_LOCALE);
  });

  it('treats no stored choice as "follow the machine", not as English', () => {
    // ⚠ `null` is a real value and it is the default.
    expect(initialLocale(null)).toBe(initialLocale());
  });
});

describe('Settings → Language', () => {
  it('⛔ remembers the choice', async () => {
    // ⛔ Without this, the application falls back to the machine's language on
    // every launch — which is exactly wrong for the one user who went looking
    // for this control.
    // ⚠ Remembered by Apply (2026-11-17: Settings saves nothing until Apply or OK).
    const user = userEvent.setup();
    render(<LanguageSection />);
    await user.selectOptions(screen.getByTestId('settings-language'), 'de');
    expect(usePreferences.getState().locale).not.toBe('de');
    await act(() => applySettings());
    expect(usePreferences.getState().locale).toBe('de');
  });
});
