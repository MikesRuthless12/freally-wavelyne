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

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT, BUILD_DIRECTORIES, repoPath, walk, withoutIgnored } from './lib/files.mjs';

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
/**
 * ⚠ Marks that are also ordinary English words.
 *
 * `Reason`, `Vital`, `Serum`, `Splice`, `Avid`, `Sonar` and `Audacity` are all
 * products **and** words people write. For these the match must be
 * case-SENSITIVE, or "Copyright law is the reason this file exists" reports
 * ⛔ *a copyright notice names "Reason"* — in `EULA.md` and `ATTRIBUTION.md`,
 * which is exactly where that sentence shape lives.
 */
const AMBIGUOUS_MARKS = new Set([
  'Reason',
  'Vital',
  'Serum',
  'Splice',
  'Avid',
  'Sonar',
  'Audacity',
  'Cakewalk',
]);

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

/**
 * The competitor patterns, compiled **once**.
 *
 * ⚠ These used to be built inside the per-line loop, which meant seven
 * `new RegExp` per mark per line — 3.5 million objects and 994 ms of the
 * gate's 1.26 s. The patterns do not depend on the line, so building them per
 * line was pure waste; the gate now runs in about a third of the time.
 */
const MARK_PATTERNS = COMPETITOR_MARKS.map((mark) => {
  const escaped = mark.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  // See AMBIGUOUS_MARKS: an ordinary English word only counts when capitalised
  // the way the product is.
  const flags = AMBIGUOUS_MARKS.has(mark) ? '' : 'i';
  return {
    mark,
    // A ™ or ® we are asserting on a mark that is not ours.
    asserted: new RegExp(`${escaped}\\s*[\u2122\u00ae]`, flags),
    // A copyright line over somebody else's mark.
    copyrighted: new RegExp(`(?:\u00a9|\\(c\\)|Copyright)[^\\n]{0,40}${escaped}`, flags),
    // "our Ableton", "Ronin's FL Studio" — ownership language.
    owned: new RegExp(`\\b(?:our|Ronin's|Havoc Software's)\\s+${escaped}\\b`, flags),
    // In an identity field, where the string *is* the product's name.
    fields: IDENTITY_FIELDS.map((field) => ({
      field,
      pattern: new RegExp(`"${field}"\\s*:\\s*"[^"]*${escaped}`, flags),
    })),
  };
});

/** The family-word matcher, compiled once for the same reason. */
const FAMILY_PATTERN = new RegExp(`\\b${FAMILY}\\b`, 'gi');

const EXTENSIONS = /\.(md|html|htm|txt|json|jsonc|ts|tsx|js|mjs|cjs|rs|toml|yml|yaml|css)$/;

// `icons/` on top of the shared build list: it is generated PNG metadata, and
// nothing in it is prose.
const SKIP = new Set([...BUILD_DIRECTORIES, 'icons']);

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
  problems.push({ file: repoPath(file), line, detail });
}

// ⚠ This script is skipped, for the same reason `fonts.test.ts` skips itself:
// it spells the misspellings out in order to forbid them, and a checker that
// cannot tell a prohibition from an occurrence finds only its own source.
const SELF = join(ROOT, 'scripts', 'check-product-names.mjs');
const files = withoutIgnored(walk(ROOT, { skip: SKIP, match: EXTENSIONS })).filter(
  (f) => f !== SELF,
);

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
      // ⛔ A near miss has to LOOK like the product name, which means starting
      // with a capital F. Without this, `distance('really', 'Freally') === 1`
      // and the ordinary English word "really" fails the build — in prose, in a
      // comment, in a locale string, anywhere. A gate that forbids a common
      // word is a gate somebody deletes, and it would take the real check with
      // it.
      if (word[0] !== 'F') continue;
      if (distance(word, FAMILY, 2) <= 1) {
        fail(file, lineNumber, `"${word}" is one edit from "${FAMILY}" — misspelled product name?`);
      }
    }

    // ── 2. Near misses of a product's second half ────────────────────────
    FAMILY_PATTERN.lastIndex = 0;
    for (const match of line.matchAll(FAMILY_PATTERN)) {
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
    for (const { mark, asserted, copyrighted, owned, fields } of MARK_PATTERNS) {
      if (asserted.test(line)) {
        fail(
          file,
          lineNumber,
          `\u26d4 "${mark}" carries a \u2122/\u00ae here — we do not own that mark`,
        );
      }
      if (copyrighted.test(line)) {
        fail(file, lineNumber, `\u26d4 a copyright notice names "${mark}"`);
      }
      if (owned.test(line)) {
        fail(file, lineNumber, `\u26d4 "${mark}" is written as if it were ours`);
      }
      for (const { field, pattern } of fields) {
        if (pattern.test(line)) {
          fail(file, lineNumber, `\u26d4 "${mark}" appears in the "${field}" field`);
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
if (!files.some((f) => repoPath(f) === 'README.md')) {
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
