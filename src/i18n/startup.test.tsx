/**
 * Which language Ronin opens in, and whether the choice survives quitting.
 *
 * ⛔ **Two defects this file exists for, both found by review rather than by a
 * test.** `initialLocale` was given a `stored` parameter and a doc comment
 * stating the precedence rule — and nothing ever passed it, so the rule was
 * really enforced by a line in `main.tsx` that skipped the validation. And the
 * footer's picker changed the language without persisting it, so which of
 * Ronin's two pickers a user happened to reach decided whether their language
 * came back.
 */

import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';

import '.';

import { LanguagePicker } from '../components/LanguagePicker';
import { resetPreferencesForTest, usePreferences } from '../state/preferences';

import { initialLocale } from '.';
import { DEFAULT_LOCALE } from './locales';

beforeEach(() => {
  resetPreferencesForTest();
});

describe('the language Ronin opens in', () => {
  it('honours a stored choice over the machine', () => {
    // ⚠ Somebody who went looking for the picker meant it. Falling back to the
    // OS language next launch is exactly what sends them looking again.
    expect(initialLocale('ja')).toBe('ja');
  });

  it('⛔ falls back to English for a stored language Ronin does not ship', () => {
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

describe('the footer picker', () => {
  it('⛔ remembers the choice, the same as Settings → Language', async () => {
    // ⛔ Two pickers on one screen where one silently forgets is worse than one
    // picker: whichever the user happens to reach decides whether their
    // language survives quitting.
    const user = userEvent.setup();
    render(<LanguagePicker />);
    await user.selectOptions(screen.getByTestId('language-picker'), 'de');
    expect(usePreferences.getState().locale).toBe('de');
  });
});
