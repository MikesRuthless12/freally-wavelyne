/**
 * One answer to "which files are ours", for the tests that scan the tree.
 *
 * ⛔ **This was four copies and they had already disagreed.** Each test file
 * grew its own `walk()` with its own ad-hoc skip list: one skipped
 * `node_modules` only, one added `assets`, one added `docs` but missed
 * `playwright-report` — so `fonts.test.ts` was regex-scanning a 500 KB
 * Playwright report after every e2e run. Four places to fix when a new
 * generated directory appears, with nothing to say the other three exist.
 *
 * ⛔ **And then it was a fifth copy — of `scripts/lib/files.mjs`.** The gate
 * scripts and the tests answered the same question from two skip lists, so it
 * is re-exported from there rather than repeated. ⚠ `docs/` is deliberately
 * **not** skipped — `docs/index.html` is a hand-authored public page from
 * Phase 11 and a test that scans the tree should see it.
 */

export { BUILD_DIRECTORIES, walk } from '../../scripts/lib/files.mjs';

/** Is this one of our own test files? */
export const isTestFile = (path: string): boolean => /\.(test|spec)\.tsx?$/.test(path);
