/**
 * ⛔⛔ **THE SHARED CRATES, CHECKED OUT ON THE HOST — NO CONTAINER HOLDS A
 * CREDENTIAL** (2026-10-25). Freally MIDI Master's crates are git dependencies
 * on its private repository, and a clone from inside a container failed to
 * authenticate — which is right: nothing in there may hold one. So the host,
 * with its own, makes a shallow clone at the pinned tag, the container mounts
 * it read-only at {@link MM_MOUNT}, and git's `insteadOf` sends cargo's fetch
 * of that URL there. ⚠ `Cargo.lock` is untouched: the commit it pins is the
 * commit cargo checks out, from the host's copy.
 *
 * ▶ **Since 2026-12-04 the crates are in the tree** (TASK-1340.9: Freally MIDI Master is
 * built inside Wavelyne), so the manifest names no git dependency on its repository and
 * there is nothing to check out: {@link sharedPin} answers `{ inTree: true }`, and both
 * Linux runners mount nothing. The checkout stays for a manifest that pins it again.
 *
 * Plumbing only: the runner says what a refusal means and ends the run.
 */

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/** ⚠ Where a container sees the host's checkout, and what `insteadOf` points at. */
export const MM_MOUNT = '/mm';

/** Freally MIDI Master's repository, as a git dependency's URL names it. */
const SHARED_REPO = /github\.com\/MikesRuthless12\/freally-midi-master(?:\.git)?\/?$/i;

/** A dependency written on one line: `name = { git = "…", tag = "…", … }`. */
const INLINE = /^([A-Za-z0-9_-]+)\s*=\s*\{(.*)\}/;

/**
 * Every git dependency on Freally MIDI Master's repository, as the manifest
 * writes it. `undefined` when the repository is named in a shape this cannot
 * read (a `[dependencies.x]` table, a value split over lines): a crate the
 * reader skipped is a crate nobody checked the tag of.
 *
 * @param {string} manifest
 * @returns {{ name: string, git: string, tag: string | undefined }[] | undefined}
 */
export function sharedCrates(manifest) {
  const lines = manifest.split(/\r?\n/).filter((line) => !line.trimStart().startsWith('#'));
  const crates = [];
  for (const line of lines) {
    const entry = INLINE.exec(line.trim());
    const git = entry && /\bgit\s*=\s*"([^"]+)"/.exec(entry[2])?.[1];
    if (!git || !SHARED_REPO.test(git)) continue;
    const tag = /\btag\s*=\s*"([^"]+)"/.exec(entry[2])?.[1];
    crates.push({ name: entry[1], git, tag });
  }
  const named = lines.filter((line) => /\bgit\s*=\s*"[^"]*freally-midi-master/i.test(line)).length;
  return named === crates.length ? crates : undefined;
}

/**
 * ⛔⛔ **THE ONE URL AND TAG EVERY SHARED CRATE NAMES — OR WHY THERE IS NONE.**
 * One checkout serves them all, so they have to agree. ▶ Code review,
 * 2026-10-28: this read `freally-extract`'s line alone, and the crates only
 * "move together" by convention. A `synth` moved to the next tag would have
 * been fetched from a checkout of the old one, and failed inside the
 * container as a missing ref, far from the line that caused it.
 *
 * @param {string} manifest the workspace's `Cargo.toml`
 * @returns {{ git: string, tag: string } | { inTree: true } | { problem: string, reason: string }}
 */
export function sharedPin(manifest) {
  const crates = sharedCrates(manifest);
  const unreadable = 'the shared crates’ tag is unreadable';
  if (crates === undefined) {
    return {
      problem:
        'Cargo.toml names Freally MIDI Master’s repository in a shape this cannot read: ' +
        'write each shared crate on one line, `name = { git = "…", tag = "…", … }`.',
      reason: unreadable,
    };
  }
  // ⛔ No git dependency on it: its crates are workspace members (TASK-1340.9).
  if (crates.length === 0) return { inTree: true };
  const untagged = crates.filter((crate) => crate.tag === undefined).map((crate) => crate.name);
  if (untagged.length > 0) {
    return {
      problem: `${untagged.join(', ')} pins no tag in Cargo.toml: one tag is what the host checks out.`,
      reason: unreadable,
    };
  }
  const [{ git, tag }] = crates;
  if (crates.some((crate) => crate.tag !== tag || crate.git !== git)) {
    const each = crates.map((crate) => `${crate.name} = ${crate.tag} (${crate.git})`).join(', ');
    return {
      problem: `the shared crates disagree, and one checkout serves them all: ${each}.`,
      reason: 'the shared crates’ tags disagree',
    };
  }
  return { git, tag: /** @type {string} */ (tag) };
}

/**
 * The host's checkout at the pinned tag, cloned the first time it is asked for.
 *
 * @param {string} root
 * @param {(line: string) => void} [say]
 * @returns {{ git: string, tag: string, dir: string } | { inTree: true } | { problem: string, reason: string }}
 */
export function sharedCheckout(root, say = (line) => process.stdout.write(`${line}\n`)) {
  const pin = sharedPin(readFileSync(join(root, 'Cargo.toml'), 'utf8'));
  if ('problem' in pin || 'inTree' in pin) return pin;
  const dir = join(root, 'target', 'ci-linux-mm', pin.tag);
  if (!existsSync(join(dir, '.git'))) {
    say(`▶ checking out Freally MIDI Master ${pin.tag} on the host, for the shared crates`);
    const cloned = spawnSync(
      'git',
      ['clone', '--quiet', '--depth', '1', '--branch', pin.tag, pin.git, dir],
      { stdio: 'inherit' },
    );
    if (cloned.status !== 0) {
      return {
        problem: `could not check out Freally MIDI Master ${pin.tag}.`,
        reason: `Freally MIDI Master ${pin.tag} did not check out`,
      };
    }
  }
  return { ...pin, dir };
}
