/**
 * ⛔⛔ **WHAT MUST NEVER BE PUBLISHED, CHECKED CHARACTER BY CHARACTER.**
 *
 * ▶ Review, 2026-09-24 (CRH8). A BEL (U+0007) reached the public changelog
 * once already: a shell heredoc turned a written `\a` into the byte itself, and
 * nothing between the edit and GitHub Pages looked at bytes. The site kit's `markdown.mjs`
 * strips NUL — because NUL is its own sentinel — and nothing else.
 *
 * ⚠ **Char codes, not a regex.** A pattern holding control characters trips
 * `no-control-regex`, and the escape needed to write one is exactly the thing a
 * shell eats. Numbers cannot be mangled on the way into a file.
 *
 * ⚠ Plumbing only, like `gate.mjs` beside it: `scripts/check-docs-site.mjs`
 * owns the verdict and the exit code; this answers "what is wrong where".
 * Deliberately dependency-free.
 */

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/** ⛔ The root files a stranger reads, each of which must be present. */
export const HYGIENE_ROOT_FILES = Object.freeze(['CHANGELOG.md', 'README.md', 'SECURITY.md']);

/** The published directories, and which files in each (not recursive). */
const HYGIENE_DIRECTORIES = Object.freeze([
  { dir: 'docs', match: /\.(html|js)$/ },
  { dir: join('docs', 'i18n'), match: /\.json$/ },
]);

/** The names a reader might recognise; everything else is "a C0 control". */
const NAMES = {
  0x00: 'NUL',
  0x07: 'BEL',
  0x08: 'BACKSPACE',
  0x0b: 'VERTICAL TAB',
  0x0c: 'FORM FEED',
  0x1b: 'ESC',
  0x7f: 'DEL',
  0xfffd: 'REPLACEMENT CHARACTER — a byte that was mis-decoded, i.e. mojibake',
};

/**
 * ⛔ Every C0 control except TAB, LF and CR; DEL; and U+FFFD.
 *
 * ⚠ NUL is refused too, although `markdown.mjs` strips it: the renderer is one
 * consumer, and the kit's `i18n/<code>.js` and `search-index.js` are written by `JSON.stringify`,
 * which would carry it through as text a translator never wrote.
 */
function refused(code) {
  return (
    (code <= 0x1f && code !== 0x09 && code !== 0x0a && code !== 0x0d) ||
    code === 0x7f ||
    code === 0xfffd
  );
}

/**
 * Every refused character in one text, with a 1-based line and column.
 *
 * @param {string} text
 * @returns {{ line: number, column: number, code: number }[]}
 */
export function controlCharacters(text) {
  const found = [];
  let line = 1;
  let column = 0;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    if (code === 0x0a) {
      line += 1;
      column = 0;
      continue;
    }
    column += 1;
    if (refused(code)) found.push({ line, column, code });
  }
  return found;
}

const hex = (code) => `U+${code.toString(16).toUpperCase().padStart(4, '0')}`;

/**
 * ⛔⛔ **Scans every published text file under `root`.**
 *
 * @param {string} root the repository root
 * @returns {{ problems: string[], scanned: string[] }} `scanned` is the
 *   anti-vacuity half: the gate fails if it did not read what it was meant to
 */
export function textHygiene(root) {
  const problems = [];
  const scanned = [];
  const paths = [];

  for (const name of HYGIENE_ROOT_FILES) {
    if (existsSync(join(root, name))) paths.push(name);
    else problems.push(`⛔ ${name} is not there to check — a scan that skips it proves nothing`);
  }
  for (const { dir, match } of HYGIENE_DIRECTORIES) {
    const found = existsSync(join(root, dir))
      ? readdirSync(join(root, dir), { withFileTypes: true })
          .filter((entry) => entry.isFile() && match.test(entry.name))
          .map((entry) => `${dir.replaceAll('\\', '/')}/${entry.name}`)
          .sort()
      : [];
    if (found.length === 0) {
      problems.push(
        `⛔ ${dir.replaceAll('\\', '/')}/ holds nothing to check — the scan read nothing there`,
      );
    }
    paths.push(...found);
  }

  for (const path of paths) {
    const text = readFileSync(join(root, path), 'utf8');
    scanned.push(path);
    const hits = controlCharacters(text);
    // ⚠ The first few, then a count: a file full of them is one finding, and
    // three hundred lines of it would bury every other problem in the gate.
    for (const hit of hits.slice(0, 5)) {
      problems.push(
        `⛔⛔ ${path}:${hit.line}:${hit.column} carries ${hex(hit.code)}` +
          `${NAMES[hit.code] === undefined ? ' (a C0 control)' : ` (${NAMES[hit.code]})`} — ` +
          'invisible in an editor, and a box or nothing at all on the published page.',
      );
    }
    if (hits.length > 5) problems.push(`⛔ ${path}: and ${hits.length - 5} more like it`);
  }
  return { problems, scanned };
}

/**
 * Every `id` that occurs more than once in one page, each named once.
 *
 * ▶ `docs/changelog.html` carried `id="fixed"` four times (CRH7). A duplicate
 * id is a link that lands on the wrong section and a search result that does.
 *
 * @param {string} html
 * @returns {string[]}
 */
export function duplicateIds(html) {
  const seen = new Set();
  const twice = new Set();
  for (const match of String(html).matchAll(/\sid\s*=\s*"([^"]*)"/g)) {
    if (seen.has(match[1])) twice.add(match[1]);
    seen.add(match[1]);
  }
  return [...twice];
}
