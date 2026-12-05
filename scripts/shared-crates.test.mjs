/**
 * ⛔⛔ **THE SHARED CRATES MOVE TOGETHER, AND BOTH LINUX BUILDS FETCH THEM FROM
 * ONE HOST CHECKOUT.** `ci-linux.mjs` and `release-linux.mjs` check out Freally
 * MIDI Master at one tag and send every git dependency on its repository there.
 * ▶ Code review, 2026-10-28: the checkout read `freally-extract`'s tag alone. A
 * manifest that moved `synth` to the next tag and left the rest would have
 * mounted the old tag's checkout, and cargo's fetch of `synth`'s tag would have
 * found nothing there.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { sharedCrates, sharedPin } from './lib/shared-crates.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
/** ⛔ The real manifest: since TASK-1340.9 (2026-12-04) the crates are in the tree. */
const REAL = readFileSync(join(ROOT, 'Cargo.toml'), 'utf8');

/**
 * ⚠ A manifest of the shape the Linux runners still serve, a git dependency per crate on one tag,
 * for the refusals: a repository that pins MIDI Master again is held to the same rules.
 */
const MANIFEST = [
  '[workspace]',
  'members = ["src-tauri"]',
  '[workspace.dependencies]',
  ...['freally-extract', 'engine', 'freally-library', 'synth', 'freally-drag'].map(
    (name) =>
      `${name} = { git = "https://github.com/MikesRuthless12/freally-midi-master", tag = "shared-v35", package = "${name}" }`,
  ),
  '',
].join('\n');

/** `name`'s line in the manifest, with its tag swapped for `tag`. */
const retagged = (name, tag) =>
  MANIFEST.replace(new RegExp(`^(${name} = \\{[^\\n]*\\btag = ")[^"]+`, 'm'), `$1${tag}`);

describe('the shared crates in Cargo.toml', () => {
  it('⛔⛔ Freally MIDI Master is built here: no git dependency on its repository is left (TASK-1340.9)', () => {
    // The owner, 2026-12-04: MIDI Master is Wavelyne's stock plugin, built the same way as the rest
    // of it. Its crates are workspace members, so the Linux runners have nothing to check out.
    expect(sharedCrates(REAL)).toEqual([]);
    expect(sharedPin(REAL)).toEqual({ inTree: true });
    for (const [name, dir] of [
      ['freally-extract', 'extract'],
      ['engine', 'engine'],
      ['freally-library', 'library'],
      ['synth', 'synth'],
      ['freally-drag', 'drag'],
      ['freally-window-picture', 'picture'],
    ]) {
      expect(REAL, name).toMatch(
        new RegExp(`^${name} = \\{ path = "crates/midi-master/${dir}"`, 'm'),
      );
    }
  });

  it('⛔ a manifest that pins it again names one tag, and that is what the host checks out', () => {
    const crates = sharedCrates(MANIFEST);
    expect(new Set(crates?.map((crate) => crate.tag))).toEqual(new Set(['shared-v35']));
    const [first] = crates ?? [];
    expect(sharedPin(MANIFEST)).toEqual({ git: first?.git, tag: first?.tag });
  });
});

describe('⛔ the checkout refuses a manifest it cannot serve, and says which crate', () => {
  it('⛔⛔ one crate on another tag: the mount would hold the wrong one', () => {
    const planted = retagged('synth', 'shared-v1');
    expect(planted).not.toBe(MANIFEST);
    expect(sharedPin(planted)).toMatchObject({
      problem: expect.stringMatching(/synth = shared-v1/),
      reason: expect.stringMatching(/disagree/),
    });
  });

  it('⛔ the first crate moved and the rest not: still refused, not read off the first', () => {
    expect(sharedPin(retagged('freally-extract', 'shared-v1'))).toMatchObject({
      problem: expect.stringMatching(/freally-extract = shared-v1/),
    });
  });

  it('⛔ a crate on a branch or a rev: there is no tag to check out', () => {
    const planted = MANIFEST.replace(
      /^(engine = \{[^\n]*)\btag = "[^"]+"/m,
      '$1rev = "0123456789abcdef0123456789abcdef01234567"',
    );
    expect(planted).not.toBe(MANIFEST);
    expect(sharedPin(planted)).toMatchObject({ problem: expect.stringMatching(/engine/) });
  });

  it('⛔ a crate in a shape the reader cannot read is never skipped over', () => {
    const planted = `${MANIFEST}\n[workspace.dependencies.extra]\ngit = "https://github.com/MikesRuthless12/freally-midi-master"\ntag = "shared-v1"\n`;
    expect(sharedCrates(planted)).toBeUndefined();
    expect(sharedPin(planted)).toHaveProperty('problem');
  });

  it('⛔ a manifest with no shared crate at all: the crates are in the tree, nothing to check out', () => {
    expect(sharedPin('[workspace]\nmembers = []\n')).toEqual({ inTree: true });
  });

  it('⚠ a comment naming the repository is not a crate', () => {
    const planted = `${MANIFEST}\n# synth = { git = "https://github.com/MikesRuthless12/freally-midi-master", tag = "shared-v1" }\n`;
    expect(sharedPin(planted)).toEqual(sharedPin(MANIFEST));
  });
});

describe('⛔ the reader never ends a run itself', () => {
  it('returns its refusal, so the runner prints its last line before it exits', () => {
    // ⚠ `ci-linux.mjs`'s summary line is printed by `noGateRan`; a library that
    // called `process.exit` would stop the run without it.
    const lib = readFileSync(join(ROOT, 'scripts', 'lib', 'shared-crates.mjs'), 'utf8');
    expect(lib).not.toMatch(/process\.exit\(/);
  });
});
