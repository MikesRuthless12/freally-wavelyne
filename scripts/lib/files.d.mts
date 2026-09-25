/**
 * ⛔ **Types for the half of `files.mjs` the test suite shares.**
 *
 * ▶ `src/test/files.ts` re-exports the real `walk` and `BUILD_DIRECTORIES` —
 * not a copy of them — so "which files are ours" has one answer for the gates
 * and the tests alike. ⚠ TypeScript cannot infer a `.mjs` module's shape, and
 * without this the re-export would be `any`.
 *
 * ⚠ **Hand-written, and deliberately minimal**, the same rule as
 * `version.d.mts`: only what `src/` imports is declared.
 */

/** Directories no gate ever wants to look inside. */
export const BUILD_DIRECTORIES: Set<string>;

/** Every file under `dir`, recursively. */
export function walk(
  dir: string,
  options?: { skip?: ReadonlySet<string>; match?: RegExp },
): string[];
