#!/usr/bin/env node
/**
 * ⛔⛔ **THE DOCS SITE'S GATE — TASK-130, TASK-131, TASK-132, TASK-132A.**
 *
 * ▶ The site is published from `main` by GitHub Pages, so it is the one thing
 * in this repository that a stranger reads **before** they read anything else —
 * and the only one where a mistake is public the moment it is pushed. Every
 * check below is something that would otherwise be found by somebody outside
 * the project.
 *
 * | | What fails |
 * |---|---|
 * | **No CDN, no tracker, no font** | any `src`, `@import` or `url()` pointing off this origin. `<a href>` is fine — that is a link a reader clicks |
 * | **The ladder** | `docs/ladder.json` disagreeing with `CHANGELOG.md`, in either direction — and with the private roadmap on a machine that has one |
 * | **Locale parity** | a catalogue missing a key, carrying an extra one, or the site's locale set differing from the application's |
 * | **Every used key exists** | a `data-i18n` on the page with nothing behind it, and a key in `en.json` nothing uses |
 * | **Alt text** | an `<img>` with no `alt`, an `alt` that is the filename, or a `figure.shot` with an empty one |
 * | **Screenshot coverage** | an `<img src="img/…">` with no manifest entry, or a manifest entry no page references |
 * | **The tokens** | the site's colours drifting from the Freally family's palette |
 * | **The generated parts** | delegated to `build-docs-site.mjs --check` |
 * | **Nothing internal is published** | any file git would publish under `docs/` that is not part of the site |
 * | **No control characters** | a C0 control (bar TAB, LF, CR), DEL or U+FFFD in `CHANGELOG.md`, `README.md`, `SECURITY.md`, `docs/*.html`, `docs/*.js` or `docs/i18n/*.json` |
 * | **One of each id** | an `id` that occurs twice on one page — a link, or a search result, that lands on the wrong section |
 *
 * ⛔ **No warnings.** Every finding is a failure, because the alternative is a
 * list of warnings nobody reads on a page nobody in the project looks at.
 */

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { HYGIENE_ROOT_FILES, duplicateIds, textHygiene } from './lib/text-hygiene.mjs';

const DOCS = join(ROOT, 'docs');
const PAGES = ['index.html', 'features.html', 'documentation.html', 'changelog.html'];

const problems = [];
const fail = (line) => problems.push(line);

const html = Object.fromEntries(
  PAGES.map((name) => [name, readFileSync(join(DOCS, name), 'utf8')]),
);

// ── 1. nothing is fetched from anywhere but this origin ─────────────────────

/**
 * ⛔ § the site plan: *"No CDN, no analytics, no tracker, no embedded font, no
 * third-party script. The site is as offline-honest as the app."*
 *
 * ⚠ **`src` and `@import`, not `href` in general.** A link a reader clicks is
 * the whole point of a documentation site; a *subresource* fetched from
 * somebody else's server is the thing that makes the claim false — and it is
 * also how an analytics script arrives without anybody calling it analytics.
 */
for (const [name, source] of Object.entries(html)) {
  for (const match of source.matchAll(/\bsrc\s*=\s*"([^"]+)"/g)) {
    if (/^https?:|^\/\//i.test(match[1])) {
      fail(`⛔ ${name} fetches a subresource from off this origin: ${match[1]}`);
    }
  }
  // ⚠ A stylesheet is a `<link href>` rather than a `src`, so it is checked by
  // relationship instead of by attribute name.
  for (const match of source.matchAll(/<link\b[^>]*>/g)) {
    const tag = match[0];
    if (!/rel\s*=\s*"(stylesheet|preload|icon|apple-touch-icon)"/.test(tag)) continue;
    const href = /href\s*=\s*"([^"]+)"/.exec(tag);
    if (href !== null && /^https?:|^\/\//i.test(href[1])) {
      fail(`⛔ ${name} loads ${href[1]} from off this origin`);
    }
  }
}

const css = readFileSync(join(DOCS, 'styles.css'), 'utf8');
/**
 * ⛔ **Comments out first, and that is not tidiness.** The first version of this
 * gate matched `@import` and `@font-face` inside `styles.css`'s own header — the
 * comment that explains why neither is allowed — and failed the build for
 * saying so. A gate that cannot be explained in the file it guards is a gate
 * somebody deletes the comment to satisfy.
 */
const cssCode = css.replace(/\/\*[\s\S]*?\*\//g, ' ');
for (const match of cssCode.matchAll(/@import[^;]+;|url\(\s*['"]?(https?:)?\/\//g)) {
  fail(`⛔ styles.css reaches off this origin: ${match[0].slice(0, 60)}`);
}
if (/@font-face/.test(cssCode)) {
  fail('⛔ styles.css declares an @font-face — § F-24: the OS’s own fonts, no font file');
}

// ── 2. the ladder, in both directions ───────────────────────────────────────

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
  const missing = siteRungs.filter((rung) => !changelogRungs.includes(rung));
  const extra = changelogRungs.filter((rung) => !siteRungs.includes(rung));
  for (const rung of missing) {
    fail(`⛔ the site publishes the rung ${rung} and CHANGELOG.md's ladder does not carry it`);
  }
  for (const rung of extra) {
    fail(`⛔ CHANGELOG.md's ladder carries ${rung} and the site does not publish it`);
  }
}

/**
 * ⚠ **The private roadmap is `.gitignore`d, so it is NOT in a CI checkout.**
 *
 * ⛔ That is why the comparison above is against `CHANGELOG.md` — a committed,
 * public file that carries the same ladder and is checked on every machine.
 * This second comparison is a *bonus* on a machine that has the plan, and its
 * absence is reported rather than passed over in silence: a gate that skips
 * itself quietly is the shape this project has been bitten by before.
 */
const roadmap = join(DOCS, 'product-roadmap.md');
if (existsSync(roadmap)) {
  const planned = rungsIn(readFileSync(roadmap, 'utf8'), '\n## ⛔ THE VERSION LADDER');
  if (planned === null) {
    fail('⛔ the private roadmap is present but its version-ladder section could not be found');
  } else {
    // ⚠ The roadmap's ladder carries one row the site deliberately does not —
    // the post-1.0 range — so the check is one-directional: everything the
    // SITE publishes must be in the plan.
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

// ── 3. the locales ──────────────────────────────────────────────────────────

const siteLocales = readdirSync(join(DOCS, 'i18n'))
  .filter((name) => name.endsWith('.json'))
  .map((name) => name.replace(/\.json$/, ''))
  .sort();

const appLocales = readdirSync(join(ROOT, 'src', 'i18n', 'locales'))
  .filter((name) => name.endsWith('.json'))
  .map((name) => name.replace(/\.json$/, ''))
  .sort();

if (siteLocales.join(',') !== appLocales.join(',')) {
  fail(
    `⛔⛔ THE SITE AND THE APPLICATION SHIP DIFFERENT LANGUAGES.\n` +
      `      site: ${siteLocales.join(', ')}\n` +
      `      app:  ${appLocales.join(', ')}\n` +
      '      A reader who runs Wavelyne in a language the site does not have is told, in effect, ' +
      'that their language is an afterthought.',
  );
}

const catalogues = Object.fromEntries(
  siteLocales.map((code) => [
    code,
    JSON.parse(readFileSync(join(DOCS, 'i18n', `${code}.json`), 'utf8')),
  ]),
);
const englishKeys = Object.keys(catalogues.en ?? {}).sort();
if (englishKeys.length === 0) fail('⛔ docs/i18n/en.json is empty');

/** The `{{named}}` holes in one string, sorted, as a comparable key. */
const placeholdersOf = (text) =>
  [...String(text).matchAll(/\{\{(\w+)\}\}/g)]
    .map((match) => match[1])
    .sort()
    .join(',');

// ⚠ Derived once, before the loop. The English placeholder set used to be
// re-extracted inside it — 17 × 98 extractions of the same 98 strings — and the
// membership tests were `Array.includes` over two 98-entry lists, which is
// ~330k string comparisons across seventeen locales.
const englishSet = new Set(englishKeys);
const englishHoles = new Map(englishKeys.map((key) => [key, placeholdersOf(catalogues.en[key])]));

for (const code of siteLocales) {
  if (code === 'en') continue;
  const keys = Object.keys(catalogues[code]);
  const theirs = new Set(keys);
  for (const key of englishKeys) {
    if (!theirs.has(key)) fail(`⛔ ${code}.json is missing "${key}"`);
  }
  for (const key of keys) {
    if (!englishSet.has(key)) {
      fail(`⛔ ${code}.json has "${key}", which English does not`);
      continue;
    }
    // ⛔ A placeholder that changed name renders as literal `{{url}}` on the
    // page — the same rule the application's own locale gate applies.
    const mine = placeholdersOf(catalogues[code][key]);
    if (mine !== englishHoles.get(key)) {
      fail(
        `⛔ ${code}.json's "${key}" has placeholders ${mine}; English has ${englishHoles.get(key)}`,
      );
    }
  }
}

/**
 * ⛔⛔ **AND THE PICKER OFFERS EVERY ONE OF THEM.**
 *
 * ▶ The catalogue *files* matching is not enough. `docs/site.js` carries the
 * list the `<select>` is built from, by hand, and a nineteenth locale added to
 * `src/i18n/locales.ts`, to `src/i18n/locales/xx.json` and to `docs/i18n/xx.json`
 * would pass the application's own parity gate, pass the file-set check above,
 * get inlined into `i18n.js` by the generator — **and never appear in the
 * site's picker.** The catalogue would ship and be unreachable.
 *
 * ⚠ The codes are read out of the source rather than the file imported, because
 * `site.js` is a plain browser script with no exports. A parse that found
 * nothing is a failure, not an empty pass.
 */
const pickerCodes = [
  ...readFileSync(join(DOCS, 'site.js'), 'utf8').matchAll(/\{\s*code:\s*'([^']+)'/g),
].map((match) => match[1]);

if (pickerCodes.length === 0) {
  fail('⛔ no locales were found in docs/site.js — this check read nothing');
} else {
  for (const code of siteLocales) {
    if (!pickerCodes.includes(code)) {
      fail(
        `⛔⛔ docs/i18n/${code}.json ships and the picker in docs/site.js does not offer ${code}. ` +
          'The catalogue is on the page and no reader can reach it.',
      );
    }
  }
  for (const code of pickerCodes) {
    if (!siteLocales.includes(code)) {
      fail(`⛔ the picker offers ${code} and there is no docs/i18n/${code}.json behind it`);
    }
  }
  // ⛔ English first, the other seventeen alphabetically — the ordering rule the
  // application's own picker follows, and the charter's rule 6.
  const expected = ['en', ...siteLocales.filter((code) => code !== 'en').sort()];
  if (pickerCodes.join(',') !== expected.join(',')) {
    fail(
      `⛔ the picker's order is ${pickerCodes.join(', ')}; it must be English first and the ` +
        `other seventeen alphabetically: ${expected.join(', ')}`,
    );
  }
}

// ── 4. every key used exists, and every key that exists is used ─────────────

const used = new Set();
for (const source of Object.values(html)) {
  for (const match of source.matchAll(/data-i18n="([^"]+)"/g)) used.add(match[1]);
  for (const match of source.matchAll(/data-i18n-attr="([^"]+)"/g)) {
    for (const pair of match[1].split(',')) used.add(pair.split(':')[1].trim());
  }
}
// ⚠ `search.none` is written by `search.js` rather than by the markup, and the
// ladder's three state words are written by the generator. Named rather than
// pattern-matched, so a fourth one added there fails here.
for (const key of [
  'search.none',
  'ladder.state.done',
  'ladder.state.planned',
  'ladder.state.goal',
]) {
  used.add(key);
}

for (const key of used) {
  if (!englishSet.has(key)) {
    fail(`⛔ the site uses the key "${key}" and docs/i18n/en.json does not define it`);
  }
}
for (const key of englishKeys) {
  if (!used.has(key)) {
    fail(
      `⛔ docs/i18n/en.json defines "${key}" and nothing uses it — seventeen translators were ` +
        'asked for a sentence that is never drawn.',
    );
  }
}

// ── 5. alt text, and the screenshot manifest ────────────────────────────────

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
      const alt = /alt\s*=\s*"([^"]*)"/.exec(tag[0]);

      if (alt === null) {
        fail(`⛔ ${name} has an <img src="${src}"> with no alt attribute at all`);
        continue;
      }
      // ⚠ `alt=""` is correct for a decorative image and wrong for a
      // documentation screenshot. The distinction is which it is, not whether
      // the attribute is there.
      if (src.startsWith('img/')) {
        // ⚠ One derivation. It was spelled three ways — `slice`, `replace` and
        // `slice` again — which is three chances for an edit to make two of
        // them disagree.
        const file = src.slice('img/'.length);
        referenced.add(file);
        if (alt[1].trim() === '') {
          fail(`⛔ ${name}: the screenshot ${src} has empty alt text`);
        }
        // ⚠ The bare filename, not the `img/…` path: an alt containing the
        // path necessarily contains the filename, so testing both was one
        // condition that could never be the deciding one.
        if (alt[1].includes(file)) {
          fail(`⛔ ${name}: ${src}'s alt text is its filename, which tells a reader nothing`);
        }
        const shot = declared.get(file);
        if (shot === undefined) {
          fail(
            `⛔⛔ ${name} shows ${src} and docs/img/manifest.json does not describe it. ` +
              'A screenshot nothing produced is a screenshot of a build that may no longer exist.',
          );
        } else if (shot.alt !== alt[1]) {
          fail(
            `⛔ ${src}'s alt text on the page differs from the one declared in ` +
              'docs/shots.config.ts. The config is the source; the page copies it.',
          );
        }
      }
    }
  }

  for (const file of declared.keys()) {
    if (!referenced.has(file)) {
      fail(
        `⛔ docs/img/${file} is declared and rendered, and no page shows it. An orphan ` +
          'screenshot is a picture nobody reviews and a drift gate nobody benefits from.',
      );
    }
    if (!existsSync(join(DOCS, 'img', file))) {
      fail(`⛔ docs/img/${file} is in the manifest and is not on disk`);
    }
  }
}

// ── 6. the tokens are the family's ─────────────────────────────────────────

/**
 * ⛔ **Every Freally docs site has one palette: Freally Flipcopy's** (owner,
 * 2026-10-01/02: *"i want all 4 pages to be like 'Flipcopy''s and not different
 * from one another"*). The site used to copy this application's own tokens,
 * whose ground is a blue-black; the family's is the flat `#090c09`. So the
 * values are pinned here, and a site value that is not the family's fails.
 *
 * ⛔⛔ **DERIVED FROM THE SITE, NOT FROM A LIST.** Every `--name: #hex;` in
 * `docs/styles.css` is checked — a hand-kept list of names once left eighteen of
 * twenty-eight values unguarded — and a token the family has no value for fails
 * too, so a new colour cannot slip in unpinned.
 */
const FAMILY = new Map([
  ['--color-bg', '#090c09'],
  ['--color-surface', '#131813'],
  ['--color-surface-2', '#1a211a'],
  ['--color-border', '#27302a'],
  ['--color-primary', '#79d920'],
  ['--color-primary-hot', '#8cf523'],
  ['--color-on-primary', '#090c09'],
  ['--color-signal', '#22d3ee'],
  ['--color-text', '#e8eaf0'],
  ['--color-text-2', '#9aa3b2'],
  ['--color-text-3', '#858fa0'],
  ['--color-success', '#4ade80'],
  ['--color-warning', '#fbbf24'],
  ['--color-error', '#f87171'],
  // Wavelyne's notices only; Flipcopy's site has none.
  ['--color-info', '#60a5fa'],
]);

/** Every `--name: #hex;` in a stylesheet, as a map. ⚠ All of them, not the first. */
function hexTokens(source) {
  return new Map(
    [...source.matchAll(/(--[a-z0-9-]+):\s*(#[0-9a-fA-F]{3,8})\s*;/g)].map((match) => [
      match[1],
      match[2].toLowerCase(),
    ]),
  );
}

const siteHexes = hexTokens(cssCode);

// ⛔ Anti-vacuity. A stylesheet that stopped matching the pattern would make
// every comparison below vacuous and the gate would report clean over nothing.
if (siteHexes.size === 0) {
  fail('⛔ no colour tokens were found in docs/styles.css — this check read nothing');
}

for (const [token, onSite] of siteHexes) {
  const family = FAMILY.get(token);
  if (family === onSite) continue;
  if (family === undefined) {
    fail(`⛔ the site defines ${token}, which the Freally family's palette does not`);
  } else {
    fail(
      `⛔ ${token} is ${onSite} on the site and ${family} in the family. Every Freally ` +
        'site reads as one site, and a shade nobody can name is exactly what everybody notices.',
    );
  }
}

// ── 7. the generated parts are current ──────────────────────────────────────

const generated = spawnSync(
  process.execPath,
  [join(ROOT, 'scripts', 'build-docs-site.mjs'), '--check'],
  {
    cwd: ROOT,
    stdio: 'inherit',
  },
);
if (generated.status !== 0) {
  fail('⛔ the generated parts of the site are out of date — run `npm run docs:site`');
}

/**
 * ⛔⛔ **EVERY FILE GIT WOULD PUBLISH UNDER `docs/` IS PART OF THE SITE.**
 *
 * ▶ **`docs/` is two things at once, and that is the whole danger.** It is where
 * this project keeps its planning documents — the roadmap, the build prompts, the
 * research — *and* it is the folder GitHub Pages serves as the site's root. Every
 * private document in there is one `.gitignore` line away from being a public URL,
 * and the pattern list is the only thing standing between them.
 *
 * ⚠ **Found by the security review, twice over.** `docs/handoff-2026-09-10.md` was
 * already committed, and `docs/runbooks/release.md` — carrying the `gh secret set`
 * line and where the updater's signing key is kept — was staged to be. Neither was
 * ignored, because `/HANDOFF.md` and `/docs/runbooks/triage.md` each named *one
 * file* while the habit was to write another beside it. That is trap 4 for the
 * fourth time; `.gitignore` now globs, and this is what makes the glob unnecessary
 * to remember.
 *
 * ⛔ **It asks git, not the filesystem.** A file present on disk proves nothing —
 * most of `docs/` is on disk and ignored. What matters is what a commit would
 * carry: tracked files, plus untracked ones the ignore rules do not cover.
 *
 * ⚠ **The allowance is a list of decisions.** Adding a file to it is a sentence
 * saying "this is served to strangers, and that is intended" — which is exactly
 * the thought nobody had about a release runbook.
 */
const PUBLISHED_ON_PURPOSE = [
  // The site itself.
  /^docs\/[^/]+\.(?:html|css|js|json|ico|png|svg|webmanifest|txt)$/,
  // The catalogues and the screenshots.
  /^docs\/i18n\/[a-zA-Z-]+\.json$/,
  // ⛔ The long pages in every language (owner, 2026-10-01): what the pages
  // load (`i18n/long/<kind>/<code>.js`) and what it is built from — each kind's
  // English (`i18n/<kind>/en.json`) and its translations
  // (`i18n/<kind>/<code>/part-NN.json`). Translations of pages already on the
  // site, so publishing them says nothing the site does not.
  /^docs\/i18n\/long\/(?:home|changelog|manual|features)\/[a-zA-Z-]+\.js$/,
  /^docs\/i18n\/(?:home|changelog|manual|features)\/en\.json$/,
  /^docs\/i18n\/(?:home|changelog|manual|features)\/[a-zA-Z-]+\/part-\d+\.json$/,
  /^docs\/img\/[^/]+\.(?:png|jpg|svg|json)$/,
  // ⚠ Pages needs this to stop treating the folder as a Jekyll source.
  /^docs\/\.nojekyll$/,
  // ⛔ Licence proofs. Published deliberately: `docs/legal/vst3-sdk.md` is the
  // evidence that the VST 3 SDK is MIT, and a licence claim nobody can check is
  // not a claim.
  /^docs\/legal\/[^/]+\.md$/,
  // ⛔ **The one runbook that is meant to be public.** It is the page a producer
  // is *sent to* when the application dies, and it says so in its own header.
  /^docs\/runbooks\/crash\.md$/,
  // ⚠ The screenshot set, as data. No secrets, and it documents which pictures
  // the manual is supposed to carry — which belongs beside the manual.
  /^docs\/shots\.config\.ts$/,
];

const listed = (args) =>
  spawnSync('git', args, { cwd: ROOT, encoding: 'utf8' })
    .stdout?.split('\n')
    .map((line) => line.trim().replace(/\\/g, '/'))
    .filter((line) => line !== '') ?? [];

const wouldPublish = [
  ...listed(['ls-files', '--', 'docs']),
  ...listed(['ls-files', '--others', '--exclude-standard', '--', 'docs']),
];

if (wouldPublish.length === 0) {
  // ⛔ Anti-vacuity. No git, or a listing that read nothing, must not pass as
  // "nothing internal is published".
  fail('⛔ this check listed no files under docs/ at all — it is not reading the repository');
} else {
  for (const path of wouldPublish) {
    if (PUBLISHED_ON_PURPOSE.some((shape) => shape.test(path))) continue;
    fail(
      `⛔⛔ ${path} is not part of the site and GitHub Pages would serve it at ` +
        `https://<pages-host>/${path.replace(/^docs\//, '')}. Either add it to ` +
        '`.gitignore` (internal notes, runbooks, handoffs, planning documents) or add its ' +
        'shape to PUBLISHED_ON_PURPOSE in this file, which is a decision to publish it.',
    );
  }
}

// ── 8. nothing on this site is downloadable yet ─────────────────────────────

/**
 * ⛔⛔ **CHARTER RULE 5, MADE INTO A CHECK RATHER THAN A PROMISE.**
 *
 * ▶ TASK-154 is the one rung that flips this, and the owner's standing
 * instruction (2026-09-16) is that they publish the downloads themselves, by
 * hand, after their own testing -- not a workflow and not a build script.
 *
 * ⚠ **There is no `download.html` before then** (owner, 2026-10-01: *"remove
 * those download links now"*); the pages still say so in words -- *"There is nothing to
 * download yet, and that is on purpose"* -- and words are exactly what drifts.
 * A single `<a href>` added to a per-platform card is all it takes for the page
 * to contradict its own first paragraph, and the site is published from `main`
 * by GitHub Pages, so that mistake is public the moment it is pushed.
 *
 * ⛔ **`href`, deliberately, where section 1 checks `src`.** Here a link IS the
 * thing being forbidden. ⚠ Which is why this reads attribute values and not
 * page text: `changelog.html` discusses `wavelyne-hostproc.exe` in prose, and
 * that is a sentence about a bug rather than an offer to download anything.
 *
 * ▶ **To lift it:** set `DOWNLOADS_ARE_LIVE` to `true`, in the same commit
 * that adds the links. That is TASK-154, and it is one edit in one place rather
 * than the absence of a check nobody notices.
 */
const DOWNLOADS_ARE_LIVE = false;

/** ⚠ Compound extensions first -- `.tar.gz` must not be read as `.gz`. */
const INSTALLER =
  /\.(msi\.zip|nsis\.zip|app\.tar\.gz|tar\.gz|AppImage|msi|exe|dmg|deb|rpm)(\?|#|$)/i;

if (!DOWNLOADS_ARE_LIVE) {
  for (const [name, source] of Object.entries(html)) {
    for (const match of source.matchAll(/\bhref\s*=\s*"([^"]+)"/g)) {
      const href = match[1];

      // ⛔ A release asset, however it is spelt -- `/releases/download/...`,
      // `/releases/latest/download/...`, or the updater manifest itself.
      if (/\/releases\/(latest\/)?download\//i.test(href) || /\blatest\.json(\?|#|$)/i.test(href)) {
        fail(
          `⛔⛔ ${name} links to a release asset: ${href}. Charter rule 5 -- nothing on ` +
            'this site is downloadable before TASK-154. Flip DOWNLOADS_ARE_LIVE in ' +
            'scripts/check-docs-site.mjs in the same commit that publishes them.',
        );
        continue;
      }

      if (INSTALLER.test(href)) {
        fail(
          `⛔⛔ ${name} links to an installer: ${href}. Charter rule 5 -- nothing on ` +
            'this site is downloadable before TASK-154. Flip DOWNLOADS_ARE_LIVE in ' +
            'scripts/check-docs-site.mjs in the same commit that publishes them.',
        );
      }
    }
  }
}

// ── 9. no control character reaches a stranger ─────────────────────────────

/**
 * ⛔⛔ **A BEL HAS ALREADY BEEN PUBLISHED ONCE — REVIEW, 2026-09-24 (CRH8).**
 *
 * ▶ A shell heredoc turned a written `\a` into U+0007 and it went out on the
 * changelog. `markdown.mjs` strips NUL and nothing else, and no check anywhere
 * looked at bytes. ⚠ The scan is `scripts/lib/text-hygiene.mjs`, unit tested
 * with a planted BEL; this owns the verdict.
 *
 * ⛔ Anti-vacuity: the three root files are required to exist, each published
 * directory is required to hold something, and the count read is compared
 * against a floor — a scan that reads nothing must not report clean.
 */
const hygiene = textHygiene(ROOT);
for (const problem of hygiene.problems) fail(problem);
const HYGIENE_FLOOR = HYGIENE_ROOT_FILES.length + PAGES.length + 1 + siteLocales.length;
if (hygiene.scanned.length < HYGIENE_FLOOR) {
  fail(
    `⛔ the control-character scan read ${hygiene.scanned.length} file(s), expected at least ` +
      `${HYGIENE_FLOOR} — it is not reading the site`,
  );
}

// ── 10. one of each id, on every page ───────────────────────────────────────

/**
 * ⛔ **CRH7.** `docs/changelog.html` carried `id="fixed"` four times and
 * `id="changed"` four times, so a link to the second landed on the first and
 * `search-index.js` — built from these ids — sent those results to the wrong
 * release. `markdown.mjs` now names every sub-heading after its release; this
 * is what keeps every page, hand-written or generated, that way.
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
    `docs site: clean — ${PAGES.length} pages, ${siteLocales.length} locales, ` +
      `${englishKeys.length} strings, ${siteRungs.length} rungs, ` +
      `${hygiene.scanned.length} files free of control characters\n`,
  );
  process.exit(0);
}

process.stderr.write('\n⛔ THE DOCS SITE\n');
for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
process.stderr.write(`\ndocs site: ${problems.length} problem(s). The build stops here.\n`);
process.exit(1);
