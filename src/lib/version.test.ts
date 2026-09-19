/**
 * ⛔⛔ **THE TWO COPIES OF THE TAG SCHEME AGREE, OR THIS FAILS.**
 *
 * ▶ `scripts/lib/version.mjs` decides which tag a release is cut under.
 * `src/lib/version.ts` decides what the titlebar prints. They are the same
 * decision in two places because one runs in Node at build time and the other
 * runs inside the bundle — and a second copy is only tolerable with a gate
 * across it.
 *
 * ⚠ This imports the **real** `.mjs`, not a transcription of it. A test that
 * re-typed the expected answers would pass while the two implementations
 * disagreed, which is the failure it exists to prevent.
 */

import { describe, expect, it } from 'vitest';

import { tagOf as tagOfMjs, versionOf } from '../../scripts/lib/version.mjs';

import { tagOf } from './version';

/** Every shape the owner's scheme defines, plus the ones it deliberately does not. */
const VERSIONS = [
  '1.0.0-rc',
  '1.0.0-rc.2',
  '1.0.0-rc.10',
  '2.0.0-b',
  '2.0.0-b.3',
  '2.2.0',
  '0.5.5',
  '10.20.30',
  // ⚠ Outside the scheme on purpose — both sides must fall back the same way.
  '1.0.0-alpha.1',
  '1.0.0-rc.beta',
];

describe('the tag scheme, across both implementations', () => {
  it.each(VERSIONS)('%s spells the same tag in the bundle and in the build', (version) => {
    expect(tagOf(version)).toBe(tagOfMjs(version));
  });

  // ⛔ The pairs the owner actually named, asserted as literals so a change to
  // BOTH implementations still has to be deliberate.
  it('spells the owner’s scheme', () => {
    expect(tagOf('1.0.0-rc')).toBe('v1.0.0RC');
    expect(tagOf('2.0.0-b')).toBe('v2.0.0b');
    expect(tagOf('1.0.0-rc.2')).toBe('v1.0.0RC2');
    expect(tagOf('2.2.0')).toBe('v2.2.0');
  });

  /**
   * ⛔⛔ **ROUND-TRIP, WHICH IS THE PROPERTY THAT ACTUALLY MATTERS.** The tag
   * the titlebar shows must be the tag the release is cut under, or a producer
   * reads a version that names no release.
   */
  it.each(VERSIONS)('%s survives a round trip through the build-time half', (version) => {
    expect(versionOf(tagOf(version))).toBe(version);
  });

  // ⚠ A version the scheme cannot spell is passed through, not mangled.
  it('leaves an unspellable version alone', () => {
    expect(tagOf('1.0.0-alpha.1')).toBe('v1.0.0-alpha.1');
  });
});
