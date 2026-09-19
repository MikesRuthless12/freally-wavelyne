/**
 * ⛔⛔ **THE VERSION THE PRODUCT *IS*, SPELLED THE WAY THE OWNER NAMES IT.**
 *
 * ▶ Owner's scheme, 2026-09-16: a full version gets a beta and a release
 * candidate — `v2.0.0b`, `v2.0.0RC` — and everything else is plain, `v2.2.0`.
 * That is what goes on the git tag, on the release page, and on the titlebar.
 *
 * ⛔ **It cannot be what the manifests carry.** Cargo versions are semver and
 * semver spells a pre-release with a hyphen: `cargo metadata` rejects `1.0.0RC`
 * outright (verified 2026-09-16), and the updater parses `latest.json`'s
 * `version` as semver to decide what is newer. So the workspace is `1.0.0-rc`
 * and this turns that back into `v1.0.0RC` for the one place a person reads it.
 *
 * ## ⛔⛔ THERE ARE TWO IMPLEMENTATIONS OF THIS MAPPING AND THAT IS DELIBERATE
 *
 * `scripts/lib/version.mjs` owns the build-time half — it decides which tag a
 * release is cut under. This owns the display half, inside the bundle, where a
 * Node script cannot reach.
 *
 * ⚠ **`src/lib/version.test.ts` drives BOTH and asserts they agree**, over the
 * whole table, in both directions. ▶ That gate is the only reason a second copy
 * is acceptable here: `scripts/lib/files.mjs`' header records what happens
 * otherwise — *"four copies and they had already disagreed"*.
 */

/**
 * The tag a workspace version belongs on.
 *
 * ⚠ **A version the scheme has no spelling for comes back as a plain `v` tag**
 * rather than being mangled into one that means something else. `1.0.0-alpha.1`
 * is a perfectly good version the owner's naming simply has no word for.
 *
 * @param version e.g. `1.0.0-rc` or `1.0.0-rc.2`
 * @returns e.g. `v1.0.0RC` or `v1.0.0RC2`
 */
export function tagOf(version: string): string {
  const match = /^(\d+\.\d+\.\d+)-(b|rc)(?:\.(\d+))?$/.exec(version);
  if (match === null) return `v${version}`;

  const [, release, marker, number] = match;
  // ⚠ Uppercase `RC`, lowercase `b` — the scheme's own spelling, and the thing
  // `versionProblems` refuses a tag for getting wrong.
  const spelt = marker === 'rc' ? 'RC' : 'b';
  return `v${release}${spelt}${number ?? ''}`;
}
