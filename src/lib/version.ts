/**
 * ⛔⛔ **THE VERSION THE PRODUCT *IS*, SPELLED THE WAY ITS TAG IS.**
 *
 * ▶ Since the merge (owner, 2026-10-27, TASK-301 (a)) the ladder uses the
 * fleet's spelling: a tag is the version with a `v` in front, `v0.7.0`,
 * `v1.0.0-beta.1`, `v1.0.0-rc.2`. That is what goes on the git tag, on the
 * release page and on the titlebar. (Until then the owner's scheme was
 * `v1.0.0RC` / `v2.0.0b`, translated from `1.0.0-rc` / `2.0.0-b`; the one tag it
 * made is shelved.)
 *
 * ## ⛔ TWO COPIES OF ONE LINE, AND WHY THEY STAY TWO
 *
 * `scripts/lib/version.mjs` owns the build-time half: it decides which tag a
 * release is cut under. It reads the manifests with `node:fs`, so the bundle
 * cannot import it, and this is the display half. Since the merge both are a
 * `v` in front of the version; they stay one named function each so the
 * titlebar and the release can only change together.
 *
 * ⚠ **`src/lib/version.test.ts` drives BOTH and asserts they agree**, over the
 * whole table, in both directions. ▶ That gate is the only reason a second copy
 * is acceptable here: `scripts/lib/files.mjs`' header records what happens
 * otherwise — *"four copies and they had already disagreed"*.
 */

/**
 * The tag a workspace version belongs on.
 *
 * @param version e.g. `1.0.0-rc.2`
 * @returns e.g. `v1.0.0-rc.2`
 */
export function tagOf(version: string): string {
  return `v${version}`;
}
