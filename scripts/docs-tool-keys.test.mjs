/*
 * ⛔ **THE MANUAL'S WORDS NAME THE ARRANGEMENT'S TOOL KEYS THE PRODUCT BINDS** — R9-3, 488.2's
 * review of M7–M10.
 *
 * ▶ TASK-437S moved the blade from `B` to `C` (FL Studio's slice key; `B` became the paint
 * tool's), and the Shortcuts table followed (`src/lib/shortcutdocs.test.ts` holds it). The Cut's
 * paragraph still said *"Press B for the blade"*, in English and in all seventeen translations:
 * a producer pressed `B` and got the paint tool. ⚠ That test reads the table's `<tbody>` alone,
 * so a sentence in the prose could drift with nothing to say so.
 *
 * ⚠ Read from the sources as text: `src/lib/shortcuts.ts` imports the app's stores, which a
 * script's test has no business loading.
 */

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const ROOT = process.cwd();
const read = (...parts) => readFileSync(join(ROOT, ...parts), 'utf8');

/** The chord `src/lib/shortcuts.ts` binds to `id`, or `null`. */
function chordOf(id) {
  const table = read('src', 'lib', 'shortcuts.ts');
  const found = new RegExp(`id: '${id.replace('.', '\\.')}', chord: '([^']+)'`).exec(table);
  return found === null ? null : found[1];
}

/**
 * ⚠ The Cut's key in the site's catalogues, found by its English — a manual block is keyed by
 * the hash of its own English (`check-docs-site.mjs` § 7), so the corrected sentence has a new
 * key, and a test that wrote the old one would read nothing.
 */
const cutKey = (english) =>
  Object.keys(english).find((key) => String(english[key]).includes('for the blade'));

/** The keys a passage names, `<kbd>` by `<kbd>`, sorted. */
const keysIn = (text) =>
  [...String(text).matchAll(/<kbd>(.*?)<\/kbd>/g)].map((found) => found[1]).sort();

describe('the manual names the tool keys the arrangement answers', () => {
  it('⛔ the Cut says the blade’s key and the pointer’s, as the product binds them', () => {
    const blade = chordOf('arrangement.blade');
    const pointer = chordOf('arrangement.pointer');
    expect(blade, 'no blade in src/lib/shortcuts.ts: this test reads nothing').not.toBeNull();
    expect(pointer).not.toBeNull();
    for (const page of [
      ['docs', 'src', 'documentation.html'],
      ['docs', 'documentation.html'],
    ]) {
      const html = read(...page).replace(/\s+/g, ' ');
      const said = /Press <kbd>([^<]+)<\/kbd> for the blade/.exec(html);
      expect(said, `${page.join('/')} no longer says which key is the blade`).not.toBeNull();
      expect(said?.[1], `⛔ ${page.join('/')} names the wrong key for the blade`).toBe(blade);
      const back = /Press <kbd>([^<]+)<\/kbd> to go back to the pointer/.exec(html);
      expect(back?.[1], `${page.join('/')} names the wrong key for the pointer`).toBe(pointer);
    }
    const english = JSON.parse(read('docs', 'i18n', 'en.json'));
    const cut = cutKey(english);
    expect(cut, 'the Cut is not in docs/i18n/en.json').toBeDefined();
    expect(english[cut]).toContain(`<kbd>${blade}</kbd>`);
  });

  it('⛔ every translation names the keys its English names', () => {
    const english = JSON.parse(read('docs', 'i18n', 'en.json'));
    const cut = cutKey(english);
    const codes = readdirSync(join(ROOT, 'docs', 'i18n'))
      .filter((name) => name.endsWith('.json') && name !== 'en.json')
      .map((name) => name.replace(/\.json$/, ''));
    expect(codes.length, 'no translation read').toBeGreaterThanOrEqual(17);
    const off = [];
    for (const code of codes) {
      if (typeof JSON.parse(read('docs', 'i18n', `${code}.json`))[cut] !== 'string') {
        off.push(`${code}.json has no ${cut}: the Cut is not translated`);
      }
    }
    for (const code of codes) {
      const translated = JSON.parse(read('docs', 'i18n', `${code}.json`));
      const built = read('docs', 'i18n', `${code}.js`);
      for (const [key, words] of Object.entries(english)) {
        if (typeof translated[key] !== 'string') continue;
        if (keysIn(translated[key]).join(' ') !== keysIn(words).join(' ')) {
          off.push(`${code} ${key}: [${keysIn(translated[key])}] for [${keysIn(words)}]`);
        }
        // ⚠ The page a reader loads takes the generated script, never the JSON.
        if (key === cut && !built.includes(JSON.stringify(translated[key]))) {
          off.push(`${code}.js does not carry ${code}.json's ${key}`);
        }
      }
    }
    expect(off).toEqual([]);
  });

  it('⛔ the search finds the blade under its key', () => {
    const blade = chordOf('arrangement.blade');
    const index = read('docs', 'search-index.js');
    const said = /Press (\S+) for the blade/.exec(index);
    expect(said, 'the search index no longer carries the Cut').not.toBeNull();
    expect(said?.[1], '⛔ the search finds the blade under the wrong key').toBe(blade);
  });
});
