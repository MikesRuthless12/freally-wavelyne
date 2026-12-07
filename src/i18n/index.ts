/**
 * i18next setup.
 *
 * ⛔⛔ **ENGLISH IN THE BUNDLE, EVERY OTHER LANGUAGE A CHUNK OF ITS OWN** —
 * TASK-679D (the owner, 2026-11-14: *"not slow and hogging the ram and cpu
 * usage across the board"*). ▶ All eighteen catalogues of both namespaces were
 * imported statically — about 5.5 MB of text in the application's one script —
 * and parsed into every window at start-up, so the main window and each panel
 * window held seventeen languages nobody had chosen. Now English, the fallback,
 * is bundled, and a language is loaded when it is chosen (`main.tsx` waits for
 * the stored one before the first render, so nothing flashes in English).
 *
 * ⛔ **Still never fetched from anywhere.** A chunk is part of the application,
 * served from its own bundle exactly as the stage's and the lessons' are — no
 * request leaves the machine, and charter rule 3 (the only traffic Wavelyne
 * makes is a peer connection the user opened) holds. ⚠ The old note here said a
 * lazy catalogue *"is a network request"*; for a chunk of the built bundle it
 * is not.
 */

import i18n, { type BackendModule } from 'i18next';
import { initReactI18next } from 'react-i18next';

import { sayRefusalsWith } from '../lib/refusal';

import { DEFAULT_LOCALE, LOCALE_CODES, directionOf } from './locales';
import english from './locales/en.json';
import englishScore from './score/en.json';
import englishTags from './tags/en.json';

/** One namespace's catalogues, as a lazy `import.meta.glob` hands them over. */
type Loaders = Record<string, () => Promise<{ default: Record<string, unknown> }>>;

/**
 * ⚠ **Each catalogue a glob found, keyed by its file's name** — `./locales/de.json`
 * and `./score/de.json` are both `de`. One mapping for both namespaces (M2's
 * `/simplify`, 2026-10-30); ⚠ the globs stay one per namespace, because Vite
 * reads each `import.meta.glob` call's literal at build time.
 */
function byLocale(found: Loaders): Readonly<Record<string, Loaders[string]>> {
  return Object.fromEntries(
    Object.entries(found).map(([file, load]) => [file.replace(/^.*\/|\.json$/g, ''), load]),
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
 * ⛔ **Every catalogue's loader, keyed by locale code.**
 *
 * ⛔ **Derived, not listed.** This was eighteen `import` lines plus an
 * eighteen-entry object, which is the fifth hand-written list of eighteen in
 * the project and the only one with no gate: add a locale, forget one of the
 * two lines, and every unit test passes while the whole language renders as
 * raw keys — caught only by the Playwright sweep at the far end of the run.
 *
 * ⚠ **Lazy since TASK-679D**: Vite resolves the glob at build time and makes
 * each file a chunk of the bundle; nothing is read from a directory at run time.
 */
const LOADERS: Readonly<Record<string, Loaders[string]>> = {
  ...byLocale(
    import.meta.glob<{ default: Record<string, unknown> }>([
      './locales/*.json',
      '!./locales/en.json',
    ]),
  ),
  // ⚠ English is the bundle's own (above), so the glob leaves it out — a file
  // both imported and globbed would be a chunk that is never split off.
  [DEFAULT_LOCALE]: () => Promise.resolve({ default: english }),
};
everyLocale(LOADERS, 'translation');

/**
 * ⛔⛔ **HANDSCORE'S CATALOGUES: THE `score` NAMESPACE** — TASK-354.
 *
 * ▶ Freally Handscore's page comes into Wavelyne in M2–M5, and its eighteen
 * catalogues came first, as a namespace of their own: the page asks for
 * `t('score:transport.play')` or `useTranslation('score')`, keeps its own key
 * names, and renames none of ours. `translation` stays the default, so every
 * `t()` already in `src/` means what it meant.
 *
 * ⚠ **Loaded exactly as the catalogues above are.** ⛔ The glob skips
 * `left-out.json`, the list of the keys that stayed behind (every generation
 * string) — it is a record, not a language, and globbed in it would count as a
 * nineteenth "locale".
 */
const SCORE_LOADERS: Readonly<Record<string, Loaders[string]>> = {
  ...byLocale(
    import.meta.glob<{ default: Record<string, unknown> }>([
      './score/*.json',
      '!./score/left-out.json',
      '!./score/en.json',
    ]),
  ),
  [DEFAULT_LOCALE]: () => Promise.resolve({ default: englishScore }),
};
everyLocale(SCORE_LOADERS, 'score');

/**
 * ⛔ **THE PRESET TAGS: THE `tags` NAMESPACE** — TASK-679C (the owner's fifth note on the look
 * samples, 2026-11-15: *the preset tags are untranslated*). Each factory tag worded in every
 * language, keyed by the English tag the libraries write, which stays the tag's id (a category,
 * the search). Loaded exactly as the catalogues above are.
 */
const TAGS_LOADERS: Readonly<Record<string, Loaders[string]>> = {
  ...byLocale(
    import.meta.glob<{ default: Record<string, unknown> }>(['./tags/*.json', '!./tags/en.json']),
  ),
  [DEFAULT_LOCALE]: () => Promise.resolve({ default: englishTags }),
};
everyLocale(TAGS_LOADERS, 'tags');

/** Each namespace's loaders. */
const NAMESPACES: Readonly<Record<string, Readonly<Record<string, Loaders[string]>>>> = {
  translation: LOADERS,
  score: SCORE_LOADERS,
  tags: TAGS_LOADERS,
};

/** ⛔ The locales each namespace can load — the score namespace's glob is checked like the first. */
export const CATALOGUE_CODES: readonly string[] = Object.keys(LOADERS);
export const SCORE_CATALOGUE_CODES: readonly string[] = Object.keys(SCORE_LOADERS);

/**
 * ⛔ **Where a language that is not bundled comes from**: its chunk, imported
 * the first time i18next asks for it. ⚠ A code no glob found is refused, never
 * guessed at — `initialLocale` already keeps an unshipped one from asking.
 */
const chunks: BackendModule = {
  type: 'backend',
  init: () => undefined,
  read(language, namespace, done) {
    const load = NAMESPACES[namespace]?.[language];
    if (load === undefined) {
      done(new Error(`no ${namespace} catalogue for ${language}`), false);
      return;
    }
    load().then(
      (module) => {
        done(null, module.default);
      },
      (error: unknown) => {
        done(error instanceof Error ? error : new Error(String(error)), false);
      },
    );
  },
};

/** ⚠ English, the fallback, is the one language in the bundle. */
const resources = {
  [DEFAULT_LOCALE]: { translation: english, score: englishScore, tags: englishTags },
};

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

void i18n
  .use(initReactI18next)
  .use(chunks)
  .init({
    resources,
    // ⛔ TASK-679D: English bundled, the rest through `chunks` when chosen.
    partialBundledLanguages: true,
    // ⚠ Every namespace named, `translation` the default (TASK-354; `tags`, TASK-679C).
    ns: ['translation', 'score', 'tags'],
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
