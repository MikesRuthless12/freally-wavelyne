#!/usr/bin/env node
/**
 * ⛔⛔ **THE CLEAN-ROOM GATE — nobody else's name ships** (TASK-603; PRD FR-193;
 * `build-prompts-guide.md` § F-39, the roadmap's *THE FLAGSHIP STANDARD* rules 1–2).
 *
 * Every flagship device matches a famous plugin's features under a name, face
 * and code of its own. The names are the part a grep can hold: a reference's
 * product, brand, module, mode and distinctive control names, and the hardware
 * its circuits are described *generically* instead of naming. They are listed
 * once, in the private denylist, and grow the day a reference's register row
 * is written (`check-flagship-register.mjs` fails a row whose marks the list
 * lacks). ⛔ The list is the owner's, private for good (2026-12-04): it lives in
 * `freally-private-docs\Freally Wavelyne\clean-room-denylist.json` and is read
 * from there at check time (`scripts/lib/private-docs.mjs`). Where it is absent
 * the gate says SKIPPED and why.
 *
 * This half reads what is text on disk; the registry's device names, control
 * labels and choice labels, and the factory libraries' preset names, are read
 * in Rust, where they are values rather than source
 * (`crates/wavelyne-dsp/tests/the_clean_room.rs`, over `factory::load()`). Here:
 *
 * - **every UI string in all 18 locales** — `src/i18n/locales/*.json` (a
 *   `controlLabels.*` value is a label; everything else is prose);
 * - **the docs site's pages** — the built `docs/*.html`, the site catalogues
 *   `docs/i18n/*.json` and the changelog's `docs/i18n/changelog/*.json` (prose).
 *
 * A mark is matched as a whole word (letters, digits and `_` on neither side):
 * `anywhere` in any case and every scope; `labels` in its own case in names and
 * labels; `names` in its own case in names only.
 *
 * Usage: `node scripts/check-clean-room.mjs`
 */

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { ROOT, repoPath } from './lib/files.mjs';
import { denylistAbsent, denylistPath } from './lib/private-docs.mjs';

/** The never-use list, private (`lib/private-docs.mjs`): `undefined` where no private docs are. */
export const DENYLIST = denylistPath();

/** Which scopes each match kind reaches. */
const REACH = {
  anywhere: new Set(['name', 'label', 'prose']),
  labels: new Set(['name', 'label']),
  names: new Set(['name']),
};

/** What a whole word may not touch on either side: any script's letter or digit, or `_`. */
const BEFORE = String.raw`(?<![\p{L}\p{N}_])`;
const AFTER = String.raw`(?![\p{L}\p{N}_])`;

/**
 * ⛔ **One matcher per mark**: a whole word, in its own case unless it is matched
 * `anywhere`. ⚠ `\b` is ASCII-only and treats `-` as a boundary inside `Pro-Q`,
 * so the boundaries are lookarounds over every script's letters and digits.
 *
 * ⚠ **And one screen per scope** (`matchers.screens`): every mark reaching it as
 * one alternation per case rule, the same patterns, so a text no screen matches
 * carries no mark and only one that does is tried mark by mark. Nearly every text
 * carries none — ▶ a regex per mark over each of ~94,000 texts took the gate
 * 1.5 s; the screens take 0.2 s.
 *
 * @param {{ mark: string, match: string, whose?: string }[]} marks
 */
export function matchersOf(marks) {
  const matchers = marks.map((entry) => {
    if (!(entry.match in REACH))
      throw new Error(
        `"${entry.mark}": match "${entry.match}" is not one of ${Object.keys(REACH)}`,
      );
    const escaped = entry.mark.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/ /g, '\\s+');
    const flags = entry.match === 'anywhere' ? 'iu' : 'u';
    return {
      ...entry,
      reach: REACH[entry.match],
      escaped,
      re: new RegExp(`${BEFORE}${escaped}${AFTER}`, flags),
    };
  });
  const screenOf = (scope) =>
    ['iu', 'u'].flatMap((flags) => {
      const escaped = matchers
        .filter((m) => m.reach.has(scope) && m.re.flags === flags)
        .map((m) => m.escaped);
      return escaped.length > 0
        ? [new RegExp(`${BEFORE}(?:${escaped.join('|')})${AFTER}`, flags)]
        : [];
    });
  const screens = Object.fromEntries([...REACH.anywhere].map((scope) => [scope, screenOf(scope)]));
  return Object.assign(matchers, { screens });
}

/**
 * ⛔ **Every mark a text carries**, for a text of scope `scope` (`name`, `label`
 * or `prose`) found at `where`.
 *
 * @param {ReturnType<typeof matchersOf>} matchers
 * @param {'name' | 'label' | 'prose'} scope
 * @param {string} where
 * @param {string} text
 * @returns {{ where: string, mark: string, whose: string, text: string }[]}
 */
export function hitsIn(matchers, scope, where, text) {
  const hits = [];
  if (!(matchers.screens[scope] ?? []).some((screen) => screen.test(text))) return hits;
  for (const m of matchers) {
    if (m.reach.has(scope) && m.re.test(text)) {
      hits.push({
        where,
        mark: m.mark,
        whose: m.whose ?? '',
        text: text.length > 90 ? `${text.slice(0, 87)}…` : text,
      });
    }
  }
  return hits;
}

/**
 * Every string value in a parsed catalogue, with its dotted key.
 *
 * @param {unknown} node
 * @param {string} [prefix]
 * @returns {[string, string][]}
 */
export function stringsOf(node, prefix = '') {
  if (typeof node === 'string') return [[prefix, node]];
  if (Array.isArray(node)) return node.flatMap((value, at) => stringsOf(value, `${prefix}[${at}]`));
  if (node && typeof node === 'object') {
    return Object.entries(node).flatMap(([key, value]) =>
      stringsOf(value, prefix ? `${prefix}.${key}` : key),
    );
  }
  return [];
}

/**
 * ⛔ **The named exceptions** — a mark used to say whose thing Wavelyne reads or
 * differs from, never as a name Wavelyne wears (`nominative` in the list, each
 * with its `why`). ⚠ Narrow on purpose: a catalogue entry is excused only at its
 * own `keys`, and a built page only for its exact `english` sentence, so the
 * same mark anywhere else on that page or in that catalogue is still a hit.
 *
 * @param {{ marks: string[], keys?: string[], english?: string[], why: string }[]} nominative
 */
export function excusesOf(nominative = []) {
  for (const entry of nominative) {
    if (!entry.why || entry.why.length < 20)
      throw new Error(`a nominative use of ${entry.marks} says why`);
  }
  return {
    /** Whether a hit of `mark` at catalogue key `key` is excused. */
    atKey(mark, key) {
      return nominative.some(
        (n) => n.marks.includes(mark) && (n.keys ?? []).some((k) => key.endsWith(k)),
      );
    },
    /** A page's text with every excused English sentence taken out. */
    page(text) {
      return nominative
        .flatMap((n) => n.english ?? [])
        .reduce((out, sentence) => out.split(sentence.replace(/\s+/g, ' ')).join(' '), text);
    },
  };
}

/** The visible text of a built page: tags, scripts and styles gone, entities as characters. */
export function textOfHtml(html) {
  return html
    .replace(/<script[\s\S]*?<\/script>/gi, ' ')
    .replace(/<style[\s\S]*?<\/style>/gi, ' ')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&nbsp;/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&#39;|&rsquo;/g, '’')
    .replace(/\s+/g, ' ');
}

const jsonIn = (dir) =>
  existsSync(dir)
    ? readdirSync(dir)
        .filter((f) => f.endsWith('.json'))
        .map((f) => join(dir, f))
    : [];

/** The gate itself. */
function main() {
  const absent = denylistAbsent();
  if (absent !== undefined) {
    process.stdout.write(`clean room: SKIPPED — ${absent}
`);
    return;
  }
  const list = JSON.parse(readFileSync(/** @type {string} */ (DENYLIST), 'utf8'));
  const matchers = matchersOf(list.marks);
  const excuse = excusesOf(list.nominative);
  const hits = [];
  let scanned = 0;
  /** A catalogue entry's hits, less those excused at its key. */
  const catalogue = (scope, where, key, text) =>
    hitsIn(matchers, scope, where, text).filter((hit) => !excuse.atKey(hit.mark, key));

  const locales = jsonIn(join(ROOT, 'src', 'i18n', 'locales'));
  // ⛔ Anti-vacuity: the 18 catalogues, or the reader is looking in the wrong place.
  if (locales.length !== 18) {
    process.stderr.write(
      `clean room: found ${locales.length} UI catalogues, not 18 — the reader is broken\n`,
    );
    process.exit(1);
  }
  for (const file of locales) {
    for (const [key, text] of stringsOf(JSON.parse(readFileSync(file, 'utf8')))) {
      scanned += 1;
      const scope = key.startsWith('controlLabels.') ? 'label' : 'prose';
      hits.push(...catalogue(scope, `${repoPath(file)} ${key}`, key, text));
    }
  }

  const docs = join(ROOT, 'docs');
  for (const file of readdirSync(docs).filter((f) => f.endsWith('.html'))) {
    scanned += 1;
    const text = excuse.page(textOfHtml(readFileSync(join(docs, file), 'utf8')));
    hits.push(...hitsIn(matchers, 'prose', `docs/${file}`, text));
  }
  for (const file of [...jsonIn(join(docs, 'i18n')), ...jsonIn(join(docs, 'i18n', 'changelog'))]) {
    for (const [key, text] of stringsOf(JSON.parse(readFileSync(file, 'utf8')))) {
      scanned += 1;
      hits.push(...catalogue('prose', `${repoPath(file)} ${key}`, key, textOfHtml(text)));
    }
  }

  if (hits.length > 0) {
    process.stderr.write('\n⛔ Somebody else’s name, where Wavelyne’s own belongs:\n');
    for (const hit of hits) {
      process.stderr.write(`  · ${hit.where}: "${hit.mark}" (${hit.whose}) in “${hit.text}”\n`);
    }
    process.stderr.write(
      `\nclean room: ${hits.length} hit(s). Name it ours, or describe the circuit generically ` +
        '(the private denylist says whose each mark is). The build stops here.\n',
    );
    process.exit(1);
  }
  process.stdout.write(
    `clean room: ${matchers.length} marks over ${scanned} UI strings and site texts — none found\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
