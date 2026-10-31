/**
 * ⛔⛔ **THE TAG THE OWNER TYPES, AND THE VERSION THE UPDATER CAN COMPARE.**
 *
 * ▶ **The scheme since the merge (owner, 2026-10-27, TASK-301 (a)): the fleet's
 * spelling.** A tag is the version with a `v` in front: `v0.7.0` … `v0.16.0`,
 * then `v1.0.0-beta.N`, `v1.0.0-rc.N` and `v1.0.0`, as Freally Flipcopy tags
 * (`v1.0.0-beta`, `v1.0.0-beta.1`). Nothing is translated any more.
 *
 * ## ⛔ THE SHELVED SPELLING IS REFUSED, BY NAME
 *
 * Until the merge the owner's scheme (2026-09-16) was `v2.0.0b` / `v2.0.0RC`,
 * translated into `2.0.0-b` / `2.0.0-rc` because Cargo refuses `1.0.0b` and
 * `1.0.0RC` (verified 2026-09-16 with `cargo metadata`). The `v1.0.0RC` tag is
 * the one it ever made, shelved and never published. ⚠ Accepting both
 * spellings now would give one version two tags, which an updater cannot be
 * asked to resolve, so `versionProblems` refuses the old one and names the
 * spelling to use.
 *
 * ## ✅ THE ORDER IS SEMVER'S, AND IT COMES OUT RIGHT
 *
 * ```
 * ✅ 0.7.0 -> 0.16.0 -> 1.0.0-beta -> 1.0.0-beta.2 -> 1.0.0-rc -> 1.0.0-rc.2 -> 1.0.0 -> 2.0.0-beta.1
 * ```
 *
 * Semver orders every pre-release BEFORE its own release, and `beta` before
 * `rc` (identifiers that are not all digits compare as text). A beta tester is
 * carried to stable without reinstalling, and a stable user is never offered a
 * beta. ⚠ `.2` rather than `2`: `rc10` would sort before `rc2` as text, and a
 * numeric field of its own is what makes `rc.10` newer than `rc.2`.
 * The updater's own semver pins that order over the ladder, in
 * `src-tauri/tests/an_rc_install_is_offered_stable.rs` (TASK-311).
 *
 * ⛔ **A version the updater cannot parse is not a loud failure.** § F-32: the
 * updater that cannot read a manifest does nothing at all, and a producer reads
 * that as "there is no update".
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/**
 * ⛔ The shelved spelling (2026-09-16 to the merge): `v1.0.0b`, `v1.0.0RC2`.
 * Matched only to be refused with the spelling that replaced it.
 */
const SHELVED_TAG = /^(\d+\.\d+\.\d+)(b|RC)(\d*)$/;

/**
 * ⛔⛔ **THE LADDER'S GRAMMAR, AND THE ONE RULE A TAG'S VERSION MEETS.** A
 * release `X.Y.Z`, or a beta or a release candidate of one, numbered or not:
 * `1.0.0-beta`, `1.0.0-beta.2`, `1.0.0-rc.1`. Everything Cargo and the updater
 * need (semver, so no leading zero in any number) and nothing the ladder has
 * no rung for (`-alpha`, build metadata, `-rc2`).
 */
const LADDER_VERSION =
  /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-(?:beta|rc)(?:\.(?:0|[1-9]\d*))?)?$/;

/**
 * ⚠ **The same rule, for a version on its own** — no tag, no manifests.
 * `check-bundled-pins.mjs` reads each bundled plugin's version with it, and
 * it is exactly `versionProblems`' verdict on `tagOf(version)` with both
 * manifests agreeing: the shelved spelling and every other off-ladder string
 * are refused alike.
 *
 * @param {unknown} version
 * @returns {boolean}
 */
export function isLadderVersion(version) {
  return typeof version === 'string' && LADDER_VERSION.test(version);
}

/**
 * The version each manifest declares.
 *
 * ⛔ **`Cargo.toml` is read with a line match rather than a TOML parser, and it
 * is the `[workspace.package]` one.** ▶ The workspace inherits it into every
 * member crate, so it is the version the compiled binary reports — which is the
 * only number the updater ever compares against.
 *
 * ⛔⛔ **Inside `[workspace.package]` and nowhere else.** ▶ It used to take the
 * first `^version =` anywhere in the file, which this sentence did not say and
 * the code did not do (CRH19): a `[package]` table added above the workspace's
 * — or a `version` key in any table when the workspace had none — became "the
 * version" silently, and every release check compared against a crate that is
 * not the binary. ⚠ The section runs from its header to the next `[` header.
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
    cargo = workspaceVersionOf(readFileSync(join(root, 'Cargo.toml'), 'utf8'));
  } catch {
    cargo = undefined;
  }

  return { npm, cargo };
}

/**
 * ⛔ **The `version` line of `[workspace.package]`**: which of a `Cargo.toml`'s
 * lines it is, and what it says. The section runs from its header to the next
 * `[` header. ⚠ The one scan the reader here and `version-set.mjs`' writer
 * share, so what is read and what is written can never be two different lines.
 *
 * @param {readonly string[]} lines the file's lines, with or without their endings
 * @returns {{ at: number, version: string } | undefined}
 */
export function workspaceVersionLine(lines) {
  let inside = false;
  for (const [at, line] of lines.entries()) {
    const header = /^\s*\[([^\]]*)\]\s*(?:#.*)?$/.exec(line.trimEnd());
    if (header !== null) {
      inside = header[1].trim() === 'workspace.package';
      continue;
    }
    if (!inside) continue;
    const version = /^version\s*=\s*"([^"]*)"/.exec(line);
    if (version !== null) return { at, version: version[1] };
  }
  return undefined;
}

/**
 * The `version` key of `[workspace.package]`.
 *
 * @param {string} toml the text of a `Cargo.toml`
 * @returns {string | undefined}
 */
function workspaceVersionOf(toml) {
  return workspaceVersionLine(String(toml).split(/\r?\n/))?.version;
}

/**
 * ⛔⛔ **THE TAG THE OWNER TYPES → THE VERSION EVERYTHING ELSE USES.** The
 * leading `v` comes off, and nothing else changes.
 *
 * @param {string} tag e.g. `v1.0.0-rc.2`
 * @returns {string} e.g. `1.0.0-rc.2`
 */
export function versionOf(tag) {
  return tag.startsWith('v') ? tag.slice(1) : tag;
}

/**
 * The inverse, for naming the release a workspace version belongs on.
 *
 * @param {string} version e.g. `1.0.0-beta.1`
 * @returns {string} e.g. `v1.0.0-beta.1`
 */
export function tagOf(version) {
  return `v${version}`;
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

  // ⛔⛔ **One rule** (`LADDER_VERSION`); the message says which way it failed.
  // ⚠ A shelved spelling still names the version it meant, so the manifests are
  // compared against that too: every disagreement at once.
  let version = versionOf(tag);
  if (!LADDER_VERSION.test(version)) {
    const shelved = SHELVED_TAG.exec(version);
    if (shelved === null) {
      problems.push(
        `⛔⛔ "${tag}" gives the version "${version}", which the ladder cannot carry. Cargo and ` +
          'the updater need semver, and nobody is offered an update they cannot compare. ' +
          'The scheme is a plain version like v0.7.0, or v1.0.0-beta.1 / v1.0.0-rc.1 for a ' +
          'beta or a release candidate.',
      );
      return problems;
    }
    const [, release, marker, number] = shelved;
    version = `${release}-${marker === 'RC' ? 'rc' : 'beta'}${number === '' ? '' : `.${Number(number)}`}`;
    problems.push(
      `⛔⛔ "${tag}" is the shelved spelling. Since the merge the ladder writes it "v${version}" ` +
        "(the fleet's spelling, TASK-301 (a)), and one version is never given two tags.",
    );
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
 * Does this semver carry a pre-release suffix — `1.0.0-rc`, `1.0.0-beta.2`?
 *
 * ⚠ A hyphen straight after the patch number, and nothing else: `+build`
 * metadata is not a pre-release, and a version that is not semver at all is not
 * one either (`versionProblems` is where that is refused).
 *
 * @param {string} version
 */
export function hasPreRelease(version) {
  return /^\d+\.\d+\.\d+-/.test(String(version));
}

/**
 * ⛔ The bundle formats `tauri build --bundles` accepts on each host. ⚠ Anything
 * configured that is not in the host's list is silently skipped by Tauri
 * itself — this makes that filter visible.
 */
const HOST_BUNDLES = Object.freeze({
  win32: ['msi', 'nsis'],
  darwin: ['app', 'dmg'],
  linux: ['deb', 'rpm', 'appimage'],
});

/**
 * ⛔⛔ **WHICH INSTALLERS A RELEASE BUILD ASKS FOR — DECIDED BY THE VERSION.**
 *
 * ▶ Tauri refuses an MSI for a non-numeric pre-release (*"optional pre-release
 * identifier in app version must be numeric-only and cannot be greater than
 * 65535 for msi target"*), and `msi` is FIRST in `bundle.targets` — so a plain
 * `tauri build` at `1.0.0-rc` aborts before NSIS is attempted and produces no
 * installer at all. That hit `release-local.mjs` on 2026-09-19 and was still
 * true of CI's `release` job on 2026-09-24 (CRH4).
 *
 * ⛔ **And the first fix was a permanent one.** `tauri.updater.conf.json` pins
 * `targets: ["nsis"]`, so `release-local.mjs`' promise that *"MSI returns by
 * itself at 1.0.0 final"* was false — the final would have shipped without it.
 * ▶ So the choice is made here, from the version, and passed as `--bundles`,
 * which overrides the config's `targets` for both callers.
 *
 * ⚠ Only Windows is narrowed, and only by the suffix. Every other host builds
 * exactly the configured formats it can build — the same set `tauri build`
 * would have chosen without being asked.
 *
 * @param {object} input
 * @param {string} input.version the workspace version
 * @param {string} input.platform `process.platform`
 * @param {readonly string[]} input.configured `bundle.targets` from `tauri.conf.json`
 * @returns {string[]} the formats to pass as `--bundles`, never empty
 */
export function bundlesFor({ version, platform, configured }) {
  const host = HOST_BUNDLES[platform];
  if (host === undefined) {
    throw new Error(`⛔ ${platform} is not a host Tauri bundles on — nothing to build here.`);
  }
  // ⚠ In `bundle.targets`' own order, so the answer reads like the config it
  // was taken from.
  const wanted = configured.filter(
    (format) =>
      host.includes(format) &&
      !(platform === 'win32' && format === 'msi' && hasPreRelease(version)),
  );
  if (wanted.length === 0) {
    throw new Error(
      `⛔ at ${version} on ${platform} there is nothing to bundle: bundle.targets is ` +
        `${JSON.stringify(configured)}. A build that bundles nothing "succeeds" and ships nothing.`,
    );
  }
  return wanted;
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
