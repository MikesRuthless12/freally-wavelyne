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
const MANIFEST = readFileSync(join(ROOT, 'Cargo.toml'), 'utf8');

/** `name`'s line in the manifest, with its tag swapped for `tag`. */
const retagged = (name, tag) =>
  MANIFEST.replace(new RegExp(`^(${name} = \\{[^\\n]*\\btag = ")[^"]+`, 'm'), `$1${tag}`);

describe('the shared crates in Cargo.toml', () => {
  it('⛔⛔ every git dependency on Freally MIDI Master names the same tag', () => {
    const crates = sharedCrates(MANIFEST);
    expect(crates, 'a dependency on the repository is in a shape the reader skips').toBeDefined();
    // ⚠ `freally-drag` since TASK-367: the OS drag source a track, several or
    // the whole arrangement leaves the window by. One more line on the same
    // tag, fetched from the same checkout as the other four.
    expect(crates?.map((crate) => crate.name)).toEqual(
      expect.arrayContaining([
        'freally-extract',
        'engine',
        'freally-library',
        'synth',
        'freally-drag',
      ]),
    );
    const tags = new Set(crates?.map((crate) => crate.tag));
    expect([...tags], crates?.map(({ name, tag }) => `${name} = ${tag}`).join(', ')).toHaveLength(
      1,
    );
    expect([...tags][0]).toMatch(/^shared-v\d+$/);
    expect(new Set(crates?.map((crate) => crate.git)).size).toBe(1);
  });

  it('⛔ is the URL and tag the host checks out', () => {
    const [first] = sharedCrates(MANIFEST) ?? [];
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

  it('⛔ a manifest with no shared crate at all', () => {
    expect(sharedPin('[workspace]\nmembers = []\n')).toHaveProperty('problem');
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
