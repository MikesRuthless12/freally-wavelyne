/**
 * i18next setup.
 *
 * ⛔ All 18 catalogs are imported statically and bundled. They are small, and a
 * lazily-fetched catalog is a network request — charter rule 3 says the only
 * traffic Ronin makes is a peer connection the user opened. A DAW that reaches
 * for a JSON file to render its own menus is a DAW that does not work offline.
 */

import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';

import ar from './locales/ar.json';
import de from './locales/de.json';
import en from './locales/en.json';
import es from './locales/es.json';
import fr from './locales/fr.json';
import hi from './locales/hi.json';
import id from './locales/id.json';
import it from './locales/it.json';
import ja from './locales/ja.json';
import ko from './locales/ko.json';
import nl from './locales/nl.json';
import pl from './locales/pl.json';
import ptBR from './locales/pt-BR.json';
import ru from './locales/ru.json';
import tr from './locales/tr.json';
import uk from './locales/uk.json';
import vi from './locales/vi.json';
import zhCN from './locales/zh-CN.json';

import { DEFAULT_LOCALE, LOCALE_CODES, directionOf } from './locales';

/** Every catalog, keyed by locale code. */
export const CATALOGS: Readonly<Record<string, Record<string, unknown>>> = {
  en,
  ar,
  de,
  es,
  fr,
  hi,
  id,
  it,
  ja,
  ko,
  nl,
  pl,
  'pt-BR': ptBR,
  ru,
  tr,
  uk,
  vi,
  'zh-CN': zhCN,
};

const resources = Object.fromEntries(
  Object.entries(CATALOGS).map(([code, translation]) => [code, { translation }]),
);

/**
 * The locale the app should start in.
 *
 * ⚠ Reads the browser's language, not a stored preference — Settings owns the
 * stored one and it does not exist until Phase 1. An unshipped language falls
 * back to English rather than to a half-translated near-match.
 */
export function initialLocale(): string {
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
  // ⛔ Off. A missing key must render as the key, loudly, so the locale parity
  // test and a human reading a screenshot both see it. Silently falling back to
  // English is how a language ships 40 % translated and nobody notices.
  returnEmptyString: false,
});

applyDocumentLocale(i18n.language);
i18n.on('languageChanged', applyDocumentLocale);

export default i18n;
