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

import { sayRefusalsWith } from '../lib/refusal';

import { DEFAULT_LOCALE, LOCALE_CODES, directionOf } from './locales';

/** One namespace's catalogues, as `import.meta.glob` hands them over. */
type Found = Record<string, { default: Record<string, unknown> }>;

/**
 * ⚠ **Each catalogue a glob found, keyed by its file's name** — `./locales/de.json`
 * and `./score/de.json` are both `de`. One mapping for both namespaces (M2's
 * `/simplify`, 2026-10-30); ⚠ the globs stay one per namespace, because Vite
 * reads each `import.meta.glob` call's literal at build time.
 */
function byLocale(found: Found): Readonly<Record<string, Record<string, unknown>>> {
  return Object.fromEntries(
    Object.entries(found).map(([file, module]) => [
      file.replace(/^.*\/|\.json$/g, ''),
      module.default,
    ]),
  );
}

/**
 * ⛔ **Throws unless `catalogs` holds exactly the declared locales**, both ways:
 * a declared locale with no file renders as raw keys (or, for the score
 * namespace, in English) and nothing on screen says why, and one file too many
 * is a record bundled as a language. `locales.test.ts` checks `LOCALES`
 * against the files on disk; this closes the loop at import, not on screen.
 */
function everyLocale(catalogs: Readonly<Record<string, unknown>>, namespace: string): void {
  const found = Object.keys(catalogs).length;
  if (found !== LOCALE_CODES.length || LOCALE_CODES.some((code) => !(code in catalogs))) {
    throw new Error(
      `${namespace}: catalogues for ${found} locales on disk, but ${LOCALE_CODES.length} declared`,
    );
  }
}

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
export const CATALOGS = byLocale(
  import.meta.glob<{ default: Record<string, unknown> }>('./locales/*.json', { eager: true }),
);
everyLocale(CATALOGS, 'translation');

/**
 * ⛔⛔ **HANDSCORE'S CATALOGUES: THE `score` NAMESPACE** — TASK-354.
 *
 * ▶ Freally Handscore's page comes into Wavelyne in M2–M5, and its eighteen
 * catalogues came first, as a namespace of their own: the page asks for
 * `t('score:transport.play')` or `useTranslation('score')`, keeps its own key
 * names, and renames none of ours. `translation` stays the default, so every
 * `t()` already in `src/` means what it meant.
 *
 * ⚠ **Bundled exactly as the catalogues above are**, for the same reason: a
 * namespace fetched on first use is a network request, and charter rule 3 has
 * none to give it. ⛔ The glob skips `left-out.json`, the list of the keys
 * that stayed behind (every generation string) — it is a record, not a
 * language, and globbed in it would count as a nineteenth "locale".
 */
export const SCORE_CATALOGS = byLocale(
  import.meta.glob<{ default: Record<string, unknown> }>(
    ['./score/*.json', '!./score/left-out.json'],
    { eager: true },
  ),
);
everyLocale(SCORE_CATALOGS, 'score');

const resources = Object.fromEntries(
  Object.entries(CATALOGS).map(([code, translation]) => [
    code,
    // ⚠ Never missing — `everyLocale` threw above if one were; the `?? {}` is
    // for the index's type, never a fallback anything reaches.
    { translation, score: SCORE_CATALOGS[code] ?? {} },
  ]),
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
  // ⚠ Both namespaces named, `translation` the default (TASK-354).
  ns: ['translation', 'score'],
  defaultNS: 'translation',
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

// ⛔ A refusal that carries a catalogue key is said in the producer's language (398.2 T6,
// `lib/refusal.ts`): handed over from here so `lib/backend.ts`, the splash window's too, never
// imports the catalogues. ⚠ `replace`, not the options: a refusal's values are values only.
sayRefusalsWith((key, values) => (i18n.exists(key) ? i18n.t(key, { replace: values }) : null));

export default i18n;
