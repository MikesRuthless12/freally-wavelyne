#!/usr/bin/env node
/**
 * ⛔⛔ **Refuses while `docs/legal-review.md`'s register holds a flagged row.**
 *
 *   node scripts/check-legal-flags.mjs
 *
 * The global rule *Always legal, always disclosed* (owner, 2026-11-30): nothing flagged is
 * released, and the release and publish scripts refuse while a flag is open. `release:local`,
 * `release-linux.mjs` and `release:upload` call {@link refuseWhileFlagged} before they build, sign
 * or upload anything, and the release workflow runs this script before its first build
 * (`check-legal-flags.test.mjs` pins all four). Freally MIDI Master's gate is the reference
 * (TASK-LEGAL1, 2026-12-04).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';

export const REVIEW = 'docs/legal-review.md';

/** The cells of one Markdown table row, trimmed, without the outer pipes. */
const cells = (line) =>
  line
    .trim()
    .replace(/^\||\|$/g, '')
    .split('|')
    .map((cell) => cell.trim());

/** A cell's text without Markdown emphasis or code marks. */
const plain = (cell) => cell.replace(/[*_`]/g, '').trim();

/**
 * The first column of every register row whose verdict is *flagged*.
 *
 * The register is the first table under the `## The register` heading, and its verdict is the
 * second column. ⛔ A review with no register throws: a gate that read nothing would pass
 * everything.
 *
 * @param {string} text
 * @returns {string[]}
 */
export function openFlags(text) {
  const lines = text.split(/\r?\n/);
  const heading = lines.findIndex((line) => /^##\s+The register\b/i.test(line));
  if (heading < 0) throw new Error(`${REVIEW} has no "## The register" section`);
  const rows = [];
  let inTable = false;
  for (const line of lines.slice(heading + 1)) {
    if (/^#{1,2}\s/.test(line)) break;
    if (!line.trim().startsWith('|')) {
      if (inTable) break;
      continue;
    }
    inTable = true;
    rows.push(cells(line));
  }
  if (rows.length < 2) throw new Error(`${REVIEW}'s register has no table`);
  // rows[0] is the header and rows[1] the |---| line.
  return rows
    .slice(2)
    .filter((row) => /^flagged\b/i.test(plain(row[1] ?? '')))
    .map((row) => plain(row[0] ?? ''));
}

/**
 * Exits 1, naming every open flag, when the review holds one.
 *
 * @param {string} [root]
 */
export function refuseWhileFlagged(root = ROOT) {
  const flags = openFlags(readFileSync(join(root, REVIEW), 'utf8'));
  if (flags.length === 0) return;
  console.error(
    `check-legal-flags: refused. ${flags.length} open flag(s) in ${REVIEW}; nothing is released while one is open:\n` +
      flags.map((flag) => `  - ${flag}`).join('\n'),
  );
  exit(1);
}

if (isMain(import.meta.url)) {
  refuseWhileFlagged();
  console.log(`check-legal-flags: no open flag in ${REVIEW}.`);
}
