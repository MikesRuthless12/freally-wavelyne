/**
 * ⛔ **Types for the build-time half of the tag scheme.**
 *
 * ▶ `src/lib/version.test.ts` imports the real `version.mjs` — not a
 * transcription of it — so that the bundle's copy of the mapping and the build's
 * copy are driven against each other. ⚠ TypeScript cannot infer a `.mjs`
 * module's shape, and without this the gate compiles as `any`: the test would
 * still pass while comparing two values TypeScript knows nothing about, and a
 * signature change on either side would go unnoticed.
 *
 * ⚠ **Hand-written, and deliberately minimal.** Only what the gate imports is
 * declared; adding the rest would be a second description of a module whose
 * JSDoc is already its documentation.
 */

/** The tag the owner types → the semver everything else uses. `v2.0.0RC` → `2.0.0-rc`. */
export function versionOf(tag: string): string;

/** The inverse. `2.0.0-rc` → `v2.0.0RC`. */
export function tagOf(version: string): string;

/** What `package.json` and `Cargo.toml` each declare. */
export function readVersions(root: string): {
  npm: string | undefined;
  cargo: string | undefined;
};

/** Every disagreement between a tag and the two manifests, or an empty list. */
export function versionProblems(input: {
  tag: string | undefined;
  npm: string | undefined;
  cargo: string | undefined;
}): string[];

/** The sentence printed under a list of problems. */
export const WHY_IT_MATTERS: string;
