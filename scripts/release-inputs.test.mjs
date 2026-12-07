/**
 * ⛔⛔ **THE STALE-EXE GUARD SEES EVERYTHING THE RELEASE BUILD READS** — the
 * guard `probe-m1.mjs` asks before it drives the shipped app
 * (`scripts/lib/release-inputs.mjs`).
 *
 * ▶ Found by review: it walked `src`, `src-tauri/src`, `crates` and a few root
 * files, and nothing the bundle carries beside them. A favicon in `public/`,
 * the splash, an icon, a sidecar or a bundled one-shot edited after the build
 * left the exe "current", and the probe reported on a product that was not the
 * tree's. Held on a planted tree in a temp folder: never this repository's
 * `target/`.
 */

import { mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { staleExeProblem } from './lib/release-inputs.mjs';

const CONFIG = {
  build: { frontendDist: '../dist' },
  bundle: {
    externalBin: ['binaries/wavelyne-hostproc'],
    resources: ['assets/oneshots/*.wav', 'assets/kits/**/*'],
    icon: ['icons/128x128.png', 'icons/icon.ico'],
  },
};

/** What the planted tree holds, every file the release build reads. */
const INPUTS = [
  'src/main.tsx',
  'src-tauri/src/main.rs',
  'crates/wavelyne-app/src/lib.rs',
  'Cargo.toml',
  'index.html',
  'public/favicon.ico',
  'public/ui/click.wav',
  'splash.html',
  'src-tauri/build.rs',
  'src-tauri/icons/icon.ico',
  'src-tauri/icons/128x128.png',
  'src-tauri/binaries/wavelyne-hostproc-x86_64-pc-windows-msvc.exe',
  'src-tauri/assets/oneshots/kick.wav',
  'src-tauri/assets/kits/boom-bap/kit.json',
];

const BUILT = new Date('2026-10-28T10:00:00Z');
const BEFORE = new Date('2026-10-28T09:00:00Z');
const AFTER = new Date('2026-10-28T11:00:00Z');

const roots = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** A tree whose every input is older than its exe. */
function tree(extra = []) {
  const root = mkdtempSync(join(tmpdir(), 'release-inputs-'));
  roots.push(root);
  const put = (file, text = file) => {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
    utimesSync(join(root, file), BEFORE, BEFORE);
  };
  for (const file of [...INPUTS, ...extra]) put(file);
  put('src-tauri/tauri.conf.json', JSON.stringify(CONFIG));
  const exe = join(root, 'target', 'release', 'freally-wavelyne.exe');
  put('target/release/freally-wavelyne.exe');
  utimesSync(exe, BUILT, BUILT);
  return { root, exe, touch: (file) => utimesSync(join(root, file), AFTER, AFTER) };
}

describe('the stale-exe guard', () => {
  it('passes an exe newer than everything it is made from', () => {
    const { root, exe } = tree();
    expect(staleExeProblem(exe, root)).toBeNull();
  });

  it('⛔ says so when there is no exe at all', () => {
    const { root, exe } = tree();
    rmSync(exe);
    expect(staleExeProblem(exe, root)).toMatch(/does not exist/);
  });

  it.each(INPUTS)('⛔⛔ calls the exe stale when %s is newer', (file) => {
    const { root, exe, touch } = tree();
    touch(file);
    expect(staleExeProblem(exe, root)).toMatch(
      new RegExp(`is older than ${file.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')} `),
    );
  });

  it('⛔ reads the bundled resources from tauri.conf.json, not from a list of its own', () => {
    const { root, exe, touch } = tree(['src-tauri/samples/snare.wav']);
    touch('src-tauri/samples/snare.wav');
    // ⚠ Not in the config: not an input, so the exe is current.
    expect(staleExeProblem(exe, root)).toBeNull();
    const config = { ...CONFIG, bundle: { ...CONFIG.bundle, resources: ['samples/*.wav'] } };
    writeFileSync(join(root, 'src-tauri', 'tauri.conf.json'), JSON.stringify(config));
    utimesSync(join(root, 'src-tauri', 'tauri.conf.json'), BEFORE, BEFORE);
    expect(staleExeProblem(exe, root)).toMatch(/is older than src-tauri\/samples\/snare\.wav /);
  });

  it('⚠ leaves the exe current when only a test, an example or a build output moved', () => {
    const { root, exe, touch } = tree([
      'src/app.test.tsx',
      'crates/wavelyne-app/tests/it.rs',
      'crates/wavelyne-app/examples/probe_project.rs',
      'public/ui/node_modules/x.js',
      'dist/index.html',
    ]);
    for (const file of [
      'src/app.test.tsx',
      'crates/wavelyne-app/tests/it.rs',
      'crates/wavelyne-app/examples/probe_project.rs',
      'public/ui/node_modules/x.js',
      'dist/index.html',
    ]) {
      touch(file);
    }
    expect(staleExeProblem(exe, root)).toBeNull();
  });
});
