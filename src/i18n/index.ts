/**
 * i18next setup.
 *
 * ⛔ All 18 catalogs are imported statically and bundled. They are small, and a
 * lazily-fetched catalog is a network request — charter rule 3 says the only
 * traffic Wavelyne makes is a peer connection the user opened. A DAW that reaches
 * for a JSON file to render its own menus is a DAW that does not work offline.
 */

import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';

import { DEFAULT_LOCALE, LOCALE_CODES, directionOf } from './locales';

/**
 * Every catalogue, keyed by locale code.
 *
 * ⛔ **Derived, not listed.** This was eighteen `import` lines plus an
 * eighteen-entry object, which is the fifth hand-written list of eighteen in
 * the project and the only one with no gate: add a locale, forget one of the
 * two lines, and every unit test passes while the whole language renders as
 * raw keys — caught only by the Playwright sweep at the far end of the run.
 *
 * ⚠ `eager: true` keeps them **statically bundled**, which is the point:
 * charter rule 3 means a catalogue is never fetched. Vite resolves this glob
 * at build time, so it is not a runtime directory read.
 */
export const CATALOGS: Readonly<Record<string, Record<string, unknown>>> = Object.fromEntries(
  Object.entries(
    import.meta.glob<{ default: Record<string, unknown> }>('./locales/*.json', { eager: true }),
  ).map(([path, module]) => [path.replace(/^\.\/locales\/|\.json$/g, ''), module.default]),
);

// ⛔ The glob and `LOCALES` must agree. `locales.test.ts` already checks
// `LOCALES` against the files on disk in both directions, so asserting the same
// count here closes the loop: a catalogue file that exists but is not declared,
// or a declared locale with no file, now fails at import rather than on screen.
if (Object.keys(CATALOGS).length !== LOCALE_CODES.length) {
  throw new Error(
    `${Object.keys(CATALOGS).length} catalogues on disk but ${LOCALE_CODES.length} locales declared`,
  );
}

const resources = Object.fromEntries(
  Object.entries(CATALOGS).map(([code, translation]) => [code, { translation }]),
);

/**
 * The locale the app should start in.
 *
 * ⚠ **The stored choice wins over the machine's.** Somebody who went looking
 * for the language picker meant it; falling back to the OS language on the next
 * launch is exactly the failure that sends them looking again. `null` — the
 * default — means "follow the machine", which is a real choice rather than an
 * absent one.
 *
 * ⚠ An unshipped language falls back to English rather than to a
 * half-translated near-match.
 */
export function initialLocale(stored?: string | null): string {
  if (typeof stored === 'string' && LOCALE_CODES.includes(stored)) return stored;
  const preferred = typeof navigator === 'undefined' ? [] : navigator.languages;
  for (const candidate of preferred ?? []) {
    if (LOCALE_CODES.includes(candidate)) return candidate;
    const base = candidate.split('-')[0];
    if (base !== undefined && LOCALE_CODES.includes(base)) return base;
  }
  return DEFAULT_LOCALE;
}

/**
 * Puts the language and its direction on `<html>`.
 *
 * ⛔ Both, together. Setting `lang` without `dir` is how an Arabic UI renders
 * left to right with correct words in the wrong order.
 */
export function applyDocumentLocale(code: string): void {
  if (typeof document === 'undefined') return;
  document.documentElement.lang = code;
  document.documentElement.dir = directionOf(code);
}

void i18n.use(initReactI18next).init({
  resources,
  lng: initialLocale(),
  fallbackLng: DEFAULT_LOCALE,
  interpolation: {
    // React escapes for us; i18next doing it again produces `&amp;amp;`.
    escapeValue: false,
  },
  // ⚠ `returnEmptyString: false` governs EMPTY values, not MISSING keys —
  // `fallbackLng` above already means a missing key renders the English string,
  // never the key itself.
  //
  // ⛔ That is the right behaviour for a **user** and the wrong one for a
  // **gate**, so the gate does not live here: `locales.test.ts` asserts exact
  // key parity across all 18 catalogues in both directions, and a key cannot go
  // missing without that going red. ⚠ It also means the sweep's "did a key leak
  // into the UI?" assertion can never fire on its own — which is why the sweep
  // also compares each locale's rendering against English.
  returnEmptyString: false,
});

applyDocumentLocale(i18n.language);
i18n.on('languageChanged', applyDocumentLocale);

export default i18n;
