/**
 * ⛔ **The grade reads a section's name in every language Wavelyne speaks** —
 * TASK-364A (owner, 2026-10-30: *"for this all languages"*).
 *
 * The bridge reads a marker's kind from the table beside it,
 * `crates/wavelyne-app/src/score/section-names.json`, and its own tests hold
 * every word of the table, and every `score` catalog's section words, to the
 * kind they name. This holds the panel to the same rule: when the arrangement
 * has no sections, its hint asks for them **in the producer's own words**, the
 * ones the page shows (`score:song.kind.*`, `score:lessons.word.*`), each one
 * a word the grade reads as that kind, and ⛔ never asks for English.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { LOCALE_CODES } from '../i18n/locales';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

const json = (path: string) => JSON.parse(readFileSync(join(root, path), 'utf8')) as unknown;

/** The six kinds: the table's and `song.kind`'s key, and `lessons.word`'s. */
const KINDS = [
  ['intro', 'intro'],
  ['verse', 'verse'],
  ['preChorus', 'pre-chorus'],
  ['hook', 'hook'],
  ['bridge', 'bridge'],
  ['outro', 'outro'],
] as const;

type Kind = (typeof KINDS)[number][0];

/** Each language's word for English, as the old hint said it (matched in lower case). */
const ENGLISH: Record<string, string> = {
  en: 'english',
  ar: 'الإنجليزية',
  de: 'englisch',
  es: 'inglés',
  fr: 'anglais',
  hi: 'अंग्रे',
  id: 'inggris',
  it: 'inglese',
  ja: '英語',
  ko: '영어',
  nl: 'engels',
  pl: 'angielsk',
  'pt-BR': 'inglês',
  ru: 'англ',
  tr: 'ngilizce',
  uk: 'англ',
  vi: 'tiếng anh',
  'zh-CN': '英文',
};

const table = json('crates/wavelyne-app/src/score/section-names.json') as {
  languages: Record<string, Record<Kind, string[]>>;
};

const score = (lang: string) =>
  json(`src/i18n/score/${lang}.json`) as {
    song: { kind: Record<string, string> };
    lessons: { word: Record<string, string> };
  };

const hint = (lang: string) =>
  (json(`src/i18n/locales/${lang}.json`) as { gradePanel: { ungraded: { noSections: string } } })
    .gradePanel.ungraded.noSections;

describe('the grade panel asks for sections in the producer’s own words (TASK-364A)', () => {
  it('names every language', () => {
    expect(Object.keys(ENGLISH).sort()).toEqual([...LOCALE_CODES].sort());
    expect(Object.keys(table.languages).sort()).toEqual([...LOCALE_CODES].sort());
  });

  it.each([...LOCALE_CODES])(
    '%s: names each kind as the page does, in a word the grade reads, and never asks for English',
    (lang) => {
      const said = hint(lang);
      const lower = said.toLowerCase();
      expect(lower).not.toContain(ENGLISH[lang]);
      const { song, lessons } = score(lang);
      const own = table.languages[lang]!;
      for (const [kind, lesson] of KINDS) {
        const words = [song.kind[kind]!, lessons.word[lesson]!].filter((word) =>
          lower.includes(word.toLowerCase()),
        );
        expect(words, `${lang}: no ${kind} in “${said}”`).not.toEqual([]);
        for (const word of words) expect(own[kind]).toContain(word.toLowerCase());
      }
    },
  );
});
