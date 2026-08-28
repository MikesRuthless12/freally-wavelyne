#!/usr/bin/env node
/**
 * Keeps `LICENSE` in the shape the installers can render.
 *
 * ⛔ **The MSI's licence page was unreadable, and the reason is in the
 * bundler.** Tauri **always** rewrites the licence file into RTF for WiX — it
 * does not pass an `.rtf` through, it wraps whatever it is given inside a fixed
 * template. That template joins the **source lines** with `\par` and carries
 * `\sa200`: ten points of blank space after every paragraph. `LICENSE` was
 * hard-wrapped at 86 columns, so each wrapped line became its own paragraph with
 * a ten-point gap under it — a line of text, a gap, a line of text, a gap, for
 * four pages. ⚠ Shipping a hand-written RTF instead was tried and is worse: the
 * bundler wrapped that too, and the installer showed the control words as prose.
 *
 * ⛔ **And the template declares `\ansicpg1252` while the bytes are UTF-8.** An
 * em-dash is three bytes that a code-page-1252 reader renders as `â€"`, and
 * there was one in the first line a user reads.
 *
 * So `LICENSE` has to satisfy two rules, and this gate is what keeps it there:
 *
 *   1. ⛔ **A paragraph is one line.** Let the installer's control do the
 *      wrapping — it knows its own width and the terminal does not.
 *   2. ⛔ **ASCII only.** Not a style preference: a non-ASCII character is
 *      mojibake in the MSI, in the one document a user is being asked to agree
 *      to.
 *
 * ⚠ **A gate rather than a generator.** The alternative was writing a second
 * licence document from this one, and two copies of a legal text is the one
 * duplication this project can least afford. There is one `LICENSE`, and this
 * says whether the installers can show it.
 *
 * Usage: `node scripts/check-licence.mjs`
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(fileURLToPath(new URL('.', import.meta.url)), '..');
const LICENCE = join(ROOT, 'LICENSE');

/**
 * What a line that legitimately follows another one looks like.
 *
 * ⚠ **A list item.** The lettered permissions and the numbered restrictions
 * are separate paragraphs with nothing but a blank line's worth of meaning
 * between them, and requiring one would turn a list into a page of gaps.
 * Everything else that follows a non-blank line is a paragraph that got
 * wrapped — which is the whole thing this gate exists to catch.
 */
const LIST_ITEM = /^\s+(?:[a-z]|\d+)\.\s/;

const text = readFileSync(LICENCE, 'utf8').replace(/\r\n/g, '\n');
const lines = text.split('\n');
const problems = [];

// ── Rule 2: ASCII only ────────────────────────────────────────────────────
lines.forEach((line, index) => {
  const offending = [...line].find((character) => character.codePointAt(0) > 0x7f);
  if (offending !== undefined) {
    problems.push(
      `LICENSE:${index + 1} contains ${JSON.stringify(offending)} (U+${offending
        .codePointAt(0)
        .toString(16)
        .toUpperCase()
        .padStart(4, '0')}).\n` +
        `    ⛔ The MSI's licence template declares code page 1252 over UTF-8 bytes, so this ` +
        `renders as mojibake in the installer. Use an ASCII equivalent.`,
    );
  }
});

// ── Rule 1: a paragraph is one line ─────────────────────────────────────
lines.forEach((line, index) => {
  if (line.trim() === '' || index === 0) return;
  const previous = lines[index - 1] ?? '';
  if (previous.trim() === '') return;
  // ⚠ A list item may follow another line. Anything else that does is the
  // second half of a paragraph, and the bundler will give it its own gap.
  if (LIST_ITEM.test(line)) return;
  problems.push(
    `LICENSE:${index + 1} continues the paragraph on the line above it.\n` +
      `    ⛔ Tauri turns every source line into its own RTF paragraph with ten points of ` +
      `space under it, so a wrapped paragraph reads as a line, a gap, a line, a gap. Put the ` +
      `whole paragraph on one line and let the installer wrap it to its own width.`,
  );
});

if (problems.length > 0) {
  console.error('licence: LICENSE is in a shape the installers cannot render.\n');
  for (const problem of problems) console.error(`  ${problem}\n`);
  process.exit(1);
}

const paragraphs = lines.filter((line) => line.trim() !== '').length;
console.log(
  `licence: LICENSE is ASCII and unwrapped — ${paragraphs} paragraphs the installers can show.`,
);
