/**
 * ⛔⛔ **THE TAG THE OWNER TYPES, AND THE VERSION THE UPDATER CAN COMPARE.**
 *
 * ▶ **Owner's scheme, 2026-09-16:** a full version gets a beta and a release
 * candidate — `v2.0.0b`, `v2.0.0RC` — and every other version is plain:
 * `v2.2.0`, `v2.5.0`. That is what goes on the git tag and on the release page.
 *
 * ## ⛔⛔ AND IT CANNOT BE THE VERSION, WHICH IS WHY THIS FILE EXISTS
 *
 * ⚠ **Verified 2026-09-16 rather than assumed** — `cargo metadata` over a
 * throwaway crate:
 *
 * ```
 * ⛔ cargo REJECTS 1.0.0b   -> unexpected character 'b' after patch version number
 * ⛔ cargo REJECTS 1.0.0RC  -> unexpected character 'R' after patch version number
 * ✅ cargo ACCEPTS 1.0.0-rc.1
 * ```
 *
 * Cargo versions are semver and semver has exactly one way to say
 * "pre-release": a hyphen. ▶ So `1.0.0b` cannot be the workspace version — the
 * project would not *build* — and it cannot reach `latest.json` either, because
 * the updater parses that field as semver and compares it against the running
 * build's `Cargo.toml` version.
 *
 * ⛔ **A version the updater cannot parse is not a loud failure.** § F-32: the
 * updater that cannot read a manifest does nothing at all, and a producer reads
 * that as "there is no update".
 *
 * ## ✅ SO THE TAG IS TRANSLATED, AND THE ORDER STILL COMES OUT RIGHT
 *
 * ⚠ The thing that actually had to be true — that each rung reads as *newer*
 * than the one before it, so a beta tester is carried all the way to stable
 * without reinstalling. Checked against `semver`, 2026-09-16:
 *
 * ```
 * ✅ 1.0.0-b -> 1.0.0-b.2 -> 1.0.0-rc -> 1.0.0-rc.2 -> 1.0.0 -> 1.1.0 -> 2.0.0-b
 * ```
 *
 * ▶ Semver orders every pre-release BEFORE its own release, which is exactly
 * the wanted behaviour and is worth knowing is not a coincidence: `1.0.0-rc` is
 * less than `1.0.0`, so an RC tester is offered stable, and a stable user is
 * never offered an RC.
 *
 * ## THE MAPPING
 *
 * | tag           | version      | what it is                       |
 * |---------------|--------------|----------------------------------|
 * | `v2.0.0b`     | `2.0.0-b`    | the first beta of 2.0.0          |
 * | `v2.0.0b2`    | `2.0.0-b.2`  | the second, and so on            |
 * | `v2.0.0RC`    | `2.0.0-rc`   | the first release candidate      |
 * | `v2.0.0RC2`   | `2.0.0-rc.2` | the RC cycle repeats — TASK-151  |
 * | `v2.2.0`      | `2.2.0`      | everything that is not those     |
 *
 * ⛔ **`b` and `RC` exactly, in that case.** ⚠ Accepting `rc` as well would
 * give two different tags that mean one version — and two releases claiming the
 * same version is the one thing an updater cannot be asked to resolve.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/**
 * ⛔ A tag carrying the owner's pre-release marker. The number is optional
 * because the first beta is `v2.0.0b`, not `v2.0.0b1`.
 */
const OWNER_TAG = /^(\d+\.\d+\.\d+)(b|RC)(\d*)$/;

/** What each marker becomes in semver. ⚠ Lowercase — semver is case sensitive. */
const MARKER = { b: 'b', RC: 'rc' };

/**
 * ⚠ Deliberately narrow. This is not a general semver validator — it is "does
 * this look like the thing `Cargo.toml` will accept", used to say so before a
 * release rather than after one.
 */
const SEMVER = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

/**
 * The version each manifest declares.
 *
 * ⛔ **`Cargo.toml` is read with a line match rather than a TOML parser, and it
 * is the `[workspace.package]` one.** ▶ The workspace inherits it into every
 * member crate, so it is the version the compiled binary reports — which is the
 * only number the updater ever compares against.
 *
 * ⚠ The match is anchored to the start of a line (`^version`), so a `version`
 * key nested under a dependency table — which is indented — cannot be picked up
 * by mistake.
 *
 * @param {string} root the repository root
 * @returns {{ npm: string | undefined, cargo: string | undefined }}
 */
export function readVersions(root) {
  let npm;
  try {
    npm = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).version;
  } catch {
    npm = undefined;
  }

  let cargo;
  try {
    const toml = readFileSync(join(root, 'Cargo.toml'), 'utf8');
    cargo = /^version *= *"([^"]*)"/m.exec(toml)?.[1];
  } catch {
    cargo = undefined;
  }

  return { npm, cargo };
}

/**
 * ⛔⛔ **THE TAG THE OWNER TYPES → THE VERSION EVERYTHING ELSE USES.**
 *
 * See the table in this file's header. A tag that carries no marker loses only
 * its leading `v`; one that does is translated into a semver pre-release.
 *
 * @param {string} tag e.g. `v2.0.0RC`
 * @returns {string} e.g. `2.0.0-rc`
 */
export function versionOf(tag) {
  const bare = tag.startsWith('v') ? tag.slice(1) : tag;

  const owner = OWNER_TAG.exec(bare);
  if (owner === null) return bare;

  const [, release, marker, number] = owner;
  // ⚠ `.2` rather than `2`: `1.0.0-rc2` would sort as the single identifier
  // "rc2", and "rc10" would then come BEFORE "rc2" because identifiers that are
  // not all digits compare as text. Splitting the number into its own numeric
  // field is what makes rc10 newer than rc2.
  return `${release}-${MARKER[marker]}${number === '' ? '' : `.${number}`}`;
}

/**
 * The inverse, for naming the release a workspace version belongs on.
 *
 * ⚠ **Not every semver has a tag under this scheme** — `1.0.0-alpha.1` is a
 * perfectly good version that the owner's naming has no spelling for. It comes
 * back as a plain `v`-prefixed tag rather than being mangled into one.
 *
 * @param {string} version e.g. `2.0.0-rc.2`
 * @returns {string} e.g. `v2.0.0RC2`
 */
export function tagOf(version) {
  const match = /^(\d+\.\d+\.\d+)-(b|rc)(?:\.(\d+))?$/.exec(version);
  if (match === null) return `v${version}`;

  const [, release, marker, number] = match;
  const spelt = marker === 'rc' ? 'RC' : 'b';
  return `v${release}${spelt}${number ?? ''}`;
}

/**
 * ⛔⛔ **EVERY DISAGREEMENT AT ONCE, NEVER THE FIRST ONE.**
 *
 * ⚠ A release is expensive to re-run, by hand and on a machine that takes 90
 * minutes. "package.json disagrees" followed twenty minutes later by "and so
 * does Cargo.toml" is two failed releases for one cause.
 *
 * @param {object} input
 * @param {string} input.tag the tag being released, with its leading `v`
 * @param {string | undefined} input.npm  `package.json`'s version
 * @param {string | undefined} input.cargo `Cargo.toml`'s workspace version
 * @returns {string[]} empty when everything agrees
 */
export function versionProblems({ tag, npm, cargo }) {
  const problems = [];

  if (typeof tag !== 'string' || tag.trim() === '') {
    problems.push('⛔ no tag was given, and the tag is what names the release');
    return problems;
  }

  // ⛔ **Not cosmetic.** A tag without its `v` is how a tag and a version become
  // the same string and nothing below can tell them apart. ⚠ The convention is
  // every tag this repository has ever carried: `v0.0.1`, `v0.4.0`.
  if (!tag.startsWith('v')) {
    problems.push(
      `⛔ the tag is "${tag}" — tags in this repository start with "v", as in "v${tag}".`,
    );
  }

  const version = versionOf(tag);

  // ⛔⛔ **THE CASE THIS FILE WAS WRITTEN FOR.** `v1.0.0rc` is not the scheme,
  // and left alone it would sail through as the literal version `1.0.0rc` —
  // which Cargo refuses and the updater cannot parse. ▶ Caught here, where it
  // costs a re-type, rather than at the bundling step of a 90-minute build.
  if (!SEMVER.test(version)) {
    problems.push(
      `⛔⛔ "${tag}" gives the version "${version}", which is not semver — Cargo refuses it ` +
        'and the updater cannot compare it, so nobody is ever offered the update. ' +
        'The scheme is a plain version like v2.2.0, or v2.0.0b / v2.0.0RC for a ' +
        'beta or a release candidate. ⚠ "b" and "RC" exactly, in that case.',
    );
    return problems;
  }

  if (npm === undefined) {
    problems.push('⛔ package.json has no version, or could not be read');
  } else if (version !== npm) {
    problems.push(`⛔⛔ the tag ${tag} means version ${version} and package.json says ${npm}.`);
  }

  if (cargo === undefined) {
    problems.push('⛔ Cargo.toml has no [workspace.package] version, or could not be read');
  } else if (version !== cargo) {
    problems.push(`⛔⛔ the tag ${tag} means version ${version} and Cargo.toml says ${cargo}.`);
  }

  return problems;
}

/**
 * ⚠ The sentence that goes under the list, wherever the list is printed. It
 * says what the consequence is rather than repeating what disagreed — the
 * reader can already see that.
 */
export const WHY_IT_MATTERS =
  'A release whose manifest version is not the built version publishes cleanly and\n' +
  'updates NOBODY — the updater compares them and never sees a newer build. Bump\n' +
  'the version, re-tag, and run again.';
