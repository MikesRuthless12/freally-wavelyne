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
 *      or Ableton to say what Wavelyne is measured against is fair and the README
 *      does it. Writing "Freally Ableton", claiming a ™ on somebody else's mark,
 *      or putting one in a product name, window title or package name is not.
 *
 * ⛔ **Reproducing somebody else's copyright notice is the opposite of claiming
 * it, and from Phase 6 this product has to.** The MIT licence the VST 3 SDK
 * carries has exactly one condition — that its notice is reproduced — so
 * `Copyright (c) 2025, Steinberg Media Technologies GmbH` appears verbatim in
 * `docs/legal/vst3-sdk.md` and is quoted where that record is referred to.
 * ⚠ The rule that distinguishes the two is **the holder position**: a mark
 * standing where the copyright holder goes is an attribution, and a mark
 * anywhere else in a copyright line is a claim. See [[HOLDER_OF]].
 *
 * ⛔ **It checks what would become public.** Files that `.gitignore` excludes
 * are skipped, because the private planning documents discuss competitors
 * candidly by design and by name — that is what makes them private.
 */

import { readFileSync } from 'node:fs';
import { join, sep } from 'node:path';

import { ROOT, BUILD_DIRECTORIES, repoPath, walk, withoutIgnored } from './lib/files.mjs';

// ─────────────────────────────────────────────────────────────────────────────

/** The family word. Every product starts with it, and it is the one most misspelled. */
const FAMILY = 'Freally';

/** The five products, spelled correctly, once. */
const PRODUCTS = [
  'Freally Wavelyne',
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
 * ⚠ `freally-wavelyne` is the crate, the npm package, the repository and the
 * binary; `FreallyWavelyne` is the asset filename; `freally_wavelyne` is what Tauri
 * derives for Android. None of them is a misspelling and all three would fail a
 * naive "the name is two words" check.
 */
const IDENTIFIER_FORMS = [
  /freally-[a-z-]+/g,
  /freally_[a-z_]+/g,
  /FreallyWavelyne[A-Za-z]*/g,
  /com\.freally\.[a-z-]+/g,
];

/**
 * ⚠ Marks that are also ordinary English words.
 *
 * `Reason`, `Vital`, `Serum`, `Splice`, `Avid`, `Sonar`, `Audacity` and `Cakewalk` are all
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

/**
 * Marks that belong to other people.
 *
 * ⚠ Being on this list is not a ban. The README says Wavelyne's piano roll is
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
    // ⛔ …unless the mark IS the holder, which makes it a reproduced notice.
    holder: holderOf(escaped, flags),
    // "our Ableton", "Wavelyne's FL Studio" — ownership language.
    owned: new RegExp(`\\b(?:our|Wavelyne's|Freally's)\\s+${escaped}\\b`, flags),
    // In an identity field, where the string *is* the product's name.
    fields: IDENTITY_FIELDS.map((field) => ({
      field,
      pattern: new RegExp(`"${field}"\\s*:\\s*"[^"]*${escaped}`, flags),
    })),
  };
});

/**
 * ⛔ **Somebody else's mark standing where the copyright HOLDER goes.**
 *
 * `Copyright (c) 2025, Steinberg Media Technologies GmbH` is an attribution —
 * the thing a permissive licence requires in exchange for the code, and the
 * thing `docs/legal/vst3-sdk.md` exists to record. `© 2026 Freally,
 * Steinberg` would be a claim, and still fails.
 *
 * ⚠ **Deliberately narrow.** The mark must follow the year immediately, with at
 * most a comma between: that is the shape of a reproduced notice and nothing
 * else. A mark further along the line — after our own name, after a dash, in a
 * sentence — is not in the holder position and is not exempt.
 *
 * ⚠ It does not care *whose* notice it is. A reproduced notice for any mark on
 * the list is an attribution, and reproducing one we had no right to reproduce
 * is not a trademark problem this gate could see anyway.
 */
function holderOf(mark, flags) {
  // `Copyright (c) 2025, MARK` · `© 2019-2026 MARK` · `Copyright 2025 MARK`
  return new RegExp(
    `(?:\u00a9|\\(c\\)|Copyright)\\s*(?:\\(c\\)\\s*)?\\d{4}(?:\\s*[-\u2013]\\s*\\d{4})?\\s*,?\\s*${mark}`,
    flags,
  );
}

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

/**
 * ⛔ **The holder exemption proves itself before it is trusted.**
 *
 * ⚠ An exemption is a hole in a gate, and a hole nobody measures widens. These
 * four lines are the ones that decide whether it is the right size: two shapes
 * that must be allowed, two that must still fail. ⛔ They run on every
 * invocation rather than in a test file, because this script is the gate and a
 * gate whose own rule is checked somewhere else is a gate that can be right in
 * one place and wrong where it runs.
 */
{
  const steinberg = MARK_PATTERNS.find((entry) => /Steinberg/i.test(entry.mark));
  if (steinberg === undefined) {
    fail(
      'scripts/check-product-names.mjs',
      0,
      'the mark list no longer contains Steinberg, so the holder exemption is checking nothing',
    );
  } else {
    const allowed = [
      'Copyright (c) 2025, Steinberg Media Technologies GmbH',
      '\u00a9 2019-2026 Steinberg Media Technologies GmbH',
    ];
    const refused = [
      // ⛔ Ours, with their mark tacked on: a claim.
      'Copyright (c) 2026 Freally and Steinberg',
      // ⛔ Their mark in a sentence under a copyright line, not in the holder
      // position.
      'Copyright: this file describes the Steinberg interfaces',
    ];
    for (const line of allowed) {
      if (!steinberg.holder.test(line)) {
        fail(
          'scripts/check-product-names.mjs',
          0,
          `the holder exemption does not recognise a reproduced notice: ${line}`,
        );
      }
    }
    for (const line of refused) {
      if (steinberg.holder.test(line)) {
        fail(
          'scripts/check-product-names.mjs',
          0,
          `\u26d4 the holder exemption is too wide — it would allow: ${line}`,
        );
      }
    }
  }
}

// ⚠ This script is skipped, for the same reason `fonts.test.ts` skips itself:
// it spells the misspellings out in order to forbid them, and a checker that
// cannot tell a prohibition from an occurrence finds only its own source.
const SELF = join(ROOT, 'scripts', 'check-product-names.mjs');
// ⚠ And `docs/kit/` is the Freally site kit, copied byte-identical from
// `Freally Bugs/site-kit/kit` into every Freally site and refused by its own
// manifest check if edited here. Its lowercase `freally` is identifiers — a
// storage key (`freally.site.locale`), the family's URLs and icon files — and a
// finding in it could not be fixed in this repository anyway: it is checked at
// the kit's home. The pages it builds (`docs/*.html`, `docs/i18n/*`) are still
// checked here.
const KIT = `${join(ROOT, 'docs', 'kit')}${sep}`;
// ⛔ `docs/bug-fixes.md` is written from the history by Freally Bugs' `fixes/harvest.py` (the
// owner's rule, 2026-12-03) and quotes each fix's commit word for word. A commit that fixed a
// misspelling names the misspelling, and history is never rewritten to suit a gate: the global
// rule (2026-11-30) changes the gate, never the doc.
const HARVESTED = join(ROOT, 'docs', 'bug-fixes.md');
const files = withoutIgnored(walk(ROOT, { skip: SKIP, match: EXTENSIONS })).filter(
  (f) => f !== SELF && f !== HARVESTED && !f.startsWith(KIT),
);

for (const file of files) {
  const source = readFileSync(file, 'utf8');
  const lines = source.split(/\r?\n/);

  for (const [index, rawLine] of lines.entries()) {
    const lineNumber = index + 1;

    // Identifier spellings are correct by construction; blank them before any
    // word-level checking so `freally-wavelyne` is never read as a typo.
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
      // ⚠ A name inside a URL has `+` or `%20` for its spaces — the bug form is
      // prefilled with `Freally+Wavelyne`. Read them as spaces, so the name in
      // a link is spell-checked like any other instead of reported as wrong.
      const rest = line.slice(match.index + match[0].length);
      const after = (/^(?:\+|%20)/.test(rest) ? rest.replace(/\+|%20/g, ' ') : rest).replace(
        /^\s+/,
        '',
      );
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
          // `Freally Wavelyne</title>`, `*` in `**Freally Secretarium**` and `/` in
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
    for (const { mark, asserted, copyrighted, holder, owned, fields } of MARK_PATTERNS) {
      if (asserted.test(line)) {
        fail(
          file,
          lineNumber,
          `\u26d4 "${mark}" carries a \u2122/\u00ae here — we do not own that mark`,
        );
      }
      // ⛔ A copyright line naming somebody else's mark — **unless the mark is
      // the holder**, which is a reproduced notice rather than a claim.
      if (copyrighted.test(line) && !holder.test(line)) {
        fail(file, lineNumber, `\u26d4 a copyright notice names "${mark}"`);
      }
      if (owned.test(line)) {
        fail(file, lineNumber, `\u26d4 "${mark}" is written as if it were ours`);
      }
      // ⚠ A face's controls fixture (`controls.fixture.json`) is the registry's control list
      // written out for the face tests: its `name` is a CONTROL's name — Wavelyne Pitch Delay's
      // *Splice* is the tape word, and the panel says it — never a product's identity. The
      // look's roster (`look/roster.json`, TASK-679C) is the same list for EVERY stock device.
      const controlsFixture = /controls\.fixture\.json$|[\\/]look[\\/]roster\.json$/.test(file);
      for (const { field, pattern } of fields) {
        if (controlsFixture && field === 'name') continue;
        if (pattern.test(line)) {
          fail(file, lineNumber, `\u26d4 "${mark}" appears in the "${field}" field`);
        }
      }
    }
  }
}

// ── 4. Somebody else's app or feature name, used for one of ours ──────────
//
// ⛔ The owner, 2026-12-07, on a phone-memo feature: *"i know not to keep another companys app
// name, and we need to ensure we check for that as well throughout my journey"*. The marks above
// are other companies' PRODUCTS, allowed as plain facts; these are their APPS and FEATURES' own
// names, which never name anything of ours. ⚠ Checked where a name would BE ours: the app's own
// words (every catalogue under `src/i18n/`) and the device registry's names. Plain facts
// elsewhere (a drum map laid out like another product's, a comment saying what a behaviour is
// measured against) are the product-mark rule's business above, and stay allowed.
// ⚠ Case-sensitive, so ordinary words written in lower case ("a voice memo") never trip it.
// A factual mention that must stand in the app's own words goes in OTHERS_NAMES_FACTUAL with why.
const OTHERS_NAMES = [
  'Voice Memos',
  'Logic Remote',
  'Ableton Note',
  'BandLab',
  'Point Mode',
  'Pointer Mode',
  'Flex Time',
  'Flex Pitch',
  'Smart Tempo',
  'Live Loops',
  'Session View',
  'Melodyne',
  'Auto-Tune',
  'VariAudio',
  'Elastic Audio',
  'Beat Detective',
  'Gross Beat',
  'Channel Rack',
  'Drum Rack',
  'Capture MIDI',
  'Groove Pool',
  'AudioWarp',
];
/**
 * ⛔ **Other companies' names that read as ordinary words**, so they are matched in any case
 * (TASK-1401, the owner's choices of 2026-12-07, *"Plain words (Recommended)"*): TALKBOX is a live
 * US registration for audio software (Reg. 4,364,746), and Wavelyne's own words say *larynx synth*.
 * ⚠ A word inside an id or a file name (`funk-2000s-110-talkbox`, kept as the *808* ids were) is
 * not a word a user reads, so a match touching `-` or `_` is passed. ▶ TASK-1401.2: a clip
 * launcher's *follow actions* (ours: *what plays next*) and an EQ's *instance list* (ours: *every EQ
 * in the project*) are other products' feature names.
 */
const OTHERS_WORDS = [
  'talkbox',
  'talk box',
  'follow action',
  'follow actions',
  'instance list',
  'instance lists',
];
/**
 * ⛔ Our synth is **Wavelyne Analog Synth**, never *Wavelyne Analog* alone (another company's
 * instrument is called Analog; TASK-1401.2): held in the app's words and the site's.
 */
const ANALOG_ALONE = /Wavelyne Analog(?! Synth)/g;
const SITE_WORDS = (file) => {
  const path = repoPath(file);
  return (path.startsWith('docs/i18n/') && path.endsWith('.json')) || path === 'CHANGELOG.md';
};
const OTHERS_WORDS_PATTERN = new RegExp(
  `(?<![A-Za-z_-])(${OTHERS_WORDS.map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})(?![A-Za-z_-])`,
  'gi',
);
/** Where those words would be ours: the app's words, and MIDI Master's style names and hints. */
const OUR_WORDS_TOO = (file) => {
  const path = repoPath(file);
  return (
    OUR_WORDS(file) ||
    (path.startsWith('crates/midi-master/data/') && path.endsWith('.json')) ||
    path === 'crates/midi-master/library/src/presets/timbre.rs'
  );
};
/** `file:name` pairs that are plain facts in the app's own words, each with its reason. */
const OTHERS_NAMES_FACTUAL = new Map([]);
const OTHERS_NAMES_PATTERN = new RegExp(
  `(?<![A-Za-z])(${OTHERS_NAMES.map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})(?![A-Za-z])`,
  'g',
);
const OUR_WORDS = (file) => {
  const path = repoPath(file);
  return (
    (path.startsWith('src/i18n/') && path.endsWith('.json')) ||
    path === 'crates/wavelyne-dsp/src/registry.rs'
  );
};
// ⛔ The rule proves itself on every run, as the holder exemption does: two lines that must pass,
// two that must fail.
{
  const hits = (line) => [...line.matchAll(OTHERS_NAMES_PATTERN)].map((m) => m[1]);
  for (const line of [
    '"Record a voice memo on your phone"',
    '"Send the phone memo to the project"',
  ]) {
    if (hits(line).length > 0)
      fail('scripts/check-product-names.mjs', 0, `section 4 flags an ordinary line: ${line}`);
  }
  for (const line of ['"Open Voice Memos on your phone"', '"Point Mode: draw by clicking"']) {
    if (hits(line).length === 0)
      fail(
        'scripts/check-product-names.mjs',
        0,
        `⛔ section 4 misses another company's name in: ${line}`,
      );
  }
  const words = (line) => [...line.matchAll(OTHERS_WORDS_PATTERN)].map((m) => m[1]);
  for (const line of ['"id": "funk-2000s-110-talkbox"', '"timbreHint": "larynx_synth"']) {
    if (words(line).length > 0)
      fail('scripts/check-product-names.mjs', 0, `section 4 flags an id or our word: ${line}`);
  }
  for (const line of ['"name": "Funk · talkbox"', '"timbreHint": "talkbox"', 'A Talk Box lead']) {
    if (words(line).length === 0)
      fail('scripts/check-product-names.mjs', 0, `⛔ section 4 misses a word in: ${line}`);
  }
}
for (const file of files.filter((one) => OUR_WORDS(one) || SITE_WORDS(one))) {
  const lines = readFileSync(file, 'utf8').split(/\r?\n/);
  for (const [index, line] of lines.entries()) {
    if (ANALOG_ALONE.test(line)) {
      fail(file, index + 1, '⛔ "Wavelyne Analog" alone: our synth is Wavelyne Analog Synth');
    }
    ANALOG_ALONE.lastIndex = 0;
  }
}
for (const file of files.filter(OUR_WORDS_TOO)) {
  const lines = readFileSync(file, 'utf8').split(/\r?\n/);
  for (const [index, line] of lines.entries()) {
    for (const match of line.matchAll(OTHERS_WORDS_PATTERN)) {
      fail(
        file,
        index + 1,
        `⛔ "${match[1]}" is another company's name: say it in plain words of our own`,
      );
    }
  }
}
for (const file of files.filter(OUR_WORDS)) {
  const lines = readFileSync(file, 'utf8').split(/\r?\n/);
  for (const [index, line] of lines.entries()) {
    for (const match of line.matchAll(OTHERS_NAMES_PATTERN)) {
      if (OTHERS_NAMES_FACTUAL.has(`${repoPath(file)}:${match[1]}`)) continue;
      fail(
        file,
        index + 1,
        `⛔ "${match[1]}" is another company's app or feature name: give ours a name of our own`,
      );
    }
  }
}
if (!files.some((f) => repoPath(f) === 'src/i18n/locales/en.json')) {
  fail('scripts/check-product-names.mjs', 0, 'section 4 did not reach src/i18n/locales/en.json');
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
