#!/usr/bin/env node
/**
 * ⛔⛔ **THE DOCS SITE'S GATE — TASK-130, TASK-131, TASK-132, TASK-132A.**
 *
 * ▶ The site is the one thing in this repository a stranger reads **before**
 * anything else, and the only one where a mistake is public the moment it is
 * published. Every check below is something that would otherwise be found by
 * somebody outside the project.
 *
 * ▶ **The site is built by the Freally site kit** (owner, 2026-10-04: *"ensure
 * all docs sites are the same across the board, no difference in any of them"*).
 * `docs/kit/` is copied byte-identical from `Freally Bugs/site-kit/kit`, and
 * this site supplies only its words: `docs/site.json`, `docs/src/*.html`,
 * `docs/ladder.json`, `docs/i18n/<code>.json` and `docs/i18n/changelog/<code>.json`.
 * `node docs/kit/build.mjs` writes the pages; this gate runs its `--check`
 * first and then holds the site to the owner's rules and to this repository's.
 *
 * | | What fails |
 * |---|---|
 * | **The kit's own check** | `node docs/kit/build.mjs --check`: a kit file edited here, a page or catalogue out of date, a missing translation, a broken link, an inline script, a third-party URL |
 * | **No CDN, no tracker** | any `src`, `@import` or `url()` pointing off this origin. `<a href>` is fine — that is a link a reader clicks |
 * | **Dark only** | a page without `color-scheme: dark`, a light palette, a `prefers-color-scheme: light`, a theme switch |
 * | **The ladder** | `docs/ladder.json` disagreeing with `CHANGELOG.md`, in either direction — and with the private roadmap on a machine that has one |
 * | **Done pills** | a rung the ladder calls done without the kit's "Done" pill on the home page |
 * | **Eighteen languages** | a catalogue, changelog or language script missing, an extra one, the picker offering a different set, or the site's set differing from the application's |
 * | **Keyed by their English** | a `features.`/`docs.` block whose key is not the hash of its English — an edited sentence that kept its old translations |
 * | **Free, forever** | a page without the kit's price notice, or any page, catalogue or the footer's licence line saying a version may be sold |
 * | **No downloads** | a download page, a `download` attribute, an installer or a release asset linked |
 * | **Alt text** | an `<img>` with no `alt`, an `alt` that is the filename, or a screenshot the manifest does not describe |
 * | **Nothing internal is published** | any file git would publish under `docs/` that is not part of the site |
 * | **No control characters** | a C0 control (bar TAB, LF, CR), DEL or U+FFFD in anything the site is built from or serves |
 * | **One of each id** | an `id` that occurs twice on one page — a link, or a search result, that lands on the wrong section |
 *
 * ⛔ **No warnings.** Every finding is a failure, because the alternative is a
 * list of warnings nobody reads on a page nobody in the project looks at.
 */

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { published } from './check-no-private-docs.mjs';
import { ROOT, committableFiles } from './lib/files.mjs';
import {
  HYGIENE_ROOT_FILES,
  controlCharacters,
  duplicateIds,
  textHygiene,
} from './lib/text-hygiene.mjs';

const DOCS = join(ROOT, 'docs');
const site = JSON.parse(readFileSync(join(DOCS, 'site.json'), 'utf8'));
const PAGES = site.pages.map((page) => `${page}.html`);

const problems = [];
const fail = (line) => problems.push(line);

// ── 1. the kit's own check ──────────────────────────────────────────────────

/**
 * ⛔ First, because everything below reads what it wrote. It fails on a kit
 * file that differs from the kit's manifest (a site never edits its kit), on a
 * page, catalogue or search index that is not what the sources build, on any
 * language missing any string or changelog block, on a link to a file the
 * site does not have, and on an inline script or a subresource from elsewhere.
 */
const kit = spawnSync(process.execPath, [join(DOCS, 'kit', 'build.mjs'), '--check'], {
  cwd: ROOT,
  stdio: 'inherit',
});
if (kit.status !== 0) {
  fail('⛔ the kit says the site is not current — run `npm run site:build` and read what it names');
}

const html = Object.fromEntries(
  PAGES.map((name) => [
    name,
    existsSync(join(DOCS, name)) ? readFileSync(join(DOCS, name), 'utf8') : '',
  ]),
);
for (const [name, source] of Object.entries(html)) {
  if (source === '') fail(`⛔ docs/${name} is missing — run \`npm run site:build\``);
}

// ── 2. nothing is fetched from anywhere but this origin ─────────────────────

/**
 * ⛔ § the site plan: *"No CDN, no analytics, no tracker, no third-party
 * script. The site is as offline-honest as the app."* The kit's two fonts are
 * served from `kit/fonts` (SIL OFL 1.1) — a file of this site, not a request
 * to somebody else's.
 *
 * ⚠ **`src` and `@import`, not `href` in general.** A link a reader clicks is
 * the whole point of a documentation site; a *subresource* fetched from
 * somebody else's server is the thing that makes the claim false.
 */
for (const [name, source] of Object.entries(html)) {
  for (const match of source.matchAll(/\bsrc\s*=\s*"([^"]+)"/g)) {
    if (/^https?:|^\/\//i.test(match[1])) {
      fail(`⛔ ${name} fetches a subresource from off this origin: ${match[1]}`);
    }
  }
  for (const match of source.matchAll(/<link\b[^>]*>/g)) {
    const tag = match[0];
    if (!/rel\s*=\s*"(stylesheet|preload|icon|apple-touch-icon)"/.test(tag)) continue;
    const href = /href\s*=\s*"([^"]+)"/.exec(tag);
    if (href !== null && /^https?:|^\/\//i.test(href[1])) {
      fail(`⛔ ${name} loads ${href[1]} from off this origin`);
    }
  }
}

/** ⚠ Comments out first: the stylesheet's own header explains what it refuses. */
const css = readFileSync(join(DOCS, 'kit', 'kit.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, ' ');
for (const match of css.matchAll(/@import[^;]+;|url\(\s*['"]?(https?:)?\/\//g)) {
  fail(`⛔ kit/kit.css reaches off this origin: ${match[0].slice(0, 60)}`);
}

// ── 3. dark only ────────────────────────────────────────────────────────────

/**
 * ⛔ The owner, 2026-10-01: every Freally site is dark only — no light
 * palette, no theme switch, no `prefers-color-scheme: light`. The ground is
 * the apps' own `#090c09` and the accent the Freally lime `#79d920`.
 */
if (!/:root\s*\{[^}]*color-scheme:\s*dark/.test(css)) {
  fail('⛔ kit/kit.css does not declare `color-scheme: dark` on :root');
}
if (/prefers-color-scheme/.test(css)) {
  fail(
    '⛔ kit/kit.css answers prefers-color-scheme — the site is dark only, with no light palette',
  );
}
if (!/--bg-base:\s*#090c09\s*;/i.test(css)) fail('⛔ the ground is not the family ground #090c09');
if (!/--accent:\s*#79d920\s*;/i.test(css)) fail('⛔ the accent is not the Freally lime #79d920');
for (const [name, source] of Object.entries(html)) {
  if (!source.includes('<meta name="color-scheme" content="dark" />')) {
    fail(`⛔ ${name} does not declare color-scheme dark`);
  }
  if (
    /prefers-color-scheme|data-theme|theme-toggle|color-scheme"\s+content="[^"]*light/i.test(source)
  ) {
    fail(`⛔ ${name} carries a light theme or a theme switch — the site is dark only`);
  }
}

// ── 4. the ladder, in both directions ───────────────────────────────────────

const ladder = JSON.parse(readFileSync(join(DOCS, 'ladder.json'), 'utf8'));
const siteRungs = ladder.rungs.map((rung) => rung.version);

/** Every `| \`vX\` |` in a markdown table under a "ladder" heading. */
function rungsIn(markdown, heading) {
  const at = markdown.indexOf(heading);
  if (at === -1) return null;
  const until = markdown.indexOf('\n## ', at + heading.length);
  const section = markdown.slice(at, until === -1 ? markdown.length : until);
  return [...section.matchAll(/^\|\s*\**`(v[^`]+)`\**\s*\|/gm)].map((m) => m[1]);
}

const changelogRungs = rungsIn(readFileSync(join(ROOT, 'CHANGELOG.md'), 'utf8'), '\n## The ladder');
if (changelogRungs === null) {
  fail('⛔ CHANGELOG.md has no "## The ladder" section to compare the site against');
} else {
  for (const rung of siteRungs.filter((r) => !changelogRungs.includes(r))) {
    fail(`⛔ the site publishes the rung ${rung} and CHANGELOG.md's ladder does not carry it`);
  }
  for (const rung of changelogRungs.filter((r) => !siteRungs.includes(r))) {
    fail(`⛔ CHANGELOG.md's ladder carries ${rung} and the site does not publish it`);
  }
}

/**
 * ⚠ **The private roadmap is `.gitignore`d, so it is NOT in a CI checkout.**
 * The comparison above is against `CHANGELOG.md` — committed, public, and
 * checked on every machine. This one is a bonus on a machine that has the
 * plan, and its absence is reported rather than passed over in silence.
 */
const roadmap = join(DOCS, 'product-roadmap.md');
if (existsSync(roadmap)) {
  const planned = rungsIn(readFileSync(roadmap, 'utf8'), '\n## ⛔ THE VERSION LADDER');
  if (planned === null) {
    fail('⛔ the private roadmap is present but its version-ladder section could not be found');
  } else {
    // ⚠ The roadmap carries one row the site deliberately does not — the
    // post-1.0 range — so everything the SITE publishes must be in the plan.
    for (const rung of siteRungs) {
      if (!planned.includes(rung)) {
        fail(`⛔ the site publishes ${rung} and the private roadmap's ladder does not carry it`);
      }
    }
  }
} else {
  process.stdout.write(
    'docs site: ⚠ the private roadmap is not in this checkout (expected on CI), so the ladder ' +
      'was checked against CHANGELOG.md alone\n',
  );
}

// ── 5. "Done", on every rung that is ────────────────────────────────────────

/**
 * ⛔ The owner's rule for every site: a finished rung wears the kit's "Done"
 * pill (`kit.ladder.done`, translated by the kit), never a word of the site's
 * own. One pill per done rung, on the home page.
 */
const doneRungs = ladder.rungs.filter((rung) => rung.state === 'done').length;
const pills = [
  ...(html['index.html'] ?? '').matchAll(
    /<span class="state state-done" data-i18n="kit\.ladder\.done">Done<\/span>/g,
  ),
].length;
if (doneRungs === 0) fail('⛔ docs/ladder.json has no rung that is done — this check read nothing');
if (pills !== doneRungs) {
  fail(
    `⛔ the ladder has ${doneRungs} done rung(s) and the home page shows ${pills} "Done" pill(s)`,
  );
}
for (const rung of ladder.rungs) {
  if (!['done', 'planned', 'goal', 'later'].includes(rung.state)) {
    fail(`⛔ ${rung.version} is "${rung.state}" — a rung is done, planned, the goal or later`);
  }
}

// ── 6. eighteen languages, everywhere ───────────────────────────────────────

const appLocales = readdirSync(join(ROOT, 'src', 'i18n', 'locales'))
  .filter((name) => name.endsWith('.json'))
  .map((name) => name.replace(/\.json$/, ''))
  .sort();

/**
 * ⚠ The codes the picker offers are read out of the kit's script, which carries
 * the list the `<select>` is built from. A parse that found nothing is a
 * failure, not an empty pass.
 */
const pickerCodes = [
  ...readFileSync(join(DOCS, 'kit', 'kit.js'), 'utf8').matchAll(/\{\s*code:\s*'([^']+)'/g),
].map((match) => match[1]);

if (pickerCodes.length === 0) {
  fail('⛔ no locales were found in docs/kit/kit.js — this check read nothing');
}
if (pickerCodes.length !== 18) {
  fail(`⛔ the picker offers ${pickerCodes.length} languages; every Freally site speaks eighteen`);
}
if ([...pickerCodes].sort().join(',') !== appLocales.join(',')) {
  fail(
    `⛔⛔ THE SITE AND THE APPLICATION SHIP DIFFERENT LANGUAGES.\n` +
      `      site: ${[...pickerCodes].sort().join(', ')}\n` +
      `      app:  ${appLocales.join(', ')}\n` +
      '      A reader who runs Wavelyne in a language the site does not have is told, in effect, ' +
      'that their language is an afterthought.',
  );
}
// ⛔ English first, the other seventeen alphabetically — the application's rule.
const expectedOrder = ['en', ...pickerCodes.filter((code) => code !== 'en').sort()];
if (pickerCodes.join(',') !== expectedOrder.join(',')) {
  fail(`⛔ the picker's order is ${pickerCodes.join(', ')}; it must be English first, then A–Z`);
}

const sorted = (dir, extension) =>
  existsSync(dir)
    ? readdirSync(dir)
        .filter((name) => name.endsWith(extension))
        .map((name) => name.slice(0, -extension.length))
        .sort()
    : [];
const everyLanguage = [...pickerCodes].sort().join(',');
const translated = pickerCodes
  .filter((code) => code !== 'en')
  .sort()
  .join(',');
for (const [what, found, expected] of [
  ['docs/i18n/<code>.json', sorted(join(DOCS, 'i18n'), '.json'), everyLanguage],
  [
    'docs/i18n/changelog/<code>.json',
    sorted(join(DOCS, 'i18n', 'changelog'), '.json'),
    everyLanguage,
  ],
  ['docs/i18n/<code>.js', sorted(join(DOCS, 'i18n'), '.js'), translated],
]) {
  if (found.join(',') !== expected) {
    fail(`⛔ ${what} is ${found.join(', ') || 'empty'}; expected ${expected}`);
  }
}

const catalogues = Object.fromEntries(
  pickerCodes
    .filter((code) => existsSync(join(DOCS, 'i18n', `${code}.json`)))
    .map((code) => [code, JSON.parse(readFileSync(join(DOCS, 'i18n', `${code}.json`), 'utf8'))]),
);
const english = catalogues.en ?? {};
const englishKeys = Object.keys(english);
if (englishKeys.length === 0) fail('⛔ docs/i18n/en.json is empty — run `npm run site:build`');

/** The `{{named}}` holes in one string, sorted, as a comparable key. */
const placeholdersOf = (text) =>
  [...String(text).matchAll(/\{\{(\w+)\}\}/g)]
    .map((match) => match[1])
    .sort()
    .join(',');
const englishHoles = new Map(englishKeys.map((key) => [key, placeholdersOf(english[key])]));

for (const [code, catalogue] of Object.entries(catalogues)) {
  if (code === 'en') continue;
  for (const key of englishKeys) {
    if (typeof catalogue[key] !== 'string' || catalogue[key].trim() === '') {
      fail(`⛔ ${code}.json is missing "${key}"`);
    } else if (placeholdersOf(catalogue[key]) !== englishHoles.get(key)) {
      fail(`⛔ ${code}.json's "${key}" has placeholders English does not, or lacks one it has`);
    }
  }
  for (const key of Object.keys(catalogue)) {
    if (!(key in english)) fail(`⛔ ${code}.json has "${key}", which no page uses`);
  }
}

// ── 7. a block's key is the hash of its English ─────────────────────────────

/**
 * ⛔⛔ **A CORRECTED SENTENCE IS A NEW KEY.** The features page and the manual
 * are keyed `features.`/`docs.` + the first 12 hex of the SHA-256 of their own
 * English (the scheme the changelog uses, and the one this site used before the
 * kit). So when a comparison cell or a step in the manual is corrected, its key
 * changes, the kit names every language that lacks it, and no language can go
 * on showing a translation of the claim that was withdrawn. An edit that kept
 * the old key would defeat all of that silently — this is what refuses it.
 */
let hashed = 0;
for (const [key, text] of Object.entries(english)) {
  const match = /^(features|docs)\.([0-9a-f]{12})$/.exec(key);
  if (match === null) continue;
  hashed += 1;
  const expected = createHash('sha256').update(text).digest('hex').slice(0, 12);
  if (match[2] !== expected) {
    fail(
      `⛔ "${key}" is not the hash of its English ("${text.slice(0, 60)}…") — it is ` +
        `${match[1]}.${expected}. Re-key it, so every language is asked for the new sentence.`,
    );
  }
}
if (hashed < 100) {
  fail(
    `⛔ only ${hashed} hash-keyed blocks were found — the features page and the manual are not being read`,
  );
}

// ── 8. free, forever ─────────────────────────────────────────────────────────

/**
 * ⛔ **Free, always** (the owner, 2026-11-30: *"i just really want to ensure that everything …
 * is ALWAYS 100% free"*; *"ensure that is a global rule"*). It replaces his 2026-10-01 line that
 * the pages say future versions may be sold, which this rule held until 2026-12-04, after the
 * published site already said otherwise (`1f2a9a0c`). Every page carries the kit's price notice,
 * which says so, and nothing anywhere says a version may be sold.
 */
const PRICE = 'Freally Wavelyne is free, forever: no paid tiers, no ads, nothing to buy.';
const SOLD =
  /may be sold|might not be free|could be sold|may not stay free|future versions[^.]*\bsold\b/i;
for (const [name, source] of Object.entries(html)) {
  if (!source.includes(`data-i18n="kit.price">${PRICE}<`)) {
    fail(`⛔ ${name} does not carry the price notice ("${PRICE}")`);
  }
  if (SOLD.test(source.replace(/<[^>]+>/g, ' '))) {
    fail(`⛔ ${name} says a version may be sold — Freally is free, forever`);
  }
}
for (const [key, text] of Object.entries(english)) {
  if (SOLD.test(String(text))) {
    fail(`⛔ the site's "${key}" says a version may be sold`);
  }
}
if (!/free to use, forever/i.test(site.strings['footer.licence'] ?? '')) {
  fail("⛔ the footer's licence line no longer says it is free to use, forever");
}

// ── 9. nothing on this site is downloadable yet ─────────────────────────────

/**
 * ⛔⛔ **CHARTER RULE 5, MADE INTO A CHECK RATHER THAN A PROMISE.** There is
 * no download page before 1.0.0 (owner, 2026-10-01: *"remove those download
 * links now"*), and the hero says so in the kit's words. ⚠ This reads
 * attribute values, not prose: the changelog discusses `wavelyne-hostproc.exe`
 * in a sentence about a bug, which is not an offer to download anything.
 *
 * ▶ **To lift it:** set `DOWNLOADS_ARE_LIVE` to `true`, in the same commit that
 * adds the links (TASK-154).
 */
const DOWNLOADS_ARE_LIVE = false;

/** ⚠ Compound extensions first — `.tar.gz` must not be read as `.gz`. */
const INSTALLER =
  /\.(msi\.zip|nsis\.zip|app\.tar\.gz|tar\.gz|AppImage|msi|exe|dmg|deb|rpm)(\?|#|$)/i;

if (!DOWNLOADS_ARE_LIVE) {
  if (
    existsSync(join(DOCS, 'download.html')) ||
    site.pages.some((page) => /download/i.test(page))
  ) {
    fail('⛔⛔ the site has a download page — there are no downloads before 1.0.0');
  }
  if (!(html['index.html'] ?? '').includes('data-i18n="kit.noDownloads"')) {
    fail('⛔ the home page no longer says there are no downloads yet');
  }
  for (const [name, source] of Object.entries(html)) {
    if (/<a\b[^>]*\sdownload(?:[\s=>])/i.test(source)) {
      fail(`⛔⛔ ${name} offers a file to download — there are no downloads before 1.0.0`);
    }
    for (const match of source.matchAll(/\bhref\s*=\s*"([^"]+)"/g)) {
      const href = match[1];
      if (/\/releases\/(latest\/)?download\//i.test(href) || /\blatest\.json(\?|#|$)/i.test(href)) {
        fail(
          `⛔⛔ ${name} links to a release asset: ${href}. Charter rule 5 — nothing is downloadable before TASK-154.`,
        );
      } else if (INSTALLER.test(href)) {
        fail(
          `⛔⛔ ${name} links to an installer: ${href}. Charter rule 5 — nothing is downloadable before TASK-154.`,
        );
      }
    }
  }
}

// ── 10. alt text, and the screenshot manifest ───────────────────────────────

const manifestPath = join(DOCS, 'img', 'manifest.json');
if (!existsSync(manifestPath)) {
  fail('⛔ docs/img/manifest.json is missing — run `npm run docs:shots`');
} else {
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  const declared = new Map(manifest.shots.map((shot) => [shot.file, shot]));
  const referenced = new Set();

  for (const [name, source] of Object.entries(html)) {
    for (const tag of source.matchAll(/<img\b[^>]*>/g)) {
      const src = /src\s*=\s*"([^"]+)"/.exec(tag[0])?.[1] ?? '';
      const alt = /\balt\s*=\s*"([^"]*)"/.exec(tag[0]);
      if (alt === null) {
        fail(`⛔ ${name} has an <img src="${src}"> with no alt attribute at all`);
        continue;
      }
      // ⚠ `alt=""` is right for the kit's decorative art and wrong for a
      // documentation screenshot.
      if (!src.startsWith('img/')) continue;
      const file = src.slice('img/'.length);
      referenced.add(file);
      if (alt[1].trim() === '') fail(`⛔ ${name}: the screenshot ${src} has empty alt text`);
      if (alt[1].includes(file)) fail(`⛔ ${name}: ${src}'s alt text is its filename`);
      if (!/data-i18n-attr="alt:[^"]+"/.test(tag[0])) {
        fail(`⛔ ${name}: ${src}'s alt text is not translated (data-i18n-attr="alt:…")`);
      }
      const shot = declared.get(file);
      if (shot === undefined) {
        fail(
          `⛔⛔ ${name} shows ${src} and docs/img/manifest.json does not describe it. ` +
            'A screenshot nothing produced is a screenshot of a build that may no longer exist.',
        );
      } else if (shot.alt !== alt[1]) {
        fail(`⛔ ${src}'s alt text differs from docs/shots.config.ts's. The config is the source.`);
      }
    }
  }
  for (const file of declared.keys()) {
    if (!referenced.has(file))
      fail(`⛔ docs/img/${file} is declared and rendered, and no page shows it`);
    if (!existsSync(join(DOCS, 'img', file)))
      fail(`⛔ docs/img/${file} is in the manifest and is not on disk`);
  }
}

// ── 11. every file git would publish under docs/ is part of the site ────────

/**
 * ⛔⛔ **`docs/` is two things at once.** It is where this project keeps its
 * planning documents *and* it is the site's root. Every private document in
 * there is one `.gitignore` line away from being a public URL, so this asks
 * git — not the filesystem — what a commit would carry, and refuses anything
 * that is not part of the site.
 *
 * ⚠ **The allowance is a list of decisions.** Adding a shape here is a sentence
 * saying "this is served to strangers, and that is intended".
 */
const PUBLISHED_ON_PURPOSE = [
  // The pages, the search index, the site's data and its icons.
  /^docs\/[^/]+\.(?:html|js|json|ico|png|svg|webmanifest|txt)$/,
  // The pages' own words, which the kit builds them from.
  /^docs\/src\/[a-z-]+\.html$/,
  // ⛔ The site kit, byte-identical to `Freally Bugs/site-kit/kit` (its
  // manifest is checked): stylesheet, script, builder, fonts (SIL OFL, with
  // their licences), art, family icons and its own strings.
  /^docs\/kit\/(?:[\w-]+\/)*[\w.-]+\.(?:css|js|mjs|json|woff2|svg|png|txt)$/,
  // Every language: the site's strings, the changelog's blocks, and what the
  // pages load.
  /^docs\/i18n\/[a-zA-Z-]+\.(?:json|js)$/,
  /^docs\/i18n\/changelog\/[a-zA-Z-]+\.json$/,
  /^docs\/img\/[^/]+\.(?:png|jpg|svg|json)$/,
  // ⚠ Pages needs this to stop treating the folder as a Jekyll source.
  /^docs\/\.nojekyll$/,
  // ⛔ Licence proofs: `docs/legal/vst3-sdk.md` is the evidence that the VST 3
  // SDK is MIT, and a licence claim nobody can check is not a claim.
  /^docs\/legal\/[^/]+\.md$/,
  // ⛔ The one runbook meant to be public: the page a producer is sent to when
  // the application dies.
  /^docs\/runbooks\/crash\.md$/,
  // ⚠ The screenshot set, as data: which pictures the manual carries.
  /^docs\/shots\.config\.ts$/,
];

let wouldPublish = [];
try {
  wouldPublish = committableFiles(ROOT, ['docs']);
} catch {
  // ⚠ A git that cannot answer lists nothing, and the line below says so.
}
if (wouldPublish.length === 0) {
  fail('⛔ this check listed no files under docs/ at all — it is not reading the repository');
} else {
  for (const path of wouldPublish) {
    // ⛔ 2026-11-30: the planning docs are committed (the owner: every doc on
    // GitHub), and `publish.py` never serves them (`published()`, its `private()`).
    if (!published(path)) continue;
    if (PUBLISHED_ON_PURPOSE.some((shape) => shape.test(path))) continue;
    fail(
      `⛔⛔ ${path} is not part of the site and would be served at ` +
        `/${path.replace(/^docs\//, '')}. Either add it to \`.gitignore\` (internal notes, ` +
        'runbooks, handoffs, planning documents) or add its shape to PUBLISHED_ON_PURPOSE in ' +
        'this file, which is a decision to publish it.',
    );
  }
}

// ── 12. no control character reaches a stranger ────────────────────────────

/**
 * ⛔⛔ **A BEL HAS ALREADY BEEN PUBLISHED ONCE — REVIEW, 2026-09-24 (CRH8).**
 * `scripts/lib/text-hygiene.mjs` scans the root files, the pages and the
 * catalogues; the kit's sources and the changelog's blocks are scanned here
 * too. Anti-vacuity: a scan that reads less than the site must not pass.
 */
const hygiene = textHygiene(ROOT);
for (const problem of hygiene.problems) fail(problem);
const extra = [
  'docs/site.json',
  'docs/ladder.json',
  ...sorted(join(DOCS, 'src'), '.html').map((name) => `docs/src/${name}.html`),
  ...sorted(join(DOCS, 'i18n', 'changelog'), '.json').map(
    (name) => `docs/i18n/changelog/${name}.json`,
  ),
];
for (const path of extra) {
  const hits = existsSync(join(ROOT, path))
    ? controlCharacters(readFileSync(join(ROOT, path), 'utf8'))
    : [];
  for (const hit of hits.slice(0, 5)) {
    fail(
      `⛔⛔ ${path}:${hit.line}:${hit.column} carries U+${hit.code.toString(16).toUpperCase().padStart(4, '0')}`,
    );
  }
}
const HYGIENE_FLOOR = HYGIENE_ROOT_FILES.length + PAGES.length + 1 + pickerCodes.length;
if (hygiene.scanned.length < HYGIENE_FLOOR) {
  fail(
    `⛔ the control-character scan read ${hygiene.scanned.length} file(s), expected at least ` +
      `${HYGIENE_FLOOR} — it is not reading the site`,
  );
}

// ── 13. one of each id, on every page ───────────────────────────────────────

/**
 * ⛔ **CRH7.** The changelog once carried `id="fixed"` four times, so a link to
 * the second landed on the first and the search index sent results to the
 * wrong release. The kit names every sub-heading after its release; this keeps
 * every page that way.
 */
for (const [name, source] of Object.entries(html)) {
  const twice = duplicateIds(source);
  if (twice.length > 0) {
    fail(
      `⛔ ${name} uses ${twice.length} id(s) more than once: ${twice.slice(0, 8).join(', ')}` +
        `${twice.length > 8 ? ', …' : ''}. A link to the second lands on the first.`,
    );
  }
}

// ── report ──────────────────────────────────────────────────────────────────

if (problems.length === 0) {
  process.stdout.write(
    `docs site: clean — ${PAGES.length} pages, ${pickerCodes.length} languages, ` +
      `${englishKeys.length} strings (${hashed} keyed by their English), ${siteRungs.length} rungs ` +
      `(${doneRungs} done), ${hygiene.scanned.length + extra.length} files free of control characters\n`,
  );
  process.exit(0);
}

process.stderr.write('\n⛔ THE DOCS SITE\n');
for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
process.stderr.write(`\ndocs site: ${problems.length} problem(s). The build stops here.\n`);
process.exit(1);
