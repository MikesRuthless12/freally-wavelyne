#!/usr/bin/env node
/**
 * ⛔⛔ **THE DOCS SITE'S GENERATED PARTS — TASK-130, TASK-131, TASK-132.**
 *
 * ▶ Four things on the site are derived from something else in the repository,
 * and each of them is a place a public page could quietly stop matching the
 * product:
 *
 *   1. **The ladder** on `index.html`, from `docs/ladder.json`. TASK-131: *"one
 *      line per rung, matching this file's ladder exactly. ⛔ If one moves, both
 *      move."*
 *   2. **`changelog.html`'s body**, from `CHANGELOG.md`. One changelog,
 *      rendered twice — a second copy kept by hand is a second copy that goes
 *      stale, and the public one would be the stale one.
 *   3. **`i18n.js`**, from `docs/i18n/*.json`. Inlined rather than fetched, so
 *      the page is never briefly in the wrong language and works from `file://`.
 *   4. **`search-index.js`**, from the rendered pages themselves.
 *
 * ⛔ **`--check` is the gate and it writes nothing.** It regenerates in memory
 * and fails on any difference. ⚠ Without it this script is a thing somebody has
 * to remember to run, and the failure — a public site describing a build that no
 * longer exists — has no symptom anybody inside the project would ever see.
 *
 * ```
 * npm run docs:site          # write
 * npm run docs:site -- --check   # fail on drift
 * ```
 */

import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { keyer, keyHtmlBlocks, translationsOf } from './lib/long-i18n.mjs';
import { escapeHtml, renderInline, renderMarkdown, textOf } from './lib/markdown.mjs';

const DOCS = join(ROOT, 'docs');
const CHECK = process.argv.includes('--check');

const problems = [];
const written = [];

/** Writes, or in `--check` mode compares and records a problem. */
function put(path, next, what) {
  // ⚠ `null` means the file is not there yet, which is a real state on a fresh
  // checkout — not an error to report.
  let current = null;
  try {
    current = readFileSync(path, 'utf8');
  } catch {
    /* see above */
  }
  if (current === next) return;
  if (CHECK) {
    problems.push(
      current === null
        ? `⛔ ${what} has never been generated (${path} is missing)`
        : `⛔ ${what} is out of date — ${path}`,
    );
    return;
  }
  writeFileSync(path, next, 'utf8');
  written.push(what);
}

/** Replaces the text between two HTML comment markers. */
function betweenMarkers(source, name, replacement, path) {
  const start = `<!-- ${name}:START`;
  const end = `<!-- ${name}:END -->`;
  const from = source.indexOf(start);
  const to = source.indexOf(end);
  if (from === -1 || to === -1 || to < from) {
    problems.push(`⛔ ${path} has no ${name}:START / ${name}:END markers`);
    return source;
  }
  const afterStart = source.indexOf('-->', from) + '-->'.length;
  return source.slice(0, afterStart) + '\n' + replacement + '\n      ' + source.slice(to);
}

// ── 1. the ladder ───────────────────────────────────────────────────────────

/**
 * ⚠ Every rung's state is one of three words, and the word is drawn as well as
 * the colour — a reader who cannot tell the green from the grey still reads
 * "done".
 */
const STATE_WORDS = { done: 'Done', planned: 'Planned', goal: 'The goal' };

/** The ladder's summaries, in page order (`docs/i18n/home/en.json`). */
const homeEnglish = new Map();
const homeKey = keyer('home', homeEnglish);

function ladderRows() {
  const ladder = JSON.parse(readFileSync(join(DOCS, 'ladder.json'), 'utf8'));
  const rows = ['<tbody>'];
  for (const rung of ladder.rungs) {
    const word = STATE_WORDS[rung.state];
    if (word === undefined) {
      problems.push(
        `⛔ ${rung.version} has the state "${rung.state}", which is not one of ${Object.keys(STATE_WORDS).join(', ')}`,
      );
      continue;
    }
    rows.push('            <tr>');
    rows.push(`              <td><code>${escapeHtml(rung.version)}</code></td>`);
    rows.push(
      `              <td><span class="state state-${escapeHtml(rung.state)}" data-i18n="ladder.state.${escapeHtml(rung.state)}">${escapeHtml(word)}</span></td>`,
    );
    // ⛔ A rung's summary is keyed by its own English, like the changelog's
    // blocks: an edited summary can never show a stale translation.
    const summary = escapeHtml(rung.summary);
    rows.push(`              <td data-i18n-html="${homeKey(summary)}">${summary}</td>`);
    rows.push('            </tr>');
  }
  rows.push('          </tbody>');
  return rows.join('\n');
}

const indexPath = join(DOCS, 'index.html');
const indexSource = readFileSync(indexPath, 'utf8');
const indexNext = betweenMarkers(indexSource, 'LADDER', ladderRows(), 'docs/index.html');
put(indexPath, indexNext, 'the version ladder on index.html');

// ── 2. the changelog ────────────────────────────────────────────────────────

const changelogPath = join(DOCS, 'changelog.html');
const changelogSource = readFileSync(changelogPath, 'utf8');
// ⛔ Every block keyed by its own English, for the long pages' translations
// (`scripts/lib/long-i18n.mjs`; owner, 2026-10-01).
const changelogEnglish = new Map();
const changelogBody = renderMarkdown(readFileSync(join(ROOT, 'CHANGELOG.md'), 'utf8'), {
  // ⚠ `#` becomes `<h1>` in the source and the page already has one, so the
  // document's own title is dropped and everything below it moves down a level.
  // Two `<h1>`s on a page is an outline a screen reader cannot navigate.
  skipFirstHeading: true,
  blockKey: keyer('changelog', changelogEnglish),
})
  .split('\n')
  .map((line) => `      ${line}`)
  .join('\n');
const changelogNext = betweenMarkers(
  changelogSource,
  'CHANGELOG',
  `      <h1 data-i18n="nav.changelog">Changelog</h1>\n${changelogBody}`,
  'docs/changelog.html',
);
put(changelogPath, changelogNext, "changelog.html's body");

// ── 2b. the manual's blocks ─────────────────────────────────────────────────

/**
 * ⛔ The manual is hand-written HTML, so its blocks are found in the page:
 * every leaf heading, paragraph, item and cell inside `<main>` carries the key
 * of its own English (`data-i18n-html`). An edited sentence is re-keyed here,
 * and its old translation can no longer be shown.
 */
const documentationPath = join(DOCS, 'documentation.html');
const manualEnglish = new Map();
const keyedManual = keyHtmlBlocks(
  readFileSync(documentationPath, 'utf8'),
  keyer('manual', manualEnglish),
);
for (const block of keyedManual.unkeyable) {
  problems.push(
    `⛔ documentation.html: ${block} has words beside a block inside it, so it cannot be translated — put the words in a block of their own`,
  );
}
const documentationNext = keyedManual.html;
put(documentationPath, documentationNext, "documentation.html's block keys");

// ── 2c. the features page's blocks ──────────────────────────────────────────

/**
 * ⛔ **The features page is keyed exactly as the manual is** (owner,
 * 2026-10-01: a features page with a side-by-side against commercial DAWs, in
 * all eighteen languages). It is hand-written HTML, every leaf block inside
 * `<main>` carries the key of its own English, and its translations live in
 * `docs/i18n/features/<code>/` — so a comparison cell that is corrected is
 * re-keyed here, and no language can go on showing the old claim.
 */
const featuresPath = join(DOCS, 'features.html');
const featuresEnglish = new Map();
const keyedFeatures = keyHtmlBlocks(
  readFileSync(featuresPath, 'utf8'),
  keyer('features', featuresEnglish),
);
for (const block of keyedFeatures.unkeyable) {
  problems.push(
    `⛔ features.html: ${block} has words beside a block inside it, so it cannot be translated — put the words in a block of their own`,
  );
}
const featuresNext = keyedFeatures.html;
put(featuresPath, featuresNext, "features.html's block keys");

/** Each long page's English, in page order: what its translations are made from. */
const LONG = [
  ['home', homeEnglish, 'html'],
  ['changelog', changelogEnglish, 'markdown'],
  ['manual', manualEnglish, 'html'],
  ['features', featuresEnglish, 'html'],
];
for (const [kind, english] of LONG) {
  const dir = join(DOCS, 'i18n', kind);
  if (!CHECK) mkdirSync(dir, { recursive: true });
  put(
    join(dir, 'en.json'),
    `${JSON.stringify(Object.fromEntries(english), null, 2)}\n`,
    `the ${kind}'s English blocks (i18n/${kind}/en.json)`,
  );
}

// ── 3. the catalogues ───────────────────────────────────────────────────────

const localeFiles = readdirSync(join(DOCS, 'i18n'))
  .filter((name) => name.endsWith('.json'))
  .sort();

const catalogues = {};
for (const name of localeFiles) {
  const code = name.replace(/\.json$/, '');
  catalogues[code] = JSON.parse(readFileSync(join(DOCS, 'i18n', name), 'utf8'));
}

/**
 * ⛔ **English is NOT in the bundle, and that is not a gap.**
 *
 * ▶ Every translatable node ships its English text in the markup — that is what
 * makes the site readable with JavaScript off — so `site.js` returns early for
 * `en` rather than assigning ~70 nodes the strings they already hold. A
 * catalogue nothing reads is 10 KB on every page for nothing.
 *
 * ⚠ `docs/i18n/en.json` stays on disk and is still the key set every other
 * catalogue is checked against: `scripts/check-docs-site.mjs` reads the **file**,
 * not this bundle, so parity is unaffected.
 */
const shipped = Object.fromEntries(Object.entries(catalogues).filter(([code]) => code !== 'en'));

const i18nJs = [
  '/*',
  ' * ⛔ GENERATED by scripts/build-docs-site.mjs from docs/i18n/*.json.',
  ' * Do not edit by hand — `npm run docs:site -- --check` fails if you do.',
  ' *',
  ' * ⚠ Inlined rather than fetched: a catalogue fetch is a request, it breaks',
  ' * from file://, and it puts the page briefly in the wrong language.',
  ' *',
  ' * ⚠ English is absent on purpose — it is already in the markup. See the',
  ' * generator.',
  ' */',
  // ⚠ Not pretty-printed. It is machine-written, machine-read, and never
  // diffed by a person; the indentation was ~20 KB of the file.
  `window.WAVELYNE_I18N = ${JSON.stringify(shipped)};`,
  '',
].join('\n');
put(join(DOCS, 'i18n.js'), i18nJs, 'the inlined locale catalogues (i18n.js)');

// ── 3b. the long pages, one script per language ─────────────────────────────

/**
 * ⛔ **The changelog, the manual, the features page and the home page's ladder
 * in every language,
 * loaded only when asked for.** The changelog alone is hundreds of kilobytes a
 * language, so none of them is in `i18n.js`: `docs/i18n/long/<kind>/<code>.js`
 * holds one kind's blocks in one language as HTML, and `site.js` adds its
 * `<script>` the first time a reader picks that language on a page carrying
 * that kind — so the home page never downloads the changelog. A language missing a
 * block fails the build, naming it; a translation of a block that is gone is
 * dropped (`--check` fails on it).
 */
for (const [kind, english, form] of LONG) {
  if (!CHECK) mkdirSync(join(DOCS, 'i18n', 'long', kind), { recursive: true });
  for (const code of Object.keys(shipped)) {
    const long = {};
    const dir = join(DOCS, 'i18n', kind);
    const { merged, parts } = translationsOf(dir, code);
    for (const [key, text] of english) {
      const translated = merged[key];
      if (typeof translated !== 'string' || translated.trim() === '') {
        problems.push(
          `⛔ the ${kind} has no ${code} for ${key}: "${text.slice(0, 70)}…" (docs/i18n/${kind}/${code}/)`,
        );
        continue;
      }
      long[key] = form === 'markdown' ? renderInline(translated) : translated;
    }
    for (const part of parts) {
      const kept = Object.fromEntries(
        Object.entries(part.data).filter(([key]) => english.has(key)),
      );
      if (Object.keys(kept).length !== Object.keys(part.data).length) {
        put(
          part.path,
          `${JSON.stringify(kept, null, 2)}\n`,
          `${part.path} without the blocks it no longer has`,
        );
      }
    }
    // ⚠ Merged into the language's blocks rather than assigned over them: a page
    // can carry more than one kind, and each file adds its own.
    const script = [
      `/* ⛔ GENERATED by scripts/build-docs-site.mjs from docs/i18n/${kind}/${code}/.`,
      ' * Do not edit by hand — `npm run docs:site -- --check` fails if you do. */',
      '(function (all, code, blocks) {',
      '  all[code] = Object.assign(all[code] || {}, blocks);',
      `})((window.WAVELYNE_LONG = window.WAVELYNE_LONG || {}), ${JSON.stringify(code)}, ${JSON.stringify(long)});`,
      '',
    ].join('\n');
    const file = `i18n/long/${kind}/${code}.js`;
    put(join(DOCS, ...file.split('/')), script, `the ${kind} in ${code} (${file})`);
  }
}

// ── 4. the search index ─────────────────────────────────────────────────────

/**
 * ⛔ **Built from the RENDERED pages**, so a section that exists on the site is
 * findable and a section that does not is not. An index maintained by hand is
 * an index that answers questions about a page somebody deleted.
 */
function sectionsOf(html, url) {
  const entries = [];
  // ⚠ Headings and the text that follows them, up to the next heading of the
  // same or a higher level. Good enough for a few hundred sections and it needs
  // no parser — which is what keeps this file dependency-free.
  const pattern = /<h([23])[^>]*\bid="([^"]+)"[^>]*>([\s\S]*?)<\/h\1>/g;
  const found = [];
  let match = pattern.exec(html);
  while (match !== null) {
    found.push({ at: match.index, end: pattern.lastIndex, id: match[2], title: textOf(match[3]) });
    match = pattern.exec(html);
  }
  for (let i = 0; i < found.length; i += 1) {
    const until = i + 1 < found.length ? found[i + 1].at : html.length;
    entries.push({
      url: `${url}#${found[i].id}`,
      // ⚠ **`heading`, not `title`.** `scripts/check-product-names.mjs` treats
      // a `title` field as an *identity* field — a window title or a package
      // name — and refuses a competitor's mark in one. The manual's piano-roll
      // section legitimately names Ableton in its heading, which is honest
      // positioning and is what the README already does. ⛔ The gate was right
      // about the field and wrong about the meaning, and the fix is to call the
      // field what it is rather than to exempt the file.
      heading: found[i].title,
      text: textOf(html.slice(found[i].end, until)).slice(0, 1200),
    });
  }
  return entries;
}

// ⚠ **The in-memory versions, in both modes.** `put()` has either just written
// exactly these bytes or found them already on disk, so re-reading the two
// generated pages returned the same strings — 224 KB of I/O to confirm what was
// in hand, behind a ternary implying the two modes index different content.
const pages = [
  ['index.html', indexNext],
  ['features.html', featuresNext],
  ['documentation.html', documentationNext],
  ['changelog.html', changelogNext],
];

const index = [];
for (const [url, html] of pages) index.push(...sectionsOf(html, url));

const searchJs = [
  '/*',
  ' * ⛔ GENERATED by scripts/build-docs-site.mjs from the rendered pages.',
  ' * Do not edit by hand.',
  ' *',
  ' * ⚠ There is no search service behind the box on this site. Typing in it',
  ' * contacts nothing — the index is this file, which the page already loaded.',
  ' */',
  `window.WAVELYNE_SEARCH_INDEX = ${JSON.stringify(index, null, 1)};`,
  '',
].join('\n');
put(join(DOCS, 'search-index.js'), searchJs, 'the search index (search-index.js)');

// ── report ──────────────────────────────────────────────────────────────────

if (problems.length > 0) {
  process.stderr.write('\n⛔ THE DOCS SITE IS OUT OF DATE\n');
  for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
  process.stderr.write('\nRun `npm run docs:site` and commit the result.\n');
  process.exit(1);
}

if (CHECK) {
  process.stdout.write(
    `docs site: generated parts are current — ${localeFiles.length} locales, ` +
      `${index.length} indexed sections\n`,
  );
} else if (written.length === 0) {
  process.stdout.write('docs site: nothing changed\n');
} else {
  process.stdout.write(`docs site: wrote ${written.length} —\n`);
  for (const what of written) process.stdout.write(`  · ${what}\n`);
}
