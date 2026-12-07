/**
 * ⛔ **GitHub's Rust-test shards** (the owner, 2026-12-07: *"split the Rust tests across parallel
 * jobs so each system finishes inside 90 minutes"*). Each shard builds and runs only its share, and
 * the shards together run every test binary the workspace has, exactly once, but for the split
 * tests every shard runs (each checking its own part, `WAVELYNE_TEST_SHARD`). Locally nothing
 * changes: with no shard set, `cargo-test-parallel.mjs` builds and runs everything, as ever.
 */

import { describe, expect, it } from 'vitest';

import {
  cargoSelections,
  parseShard,
  planShard,
  SPLIT_TESTS,
  testTargets,
} from './lib/test-shards.mjs';

/** A small workspace, as `cargo metadata --no-deps` describes one. */
function metadata() {
  const target = (kind, name, test = true) => ({ kind: [kind], name, test });
  return {
    workspace_members: ['a-id', 'b-id', 'c-id', 'dsp-id', 'heavy-id'],
    packages: [
      {
        id: 'a-id',
        name: 'a',
        targets: [target('lib', 'a'), target('test', 'a_one'), target('test', 'a_two')],
      },
      {
        id: 'b-id',
        name: 'b',
        targets: [target('bin', 'b'), target('test', 'b_one'), target('example', 'b_ex', false)],
      },
      { id: 'c-id', name: 'c', targets: [target('lib', 'c'), target('bench', 'c_bench', false)] },
      {
        id: 'dsp-id',
        name: 'wavelyne-dsp',
        targets: [
          target('lib', 'wavelyne_dsp'),
          target('test', 'the_preset_gate'),
          target('test', 'dsp_one'),
        ],
      },
      {
        id: 'heavy-id',
        name: 'heavy',
        targets: [
          target('lib', 'heavy'),
          ...Array.from({ length: 6 }, (_, i) => target('test', `h${i}`)),
        ],
      },
      { id: 'outside-id', name: 'outside', targets: [target('lib', 'outside')] },
    ],
  };
}

const SECONDS = {
  'heavy:h0': 900,
  'heavy:h1': 800,
  'heavy:h2': 700,
  'heavy:h3': 600,
  'a:a_one': 300,
};

const key = (t) => `${t.package}:${t.name}`;

describe('⛔ the shard a job is, read from WAVELYNE_TEST_SHARD', () => {
  it('reads i/n, 1-based', () => {
    expect(parseShard('2/4')).toEqual({ index: 2, count: 4 });
    expect(parseShard(' 1/1 ')).toEqual({ index: 1, count: 1 });
  });

  it('is no shard at all when it is not set: every local run builds and runs everything', () => {
    expect(parseShard(undefined)).toBeUndefined();
    expect(parseShard('')).toBeUndefined();
  });

  it('⛔ refuses anything else, so a typo never becomes a shard that ran nothing', () => {
    for (const bad of ['0/4', '5/4', '1/0', '1', 'a/b', '1/4/2', '-1/4', '1.5/4']) {
      expect(() => parseShard(bad), bad).toThrow();
    }
  });
});

describe('⛔ the test targets are the ones `cargo test` runs by default', () => {
  it('takes every workspace target cargo tests, and nothing it only builds', () => {
    expect(testTargets(metadata()).map(key)).toEqual([
      'a:a',
      'a:a_one',
      'a:a_two',
      'b:b',
      'b:b_one',
      'c:c',
      'wavelyne-dsp:wavelyne_dsp',
      'wavelyne-dsp:the_preset_gate',
      'wavelyne-dsp:dsp_one',
      'heavy:heavy',
      ...Array.from({ length: 6 }, (_, i) => `heavy:h${i}`),
    ]);
  });
});

describe('⛔⛔ the shards together run every test binary, exactly once', () => {
  const targets = testTargets(metadata());
  const split = new Set(SPLIT_TESTS.map((t) => `${t.package}:${t.name}`));

  for (const count of [1, 2, 3, 4, 6]) {
    it(`over ${count} shard(s)`, () => {
      expect(targets.length, 'no targets: the check would pass empty').toBe(16);
      const runs = new Map();
      for (let index = 1; index <= count; index += 1) {
        for (const t of planShard(targets, { index, count }, SECONDS).targets) {
          runs.set(key(t), (runs.get(key(t)) ?? 0) + 1);
        }
      }
      for (const t of targets) {
        const expected = split.has(key(t)) ? count : 1;
        expect(runs.get(key(t)), `${key(t)} over ${count}`).toBe(expected);
      }
      expect([...runs.keys()].sort()).toEqual(targets.map(key).sort());
    });
  }

  it('is the same plan every time, so every job of one run agrees', () => {
    const one = planShard(targets, { index: 2, count: 4 }, SECONDS);
    const two = planShard(targets, { index: 2, count: 4 }, SECONDS);
    expect(two).toEqual(one);
  });
});

describe('⛔ the shards are balanced, a heavy package split by its tests', () => {
  it('spreads the heavy package’s long tests over the shards rather than one', () => {
    const targets = testTargets(metadata());
    const holding = [1, 2, 3, 4].map(
      (index) =>
        planShard(targets, { index, count: 4 }, SECONDS).targets.filter((t) =>
          ['h0', 'h1', 'h2', 'h3'].includes(t.name),
        ).length,
    );
    expect(holding).toEqual([1, 1, 1, 1]);
  });

  it('keeps a light package whole, so its library is built in one shard', () => {
    const targets = testTargets(metadata());
    const holdingA = [1, 2, 3, 4].filter((index) =>
      planShard(targets, { index, count: 4 }, SECONDS).targets.some((t) => t.package === 'a'),
    );
    expect(holdingA).toHaveLength(1);
  });
});

describe('⛔ what each shard asks cargo to build', () => {
  it('names a whole package once, with -p', () => {
    const plan = { targets: [], whole: ['a', 'b'], parts: new Map() };
    expect(cargoSelections(plan)).toEqual([['-p', 'a', '-p', 'b']]);
  });

  it('names a package’s share by its targets, each by its kind', () => {
    const plan = {
      targets: [],
      whole: [],
      parts: new Map([
        [
          'heavy',
          [
            { kind: 'lib', name: 'heavy' },
            { kind: 'bin', name: 'tool' },
            { kind: 'test', name: 'h0' },
          ],
        ],
      ]),
    };
    expect(cargoSelections(plan)).toEqual([
      ['-p', 'heavy', '--lib', '--bin', 'tool', '--test', 'h0'],
    ]);
  });

  it('⛔ builds the split test in every shard, and asks for no package twice', () => {
    const targets = testTargets(metadata());
    for (let index = 1; index <= 3; index += 1) {
      const plan = planShard(targets, { index, count: 3 }, SECONDS);
      const selections = cargoSelections(plan);
      const whole = plan.whole.includes('wavelyne-dsp');
      const part = selections.some(
        (args) => args[1] === 'wavelyne-dsp' && args.join(' ').includes('--test the_preset_gate'),
      );
      expect(whole || part, `shard ${index}`).toBe(true);
      const named = selections.flatMap((args) => args.filter((_, at) => args[at - 1] === '-p'));
      expect(new Set(named).size, `shard ${index}: ${named.join(', ')}`).toBe(named.length);
    }
  });
});
