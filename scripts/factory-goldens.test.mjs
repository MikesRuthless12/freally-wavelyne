/**
 * ⛔⛔ **A PLATFORM WITH NO FACTORY GOLDENS REPORTS THE TEST IGNORED, NEVER `ok`.**
 *
 * ▶ Code review, 2026-10-28: `the_factory_sounds_the_same.rs` found no goldens
 * file on Linux and macOS, `println!`ed "SKIPPED" and returned. libtest keeps
 * a passing test's stdout to itself, so `cargo test` showed a plain `ok`: a
 * silent pass on every platform but one, which the fleet's rule forbids.
 *
 * ▶ So the test carries `#[cfg_attr(not(<the recorded platforms>), ignore =
 * "…")]`, and `cargo test` says *ignored* and why. ⚠ That list and the goldens
 * folder are two places saying one thing: this holds them equal, so a platform
 * recorded and not listed (still ignored, checked by nothing) or listed and
 * not recorded (failing on a missing file) fails here, on every platform.
 *
 * ⚠ Text, not cargo: the attribute is what decides, and a Windows run cannot
 * compile it for Linux to look.
 */

import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const TESTS = join(ROOT, 'crates', 'wavelyne-dsp', 'tests');
const SOURCE = readFileSync(join(TESTS, 'the_factory_sounds_the_same.rs'), 'utf8');

/** `<arch>-<os>`, as `platform()` names a goldens file. */
const RECORDED = readdirSync(join(TESTS, 'the_factory_sounds_the_same'))
  .filter((name) => name.endsWith('.txt'))
  .map((name) => name.slice(0, -'.txt'.length))
  .sort();

const FN = SOURCE.indexOf('fn every_factory_sound_renders_the_samples_it_did_before_the_move(');
const TEST_AT = FN === -1 ? -1 : SOURCE.lastIndexOf('#[test]', FN);
/** The attributes stacked on the test function, from its `#[test]` down. */
const ATTRIBUTES = TEST_AT === -1 ? '' : SOURCE.slice(TEST_AT, FN);

/** `#[cfg_attr(not(…), ignore = "…")]`: the condition and the reason. */
const IGNORE =
  /#\[cfg_attr\(\s*not\(([\s\S]*)\),\s*ignore\s*=\s*"((?:[^"\\]|\\[\s\S])*)"\s*,?\s*\)\]/.exec(
    ATTRIBUTES,
  );

describe('⛔⛔ the factory goldens test, on a platform with none recorded', () => {
  it('has goldens recorded somewhere (the control)', () => {
    expect(RECORDED).toContain('x86_64-windows');
  });

  it('⛔⛔ is ignored, with why, on every platform but the recorded ones', () => {
    expect(ATTRIBUTES, 'the #[test] is not where it was').toMatch(/^#\[test\]/);
    // ⚠ Another function's `#[test]` would carry that function's body with it.
    expect(ATTRIBUTES).not.toMatch(/\bfn\b|\{/);
    expect(IGNORE, 'no `#[cfg_attr(not(…), ignore = "…")]` on the test').not.toBeNull();
    const platforms = [
      ...(IGNORE?.[1] ?? '').matchAll(
        /all\(\s*target_os\s*=\s*"([^"]+)"\s*,\s*target_arch\s*=\s*"([^"]+)"\s*\)/g,
      ),
    ]
      .map(([, os, arch]) => `${arch}-${os}`)
      .sort();
    expect(platforms, 'the platforms the test runs on are the ones with goldens').toEqual(RECORDED);
  });

  it('⛔ says why, and how to record them', () => {
    const reason = IGNORE?.[2] ?? '';
    expect(reason).toMatch(/no goldens/);
    expect(reason).toMatch(/WAVELYNE_BLESS_FACTORY_SOUNDS=1/);
    expect(reason).toMatch(/--ignored/);
  });

  it('⛔ never passes over a missing file: it says so by failing', () => {
    // ⚠ Reached only with `--ignored` on an unrecorded platform, or with the
    // recorded file deleted. Either way nothing was checked.
    expect(SOURCE).not.toMatch(/println!\(\s*"SKIPPED/);
    expect(SOURCE).toMatch(/let Ok\(text\) = std::fs::read_to_string\(&path\) else \{\s*panic!\(/);
  });
});
