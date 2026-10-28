#!/usr/bin/env node
/**
 * ⛔ **DOES THIS TAG NAME THE VERSION THIS WORKSPACE ACTUALLY IS?**
 *
 * ▶ The decisions live in `scripts/lib/version.mjs` and are unit tested. This
 * file is the I/O around them, deliberately thin — a decision that only exists
 * inside a CLI is a decision no test can reach, which is exactly what this
 * replaced: the comparison used to be shell inside `release.yml`, where the
 * only way to exercise it was to push a tag that was wrong on purpose.
 *
 * ```
 * node scripts/check-version.mjs --tag v1.0.0-rc.1
 * ```
 *
 * ⚠ Prints the version on stdout when it agrees, so a caller can read it back
 * rather than working it out a second time. Everything else goes to stderr.
 */

import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { readVersions, versionOf, versionProblems, WHY_IT_MATTERS } from './lib/version.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

const index = process.argv.indexOf('--tag');
const tag = index === -1 || index === process.argv.length - 1 ? undefined : process.argv[index + 1];

if (tag === undefined) {
  process.stderr.write('\n  · ⛔ --tag is required, e.g. --tag v1.0.0-rc.1\n');
  process.exit(1);
}

const { npm, cargo } = readVersions(root);
const problems = versionProblems({ tag, npm, cargo });

if (problems.length > 0) {
  process.stderr.write('\n');
  for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
  process.stderr.write(`\n${WHY_IT_MATTERS}\n`);
  process.exit(1);
}

process.stderr.write(`✅ tag ${tag}, version ${versionOf(tag)}, and both manifests agree\n`);
process.stdout.write(versionOf(tag));
