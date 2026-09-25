/**
 * ⛔ **A language another window chose reaches this one** — CRS4.
 *
 * ▶ A detached window kept the language it opened in: switching to Deutsch in
 * the main window left the detached mixer in English until it was reopened.
 */

import { afterEach, describe, expect, it } from 'vitest';

import i18n from '../i18n';

import { followLanguage } from './language';
import { usePreferences, type Preferences } from './preferences';

function prefs(locale: string): Preferences {
  return { ...usePreferences.getState(), locale };
}

afterEach(async () => {
  await i18n.changeLanguage('en');
});

describe('another window changes the language', () => {
  it('⛔ this window follows it', async () => {
    await i18n.changeLanguage('en');
    followLanguage(prefs('de'), prefs('en'));
    await Promise.resolve();
    expect(i18n.language).toBe('de');
  });

  it('⚠ a locale Wavelyne does not ship falls back as it does at startup', async () => {
    await i18n.changeLanguage('de');
    followLanguage(prefs('xx-not-a-locale'), prefs('de'));
    await Promise.resolve();
    expect(i18n.language).toBe('en');
  });
});
