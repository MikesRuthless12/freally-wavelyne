/**
 * The 18 locales Wavelyne ships, and the one rule about their order.
 *
 * ⛔ **English first in the picker, the other 17 alphabetically, always.**
 * That ordering is asserted by `locales.test.ts` rather than left to the order
 * somebody happened to type the array literal in — an array is exactly the kind
 * of thing a later edit appends to.
 *
 * ⚠ "Alphabetically" means **by locale code**, not by native name. Sorting by
 * native name would put `Deutsch` before `English`'s neighbours differently in
 * every UI language and make the picker's order depend on which language you
 * are already reading it in, which is the opposite of what a language picker is
 * for. Codes are stable and the same for everyone.
 */

/** A shipped locale. */
export interface Locale {
  /** BCP-47 code. Also the catalog filename. */
  readonly code: string;
  /**
   * The language's name **in that language**. A picker that reads `Deutsch`
   * finds its reader; one that reads `German` only helps people who already
   * read English, who are the people least likely to need the picker.
   */
  readonly nativeName: string;
  /** Writing direction. ⚠ RTL is real — `inset-inline-end`, never `right`. */
  readonly dir: 'ltr' | 'rtl';
}

/**
 * ⛔ Do not sort this by hand and do not append to it. Add the locale here and
 * `PICKER_ORDER` puts it in the right place; `locales.test.ts` fails if the
 * catalog files and this list disagree in either direction.
 */
export const LOCALES: readonly Locale[] = [
  { code: 'en', nativeName: 'English', dir: 'ltr' },
  { code: 'ar', nativeName: 'العربية', dir: 'rtl' },
  { code: 'de', nativeName: 'Deutsch', dir: 'ltr' },
  { code: 'es', nativeName: 'Español', dir: 'ltr' },
  { code: 'fr', nativeName: 'Français', dir: 'ltr' },
  { code: 'hi', nativeName: 'हिन्दी', dir: 'ltr' },
  { code: 'id', nativeName: 'Bahasa Indonesia', dir: 'ltr' },
  { code: 'it', nativeName: 'Italiano', dir: 'ltr' },
  { code: 'ja', nativeName: '日本語', dir: 'ltr' },
  { code: 'ko', nativeName: '한국어', dir: 'ltr' },
  { code: 'nl', nativeName: 'Nederlands', dir: 'ltr' },
  { code: 'pl', nativeName: 'Polski', dir: 'ltr' },
  { code: 'pt-BR', nativeName: 'Português (Brasil)', dir: 'ltr' },
  { code: 'ru', nativeName: 'Русский', dir: 'ltr' },
  { code: 'tr', nativeName: 'Türkçe', dir: 'ltr' },
  { code: 'uk', nativeName: 'Українська', dir: 'ltr' },
  { code: 'vi', nativeName: 'Tiếng Việt', dir: 'ltr' },
  { code: 'zh-CN', nativeName: '简体中文', dir: 'ltr' },
];

/** The locale the app falls back to, and the one every other catalog is checked against. */
export const DEFAULT_LOCALE = 'en';

/**
 * The picker's order: English, then the other 17 by code.
 *
 * Derived rather than declared, so the guarantee holds for a locale added in
 * Phase 11 by somebody who has not read this file.
 */
export const PICKER_ORDER: readonly Locale[] = [
  ...LOCALES.filter((l) => l.code === DEFAULT_LOCALE),
  ...LOCALES.filter((l) => l.code !== DEFAULT_LOCALE).sort((a, b) => a.code.localeCompare(b.code)),
];

/** Every shipped locale code, in picker order. */
export const LOCALE_CODES: readonly string[] = PICKER_ORDER.map((l) => l.code);

/** Looks up a locale by code. */
export function findLocale(code: string): Locale | undefined {
  return LOCALES.find((l) => l.code === code);
}

/**
 * The writing direction for a locale code, defaulting to `ltr` for anything
 * unknown — an unknown code is a bug, but rendering it backwards is a worse one.
 */
export function directionOf(code: string): 'ltr' | 'rtl' {
  return findLocale(code)?.dir ?? 'ltr';
}
