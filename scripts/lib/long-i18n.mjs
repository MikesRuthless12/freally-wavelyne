/**
 * ⛔⛔ **THE LONG PAGES, IN EVERY LANGUAGE** (owner, 2026-10-01: every page of
 * every Freally docs site in all eighteen languages, the changelog included,
 * and no page saying it is English-only).
 *
 * ▶ The catalogues (`docs/i18n/<code>.json`) hold the site's short strings —
 * the frame, the home page. The changelog and the manual are thousands of
 * sentences, so they are keyed block by block, **by their own English**:
 *
 *   - the changelog's blocks come from `CHANGELOG.md` (`renderMarkdown`'s
 *     `blockKey`), and a translation is Markdown;
 *   - the manual's blocks are found in `documentation.html` itself — every
 *     leaf heading, paragraph, item and cell inside `<main>` — and a
 *     translation is that block's HTML.
 *
 * A key is `<kind>.<first 12 hex of the SHA-256 of the English>`. ⚠ **New or
 * changed English is a new key**, so a translation can never be shown for a
 * sentence that is no longer on the page: the build fails naming every block a
 * language lacks, and drops a translation of a block that is gone.
 *
 * Translations live in `docs/i18n/<kind>/<code>/*.json` — any number of part
 * files, merged — so a language can be written in pieces. The English is
 * GENERATED to `docs/i18n/<kind>/en.json`, in page order: what a translation is
 * made from. The site loads `docs/i18n/long/<code>.js` only when a reader picks
 * that language on a page that has long blocks.
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/** `kind.<12 hex>` for `english`, recorded in `english` (a Map, page order). */
export function keyer(kind, english) {
  return (text) => {
    const key = `${kind}.${createHash('sha256').update(text).digest('hex').slice(0, 12)}`;
    english.set(key, text);
    return key;
  };
}

const LEAVES = [
  'p',
  'li',
  'h2',
  'h3',
  'h4',
  'td',
  'th',
  'dt',
  'dd',
  'figcaption',
  'caption',
  'summary',
];
/** Inside one of these, a block is not a leaf: its children are keyed instead. */
const BLOCKS =
  /<(?:p|ul|ol|li|div|table|thead|tbody|tr|h[1-6]|pre|section|dl|dt|dd|blockquote|figure|details)\b/i;
const collapse = (s) => s.replace(/\s+/g, ' ').trim();

/**
 * Keys every leaf block inside `<main>` of `html`: an element named in
 * `LEAVES` holding no block element, outside `<pre>`, not already translated by
 * a catalogue (`data-i18n`), and with words in it. Its key is set (or reset,
 * when its English changed) in a `data-i18n-html` attribute; nothing else in
 * the file changes. Returns the new HTML and the blocks it could not key — an
 * element with words of its own beside a block child, which would stay English.
 */
export function keyHtmlBlocks(html, key) {
  const start = html.indexOf('<main');
  const end = html.indexOf('</main>');
  if (start === -1 || end === -1) return { html, unkeyable: [] };
  const edits = [];
  const unkeyable = [];
  const tagRe = new RegExp(`<(${LEAVES.join('|')})(\\s[^>]*)?>`, 'gi');
  for (const m of html.slice(start, end).matchAll(tagRe)) {
    const at = start + m.index;
    const name = m[1].toLowerCase();
    const attrs = m[2] ?? '';
    if (/\sdata-i18n="/.test(attrs) || /\sdata-i18n-attr="/.test(attrs)) continue;
    // inside a <pre>? (code samples are never translated)
    const before = html.slice(start, at);
    if (before.lastIndexOf('<pre') > before.lastIndexOf('</pre>')) continue;
    // its matching close, counting nested elements of the same name
    const pair = new RegExp(`<${name}\\b[^>]*>|</${name}\\s*>`, 'gi');
    pair.lastIndex = at;
    let depth = 0;
    let close = -1;
    for (let t = pair.exec(html); t !== null; t = pair.exec(html)) {
      depth += t[0][1] === '/' ? -1 : 1;
      if (depth === 0) {
        close = t.index;
        break;
      }
    }
    if (close === -1) continue;
    const inner = html.slice(at + m[0].length, close);
    // ⚠ A block whose words are all in elements a catalogue already translates
    // (a contents entry is a `data-i18n` link) is not keyed twice.
    const own = inner.replace(/<(\w+)\b[^>]*\sdata-i18n="[^"]*"[^>]*>[\s\S]*?<\/\1>/gi, '');
    // ⚠ Code and keys are never translated, so a cell of `Ctrl`+`Z` has no words.
    const words = collapse(
      own.replace(/<(code|kbd)\b[\s\S]*?<\/\1>/gi, '').replace(/<[^>]+>/g, ''),
    );
    if (!/\p{L}{2}/u.test(words)) {
      if (/\sdata-i18n-html="/.test(m[0])) {
        edits.push([at, m[0].length, m[0].replace(/\sdata-i18n-html="[^"]*"/, '')]);
      }
      continue;
    }
    if (own !== inner) {
      unkeyable.push(
        `<${name}> mixes its own words with a catalogue-translated element: "${words.slice(0, 70)}"`,
      );
      continue;
    }
    if (BLOCKS.test(inner)) {
      // words of its own beside its block children stay untranslated: say so
      const own = collapse(
        inner
          .replace(/<(ul|ol|table|dl|div|pre|blockquote|figure|details)\b[\s\S]*?<\/\1>/gi, '')
          .replace(/<[^>]+>/g, ''),
      );
      if (/\p{L}{2}/u.test(own)) unkeyable.push(`<${name}> "${own.slice(0, 70)}"`);
      continue;
    }
    const k = key(collapse(inner));
    const opening = m[0];
    const next = /\sdata-i18n-html="[^"]*"/.test(opening)
      ? opening.replace(/\sdata-i18n-html="[^"]*"/, ` data-i18n-html="${k}"`)
      : opening.replace(/>$/, ` data-i18n-html="${k}">`);
    if (next !== opening) edits.push([at, opening.length, next]);
  }
  let out = html;
  for (const [at, length, next] of edits.reverse())
    out = out.slice(0, at) + next + out.slice(at + length);
  return { html: out, unkeyable };
}

/** Every translation of `kind` for `code`: the part files of `<dir>/<code>/` merged. */
export function translationsOf(dir, code) {
  const folder = join(dir, code);
  const merged = {};
  const parts = [];
  if (existsSync(folder)) {
    for (const name of readdirSync(folder)
      .filter((n) => n.endsWith('.json'))
      .sort()) {
      const path = join(folder, name);
      const data = JSON.parse(readFileSync(path, 'utf8'));
      parts.push({ path, data });
      Object.assign(merged, data);
    }
  }
  return { merged, parts };
}
