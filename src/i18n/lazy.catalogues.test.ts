/**
 * ⛔⛔ **ONE LANGUAGE HELD, NOT EIGHTEEN** — TASK-679D (the owner, 2026-11-14:
 * *"not slow and hogging the ram and cpu usage across the board"*).
 *
 * ▶ All eighteen catalogues of both namespaces — about 5.5 MB of text — were
 * bundled into the application's one script and parsed into every window at
 * start-up: the main window and each panel window held every language a
 * producer never chose, and the script itself was the size it was because of
 * them. ⛔ Now English (the fallback) is in the bundle and every other language
 * is a chunk of its own, loaded when it is chosen.
 *
 * ⚠ **Still never fetched from anywhere**: a chunk is part of the application,
 * served from its own bundle like the stage's and the lessons' — charter rule 3
 * holds. A fresh module instance per file, so this sees start-up as it is.
 */

import { describe, expect, it } from 'vitest';

import i18n from '.';
import { DEFAULT_LOCALE, LOCALE_CODES } from './locales';

describe('⛔ the catalogues at start-up', () => {
  it('⛔ hold English and no other language', () => {
    expect(i18n.hasResourceBundle(DEFAULT_LOCALE, 'translation')).toBe(true);
    expect(i18n.hasResourceBundle(DEFAULT_LOCALE, 'score')).toBe(true);
    const held = LOCALE_CODES.filter(
      (code) =>
        code !== DEFAULT_LOCALE &&
        (i18n.hasResourceBundle(code, 'translation') || i18n.hasResourceBundle(code, 'score')),
    );
    expect(held, 'languages held before anybody chose them').toEqual([]);
  });

  it('⛔ load a language, both namespaces, when it is chosen — and it reads in it at once', async () => {
    await i18n.changeLanguage('de');
    expect(i18n.hasResourceBundle('de', 'translation')).toBe(true);
    expect(i18n.hasResourceBundle('de', 'score')).toBe(true);
    expect(i18n.language).toBe('de');
    expect(document.documentElement.lang).toBe('de');
    // ⚠ A word that differs from English, so the read is German's own.
    expect(i18n.t('language.label')).toBe('Sprache');
    // ⚠ And a right-to-left language turns the page as it lands.
    await i18n.changeLanguage('ar');
    expect(document.documentElement.dir).toBe('rtl');
    await i18n.changeLanguage(DEFAULT_LOCALE);
  });
});
