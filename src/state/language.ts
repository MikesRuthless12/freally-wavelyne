/**
 * ⛔ **A language another window chose reaches this one** — CRS4, 2026-09-24.
 *
 * ▶ Every window reads the preferences file once, at startup, and a detached
 * window used to keep the language it opened in for the rest of the session:
 * switch to Deutsch in the main window and the detached mixer went on reading
 * in English. `preferences.ts` now re-reads the document when a window takes
 * focus; this is the language's half of acting on it, beside the theme's half
 * in `theme.ts`.
 *
 * ⚠ **`initialLocale` decides**, exactly as it does at startup in `main.tsx`,
 * so a stored locale Wavelyne does not ship falls back the same way here.
 */

import i18n, { initialLocale } from '../i18n';

import { whenPreferencesArrive, type Preferences } from './preferences';

/** What a window does when another window's preferences arrive. */
export async function followLanguage(next: Preferences, before: Preferences): Promise<void> {
  if (next.locale === before.locale) return;
  const wanted = initialLocale(next.locale);
  // ⚠ Awaitable since TASK-679D: a language other than English is a chunk loaded
  // when chosen, so the switch lands when it has loaded.
  if (wanted !== i18n.language) await i18n.changeLanguage(wanted);
}

whenPreferencesArrive((next, before) => {
  void followLanguage(next, before);
});
