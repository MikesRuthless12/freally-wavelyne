#!/usr/bin/env node
/**
 * ⛔⛔ **NO PRIVATE DOCUMENT REACHES THE PUBLIC REPOSITORY, AND NONE OF ITS
 * FINGERPRINTS REACHES THE SITE** — TASK-341 (the owner, 2026-10-12: *"you must
 * never publish private docs to the docs sites"*; the roadmap's *The
 * private-documents rule*, 2026-08-24: the repository is public, so a planning
 * document committed is public the moment it is pushed, and stays public).
 *
 * ⛔ **Since 2026-11-30 the planning documents ARE committed** (the owner, after
 * the folder that kept them only on one PC was lost on 2026-11-26: every doc on
 * GitHub; this repository has been private since 2026-09-30). So a private
 * document in the repository is no finding any more; one on the SITE still is.
 * The site is what Freally Bugs' `publish.py` publishes ({@link published}): it
 * never publishes Markdown but this site's {@link PUBLISHED_MARKDOWN}, nor
 * {@link NEVER_PUBLISHED}'s shapes, whatever git carries.
 *
 * ▶ Copied from Freally Handscore's, and adapted to this repository, where
 * `docs/` is two things at once: the planning documents (gitignored) and the
 * site's root, which Freally Bugs' `publish.py` serves whole from what git
 * carries. So this asks **git**, not the filesystem, what a commit would carry:
 * every tracked file, and every untracked one `.gitignore` does not exclude
 * (one `git add -A` away). It fails when
 *
 *   - **a private document is among them**, by the names the rule protects
 *     ({@link PRIVATE}: the rule's table and `.gitignore`'s lines, held a
 *     second time). ⚠ Not by asking `.gitignore`: a pattern outgrown by its
 *     files is exactly the leak this exists to catch (`*[Bb]uild-[Pp]rompts*`
 *     and `build-instruments-prompts.md`, 2026-08-26), and an ignore line
 *     cannot vouch for itself;
 *   - **a site file carries a private document's fingerprints**
 *     ({@link MARKERS}): a task id, an Open Question, the planning tool's name,
 *     a private file's name. The site is every file git carries under `docs/`,
 *     less what `publish.py` leaves out ({@link NOT_PUBLISHED}).
 *
 * ⚠ It does not compare wording: the site states the public plan (the ladder,
 * the licence line), which the private documents state too. ⚠ Which shapes may
 * be served at all is `check-docs-site.mjs`' (`PUBLISHED_ON_PURPOSE`); this is
 * what they may not say.
 *
 * Usage: node scripts/check-no-private-docs.mjs
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { exit } from 'node:process';

import { ROOT, committableFiles } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';

/**
 * ⛔ **The private documents, by name**, over a repository path with forward
 * slashes. Each line protects what the roadmap's table says it does; a new
 * planning document gets its line here the day `.gitignore` gets its own.
 * ⚠ Case-blind and with the wildcard in the MIDDLE wherever a name can grow a
 * segment: both near misses were a pattern anchored at both ends.
 */
export const PRIVATE = [
  [/(^|\/)[^/]*roadmap[^/]*$/i, 'the roadmap'],
  [/(^|\/)[^/]*build-[^/]*prompts[^/]*$/i, 'a build specification'],
  [/(^|\/)[^/]*unique-features[^/]*$/i, 'the unique features'],
  [/(^|\/)[^/]*product-vision[^/]*$/i, 'the product vision'],
  [/(^|\/)[^/]*style-[^/]*research[^/]*$/i, 'a research volume'],
  [
    /^docs\/(?:prd|gtm|daw-matrix|splash-spec|docs-site-plan|phase-9-5-implementation-plan)\.md$/i,
    'a planning document',
  ],
  [/^docs\/(?:competitor-|research)[^/]*\.md$/i, 'competitor analysis'],
  [/^vision\.json$/i, 'the vision source'],
  [/(^|\/)handoff[^/]*\.md$/i, 'a handoff'],
  [/(^|\/)live-to-do[^/]*\.md$/i, 'the live to-do list'],
  // ⛔ `crash.md` is the one runbook a user is sent to, and stays public.
  [/^docs\/runbooks\/(?!crash\.md$)[^/]+\.md$/i, 'an internal runbook'],
  [/\.private\.md$/i, 'a private document'],
  [/^private\//, 'the private folder'],
];

/** ⛔ **What only a private document says**, looked for in every site file. */
export const MARKERS = [
  // The fleet's ids too (`TASK-F01`), as Handscore's reads them.
  [/\bTASK-[A-Z]?\d+[A-Z]?/, 'a task id'],
  [/\bOpen Question\s+\d/i, 'an Open Question'],
  [/\bPLAID\b/, 'the planning tool'],
  [
    /product-roadmap|product-vision|build-[\w-]*prompts|unique-features|style-[\w-]*research|daw-matrix|docs-site-plan|splash-spec|phase-9-5-implementation-plan|Live-To-Do|\bHANDOFF\.md|\bhandoff-[\w-]+\.md|\bprd\.md\b|\bgtm\.md\b|vision\.json|runbooks\/(?:triage|release)\.md/i,
    'a private file’s name',
  ],
];

/**
 * ⚠ **What `publish.py` keeps off the site** (Freally Bugs, this site's
 * `exclude`): internal, though in the repository (owner, 2026-10-12).
 */
export const NOT_PUBLISHED = new Set(['docs/legal/collaboration.md']);

/**
 * ⛔ The only Markdown `publish.py` publishes for this site (its `markdown`,
 * 2026-11-30): the licence proofs and the crash page, as `check-docs-site.mjs`'
 * `PUBLISHED_ON_PURPOSE` has them.
 */
// ⚠ `.+`, not `[^/]+`: publish.py's `legal/*.md` is fnmatch, whose `*` crosses folders.
export const PUBLISHED_MARKDOWN = [/^docs\/legal\/.+\.md$/, /^docs\/runbooks\/crash\.md$/];

/** ⛔ What `publish.py` never publishes, whatever git carries (its `PRIVATE_SHAPES`), under `docs/`. */
export const NEVER_PUBLISHED =
  /^docs\/(?:.*\/)?(?:vision\.json|[^/]*\.records-\d{4}-\d{2}-\d{2}[^/]*|[^/]*\.bak)$|^docs\/(?:.*\/)?(?:private|research|\.claude|\.agents)\//i;

/**
 * Whether `publish.py` serves `path` (a repository path) on the site.
 *
 * @param {string} path
 */
export const published = (path) =>
  path.startsWith('docs/') &&
  !NOT_PUBLISHED.has(path) &&
  !(/\.md$/i.test(path) && !PUBLISHED_MARKDOWN.some((shape) => shape.test(path))) &&
  !NEVER_PUBLISHED.test(path);

/** The site's text, by extension; images and fonts are not read. */
const TEXT = /\.(?:html|js|mjs|json|css|xml|txt|svg|webmanifest|md|ts)$/i;

/**
 * ⛔⛔ **A path and every folder above it** (`docs/roadmap/x.md` →
 * `docs`, `docs/roadmap`, `docs/roadmap/x.md`), each a repository path that
 * {@link PRIVATE} is asked about.
 *
 * ▶ Found by security review: `.gitignore`'s `*[Rr]oadmap*` ignores a FOLDER
 * and all of it, as every pattern does that does not end at a file, and git
 * asks each folder on the way down. The rules here read the path's last part
 * only, so a force-added `docs/roadmap/x.md` passed a gate `.gitignore` would
 * have kept it out of. ⚠ Asked the way git asks, a `!` exception included:
 * `docs/runbooks/crash.md` is public as a folder too.
 *
 * @param {string} path
 */
const foldersAndSelf = (path) =>
  path.split('/').map((_, at, parts) => parts.slice(0, at + 1).join('/'));

/**
 * ⛔ What `files` (repository paths, as {@link committableFiles} gives them) hold
 * that is private, read from `root`.
 *
 * @param {string} root
 * @param {readonly string[]} files
 * @returns {{ findings: string[], scanned: number }}
 */
export function problemsOf(root, files) {
  const findings = [];
  let scanned = 0;
  for (const path of files) {
    // ⛔ 2026-11-30: committed is fine (every doc on GitHub); published is not.
    if (!published(path)) continue;
    const within = foldersAndSelf(path);
    for (const [pattern, what] of PRIVATE) {
      if (within.some((at) => pattern.test(at))) {
        findings.push(`${path}: ${what}, which is never published`);
      }
    }
    if (!TEXT.test(path)) continue;
    scanned += 1;
    const text = readFileSync(join(root, path), 'utf8');
    // ⚠ The whole file first: almost none carries a marker, and only one that
    // does is split into lines, for the line number.
    const markers = MARKERS.filter(([pattern]) => pattern.test(text));
    if (markers.length === 0) continue;
    text.split('\n').forEach((line, at) => {
      for (const [pattern, what] of markers) {
        const hit = pattern.exec(line);
        if (hit !== null) findings.push(`${path}:${at + 1}: ${what}: ${hit[0]}`);
      }
    });
  }
  return { findings, scanned };
}

if (isMain(import.meta.url)) {
  const files = committableFiles(ROOT);
  const { findings, scanned } = problemsOf(ROOT, files);
  // ⛔ A check that read nothing must never look like a pass.
  if (files.length < 100 || scanned < 50) {
    console.error(
      `check-no-private-docs: git listed ${files.length} files and ${scanned} of them are the ` +
        "site's: it is not reading this repository",
    );
    exit(1);
  }
  if (findings.length > 0) {
    console.error('\n⛔ PRIVATE DOCUMENTS, OR THEIR FINGERPRINTS, WHERE THE PUBLIC CAN READ THEM');
    for (const finding of findings) console.error(`  · ${finding}`);
    console.error(`\ncheck-no-private-docs: ${findings.length} finding(s). The build stops here.`);
    exit(1);
  }
  console.log(
    `check-no-private-docs: ${files.length} files a commit would carry; ` +
      `${scanned} site files, no private document or fingerprint`,
  );
}
