/**
 * ⛔ **Every sentence the Listen dialog says exists, in all eighteen languages** (TASK-405): each
 * key of `keys.ts`'s tables, and every literal key the folder's components ask for, found in the
 * `score` namespace's own catalogue — never by falling back to English. ▶ The locale gate's
 * templated groups, for this folder, as the grade's `found.test.ts` is for its own. (A refusal
 * kept by the store, said: `../said.test.ts`, one helper with the Lessons panel's since 425.2.)
 */

import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { LOCALE_CODES } from '../../../i18n/locales';
import { ALL_KEYS } from './keys';

const here = dirname(fileURLToPath(import.meta.url));
const scoreDir = join(here, '..', '..', '..', 'i18n', 'score');

const catalog = (lang: string) =>
  JSON.parse(readFileSync(join(scoreDir, `${lang}.json`), 'utf8')) as Record<string, unknown>;

/** The string at `key` in `lang`'s score catalogue (`score:` or bare), or a plural form of it. */
function lookup(key: string, lang: string): string | undefined {
  const parts = key.replace(/^score:/, '').split('.');
  const last = parts.pop() ?? '';
  let node: unknown = catalog(lang);
  for (const part of parts) node = (node as Record<string, unknown> | undefined)?.[part];
  const leaf = node as Record<string, unknown> | undefined;
  const value = leaf?.[last] ?? leaf?.[`${last}_other`];
  return typeof value === 'string' ? value : undefined;
}

/** Every literal key the folder's own sources ask for (each asks `useTranslation('score')`). */
const literal = readdirSync(here)
  .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file))
  .flatMap((file) => [...readFileSync(join(here, file), 'utf8').matchAll(/\bt\(\s*'([^']+)'/g)])
  .map((match) => match[1] ?? '')
  .filter((key) => key.includes('.'));

describe('the Listen dialog’s sentences (TASK-405)', () => {
  it('reads real keys', () => {
    // ⚠ The canary: three views, three tunings, four silences, two ways of four. ⛔ No chord
    // qualities since 2026-12-05: the readout names notes, never a chord (US 10,283,101 B2).
    expect(ALL_KEYS).toHaveLength(18);
    expect(literal.length).toBeGreaterThan(25);
  });

  it.each([...LOCALE_CODES])('finds every one in %s', (lang) => {
    const missing = [...ALL_KEYS, ...literal].filter((key) => lookup(key, lang) === undefined);
    expect(missing).toEqual([]);
  });

  it('builds no key in a template the locale gate cannot see', () => {
    for (const file of readdirSync(here).filter((name) => /\.tsx?$/.test(name))) {
      if (/\.test\.tsx?$/.test(file)) continue;
      expect(readFileSync(join(here, file), 'utf8'), file).not.toMatch(/\bt\(\s*`/);
    }
  });
});
