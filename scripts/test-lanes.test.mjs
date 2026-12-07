/**
 * ⛔ **How `cargo-test-parallel.mjs` fills its lanes** (the owner, 2026-11-03: *"optimize my
 * ci:local and ci:linux for speed without doing any sharding"*): every binary still runs, in one
 * invocation; only the order and the threads per lane change.
 */

import { describe, expect, it } from 'vitest';

import {
  coresToUse,
  HEAVY_AT_ONCE,
  isHeavy,
  longestFirst,
  nextToRun,
  ranOneTest,
  threadsPerBinary,
} from './lib/test-lanes.mjs';

describe('⛔ a test run alone ran, once, and passed', () => {
  it('holds for libtest’s one passing test', () => {
    expect(
      ranOneTest('running 1 test\ntest x ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored'),
    ).toBe(true);
  });

  it('⛔ fails when the name matched nothing (a renamed test would pass in silence)', () => {
    expect(ranOneTest('running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored')).toBe(
      false,
    );
  });

  it('⛔ fails when it failed, or when more than one ran', () => {
    expect(ranOneTest('test result: FAILED. 0 passed; 1 failed; 0 ignored')).toBe(false);
    expect(ranOneTest('test result: ok. 2 passed; 0 failed; 0 ignored')).toBe(false);
  });
});

describe('⛔ never more heavy binaries at once than the machine holds', () => {
  const heavy = (name) => name.startsWith('H');

  it('is two: each heavy one takes half the cores', () => {
    expect(HEAVY_AT_ONCE).toBe(2);
  });

  it('takes the next in order while a heavy slot is free', () => {
    expect(nextToRun(['H1', 'H2', 'l1'], heavy, 0)).toBe(0);
    expect(nextToRun(['H2', 'l1'], heavy, 1)).toBe(0);
  });

  it('⛔ passes a heavy one over for the next light one when two heavy ones run', () => {
    expect(nextToRun(['H3', 'H4', 'l1', 'l2'], heavy, 2)).toBe(2);
  });

  it('⛔ waits (−1) when only heavy ones are left and both slots are taken', () => {
    expect(nextToRun(['H3', 'H4'], heavy, 2)).toBe(-1);
  });

  it('answers −1 for an empty queue', () => {
    expect(nextToRun([], heavy, 0)).toBe(-1);
  });

  it('calls a binary heavy by its last run’s time, and an unknown one light', () => {
    const times = { slow: 445_000, middle: 30_000, quick: 200 };
    expect(isHeavy('slow', times)).toBe(true);
    expect(isHeavy('middle', times)).toBe(true);
    expect(isHeavy('quick', times)).toBe(false);
    expect(isHeavy('new', times)).toBe(false);
  });
});

describe('⛔ the threads a heavy binary may take', () => {
  it('is half the cores: two heavy binaries at once fill the machine, no more', () => {
    expect(threadsPerBinary(16)).toBe(8);
    expect(threadsPerBinary(32)).toBe(16);
    expect(threadsPerBinary(12)).toBe(6);
  });

  it('⛔ never under two, so a heavy binary still runs in parallel on a small machine', () => {
    expect(threadsPerBinary(2)).toBe(2);
    expect(threadsPerBinary(3)).toBe(2);
  });
});

describe('⛔ the cores a run may use', () => {
  it('takes the cores the leg states (a container quota no count inside can see)', () => {
    expect(coresToUse({ WAVELYNE_CI_CORES: '12' }, 32)).toBe(12);
  });

  it('else the cores the process may run on (its affinity), not the machine’s', () => {
    expect(coresToUse({}, 16)).toBe(16);
  });

  it('⛔ a stated count that is not a positive whole number is ignored', () => {
    expect(coresToUse({ WAVELYNE_CI_CORES: '0' }, 16)).toBe(16);
    expect(coresToUse({ WAVELYNE_CI_CORES: 'many' }, 16)).toBe(16);
    expect(coresToUse({ WAVELYNE_CI_CORES: '-4' }, 16)).toBe(16);
  });
});

describe('⛔ the longest binaries start first', () => {
  const times = { slow: 420_000, middle: 30_000, quick: 200 };

  it('orders by the last run’s time, longest first', () => {
    expect(longestFirst(['quick', 'slow', 'middle'], times)).toEqual(['slow', 'middle', 'quick']);
  });

  it('⛔ puts a binary with no recorded time first: it could be the longest', () => {
    expect(longestFirst(['quick', 'new', 'slow'], times)).toEqual(['new', 'slow', 'quick']);
  });

  it('keeps every binary, once, whatever the record holds', () => {
    const names = ['b', 'a', 'c', 'a2'];
    const ordered = longestFirst(names, { b: 5, gone: 9_999 });
    expect([...ordered].sort()).toEqual([...names].sort());
  });

  it('keeps cargo’s order between binaries that tie, so a run is repeatable', () => {
    expect(longestFirst(['x', 'y', 'z'], {})).toEqual(['x', 'y', 'z']);
    expect(longestFirst(['x', 'y', 'z'], { x: 1, y: 1, z: 1 })).toEqual(['x', 'y', 'z']);
  });
});
