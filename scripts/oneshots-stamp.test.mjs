/**
 * ⛔ **The one-shots are re-baked unless what is on disk is provably what this bake would make.**
 *
 * ▶ The owner, 2026-11-03: *"optimize my ci:local and ci:linux for speed"*. The bake renders 248
 * clips from Secretarium's engines on every run (1.6 min in `ci:local`, 5.5 in `ci:linux`), and
 * it is deterministic: each clip is a function of its instrument and the bake binary alone. So a
 * run whose bake binary and clips are byte-for-byte the ones the last bake recorded is skipped,
 * and anything else (a rebuilt binary, a clip missing, added, changed or truncated, no record)
 * bakes again from an empty folder.
 */

import { describe, expect, it } from 'vitest';

import { isCurrent, stampOf } from './lib/oneshots-stamp.mjs';

const clips = new Map([
  ['grand.wav', 'a1'],
  ['kick.wav', 'b2'],
]);

describe('⛔ the one-shots stamp', () => {
  it('holds when the bake binary and every clip are the recorded ones', () => {
    expect(isCurrent(stampOf('exe', clips), 'exe', new Map(clips))).toBe(true);
  });

  it('⛔ fails when the bake binary was rebuilt', () => {
    expect(isCurrent(stampOf('exe', clips), 'exe2', clips)).toBe(false);
  });

  it('⛔ fails when a clip changed, went missing or was added', () => {
    const stamp = stampOf('exe', clips);
    expect(isCurrent(stamp, 'exe', new Map([...clips, ['kick.wav', 'zz']]))).toBe(false);
    expect(isCurrent(stamp, 'exe', new Map([['grand.wav', 'a1']]))).toBe(false);
    expect(isCurrent(stamp, 'exe', new Map([...clips, ['tuba.wav', 'c3']]))).toBe(false);
  });

  it('⛔ fails with no record, a broken one, or one that names no clip', () => {
    expect(isCurrent(undefined, 'exe', clips)).toBe(false);
    expect(isCurrent({ exe: 'exe' }, 'exe', clips)).toBe(false);
    expect(isCurrent({ exe: 'exe', clips: [] }, 'exe', clips)).toBe(false);
    expect(isCurrent(stampOf('exe', new Map()), 'exe', new Map())).toBe(false);
  });

  it('round-trips through JSON, as it is kept', () => {
    const kept = JSON.parse(JSON.stringify(stampOf('exe', clips)));
    expect(isCurrent(kept, 'exe', clips)).toBe(true);
  });
});
