/**
 * ⛔⛔ **THE COMPARISON THAT STOPS A RELEASE NOBODY IS EVER OFFERED.**
 *
 * ▶ `scripts/lib/version.mjs`' header has the why. These are the cases that
 * used to live only inside `release.yml`'s shell, where nothing could reach
 * them: a workflow step is not testable without pushing a tag, and a tag that
 * proves the check works is a tag that had to be wrong on purpose.
 */

import { describe, expect, it } from 'vitest';

import { tagOf, versionOf, versionProblems } from './lib/version.mjs';

describe("versionOf — the owner's tag scheme", () => {
  // ⛔ The scheme, 2026-09-16: `v2.0.0b` and `v2.0.0RC` for a full version,
  // plain `vX.Y.Z` for everything else. See lib/version.mjs' header table.
  it('translates a beta tag into a semver pre-release', () => {
    expect(versionOf('v2.0.0b')).toBe('2.0.0-b');
  });

  it('translates a release-candidate tag into a semver pre-release', () => {
    expect(versionOf('v2.0.0RC')).toBe('2.0.0-rc');
  });

  /**
   * ⛔⛔ **THE RC CYCLE REPEATS — TASK-151 says so explicitly.** The number
   * becomes its OWN numeric field, `-rc.2` and not `-rc2`.
   */
  it('gives a repeated beta or RC its own numeric field', () => {
    expect(versionOf('v1.0.0b2')).toBe('1.0.0-b.2');
    expect(versionOf('v1.0.0RC2')).toBe('1.0.0-rc.2');
  });

  it('leaves a plain version alone but for its v', () => {
    expect(versionOf('v2.2.0')).toBe('2.2.0');
    expect(versionOf('v0.4.0')).toBe('0.4.0');
  });

  // ⚠ Only the FIRST character, and only when it is a `v` — a
  // `replace(/v/, '')` is the obvious wrong implementation.
  it('strips only the leading v', () => {
    expect(versionOf('1.0.0')).toBe('1.0.0');
  });

  /**
   * ⛔⛔ **`rc` IS NOT THE SCHEME AND MUST NOT QUIETLY BECOME IT.** Two tags
   * meaning one version is the single thing an updater cannot resolve, so the
   * wrong case falls through untranslated — and `versionProblems` then refuses
   * it for not being semver, loudly, rather than here, silently.
   */
  it('does not translate the wrong case', () => {
    expect(versionOf('v1.0.0rc')).toBe('1.0.0rc');
    expect(versionOf('v1.0.0B')).toBe('1.0.0B');
  });
});

describe('tagOf — the inverse', () => {
  it('names the tag a pre-release version belongs on', () => {
    expect(tagOf('2.0.0-b')).toBe('v2.0.0b');
    expect(tagOf('2.0.0-rc')).toBe('v2.0.0RC');
    expect(tagOf('1.0.0-rc.2')).toBe('v1.0.0RC2');
    expect(tagOf('2.2.0')).toBe('v2.2.0');
  });

  // ⚠ A version the scheme has no spelling for comes back as a plain tag
  // rather than being mangled into one that means something else.
  it('leaves a version the scheme cannot spell as a plain tag', () => {
    expect(tagOf('1.0.0-alpha.1')).toBe('v1.0.0-alpha.1');
  });

  it('round-trips every tag the scheme defines', () => {
    for (const tag of ['v2.0.0b', 'v2.0.0RC', 'v1.0.0b2', 'v1.0.0RC2', 'v2.2.0']) {
      expect(tagOf(versionOf(tag))).toBe(tag);
    }
  });
});

describe('versionProblems', () => {
  it('is silent when the tag and both manifests agree', () => {
    expect(versionProblems({ tag: 'v1.0.0RC', npm: '1.0.0-rc', cargo: '1.0.0-rc' })).toEqual([]);
    expect(versionProblems({ tag: 'v2.2.0', npm: '2.2.0', cargo: '2.2.0' })).toEqual([]);
  });

  /**
   * ⛔⛔ **THE CASE lib/version.mjs WAS WRITTEN FOR.** `v1.0.0rc` is not the
   * scheme. Left alone it becomes the literal version `1.0.0rc`, which Cargo
   * refuses (verified 2026-09-16) and the updater cannot compare — so nobody is
   * ever offered the update and nothing reports a fault.
   */
  it('refuses a tag whose version would not be semver', () => {
    const problems = versionProblems({ tag: 'v1.0.0rc', npm: '1.0.0-rc', cargo: '1.0.0-rc' });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('is not semver');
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
