/**
 * ⛔⛔ **EVERY FILE `tauri.conf.json` NAMES IS A FILE THAT EXISTS.**
 *
 * ▶ Found by review on 2026-09-17. The installer artwork block names four BMPs
 * under `packaging/installer/`, and those are the untracked output of
 * `scripts/make-installer-art.mjs` — a script invoked by **no gate in
 * `ci-local.mjs` and no step in `ci.yml`**.
 *
 * ⛔ **So a fresh checkout that did not happen to have them fails inside the
 * bundler**, on a release build, with an error about a missing bitmap and
 * nothing pointing back at the generator. ⚠ It is the same defect as
 * `main.rs`'s `include_bytes!` pointing at a deleted PNG, one layer out: a path
 * in a config file is exactly as load-bearing as a path in source, and there
 * was nothing checking either.
 *
 * # ⚠ WHY A TEST RATHER THAN A BUILD STEP
 *
 * ▶ Generating the artwork on every CI run would work and would be slower and
 * would hide the real question, which is *are these files in the repository?*
 * ⛔ They are committed, deliberately — 700 KB that a Windows release cannot be
 * built without, and regenerating them from `images/icon-main.png` produces
 * byte-identical output anyway. This is what says so, in the one place somebody
 * reads before a release.
 *
 * ⚠ **Every declared path, not a list of four.** Retyping the four filenames
 * here would be the second place that knows the shape — and the config is the
 * first. This walks the config.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { INSTALLER_LICENCE } from './lib/installer-licence.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const TAURI_DIR = join(ROOT, 'src-tauri');
const CONFIG = JSON.parse(readFileSync(join(TAURI_DIR, 'tauri.conf.json'), 'utf8'));

/**
 * ⚠ **Written at bundle time, so never in a checkout:** the installers' copy of `LICENSE`, which
 * Tauri's own `beforeBundleCommand` writes before every bundle (`write-installer-licence.mjs`).
 * The bundler cannot miss it, so it is the one declared path a fresh clone may lack; the test
 * below pins that the command really is that writer and writes that path. (2026-12-07: GitHub's
 * first public run, on a fresh checkout, was the first place it was absent.)
 */
const WRITTEN_BEFORE_BUNDLE = new Set([`../${INSTALLER_LICENCE.replaceAll('\\', '/')}`]);

/**
 * Every string in the config that looks like a relative path to a file.
 *
 * ⚠ **By shape, not by key name.** `headerImage`, `sidebarImage`, `bannerPath`
 * and `dialogImagePath` are four different spellings of the same idea and Tauri
 * will add a fifth; matching on the VALUE catches whatever it is called.
 *
 * ⛔ Skips anything with a scheme, a glob, or a leading `/` — those are URLs,
 * resource patterns and absolute paths, none of which this can resolve.
 */
function declaredPaths(node, at = '', found = []) {
  if (typeof node === 'string') {
    const looksLikeAFile = /^\.{0,2}[/\w][\w./\\-]*\.[a-z0-9]{2,5}$/i.test(node);
    const isSomethingElse = node.includes('://') || node.includes('*') || node.startsWith('/');
    if (looksLikeAFile && !isSomethingElse) found.push({ at, path: node });
    return found;
  }
  if (Array.isArray(node)) {
    node.forEach((child, index) => declaredPaths(child, `${at}[${index}]`, found));
    return found;
  }
  if (node !== null && typeof node === 'object') {
    for (const [key, child] of Object.entries(node)) {
      declaredPaths(child, at === '' ? key : `${at}.${key}`, found);
    }
  }
  return found;
}

describe('the bundle config names files that are really there', () => {
  it('⛔ finds declared paths at all', () => {
    // ⛔ The canary: a matcher that stopped matching would report green over an
    // empty list, which is the failure this file exists to catch.
    const found = declaredPaths(CONFIG);
    expect(found.length, 'no file paths were found in tauri.conf.json').toBeGreaterThan(4);
  });

  it('⚠ a path written at bundle time is written by the bundle command itself', () => {
    expect(CONFIG.build.beforeBundleCommand).toBe('node scripts/write-installer-licence.mjs');
    expect(existsSync(join(ROOT, 'scripts', 'write-installer-licence.mjs'))).toBe(true);
    expect([...WRITTEN_BEFORE_BUNDLE]).toEqual([CONFIG.bundle.licenseFile]);
  });

  it('⛔⛔ resolves every one of them', () => {
    // ⚠ Paths in `tauri.conf.json` are relative to `src-tauri/`, which is why
    // the installer artwork is written `../packaging/installer/...`.
    const missing = declaredPaths(CONFIG)
      .filter(({ path }) => !WRITTEN_BEFORE_BUNDLE.has(path))
      .filter(({ path }) => !existsSync(resolve(TAURI_DIR, path)))
      .map(({ at, path }) => `${at} -> ${path}`);

    expect(
      missing,
      'tauri.conf.json names files that are not in this checkout:\n  ' +
        missing.join('\n  ') +
        '\nA Windows release build fails inside the bundler on these, with no pointer ' +
        'back at `npm run icons:installer`, which is what generates the installer artwork.',
    ).toEqual([]);
  });

  /**
   * ⛔ **And the artwork is really installer artwork.**
   *
   * ⚠ NSIS and WiX both read **BMP** and neither reads PNG; a PNG renamed
   * `.bmp` is accepted by this repository's own file check and rejected by the
   * installer compiler, at the last possible moment. ▶ `BM` is the two bytes
   * that say otherwise.
   */
  it('⛔ ships real bitmaps for the installer, not renamed PNGs', () => {
    const images = declaredPaths(CONFIG).filter(({ path }) => path.endsWith('.bmp'));
    expect(images.length, 'the installer declares no artwork at all').toBeGreaterThan(0);

    for (const { at, path } of images) {
      const bytes = readFileSync(resolve(TAURI_DIR, path));
      expect(
        bytes.subarray(0, 2).toString('latin1'),
        `${at} (${path}) is not a BMP — NSIS and WiX read no other format`,
      ).toBe('BM');
    }
  });
});
