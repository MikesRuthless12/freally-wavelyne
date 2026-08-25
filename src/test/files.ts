/**
 * One answer to "which files are ours", for the tests that scan the tree.
 *
 * ⛔ **This was four copies and they had already disagreed.** Each test file
 * grew its own `walk()` with its own ad-hoc skip list: one skipped
 * `node_modules` only, one added `assets`, one added `docs` but missed
 * `playwright-report` — so `fonts.test.ts` was regex-scanning a 500 KB
 * Playwright report after every e2e run. Four places to fix when a new
 * generated directory appears, with nothing to say the other three exist.
 */

import { readdirSync } from 'node:fs';
import { join } from 'node:path';

/**
 * Directories no test wants to look inside.
 *
 * ⚠ Build output and vendored trees. `docs/` is deliberately **not** here —
 * `docs/index.html` is a hand-authored public page from Phase 11 and a test
 * that scans the tree should see it.
 */
export const BUILD_DIRECTORIES = new Set([
  'node_modules',
  'target',
  'dist',
  '.git',
  'playwright-report',
  'test-results',
  'gen', // src-tauri/gen — Tauri regenerates it on every build
]);

/** Every file under `dir`, recursively. */
export function walk(dir: string, options: { skip?: ReadonlySet<string> } = {}): string[] {
  const skip = options.skip ?? BUILD_DIRECTORIES;
  const out: string[] = [];
  const visit = (current: string): void => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      if (skip.has(entry.name)) continue;
      const path = join(current, entry.name);
      if (entry.isDirectory()) visit(path);
      else out.push(path);
    }
  };
  visit(dir);
  return out;
}

/** Is this one of our own test files? */
export const isTestFile = (path: string): boolean => /\.(test|spec)\.tsx?$/.test(path);
