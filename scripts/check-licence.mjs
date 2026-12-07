#!/usr/bin/env node
/**
 * ⛔⛔ **`LICENSE` is the GNU AGPL, version 3, as gnu.org serves it, and the installers show it
 * readably** (the owner, 2026-12-04: AGPL-3.0-only, with a closed-source commercial licence on
 * request; `lib/installer-licence.mjs`).
 *
 * Until 2026-12-04 this gate kept `LICENSE` itself unwrapped, because the installers showed it
 * as it was. The GNU text is hard-wrapped and must stay word for word, so the installers now show
 * `target/installer/LICENSE.txt`, made from it at bundle time, and the two rules below hold that
 * copy. Why they matter, as it was found:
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

import { ROOT } from './lib/files.mjs';
import { installerProblems, isTheAgpl, unwrap } from './lib/installer-licence.mjs';

const text = readFileSync(join(ROOT, 'LICENSE'), 'utf8');
const problems = [];
if (!isTheAgpl(text)) {
  problems.push(
    'LICENSE is not the GNU AGPL, version 3, byte for byte as gnu.org serves it ' +
      '(the fleet copy: tools/agpl/agpl-3.0.txt). Put that text back; nothing is edited in it.',
  );
}
const shown = unwrap(text);
for (const problem of installerProblems(shown)) problems.push(`the installers' copy: ${problem}`);

if (problems.length > 0) {
  console.error('licence: LICENSE is not as it must be.\n');
  for (const problem of problems) console.error(`  ⛔ ${problem}\n`);
  process.exit(1);
}
const paragraphs = shown.split('\n').filter((line) => line.trim() !== '').length;
console.log(
  `licence: LICENSE is the GNU AGPL v3 as gnu.org serves it; the installers show it as ${paragraphs} ASCII paragraphs.`,
);
