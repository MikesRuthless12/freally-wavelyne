/**
 * ⛔ **Every sentence the grade's panel says exists, in all eighteen languages**
 * (TASK-364): each key of `found.ts`'s tables, and every literal key the panel
 * asks for, found in its namespace's own catalog — `score` for Handscore's,
 * `translation` for Wavelyne's — never by falling back to English.
 *
 * ▶ The locale gate's templated groups, for this folder: the panel writes its
 * keys out in typed tables rather than building them in `t()`, so `tsc` holds
 * every member of each union to a key and this holds every key to a string.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { LOCALE_CODES } from '../../../i18n/locales';
import { ALL_KEYS, foundOf, refusalOf } from './found';

const here = dirname(fileURLToPath(import.meta.url));
const i18nDir = join(here, '..', '..', '..', 'i18n');

const catalog = (space: 'score' | 'translation', lang: string) =>
  JSON.parse(
    readFileSync(join(i18nDir, space === 'score' ? 'score' : 'locales', `${lang}.json`), 'utf8'),
  ) as Record<string, unknown>;

/** The string at `key` in `lang` (`score:` for the second namespace), or a plural form of it. */
function lookup(key: string, lang: string): string | undefined {
  const [space, path] = key.startsWith('score:')
    ? (['score', key.slice('score:'.length)] as const)
    : (['translation', key] as const);
  const parts = path.split('.');
  const last = parts.pop()!;
  let node: unknown = catalog(space, lang);
  for (const part of parts) node = (node as Record<string, unknown> | undefined)?.[part];
  const leaf = node as Record<string, unknown> | undefined;
  const value = leaf?.[last] ?? leaf?.[`${last}_other`];
  return typeof value === 'string' ? value : undefined;
}

/** Every literal key the panel's own source asks for. */
const literal = [
  ...readFileSync(join(here, 'GradePanel.tsx'), 'utf8').matchAll(/\bt\(\s*'([^']+)'/g),
  ...readFileSync(join(here, 'GradePanel.tsx'), 'utf8').matchAll(/'(gradePanel\.[\w.]+)'/g),
  ...readFileSync(join(here, 'found.ts'), 'utf8').matchAll(/\bt\(\s*'([^']+)'/g),
].map((match) => match[1]!);

describe('the grade panel’s sentences (TASK-364)', () => {
  it('reads real keys', () => {
    // ⚠ The canary: twelve checks of three sentences, and the panel's own.
    expect(ALL_KEYS.length).toBeGreaterThan(60);
    expect(literal.length).toBeGreaterThan(20);
  });

  it.each([...LOCALE_CODES])(
    'finds every one in %s',
    (lang) => {
      const missing = [...ALL_KEYS, ...literal].filter((key) => lookup(key, lang) === undefined);
      expect(missing).toEqual([]);
      // ⚠ Every key read from the language's file: its own time limit, so a busy machine does not
      // fail it on the default 5 s (it did, in pl, beside a CI run on 2026-12-04).
    },
    30_000,
  );

  it('says what a check found, or what the song lacks for it', () => {
    const t = ((key: string, args?: Record<string, unknown>) =>
      `${key}${args === undefined ? '' : JSON.stringify(args)}`) as never;
    expect(foundOf({ id: 'tempo', missing: 'noStyle', found: {} }, t)).toBe(
      'score:grade.missing.noStyle',
    );
    expect(foundOf({ id: 'melodyRange', found: { span: 12 } }, t)).toBe(
      'score:grade.check.melodyRange.found{"span":12}',
    );
    // ⛔ The bridge's own refusals in Handscore's words; anything else in the panel's.
    expect(refusalOf({ key: 'bridge.unavailable', args: { command: 'song_craft' } }, t)).toBe(
      'score:bridge.unavailable{"command":"song_craft","reason":""}',
    );
    expect(refusalOf({ key: 'bridge.somethingNew' }, t)).toBe('gradePanel.unavailable');
  });

  it.each([...LOCALE_CODES])('names the command and the reason in %s’s bridge refusals', (lang) => {
    expect(lookup('score:bridge.refused', lang)).toMatch(
      /\{\{command\}\}.*\{\{reason\}\}|\{\{reason\}\}.*\{\{command\}\}/s,
    );
    expect(lookup('score:bridge.unavailable', lang)).toContain('{{command}}');
  });
});
