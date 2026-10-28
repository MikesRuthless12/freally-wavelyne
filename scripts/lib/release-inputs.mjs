/**
 * ⛔⛔ **IS THE RELEASE EXE OLDER THAN WHAT IT IS MADE FROM?** — the guard a
 * probe of the shipped app asks before it drives anything (`probe-m1.mjs`).
 *
 * ▶ A verdict about a stale binary is a verdict about a different product, so
 * a missing exe, or one older than the newest file the release build reads, is
 * said in a sentence and nothing is driven.
 *
 * ⚠ Here rather than in the probe because the probe parses its argv and runs at
 * import, and a guard nobody can test is a guard nobody knows still works.
 */

import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

import { BUILD_DIRECTORIES, walk } from './files.mjs';

/**
 * Directories whose files are in the binary or beside it. ⚠ Tests, examples
 * and benches are not: a test edited after the build leaves the build current.
 *
 * ⛔⛔ **Not only the code.** ▶ This walked `src`, `src-tauri/src` and `crates`
 * alone, and review found what that missed: `public/` (Vite copies it into
 * `dist/`, which the exe embeds: the favicons, the interface sounds), the icons
 * (the window icon and the exe's own, compiled in) and the sidecars (copied
 * beside the exe). Each edited after the build left the exe "current", and a
 * probe drove a product that was not the tree's. ⚠ The icons and the sidecars
 * are read from `tauri.conf.json` by [[bundled]], not listed here.
 */
// ⚠ `synth/` and `factory/` left with TASK-312: the synth and the factory
// library are Freally MIDI Master's, pinned in `Cargo.toml`, which is below.
const SOURCE_DIRS = ['src', 'src-tauri/src', 'crates', 'public'];
const SOURCE_FILES = [
  'Cargo.toml',
  'Cargo.lock',
  'package.json',
  'index.html',
  // ⚠ Vite's second entry (`vite.config.ts`): the splash window's own document.
  'splash.html',
  'vite.config.ts',
  'EULA.md',
  'src-tauri/Cargo.toml',
  'src-tauri/build.rs',
  'src-tauri/tauri.conf.json',
];
const NOT_IN_THE_BINARY = new Set([...BUILD_DIRECTORIES, 'tests', 'examples', 'benches']);
const A_TEST = /\.(test|spec)\.[cm]?[jt]sx?$/;

/**
 * ⛔ **What `tauri.conf.json` bundles, read from it** — `bundle.resources`,
 * `bundle.externalBin` and `bundle.icon`, each relative to `src-tauri/`. A
 * resource added to the config is an input the day it is added, with no second
 * list here to forget.
 *
 * ⚠ A glob is walked from its fixed part (`assets/kits/**` is all of
 * `assets/kits`): wider than the pattern, and for this question that errs the
 * safe way, a rebuild asked for rather than a stale exe passed.
 *
 * @param {string} root
 * @returns {string[]} files and directories, absolute, that exist
 */
function bundled(root) {
  const tauri = join(root, 'src-tauri');
  const configPath = join(tauri, 'tauri.conf.json');
  if (!existsSync(configPath)) return [];
  const { bundle = {} } = JSON.parse(readFileSync(configPath, 'utf8'));
  // ⚠ `resources` is a list of paths, or a map of source → destination.
  const resources = Array.isArray(bundle.resources)
    ? bundle.resources
    : Object.keys(bundle.resources ?? {});
  const fixed = (pattern) => {
    const parts = pattern.split('/');
    const glob = parts.findIndex((part) => /[*?[{]/.test(part));
    return glob === -1 ? pattern : parts.slice(0, glob).join('/');
  };
  return [
    ...resources.map(fixed),
    // ⚠ A sidecar is named without its target triple; its folder holds them all.
    ...(bundle.externalBin ?? []).map((bin) => dirname(bin)),
    ...(bundle.icon ?? []),
  ]
    .map((path) => join(tauri, path))
    .filter((path) => existsSync(path));
}

/**
 * Every file the release build is made from, under `root`.
 *
 * @param {string} root the repository root
 * @returns {string[]}
 */
export function releaseInputs(root) {
  const paths = [
    ...SOURCE_DIRS.map((dir) => join(root, dir)),
    ...SOURCE_FILES.map((file) => join(root, file)),
    ...bundled(root),
  ].filter((path) => existsSync(path));
  const files = paths.flatMap((path) =>
    statSync(path).isDirectory() ? walk(path, { skip: NOT_IN_THE_BINARY }) : [path],
  );
  return [...new Set(files)].filter((path) => !A_TEST.test(path));
}

/** The newest file the release build is made from: `{ path, mtimeMs }`. */
function newestInput(root) {
  let newest = { path: '', mtimeMs: 0 };
  for (const path of releaseInputs(root)) {
    const { mtimeMs } = statSync(path);
    if (mtimeMs > newest.mtimeMs) newest = { path, mtimeMs };
  }
  return newest;
}

/**
 * ⛔ Says why the release exe cannot be probed, or `null` when it can.
 *
 * @param {string} exe
 * @param {string} root the repository root
 * @returns {string | null}
 */
export function staleExeProblem(exe, root) {
  const at = (path) => relative(root, path).replaceAll('\\', '/');
  if (!existsSync(exe)) {
    return `⛔ build the release app first: ${exe} does not exist (\`npm run tauri:build\`)`;
  }
  const built = statSync(exe).mtimeMs;
  const newest = newestInput(root);
  if (newest.mtimeMs > built) {
    return (
      `⛔ build the release app first: ${at(exe)} (${new Date(built).toISOString()}) ` +
      `is older than ${at(newest.path)} (${new Date(newest.mtimeMs).toISOString()})`
    );
  }
  return null;
}
