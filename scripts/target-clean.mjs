#!/usr/bin/env node
/**
 * ⛔⛔ **`npm run target:clean` — AFTER A CLOSEOUT, ONLY THE RELEASE APP AND ITS
 * INSTALLERS ARE LEFT IN `target/`** (THE DEFINITION OF DONE step 10, which
 * said *"`npm run target:clean` is not in the repo yet — until it is, the clean
 * is done by hand, to the same rule"*; TASK-336).
 *
 * ▶ What stays, all under `target/release/`:
 *
 *   - the app (`freally-wavelyne`, `.exe` on Windows);
 *   - what Tauri puts beside it for it to run from there: the sidecars
 *     (`bundle.externalBin`: no plugin is hosted and no room opened without
 *     them) and the resources' top folders (`bundle.resources`: the one-shots
 *     and the kits), when the build put them there;
 *   - `bundle/`: this version's installer for every format `release:local`
 *     builds on this host (`bundlesFor`, the choice it makes), each with the
 *     `.sig` the updater needs where it needs one.
 *
 * ▶ And beside `release/`, `bundled-plugins-source/`: the pinned builds of the
 * three plugins the installer bundles, which `release:local` stages from
 * (TASK-361A; MIDI Master's is built here from its tag).
 *
 * Everything else goes: `target/debug/`, every build cache, every other binary,
 * the installers of other versions.
 *
 * ⛔ **It deletes NOTHING when a release artefact is missing**: the app, or an
 * installer of this version, or its `.sig`. A clean run before `release:local`
 * finished (or after it failed) would otherwise leave a closeout with no build
 * to install and nothing to rebuild it from but an hour of compiling. ⛔ And
 * nothing when cargo's target directory is not inside this repository: a
 * shared `CARGO_TARGET_DIR` holds other products' builds.
 *
 * Usage:
 *   npm run target:clean
 *   node scripts/target-clean.mjs --dry-run      (says what it would delete)
 */

import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { basename, isAbsolute, join, relative, resolve } from 'node:path';
import { argv, env, exit, platform } from 'node:process';

import { SOURCES_IN_TARGET } from './lib/bundled-plugins.mjs';
import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';
import { carriesVersion } from './lib/updater-manifest.mjs';
import { bundlesFor, readVersions } from './lib/version.mjs';

/** `src-tauri`'s binary, as `shipped-app.mjs` launches it. */
const APP = 'freally-wavelyne';

/**
 * ⚠ Where each format's installer lands under `bundle/`, how its name ends, and
 * whether the updater needs a `.sig` beside it. The updater signs what it can
 * install (`UPDATABLE` in `scripts/lib/updater-manifest.mjs`); `release:local`
 * always builds with the updater overlay, so those are always signed.
 * ⚠ The macOS `.app` carries no version in its name, and its updater archive
 * is the signed file.
 */
const INSTALLERS = {
  nsis: { dir: 'nsis', suffix: '-setup.exe', signed: true, versioned: true },
  msi: { dir: 'msi', suffix: '.msi', signed: true, versioned: true },
  appimage: { dir: 'appimage', suffix: '.AppImage', signed: true, versioned: true },
  deb: { dir: 'deb', suffix: '.deb', signed: false, versioned: true },
  dmg: { dir: 'dmg', suffix: '.dmg', signed: false, versioned: true },
  app: { dir: 'macos', suffix: '.app', signed: false, versioned: false },
};

/**
 * The bundled plugins' pinned builds, beside `release/` (`bundled-plugins.lock`'s
 * `releaseIn`). ⚠ The lib's name, never a copy: `check-bundled-pins.mjs`
 * refuses a pin built here anywhere else, so what this keeps and where the
 * lock points are one folder.
 */
const BUNDLED_SOURCES = SOURCES_IN_TARGET;

/**
 * ⛔⛔ **WHAT A CLEAN KEEPS, WHAT IT DELETES, AND WHAT IS MISSING** — decided
 * in full before anything is touched.
 *
 * @param {object} input
 * @param {string} input.target cargo's target directory
 * @param {string} input.version the workspace version
 * @param {string} input.platform `process.platform`
 * @param {readonly string[]} input.formats the formats `release:local` builds here
 * @param {readonly string[]} input.sidecars `bundle.externalBin`, as configured
 * @param {readonly string[]} input.resources `bundle.resources`, as configured
 * @returns {{ missing: string[], keep: string[], remove: string[] }} paths
 *   relative to `target`, with forward slashes
 */
export function planClean({ target, version, platform: host, formats, sidecars, resources }) {
  const exe = host === 'win32' ? '.exe' : '';
  const release = join(target, 'release');
  const bundle = join(release, 'bundle');
  const missing = [];
  const keep = [];

  const app = `${APP}${exe}`;
  if (existsSync(join(release, app))) keep.push(`release/${app}`);
  else missing.push(`release/${app} (the app)`);

  // ⚠ Kept when the build put them there; their absence is not this script's
  // to judge (the installers carry their own copies).
  const beside = new Set([
    ...sidecars.map((path) => `${basename(path)}${exe}`),
    ...resources.map((path) => path.split(/[\\/]/)[0]).filter((top) => top !== '' && top !== '..'),
  ]);
  for (const name of beside) if (existsSync(join(release, name))) keep.push(`release/${name}`);

  /** bundle/<dir> → the names in it that stay. */
  const kept = new Map();
  for (const format of formats) {
    const kind = INSTALLERS[format];
    if (kind === undefined) {
      missing.push(`bundle/?? (${format} is a format this script does not know how to keep)`);
      continue;
    }
    const dir = join(bundle, kind.dir);
    const names = existsSync(dir) ? readdirSync(dir) : [];
    const installers = names.filter(
      (name) => name.endsWith(kind.suffix) && (!kind.versioned || carriesVersion(name, version)),
    );
    if (installers.length === 0) {
      missing.push(`release/bundle/${kind.dir}/ (no ${format} installer of ${version})`);
      continue;
    }
    const stays = kept.get(kind.dir) ?? new Set();
    for (const name of installers) {
      stays.add(name);
      if (kind.signed) {
        if (names.includes(`${name}.sig`)) stays.add(`${name}.sig`);
        else missing.push(`release/bundle/${kind.dir}/${name}.sig (the updater's signature)`);
      }
      // ⚠ The `.app` is a folder; the updater's archive and its signature sit beside it.
      if (format === 'app') {
        for (const extra of [`${name}.tar.gz`, `${name}.tar.gz.sig`]) {
          if (names.includes(extra)) stays.add(extra);
        }
      }
    }
    kept.set(kind.dir, stays);
  }
  for (const [dir, names] of kept)
    for (const name of names) keep.push(`release/bundle/${dir}/${name}`);

  // ⛔ **The bundled plugins' pinned builds stay** (TASK-361A): `release:local`
  // stages MIDI Master, Flipcopy and Takelight from here, and MIDI Master's is
  // built by its own release script from its tag (owner, 2026-10-30), about
  // eight minutes. Taking it would leave the next `release:local` refusing.
  if (existsSync(join(target, BUNDLED_SOURCES))) keep.push(BUNDLED_SOURCES);

  const remove = [];
  if (existsSync(target)) {
    for (const entry of readdirSync(target)) {
      if (entry !== 'release' && entry !== BUNDLED_SOURCES) remove.push(entry);
    }
  }
  if (existsSync(release)) {
    const tops = new Set([app, ...beside, 'bundle']);
    for (const entry of readdirSync(release)) if (!tops.has(entry)) remove.push(`release/${entry}`);
  }
  if (existsSync(bundle)) {
    for (const entry of readdirSync(bundle)) {
      const stays = kept.get(entry);
      if (stays === undefined) {
        remove.push(`release/bundle/${entry}`);
        continue;
      }
      for (const name of readdirSync(join(bundle, entry))) {
        if (!stays.has(name)) remove.push(`release/bundle/${entry}/${name}`);
      }
    }
  }
  return { missing, keep, remove };
}

/**
 * ⛔ The clean itself: the plan, then — only when nothing is missing and the
 * target is this repository's — the deletes.
 *
 * @param {object} input everything {@link planClean} takes, and
 * @param {string} input.root the repository the target must be inside
 * @param {boolean} [input.dryRun] plan only
 * @returns {{ refused: string[], keep: string[], removed: string[] }}
 */
export function cleanTarget({ root, dryRun = false, ...input }) {
  const inside = relative(root, input.target);
  // ⚠ On another drive `relative` answers the target's own absolute path.
  if (inside === '' || inside.startsWith('..') || isAbsolute(inside)) {
    return {
      refused: [`${input.target} is not inside this repository (${root})`],
      keep: [],
      removed: [],
    };
  }
  const plan = planClean(input);
  if (plan.missing.length > 0) return { refused: plan.missing, keep: plan.keep, removed: [] };
  if (!dryRun) {
    for (const path of plan.remove)
      rmSync(join(input.target, path), { recursive: true, force: true });
  }
  return { refused: [], keep: plan.keep, removed: plan.remove };
}

if (isMain(import.meta.url)) {
  const dryRun = argv.includes('--dry-run');
  const target = env.CARGO_TARGET_DIR ? resolve(ROOT, env.CARGO_TARGET_DIR) : join(ROOT, 'target');
  const { npm: version, cargo } = readVersions(ROOT);
  if (version === undefined || version !== cargo) {
    console.error(
      `target:clean deleted nothing: package.json says ${version} and Cargo.toml says ${cargo}, ` +
        'so there is no one version whose installers to keep.',
    );
    exit(1);
  }
  const config = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'));
  let formats;
  try {
    formats = bundlesFor({ version, platform, configured: config.bundle?.targets ?? [] });
  } catch (error) {
    console.error(
      `target:clean deleted nothing: ${error instanceof Error ? error.message : error}`,
    );
    exit(1);
  }
  const result = cleanTarget({
    root: ROOT,
    dryRun,
    target,
    version,
    platform,
    formats,
    sidecars: config.bundle?.externalBin ?? [],
    resources: config.bundle?.resources ?? [],
  });
  if (result.refused.length > 0) {
    console.error('target:clean deleted nothing. Missing, so there is no release to keep:');
    for (const line of result.refused) console.error(`  · ${line}`);
    console.error('Build it first: npm run release:local');
    exit(1);
  }
  const shown = (path) => relative(ROOT, join(target, path)).replaceAll('\\', '/');
  for (const path of result.removed)
    console.log(`${dryRun ? 'would delete' : 'deleted'} ${shown(path)}`);
  console.log(
    `target:clean: ${dryRun ? 'would leave' : 'left'} ${result.keep.length} release artefact(s) of ` +
      `${version}, ${formats.join(' + ')}:\n${result.keep.map((path) => `  ${shown(path)}`).join('\n')}`,
  );
  // ⚠ Said, so a clean that freed nothing is not mistaken for one that ran on the wrong folder.
  if (result.removed.length === 0) console.log('  (nothing else was there)');
}
