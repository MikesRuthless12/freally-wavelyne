#!/usr/bin/env node
/**
 * The product-name gate.
 *
 * Cheap, and it stops two specific embarrassments:
 *
 *   1. **A misspelled product name.** "Freallly", "Frealy", "Freally Rōnin" —
 *      nobody proofreads a string they have read forty times, and the docs site
 *      is published from `main`.
 *   2. **A competitor's trademark used as if it were ours.** Naming FL Studio
 *      or Ableton to say what Ronin is measured against is fair and the README
 *      does it. Writing "Freally Ableton", claiming a ™ on somebody else's mark,
 *      or putting one in a product name, window title or package name is not.
 *
 * ⛔ **It checks what would become public.** Files that `.gitignore` excludes
 * are skipped, because the private planning documents discuss competitors
 * candidly by design and by name — that is what makes them private.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join, relative } from 'node:path';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

// ─────────────────────────────────────────────────────────────────────────────

/** The family word. Every product starts with it, and it is the one most misspelled. */
const FAMILY = 'Freally';

/** The five products, spelled correctly, once. */
const PRODUCTS = [
  'Freally Ronin',
  'Freally MIDI Master',
  'Freally Secretarium',
  'Freally Teleprompt',
  'Freally File Manager',
];

/** The second half of each name, for near-miss checking after a correct `Freally`. */
const SUFFIXES = PRODUCTS.map((p) => p.slice(FAMILY.length + 1));

/**
 * Identifier spellings that are correct and must not be flagged.
 *
 * ⚠ `freally-ronin` is the crate, the npm package, the repository and the
 * binary; `FreallyRonin` is the asset filename; `freally_ronin` is what Tauri
 * derives for Android. None of them is a misspelling and all three would fail a
 * naive "the name is two words" check.
 */
const IDENTIFIER_FORMS = [
  /freally-[a-z-]+/g,
  /freally_[a-z_]+/g,
  /FreallyRonin[A-Za-z]*/g,
  /com\.havocsoftware\.[a-z-]+/g,
];

/**
 * Marks that belong to other people.
 *
 * ⚠ Being on this list is not a ban. The README says Ronin's piano roll is
 * measured against FL Studio's and Ableton's, and it should — that is honest
 * positioning and it is how anybody understands what the product is. What is
 * checked is the *construction* the mark appears in.
 */
const COMPETITOR_MARKS = [
  'Ableton',
  'Ableton Live',
  'FL Studio',
  'Image-Line',
  'Logic Pro',
  'Pro Tools',
  'Cubase',
  'Nuendo',
  'Reaper',
  'Bitwig',
  'Studio One',
  'PreSonus',
  'Serato',
  'Steinberg',
  'Avid',
  'Native Instruments',
  'Splice',
  'Serum',
  'Vital',
  'Reason',
  'GarageBand',
  'Audacity',
  'Cakewalk',
  'Sonar',
];

/** Fields where a name is the product's identity, not prose about it. */
const IDENTITY_FIELDS = ['productName', 'shortDescription', 'title', 'name'];

const EXTENSIONS = /\.(md|html|htm|txt|json|jsonc|ts|tsx|js|mjs|cjs|rs|toml|yml|yaml|css)$/;
const SKIP_DIRS = new Set([
  'node_modules',
  'target',
  'dist',
  '.git',
  'playwright-report',
  'test-results',
  'icons',
]);

// ─────────────────────────────────────────────────────────────────────────────

function walk(dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const path = join(dir, entry.name);
    if (entry.isDirectory()) walk(path, out);
    else if (EXTENSIONS.test(entry.name)) out.push(path);
  }
  return out;
}

/**
 * Drops the files `.gitignore` excludes.
 *
 * ⛔ One `git check-ignore` for the whole list, not one per file: the per-file
 * form spawns a process per candidate and turns a one-second gate into a
 * thirty-second one, which is how a gate gets moved out of the fast path.
 */
function withoutIgnored(paths) {
  if (paths.length === 0) return [];

  // ⚠ Forward slashes on **both** sides. `path.relative` returns backslashes on
  // Windows, git echoes back exactly what it was given, and comparing one
  // spelling against the other matches nothing — so every private document
  // sails through the filter and gets checked as if it were public. It looks
  // like the gate is working right up until it reports the roadmap.
  const key = (p) => relative(ROOT, p).replaceAll('\\', '/');

  let ignored = new Set();
  try {
    const out = execFileSync('git', ['check-ignore', '--stdin'], {
      cwd: ROOT,
      input: paths.map(key).join('\n'),
      encoding: 'utf8',
    });
    ignored = new Set(out.split(/\r?\n/).filter((line) => line !== ''));
  } catch (error) {
    // git exits 1 when **nothing** matched, which is a success for us.
    if (error.status === 1 && typeof error.stdout === 'string') {
      ignored = new Set(error.stdout.split(/\r?\n/).filter((line) => line !== ''));
    } else {
      throw error;
    }
  }
  return paths.filter((p) => !ignored.has(key(p)));
}

/** Levenshtein distance, capped — anything past `limit` is "not a near miss". */
function distance(a, b, limit) {
  if (Math.abs(a.length - b.length) > limit) return limit + 1;
  let previous = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i += 1) {
    const current = [i];
    for (let j = 1; j <= b.length; j += 1) {
      current[j] = Math.min(
        previous[j] + 1,
        current[j - 1] + 1,
        previous[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1),
      );
    }
    previous = current;
  }
  return previous[b.length];
}

const problems = [];
function fail(file, line, detail) {
  problems.push({ file: relative(ROOT, file), line, detail });
}

// ⚠ This script is skipped, for the same reason `fonts.test.ts` skips itself:
// it spells the misspellings out in order to forbid them, and a checker that
// cannot tell a prohibition from an occurrence finds only its own source.
const SELF = join(ROOT, 'scripts', 'check-product-names.mjs');
const files = withoutIgnored(walk(ROOT)).filter((f) => f !== SELF);

for (const file of files) {
  const source = readFileSync(file, 'utf8');
  const lines = source.split(/\r?\n/);

  for (const [index, rawLine] of lines.entries()) {
    const lineNumber = index + 1;

    // Identifier spellings are correct by construction; blank them before any
    // word-level checking so `freally-ronin` is never read as a typo.
    let line = rawLine;
    for (const pattern of IDENTIFIER_FORMS) line = line.replaceAll(pattern, ' ');

    // ── 1. Near misses of the family word ────────────────────────────────
    for (const [, word] of line.matchAll(/\b([A-Za-z]{5,10})\b/g)) {
      if (word === FAMILY || word === FAMILY.toUpperCase()) continue;
      if (word.toLowerCase() === FAMILY.toLowerCase()) {
        fail(
          file,
          lineNumber,
          `"${word}" — the family word is "${FAMILY}" or "${FAMILY.toUpperCase()}"`,
        );
        continue;
      }
      if (distance(word, FAMILY, 2) <= 1) {
        fail(file, lineNumber, `"${word}" is one edit from "${FAMILY}" — misspelled product name?`);
      }
    }

    // ── 2. Near misses of a product's second half ────────────────────────
    for (const match of line.matchAll(new RegExp(`\\b${FAMILY}\\b`, 'gi'))) {
      const after = line.slice(match.index + match[0].length).replace(/^\s+/, '');
      if (after === '') continue;

      // ⚠ A possessive is the normal way to write about a sibling product —
      // "Freally MIDI Master's tokens" appears dozens of times in these
      // documents — so it is stripped before comparing. Without this the gate
      // reports the correct spelling as a misspelling of itself.
      const candidate = after.replace(/['\u2019]s\b/, '').replace(/^['\u2019]/, '');

      const isCorrect = SUFFIXES.some(
        (suffix) =>
          candidate.startsWith(suffix) &&
          // ⚠ The boundary is "not a letter or digit", not a list of whatever
          // punctuation somebody thought of. Enumerating it missed `<` in
          // `Freally Ronin</title>`, `*` in `**Freally Secretarium**` and `/` in
          // a source path — three failures on three correct spellings, which is
          // exactly how a name gate teaches people to ignore it.
          /^[^A-Za-z0-9]|^$/.test(candidate.slice(suffix.length)),
      );
      if (isCorrect) continue;

      const upper = candidate.toUpperCase();
      if (SUFFIXES.some((suffix) => upper.startsWith(suffix.toUpperCase()))) {
        if (candidate === upper) continue; // ALL CAPS, correct
        const suffix = SUFFIXES.find((x) => upper.startsWith(x.toUpperCase()));
        fail(
          file,
          lineNumber,
          `"${FAMILY} ${candidate.slice(0, 24)}" — the name is "${FAMILY} ${suffix}"`,
        );
        continue;
      }

      // Take the first few words and see whether they are near a real name.
      const head = candidate.split(/\s+/).slice(0, 3).join(' ');
      const near = SUFFIXES.find(
        (suffix) => distance(head.slice(0, suffix.length), suffix, 2) <= 2,
      );
      if (near !== undefined) {
        fail(file, lineNumber, `"${FAMILY} ${head}" — did you mean "${FAMILY} ${near}"?`);
        continue;
      }
      const mark = COMPETITOR_MARKS.find((m) => head.toLowerCase().startsWith(m.toLowerCase()));
      if (mark !== undefined) {
        fail(file, lineNumber, `⛔ "${FAMILY} ${mark}" — that is somebody else's trademark`);
      }
    }

    // ── 3. Somebody else's mark, claimed ─────────────────────────────────
    for (const mark of COMPETITOR_MARKS) {
      const escaped = mark.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

      // A ™ or ® we are asserting on a mark that is not ours.
      if (new RegExp(`${escaped}\\s*[™®]`, 'i').test(line)) {
        fail(file, lineNumber, `⛔ "${mark}" carries a ™/® here — we do not own that mark`);
      }
      // A copyright line over somebody else's mark.
      if (new RegExp(`(?:©|\\(c\\)|Copyright)[^\\n]{0,40}${escaped}`, 'i').test(line)) {
        fail(file, lineNumber, `⛔ a copyright notice names "${mark}"`);
      }
      // "our Ableton", "Ronin's FL Studio" — ownership language.
      if (new RegExp(`\\b(?:our|Ronin's|Havoc Software's)\\s+${escaped}\\b`, 'i').test(line)) {
        fail(file, lineNumber, `⛔ "${mark}" is written as if it were ours`);
      }
      // In an identity field, where the string *is* the product's name.
      for (const field of IDENTITY_FIELDS) {
        if (new RegExp(`"${field}"\\s*:\\s*"[^"]*${escaped}`, 'i').test(line)) {
          fail(file, lineNumber, `⛔ "${mark}" appears in the "${field}" field`);
        }
      }
    }
  }
}

// ── The gate's own canary ───────────────────────────────────────────────────
// If the file walk or the ignore filter ever silently returns nothing, every
// check above passes over an empty list and this gate reports success forever.
if (files.length < 20) {
  fail(
    'scripts/check-product-names.mjs',
    0,
    `only ${files.length} files were checked — the walk or the ignore filter is broken`,
  );
}
if (!files.some((f) => relative(ROOT, f).replaceAll('\\', '/') === 'README.md')) {
  fail('scripts/check-product-names.mjs', 0, 'README.md was not among the files checked');
}

if (problems.length === 0) {
  process.stdout.write(`product names: clean — ${files.length} public files checked\n`);
  process.exit(0);
}

process.stderr.write('\n⛔ PRODUCT NAMES\n');
for (const problem of problems) {
  process.stderr.write(`  · ${problem.file}:${problem.line} — ${problem.detail}\n`);
}
process.stderr.write(`\nproduct names: ${problems.length} problem(s). The build stops here.\n`);
process.exit(1);
