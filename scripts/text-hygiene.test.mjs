/**
 * ⛔⛔ **NO CONTROL CHARACTER REACHES THE PUBLIC SITE — REVIEW, 2026-09-24 (CRH8).**
 *
 * ▶ A BEL (U+0007) has already reached the published changelog once: a shell
 * heredoc turned a written `\a` into the byte itself, and nothing between the
 * edit and GitHub Pages looked. `markdown.mjs` strips NUL — because NUL is its
 * own sentinel — and nothing else, and no gate scanned for the rest.
 *
 * ⚠ **The BEL below is BUILT, never typed.** `String.fromCharCode(7)` is the
 * only spelling of it in this file on purpose: a test about control characters
 * that carried one in its own source would be the defect it tests for.
 */

import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import { controlCharacters, duplicateIds, textHygiene } from './lib/text-hygiene.mjs';

const BEL = String.fromCharCode(7);
const REPLACEMENT = String.fromCharCode(0xfffd);

const roots = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** A tree shaped like this repository's published text, clean unless told otherwise. */
function tree(overrides = {}) {
  const root = mkdtempSync(join(tmpdir(), 'wavelyne-hygiene-'));
  roots.push(root);
  mkdirSync(join(root, 'docs', 'i18n'), { recursive: true });
  const files = {
    'CHANGELOG.md': '# Changelog\n\n## [Unreleased]\n\n- A change.\n',
    'README.md': '# Freally Wavelyne\n\tIndented with a tab, which is fine.\r\n',
    'SECURITY.md': '# Security\n',
    'docs/index.html': '<!doctype html><h1 id="top">Home</h1>\n',
    'docs/site.js': "window.x = 'y';\n",
    'docs/i18n/fr.json': '{ "nav.home": "Accueil" }\n',
    ...overrides,
  };
  for (const [path, text] of Object.entries(files)) {
    if (text !== null) writeFileSync(join(root, path), text, 'utf8');
  }
  return root;
}

describe('textHygiene — the characters that must never be published', () => {
  it('passes a clean tree, and says what it read (the control)', () => {
    const { problems, scanned } = textHygiene(tree());
    expect(problems).toEqual([]);
    // ⛔ Anti-vacuity: a scan that read nothing would pass everything.
    expect(scanned).toEqual(
      expect.arrayContaining([
        'CHANGELOG.md',
        'README.md',
        'SECURITY.md',
        'docs/index.html',
        'docs/site.js',
        'docs/i18n/fr.json',
      ]),
    );
  });

  it('⛔⛔ refuses a BEL in CHANGELOG.md, naming the line and column', () => {
    const root = tree({ 'CHANGELOG.md': `# Changelog\n\nA${BEL}B\n` });
    const { problems } = textHygiene(root);
    expect(problems.join('\n')).toContain('CHANGELOG.md:3:2');
    expect(problems.join('\n')).toContain('U+0007');
  });

  it('⛔⛔ refuses one in every file the site publishes', () => {
    for (const path of ['README.md', 'SECURITY.md', 'docs/index.html', 'docs/site.js']) {
      const { problems } = textHygiene(tree({ [path]: `x${BEL}\n` }));
      expect(problems.join('\n'), path).toContain(path);
    }
    const { problems } = textHygiene(tree({ 'docs/i18n/fr.json': `{ "a": "b${BEL}" }\n` }));
    expect(problems.join('\n')).toContain('docs/i18n/fr.json');
  });

  it('⛔ refuses the other C0 controls, DEL and the replacement character', () => {
    for (const code of [0x01, 0x08, 0x0b, 0x0c, 0x0e, 0x1b, 0x1f, 0x7f]) {
      const { problems } = textHygiene(tree({ 'README.md': `a${String.fromCharCode(code)}b\n` }));
      expect(problems.length, `U+${code.toString(16)}`).toBeGreaterThan(0);
    }
    // ⚠ U+FFFD is what a mis-decoded byte becomes — mojibake, already published.
    const { problems } = textHygiene(tree({ 'README.md': `caf${REPLACEMENT}\n` }));
    expect(problems.join('\n')).toContain('U+FFFD');
  });

  it('⛔ fails a tree it could not read, rather than passing over nothing', () => {
    const { problems } = textHygiene(tree({ 'SECURITY.md': null }));
    expect(problems.join('\n')).toContain('SECURITY.md');
  });
});

/**
 * ⛔⛔ **AND NONE REACHES THE WINDOW EITHER — TASK-354.**
 *
 * ▶ The site is not the only published text. Every string a producer reads in
 * Wavelyne comes out of a catalogue, and the catalogues are written the way
 * the changelog's BEL got in: eighteen languages at a time, by scripts. Handscore's
 * eighteen came in as the `score` namespace — ~1,300 strings a language —
 * through exactly that kind of script.
 *
 * ⚠ **The real tree, not a temporary one**, because the question is whether the
 * shipped files are clean, and `locales.test.ts`'s mojibake check looks for
 * a Latin-1 round trip, not for a C0 control: a BEL passes it.
 */
describe('the app’s catalogues — the characters that must never reach the window', () => {
  for (const dir of ['src/i18n/locales', 'src/i18n/score']) {
    it(`⛔⛔ ${dir}/*.json carries no control character`, () => {
      const files = readdirSync(join(ROOT, dir)).filter((name) => name.endsWith('.json'));
      // ⛔ Anti-vacuity: eighteen catalogues at the least, or the scan read nothing.
      expect(
        files.length,
        `${dir} holds no catalogue — the scan read nothing`,
      ).toBeGreaterThanOrEqual(18);
      const found = [];
      for (const name of files) {
        const text = readFileSync(join(ROOT, dir, name), 'utf8');
        for (const hit of controlCharacters(text)) {
          found.push(`${dir}/${name}:${hit.line}:${hit.column} U+${hit.code.toString(16)}`);
        }
      }
      expect(found).toEqual([]);
    });
  }
});

describe('duplicateIds — one page, one of each id', () => {
  it('finds none on a sound page (the control)', () => {
    expect(duplicateIds('<h2 id="a">A</h2><h3 id="a-b">B</h3>')).toEqual([]);
  });

  it('⛔⛔ names an id that occurs twice', () => {
    // ▶ `docs/changelog.html` carried `id="fixed"` four times (CRH7).
    expect(duplicateIds('<h3 id="fixed">x</h3><p>…</p><h3 id="fixed">y</h3>')).toEqual(['fixed']);
  });
});
