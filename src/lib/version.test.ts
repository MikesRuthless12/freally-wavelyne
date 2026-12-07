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

/** Every shape the merged ladder defines. */
const VERSIONS = [
  '0.7.0',
  '0.16.0',
  '1.0.0-beta',
  '1.0.0-beta.2',
  '1.0.0-rc',
  '1.0.0-rc.10',
  '2.2.0',
];

describe('the tag scheme, across both implementations', () => {
  it.each(VERSIONS)('%s spells the same tag in the bundle and in the build', (version) => {
    expect(tagOf(version)).toBe(tagOfMjs(version));
  });

  // ⛔ The pairs the ladder actually uses (the fleet's spelling, since the
  // merge), asserted as literals so a change to BOTH implementations still
  // has to be deliberate.
  it('spells the merged ladder', () => {
    expect(tagOf('0.7.0')).toBe('v0.7.0');
    expect(tagOf('1.0.0-beta.1')).toBe('v1.0.0-beta.1');
    expect(tagOf('1.0.0-rc')).toBe('v1.0.0-rc');
    expect(tagOf('1.0.0-rc.2')).toBe('v1.0.0-rc.2');
  });

  /**
   * ⛔⛔ **ROUND-TRIP, WHICH IS THE PROPERTY THAT ACTUALLY MATTERS.** The tag
   * the titlebar shows must be the tag the release is cut under, or a producer
   * reads a version that names no release.
   */
  it.each(VERSIONS)('%s survives a round trip through the build-time half', (version) => {
    expect(versionOf(tagOf(version))).toBe(version);
  });
});
