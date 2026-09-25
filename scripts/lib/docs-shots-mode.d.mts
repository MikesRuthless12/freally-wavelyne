/**
 * ⛔ **Types for the one decision `e2e/docs-shots.spec.ts` imports from here.**
 *
 * ⚠ Hand-written and minimal, the same rule as `version.d.mts` and
 * `files.d.mts`: without it TypeScript types the import as `any`, and a change
 * to the mode's spelling would compile against a spec that no longer agrees.
 */

/** `check` unless `DOCS_SHOTS` is exactly `write`; an unknown value throws. */
export function docsShotsMode(value: string | undefined): 'check' | 'write';
