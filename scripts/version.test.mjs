/**
 * ⛔⛔ **THE COMPARISON THAT STOPS A RELEASE NOBODY IS EVER OFFERED.**
 *
 * ▶ `scripts/lib/version.mjs`' header has the why. These are the cases that
 * used to live only inside `release.yml`'s shell, where nothing could reach
 * them: a workflow step is not testable without pushing a tag, and a tag that
 * proves the check works is a tag that had to be wrong on purpose.
 */

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import {
  bundlesFor,
  hasPreRelease,
  isLadderVersion,
  readVersions,
  tagOf,
  versionOf,
  versionProblems,
} from './lib/version.mjs';

describe("versionOf — the merged ladder's tag scheme", () => {
  // ⛔ The scheme since the merge (owner, 2026-10-27, TASK-301 (a)): the fleet's
  // spelling. A tag is the version with a `v` in front, and nothing is translated.
  it('takes the v off a plain tag', () => {
    expect(versionOf('v0.7.0')).toBe('0.7.0');
    expect(versionOf('v2.2.0')).toBe('2.2.0');
  });

  it('takes the v off a beta and a release candidate, and changes nothing else', () => {
    expect(versionOf('v1.0.0-beta')).toBe('1.0.0-beta');
    expect(versionOf('v1.0.0-beta.2')).toBe('1.0.0-beta.2');
    expect(versionOf('v1.0.0-rc')).toBe('1.0.0-rc');
    expect(versionOf('v1.0.0-rc.10')).toBe('1.0.0-rc.10');
  });

  // ⚠ Only the FIRST character, and only when it is a `v`. A
  // `replace(/v/, '')` is the obvious wrong implementation.
  it('strips only the leading v', () => {
    expect(versionOf('1.0.0')).toBe('1.0.0');
  });

  /**
   * ⛔⛔ **The shelved spelling is no longer translated.** `v1.0.0RC` and
   * `v1.0.0-rc` meaning one version would be two tags for one release, the one
   * thing an updater cannot resolve. It falls through as written, and
   * `versionProblems` refuses it by name.
   */
  it('no longer translates the shelved b and RC markers', () => {
    expect(versionOf('v1.0.0RC')).toBe('1.0.0RC');
    expect(versionOf('v2.0.0b')).toBe('2.0.0b');
  });
});

describe('tagOf — the inverse', () => {
  it('names the tag a version belongs on', () => {
    expect(tagOf('0.7.0')).toBe('v0.7.0');
    expect(tagOf('1.0.0-beta.1')).toBe('v1.0.0-beta.1');
    expect(tagOf('1.0.0-rc')).toBe('v1.0.0-rc');
  });

  it('round-trips every tag the scheme defines', () => {
    for (const tag of [
      'v0.7.0',
      'v0.16.0',
      'v1.0.0-beta',
      'v1.0.0-beta.2',
      'v1.0.0-rc.1',
      'v2.2.0',
    ]) {
      expect(tagOf(versionOf(tag))).toBe(tag);
    }
  });
});

/**
 * ⚠ The ladder's one rule, asked of a version alone — `check-bundled-pins.mjs`
 * reads every plugin's version with it. It used to ask `versionProblems` with a
 * tag and two manifests made up for the purpose, which is the same answer by a
 * longer road.
 */
describe('isLadderVersion — the one rule, for a version on its own', () => {
  it('takes every rung the ladder writes', () => {
    for (const version of ['0.7.0', '0.16.0', '1.0.0-beta', '1.0.0-beta.2', '1.0.0-rc', '2.2.0']) {
      expect(isLadderVersion(version), version).toBe(true);
    }
  });

  it('⛔ refuses the shelved spelling, a tag, a leading zero, other suffixes and a non-string', () => {
    for (const version of [
      '1.0.0RC',
      '1.0.0b',
      'v1.0.0',
      '01.0.0',
      '1.0.0-alpha',
      '1.0.0-rc2',
      '',
    ]) {
      expect(isLadderVersion(version), version).toBe(false);
    }
    expect(isLadderVersion(undefined)).toBe(false);
    expect(isLadderVersion(100)).toBe(false);
  });

  it('agrees with versionProblems on every one of them', () => {
    for (const version of ['0.7.0', '1.0.0-rc', '1.0.0RC', 'v1.0.0', '1.0.0-alpha', '01.0.0']) {
      const viaProblems =
        versionProblems({ tag: tagOf(version), npm: version, cargo: version }).length === 0;
      expect(isLadderVersion(version), version).toBe(viaProblems);
    }
  });
});

describe('versionProblems', () => {
  it('is silent when the tag and both manifests agree', () => {
    expect(versionProblems({ tag: 'v0.7.0', npm: '0.7.0', cargo: '0.7.0' })).toEqual([]);
    expect(
      versionProblems({ tag: 'v1.0.0-beta.1', npm: '1.0.0-beta.1', cargo: '1.0.0-beta.1' }),
    ).toEqual([]);
    expect(versionProblems({ tag: 'v1.0.0-rc', npm: '1.0.0-rc', cargo: '1.0.0-rc' })).toEqual([]);
    expect(versionProblems({ tag: 'v2.2.0', npm: '2.2.0', cargo: '2.2.0' })).toEqual([]);
  });

  /**
   * ⛔⛔ **The shelved spelling, refused by name.** `v1.0.0RC` used to mean
   * `1.0.0-rc`. Accepting it now would give that version two tags, so the
   * refusal says which spelling the ladder uses instead.
   */
  it('refuses the shelved b and RC spellings and names the one to use', () => {
    const rc = versionProblems({ tag: 'v1.0.0RC2', npm: '1.0.0-rc.2', cargo: '1.0.0-rc.2' });
    expect(rc).toHaveLength(1);
    expect(rc[0]).toContain('v1.0.0-rc.2');
    const beta = versionProblems({ tag: 'v1.0.0b', npm: '1.0.0-beta', cargo: '1.0.0-beta' });
    expect(beta).toHaveLength(1);
    expect(beta[0]).toContain('v1.0.0-beta');
  });

  // ⛔ Semver and Cargo refuse a leading zero ("invalid leading zero"), so the
  // ladder does too, in every numeric field.
  it('refuses a leading zero in any number', () => {
    for (const tag of ['v01.0.0', 'v1.00.0', 'v1.0.01', 'v1.0.0-rc.01']) {
      const version = tag.slice(1);
      expect(versionProblems({ tag, npm: version, cargo: version })).toHaveLength(1);
    }
    expect(versionProblems({ tag: 'v1.0.0-rc.0', npm: '1.0.0-rc.0', cargo: '1.0.0-rc.0' })).toEqual(
      [],
    );
  });

  /**
   * ⛔⛔ **Every disagreement at once, the shelved spelling included.** A
   * shelved tag is refused, and the manifests are still compared against the
   * version it was meant to be, so one re-run fixes everything.
   */
  it('still compares both manifests when the tag is the shelved spelling', () => {
    const problems = versionProblems({ tag: 'v1.0.0RC', npm: '0.7.0', cargo: '0.6.0' });
    expect(problems).toHaveLength(3);
    expect(problems.join('\n')).toContain('package.json says 0.7.0');
    expect(problems.join('\n')).toContain('Cargo.toml says 0.6.0');
  });

  // ⚠ Semver would take `-alpha.1`, but the ladder has no rung that is one.
  it('refuses a pre-release that is not a beta or a release candidate', () => {
    const problems = versionProblems({
      tag: 'v1.0.0-alpha.1',
      npm: '1.0.0-alpha.1',
      cargo: '1.0.0-alpha.1',
    });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('v1.0.0-beta.1');
  });

  /**
   * ⛔⛔ **A tag that is not semver.** Cargo refuses it (verified 2026-09-16)
   * and the updater cannot compare it, so nobody is ever offered the update and
   * nothing reports a fault.
   */
  it('refuses a tag whose version would not be semver', () => {
    const problems = versionProblems({ tag: 'v1.0.0.1', npm: '1.0.0-rc', cargo: '1.0.0-rc' });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('the ladder cannot carry');
  });

  /**
   * ⛔⛔ **THE CASE THE WHOLE FILE EXISTS FOR.** A tag ahead of the workspace
   * publishes a flawless release that updates nobody.
   */
  it('catches a tag that is ahead of both manifests', () => {
    const problems = versionProblems({ tag: 'v1.0.0', npm: '0.5.5', cargo: '0.5.5' });
    expect(problems).toHaveLength(2);
    expect(problems.join('\n')).toContain('package.json says 0.5.5');
    expect(problems.join('\n')).toContain('Cargo.toml says 0.5.5');
  });

  /**
   * ⚠ **Every disagreement at once.** A release is expensive to re-run; being
   * told about `package.json` and only then about `Cargo.toml` is two failed
   * releases for one cause. ▶ This is the assertion that would catch a
   * refactor to early-return on the first problem.
   */
  it('reports both manifests rather than stopping at the first', () => {
    const problems = versionProblems({ tag: 'v2.0.0', npm: '1.0.0', cargo: '0.9.0' });
    expect(problems).toHaveLength(2);
  });

  it('catches one manifest drifting while the other is right', () => {
    const problems = versionProblems({ tag: 'v1.0.0', npm: '1.0.0', cargo: '0.5.5' });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('Cargo.toml says 0.5.5');
  });

  /**
   * ⛔ A tag without its `v` makes `versionOf` the identity function: every
   * comparison below it passes, and the manifest receives a version that is
   * really a tag.
   */
  it('refuses a tag that does not start with v', () => {
    const problems = versionProblems({ tag: '1.0.0', npm: '1.0.0', cargo: '1.0.0' });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('start with "v"');
  });

  it('says so when a manifest could not be read at all', () => {
    const problems = versionProblems({ tag: 'v1.0.0', npm: undefined, cargo: undefined });
    expect(problems).toHaveLength(2);
    expect(problems.join('\n')).toContain('package.json has no version');
    expect(problems.join('\n')).toContain('Cargo.toml has no [workspace.package] version');
  });

  // ⚠ "No tag" is not four problems about things that cannot be compared yet.
  it('stops at the missing tag rather than comparing against nothing', () => {
    expect(versionProblems({ tag: '', npm: '1.0.0', cargo: '1.0.0' })).toHaveLength(1);
    expect(versionProblems({ tag: undefined, npm: '1.0.0', cargo: '1.0.0' })).toHaveLength(1);
  });
});

/**
 * ⛔⛔ **THE PUBLISH HINT DECIDES ON THE VERSION, BY SEMVER'S HYPHEN.**
 *
 * ▶ Review, 2026-10-28. `release.yml`'s last step tells a person whether to
 * publish a draft as a pre-release or as the latest. It matched the shelved
 * spelling (`*RC`, `*b`) on the tag, so `v1.0.0-rc.1` fell through to
 * *"--latest"*, and an RC published that way is what every installed stable
 * updater is offered. It now reads the version the `version` job validated, and
 * a ladder version carries a hyphen exactly when it is a pre-release.
 */
describe('release.yml — the publish hint', () => {
  const workflow = readFileSync(
    join(dirname(fileURLToPath(import.meta.url)), '..', '.github', 'workflows', 'release.yml'),
    'utf8',
  );
  const step = workflow.split('- name: What is left for a human')[1] ?? '';

  it('reads the validated version, not the tag', () => {
    expect(step).toContain('VERSION: ${{ needs.version.outputs.version }}');
    expect(step).toMatch(/case "\$VERSION" in\s+\*-\*\)/);
  });

  it('keeps no pattern of the shelved spelling', () => {
    expect(step).not.toMatch(/\*RC|\*b\|/);
  });

  it('agrees with hasPreRelease over the ladder', () => {
    for (const tag of ['v1.0.0-beta', 'v1.0.0-beta.2', 'v1.0.0-rc.1']) {
      expect(hasPreRelease(versionOf(tag))).toBe(true);
    }
    for (const tag of ['v0.7.0', 'v1.0.0', 'v2.2.0'])
      expect(hasPreRelease(versionOf(tag))).toBe(false);
  });
});

/**
 * ⛔⛔ **WHICH INSTALLERS A RELEASE BUILD ASKS FOR, FROM THE VERSION.**
 *
 * ▶ Review, 2026-09-24 (CRH4). Tauri refuses an MSI for a non-numeric
 * pre-release, and `msi` is FIRST in `bundle.targets`, so CI's `release` job —
 * a plain `npm run tauri:build` — aborted at `1.0.0-rc` before NSIS was even
 * attempted. ⚠ And `release-local.mjs`'s header promised *"MSI returns by
 * itself at 1.0.0 final"* over an overlay that pinned `["nsis"]` for every
 * version, so the promise was false: the final would have shipped NSIS only.
 */
describe('bundlesFor — the installers a build asks for', () => {
  const CONFIGURED = ['msi', 'nsis', 'dmg', 'appimage', 'deb'];

  it('knows which versions carry a pre-release suffix', () => {
    for (const version of ['1.0.0-rc', '1.0.0-rc.2', '1.0.0-beta.1']) {
      expect(hasPreRelease(version), version).toBe(true);
    }
    expect(hasPreRelease('1.0.0')).toBe(false);
    // ⚠ Build metadata is not a pre-release: `+` is not `-`.
    expect(hasPreRelease('1.0.0+build.7')).toBe(false);
  });

  it('⛔⛔ builds NSIS alone on Windows while the version has a suffix', () => {
    for (const version of ['1.0.0-rc', '1.0.0-rc.2', '1.0.0-beta.1']) {
      expect(bundlesFor({ version, platform: 'win32', configured: CONFIGURED }), version).toEqual([
        'nsis',
      ]);
    }
  });

  it('⛔⛔ brings the MSI back at the final, as the release header promises', () => {
    expect(bundlesFor({ version: '1.0.0', platform: 'win32', configured: CONFIGURED })).toEqual([
      'msi',
      'nsis',
    ]);
  });

  it("builds each other platform's own configured installers, untouched by the suffix", () => {
    expect(bundlesFor({ version: '1.0.0-rc', platform: 'linux', configured: CONFIGURED })).toEqual([
      'appimage',
      'deb',
    ]);
    expect(bundlesFor({ version: '1.0.0-rc', platform: 'darwin', configured: CONFIGURED })).toEqual(
      ['dmg'],
    );
  });

  it('⛔ refuses a build that would bundle nothing, rather than succeeding at it', () => {
    expect(() =>
      bundlesFor({ version: '1.0.0-rc', platform: 'win32', configured: ['msi'] }),
    ).toThrow(/nothing/i);
    expect(() =>
      bundlesFor({ version: '1.0.0', platform: 'sunos', configured: CONFIGURED }),
    ).toThrow();
  });
});

/**
 * ⛔ **`readVersions` reads `[workspace.package]`, as its own header says.**
 *
 * ▶ Review, 2026-09-24 (CRH19). It took the first `^version =` ANYWHERE in
 * `Cargo.toml`. Today the workspace table happens to be the first to carry one;
 * a `[package]` table added above it would silently become "the version", and
 * every release check would compare against a crate that is not the binary.
 */
describe('readVersions — the workspace version, not the first one', () => {
  function workspace(cargoToml) {
    const root = mkdtempSync(join(tmpdir(), 'wavelyne-version-'));
    writeFileSync(join(root, 'package.json'), JSON.stringify({ version: '1.0.0-rc' }));
    writeFileSync(join(root, 'Cargo.toml'), cargoToml);
    try {
      return readVersions(root);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  }

  it('reads the version under [workspace.package] (the control)', () => {
    expect(workspace('[workspace]\n\n[workspace.package]\nversion = "1.0.0-rc"\n').cargo).toBe(
      '1.0.0-rc',
    );
  });

  it('⛔⛔ ignores a version in a table above it', () => {
    const toml = [
      '[package]',
      'name = "something-else"',
      'version = "0.0.9"',
      '',
      '[workspace.package]',
      'edition = "2024"',
      'version = "1.0.0-rc"',
      '',
      '[workspace.dependencies]',
      'serde = { version = "1" }',
    ].join('\n');
    expect(workspace(toml).cargo).toBe('1.0.0-rc');
  });

  it('⛔ ignores a version in a table below it when the workspace has none', () => {
    const toml = '[workspace.package]\nedition = "2024"\n\n[profile.dev]\nversion = "9.9.9"\n';
    expect(workspace(toml).cargo).toBeUndefined();
  });
});
