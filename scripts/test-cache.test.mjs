/**
 * ⛔⛔ **The golden binaries' cache never makes a red green** (TASK-400C; the owner, 2026-11-04:
 * both CI speed-ups). A listed binary is served from its last passing run only when its
 * executable, every golden and the platform are that run's to the byte; a change to any of them
 * runs it, a failure takes its stamp away, and a binary off the list is never served.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import {
  CACHEABLE,
  cacheable,
  cachedPass,
  cacheOn,
  keyOf,
  mathLibraryCandidates,
  nextStamps,
  platformKey,
} from './lib/test-cache.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const FACTORY = 'the_factory_sounds_the_same';
const GOLDEN = 'crates/wavelyne-dsp/tests/the_factory_sounds_the_same/x86_64-windows.txt';
const PLATFORM = platformKey({
  platform: 'win32',
  arch: 'x64',
  release: '10.0.26300',
  mathLibrary: 'ucrt1',
});

const key = (exe = 'exe1', goldens = new Map([[GOLDEN, 'g1']]), platform = PLATFORM) =>
  keyOf(exe, goldens, platform);

/** The stamps after one passing run of the factory binary. */
const greenOnce = () => nextStamps(undefined, [{ name: FACTORY, key: key(), passed: true }]);

describe('⛔ a golden binary is served from the cache only when nothing it reads has moved', () => {
  it('holds for the same binary, the same goldens and the same platform', () => {
    expect(cachedPass(greenOnce(), FACTORY, key())).toBe(true);
  });

  it('⛔ a changed binary misses', () => {
    expect(cachedPass(greenOnce(), FACTORY, key('exe2'))).toBe(false);
  });

  it('⛔ a changed golden misses', () => {
    expect(cachedPass(greenOnce(), FACTORY, key('exe1', new Map([[GOLDEN, 'g2']])))).toBe(false);
  });

  it('⛔ a golden added, gone or no longer there misses', () => {
    const stamps = greenOnce();
    const added = new Map([
      [GOLDEN, 'g1'],
      ['crates/wavelyne-dsp/tests/the_factory_sounds_the_same/x86_64-linux.txt', 'l1'],
    ]);
    expect(cachedPass(stamps, FACTORY, key('exe1', added))).toBe(false);
    expect(cachedPass(stamps, FACTORY, key('exe1', new Map()))).toBe(false);
    expect(cachedPass(stamps, FACTORY, key('exe1', new Map([[GOLDEN, null]])))).toBe(false);
  });

  it('⛔ another platform, or another maths library under the same one, misses', () => {
    const stamps = greenOnce();
    const linux = platformKey({ platform: 'linux', arch: 'x64', release: '6.6', mathLibrary: 'm' });
    const updated = platformKey({
      platform: 'win32',
      arch: 'x64',
      release: '10.0.26300',
      mathLibrary: 'ucrt2',
    });
    expect(cachedPass(stamps, FACTORY, key('exe1', undefined, linux))).toBe(false);
    expect(cachedPass(stamps, FACTORY, key('exe1', undefined, updated))).toBe(false);
  });

  it('⛔ no stamp, a broken one, or one for another binary misses', () => {
    expect(cachedPass(undefined, FACTORY, key())).toBe(false);
    expect(cachedPass([], FACTORY, key())).toBe(false);
    expect(cachedPass({ [FACTORY]: { exe: 'exe1' } }, FACTORY, key())).toBe(false);
    expect(cachedPass({ [FACTORY]: { ...key(), exe: '' } }, FACTORY, { ...key(), exe: '' })).toBe(
      false,
    );
    expect(cachedPass(greenOnce(), 'golden_scales', key())).toBe(false);
  });

  it('round-trips through JSON, as it is kept', () => {
    const kept = JSON.parse(JSON.stringify(greenOnce()));
    expect(cachedPass(kept, FACTORY, key())).toBe(true);
  });
});

describe('⛔⛔ only a passing run writes a stamp', () => {
  it('⛔ a failed run writes no stamp', () => {
    const stamps = nextStamps(undefined, [{ name: FACTORY, key: key(), passed: false }]);
    expect(stamps).toEqual({});
    expect(cachedPass(stamps, FACTORY, key())).toBe(false);
  });

  it('⛔ a failed run takes away the stamp a green one left', () => {
    const red = nextStamps(greenOnce(), [{ name: FACTORY, key: key('exe2'), passed: false }]);
    expect(red[FACTORY]).toBeUndefined();
    // ⚠ Even with the old binary back: the next run runs it.
    expect(cachedPass(red, FACTORY, key())).toBe(false);
  });

  it('a binary served from the cache keeps its stamp; a new pass replaces it', () => {
    expect(nextStamps(greenOnce(), [])).toEqual(greenOnce());
    const again = nextStamps(greenOnce(), [{ name: FACTORY, key: key('exe2'), passed: true }]);
    expect(cachedPass(again, FACTORY, key('exe2'))).toBe(true);
    expect(cachedPass(again, FACTORY, key())).toBe(false);
  });
});

describe('⛔⛔ a binary off the list is never cached', () => {
  it('is never served, whatever its stamp says', () => {
    expect(cacheable('the_amps_measured', {})).toBeUndefined();
    expect(cacheable('golden_plans', {})).toBeUndefined();
    expect(cacheable('wavelyne_app', {})).toBeUndefined();
  });

  it('is never stamped, and a stamp it had is dropped', () => {
    const stamps = nextStamps({ the_amps_measured: key() }, [
      { name: 'wavelyne_app', key: key(), passed: true },
    ]);
    expect(stamps).toEqual({});
  });

  it('⛔ re-recording runs it: the variable that blesses or updates its goldens set', () => {
    expect(cacheable(FACTORY, {})).toBeDefined();
    expect(cacheable(FACTORY, { WAVELYNE_BLESS_FACTORY_SOUNDS: '1' })).toBeUndefined();
    expect(cacheable('golden_lyrics', { UPDATE_GOLDENS: '1' })).toBeUndefined();
  });

  it('⛔ WAVELYNE_TEST_CACHE=off runs every one', () => {
    for (const off of ['0', 'off', 'OFF', 'false', 'no']) {
      expect(cacheOn({ WAVELYNE_TEST_CACHE: off })).toBe(false);
      expect(cacheable(FACTORY, { WAVELYNE_TEST_CACHE: off })).toBeUndefined();
    }
    expect(cacheOn({})).toBe(true);
    expect(cacheOn({ WAVELYNE_TEST_CACHE: '1' })).toBe(true);
  });
});

describe('⛔ the list is what it says it is', () => {
  /** A test file's source, by its binary's name (`crates/*\/tests/<name>.rs`). */
  const source = (binary) => {
    for (const crate of ['wavelyne-dsp', 'wavelyne-score', 'wavelyne-audio', 'wavelyne-app']) {
      try {
        return readFileSync(join(ROOT, 'crates', crate, 'tests', `${binary}.rs`), 'utf8');
      } catch {
        // the next crate
      }
    }
    throw new Error(`⛔ no crates/*/tests/${binary}.rs: renamed?`);
  };

  it('⛔ every listed binary is a test file in the tree, and every golden is there', () => {
    for (const { binary, goldens } of CACHEABLE) {
      expect(source(binary).length, binary).toBeGreaterThan(0);
      for (const golden of goldens) {
        expect(existsSync(join(ROOT, golden)), golden).toBe(true);
      }
    }
  });

  it('⛔ no listed binary reads a clock: a wall-clock bound is a fact about the machine', () => {
    for (const { binary } of CACHEABLE) {
      expect(source(binary), binary).not.toMatch(/\bInstant\b|SystemTime|elapsed\(\)/);
    }
  });

  it('⛔ every variable a listed binary reads is one that runs it', () => {
    for (const { binary, bypass } of CACHEABLE) {
      const read = [...source(binary).matchAll(/env::var(?:_os)?\(\s*"([A-Z_]+)"\s*\)/g)].map(
        (m) => m[1],
      );
      // A `const NAME: &str = "VAR"` read through `env::var_os(NAME)`.
      const named = [...source(binary).matchAll(/const [A-Z_]+: &str = "([A-Z_]+)";/g)].map(
        (m) => m[1],
      );
      for (const variable of [...read, ...named.filter((v) => v.startsWith('WAVELYNE_'))]) {
        expect(bypass, `${binary} reads ${variable}`).toContain(variable);
      }
    }
  });

  it('the maths library is looked for where each platform keeps it', () => {
    expect(mathLibraryCandidates('win32', { SystemRoot: 'C:\\Windows' })).toEqual([
      'C:\\Windows\\System32\\ucrtbase.dll',
    ]);
    expect(mathLibraryCandidates('linux', {})).toContain('/lib/x86_64-linux-gnu/libm.so.6');
    expect(mathLibraryCandidates('darwin', {})).toEqual([]);
  });
});
