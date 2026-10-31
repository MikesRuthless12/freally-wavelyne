/**
 * ⛔ **The hit-readiness gate** (owner instruction 99; Handscore's PRD FR-121's
 * acceptance; kept in Wavelyne, TASK-364): the grade is a rule-based craft
 * check, so no string of it — in any of the 18 catalogs, Handscore's own
 * (`score:grade.…`) or the panel's (`gradePanel.…`) — and no line of the site
 * that names it ever calls it a probability, a chance, odds or a prediction,
 * in English or in the catalog's own language.
 *
 * ▶ Carried from Handscore's `src/components/Grade/grade.test.ts`, pointed at
 * Wavelyne's catalogs and site (`docs/i18n/`, `docs/*.html`). ⛔ And one rule
 * of Wavelyne's own: Wavelyne has no styles, so the tempo check's sentences
 * no longer speak of one (TASK-354's *for later*, settled here).
 */

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { LOCALE_CODES } from '../../../i18n/locales';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..');

/** The words the grade never uses, by language (matched in lower case, anywhere in a string). */
const BANNED: Record<string, string[]> = {
  en: ['probab', 'chance', 'odds', 'likelihood', 'likely', 'predict', 'forecast'],
  de: ['wahrscheinlich', 'chance', 'vorhersag', 'prognose'],
  es: ['probab', 'posibilidad', 'predic', 'pronóstico'],
  fr: ['probab', 'chance', 'prédi', 'prévision'],
  it: ['probab', 'possibilità', 'previsione', 'predizion'],
  'pt-BR': ['probab', 'chance', 'previsão', 'prediç'],
  nl: ['waarschijnlijk', 'kans', 'voorspel'],
  pl: ['prawdopodob', 'szans', 'przewidyw', 'prognoz'],
  ru: ['вероятн', 'шанс', 'прогноз', 'предсказ'],
  uk: ['ймовірн', 'шанс', 'прогноз', 'передбач'],
  tr: ['olasılık', 'ihtimal', 'şans', 'tahmin'],
  id: ['probabilitas', 'peluang', 'kemungkinan', 'prediksi', 'ramalan'],
  vi: ['xác suất', 'cơ hội', 'khả năng', 'dự đoán'],
  hi: ['संभावना', 'प्रायिकता', 'मौका', 'भविष्यवाणी', 'पूर्वानुमान'],
  ar: ['احتمال', 'فرصة', 'توقع', 'تنبؤ'],
  ja: ['確率', '可能性', 'チャンス', '予測', '予想'],
  ko: ['확률', '가능성', '기회', '예측'],
  'zh-CN': ['概率', '可能性', '机会', '几率', '预测'],
};

/** Each language's word for a style — what the tempo check may no longer say. */
const STYLE: Record<string, string> = {
  en: 'style',
  de: 'stil',
  es: 'estilo',
  fr: 'style',
  it: 'stile',
  'pt-BR': 'estilo',
  nl: 'stijl',
  pl: 'styl',
  ru: 'стил',
  uk: 'стил',
  tr: 'stil',
  id: 'gaya',
  vi: 'phong cách',
  hi: 'शैली',
  ar: 'أسلوب',
  ja: 'スタイル',
  ko: '스타일',
  'zh-CN': '风格',
};

function strings(value: unknown): string[] {
  if (typeof value === 'string') return [value];
  if (value && typeof value === 'object') return Object.values(value).flatMap(strings);
  return [];
}

const json = (path: string) => JSON.parse(readFileSync(join(root, path), 'utf8')) as unknown;

/** Handscore's grade strings in `lang`, the `score` namespace. */
const scoreGrade = (lang: string) =>
  (json(`src/i18n/score/${lang}.json`) as { grade?: Record<string, unknown> }).grade;

/** The panel's own strings in `lang`, Wavelyne's catalog. */
const panel = (lang: string) =>
  (json(`src/i18n/locales/${lang}.json`) as { gradePanel?: unknown }).gradePanel;

/** What `text` says that the grade must never say, in `lang` or in English. */
function banned(text: string, lang: string): string[] {
  const lower = text.toLowerCase();
  return [...new Set([...(BANNED.en ?? []), ...(BANNED[lang] ?? [])])].filter((w) =>
    lower.includes(w),
  );
}

/** The grade's own name in `lang`'s catalog. */
const nameIn = (lang: string) => (scoreGrade(lang) as { title: string }).title;

describe('the hit-readiness grade is never a probability (instruction 99)', () => {
  it('names every catalog’s ban list', () => {
    expect(Object.keys(BANNED).sort()).toEqual([...LOCALE_CODES].sort());
    expect(Object.keys(STYLE).sort()).toEqual([...LOCALE_CODES].sort());
  });

  it.each([...LOCALE_CODES])('says no chance anywhere in %s’s grade strings', (lang) => {
    const said = [...strings(scoreGrade(lang)), ...strings(panel(lang))];
    expect(strings(scoreGrade(lang)).length).toBeGreaterThan(40);
    expect(strings(panel(lang)).length).toBeGreaterThan(20);
    expect(said.flatMap((s) => banned(s, lang).map((w) => `${w}: ${s}`))).toEqual([]);
  });

  it.each([...LOCALE_CODES])('⛔ speaks of no style in %s’s tempo check', (lang) => {
    const grade = scoreGrade(lang) as {
      check: { tempo: Record<string, string> };
      missing: { noStyle: string };
    };
    const said = [...Object.values(grade.check.tempo), grade.missing.noStyle];
    const word = STYLE[lang] ?? 'style';
    expect(said.filter((s) => s.toLowerCase().includes(word))).toEqual([]);
  });

  it('says no chance wherever the site names the grade', () => {
    const found: string[] = [];
    const site = join(root, 'docs');
    const catalogs = join(site, 'i18n');
    const files = [
      ...readdirSync(catalogs)
        .filter((f) => f.endsWith('.json'))
        .map((f) => `i18n/${f}`),
      ...(existsSync(join(catalogs, 'changelog'))
        ? readdirSync(join(catalogs, 'changelog'))
            .filter((f) => f.endsWith('.json'))
            .map((f) => `i18n/changelog/${f}`)
        : []),
    ];
    // ⚠ The canary: if the site's catalogs move, this reads nothing and passes.
    expect(files.length).toBeGreaterThan(18);
    for (const file of files) {
      const lang = file.split('/').pop()!.replace('.json', '');
      const names = [nameIn('en'), LOCALE_CODES.includes(lang as never) ? nameIn(lang) : ''].filter(
        Boolean,
      );
      for (const s of strings(json(`docs/${file}`))) {
        const lower = s.toLowerCase();
        if (!names.some((n) => lower.includes(n.toLowerCase()))) continue;
        for (const w of banned(s, lang)) found.push(`${file}: ${w}: ${s}`);
      }
    }
    for (const file of readdirSync(site).filter((f) => f.endsWith('.html'))) {
      for (const text of readFileSync(join(site, file), 'utf8').split('<')) {
        if (!text.toLowerCase().includes('hit-readiness')) continue;
        for (const w of banned(text, 'en')) found.push(`${file}: ${w}: ${text}`);
      }
    }
    expect(found).toEqual([]);
  });
});
