/**
 * ⛔⛔ **`npm run target:clean` — ONLY THE RELEASE APP AND ITS INSTALLERS ARE
 * LEFT, AND NOTHING IS DELETED WHEN ONE OF THEM IS MISSING** (THE DEFINITION
 * OF DONE step 10; TASK-336). Every case runs on a planted `target/`.
 */

import { mkdirSync, mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { cleanTarget } from './target-clean.mjs';

const VERSION = '0.7.0';

/** A Windows release of 0.7.0 as `release:local` leaves it, and the build's leftovers. */
const RELEASE = {
  'release/freally-wavelyne.exe': 'app',
  'release/wavelyne-hostproc.exe': 'sidecar',
  'release/wavelyne-room.exe': 'sidecar',
  'release/wavelyne-mixsir.exe': 'sidecar',
  'release/assets/oneshots/kick.wav': 'audio',
  'release/bundle/nsis/Freally Wavelyne_0.7.0_x64-setup.exe': 'installer',
  'release/bundle/nsis/Freally Wavelyne_0.7.0_x64-setup.exe.sig': 'signature',
  'release/bundle/msi/Freally Wavelyne_0.7.0_x64_en-US.msi': 'installer',
  'release/bundle/msi/Freally Wavelyne_0.7.0_x64_en-US.msi.sig': 'signature',
};
const LEFTOVERS = {
  'CACHEDIR.TAG': 'tag',
  'debug/freally-wavelyne.exe': 'debug app',
  'debug/deps/x.rlib': 'cache',
  'ci-linux-mm/shared-v24/README.md': 'checkout',
  'release/deps/x.rlib': 'cache',
  'release/.fingerprint/x': 'cache',
  'release/bake-oneshots.exe': 'tool',
  'release/freally_wavelyne.pdb': 'symbols',
  'release/nsis/x64/installer.nsi': 'bundler scratch',
  'release/bundle/nsis/Freally Wavelyne_0.6.5_x64-setup.exe': 'old installer',
  'release/bundle/nsis/Freally Wavelyne_0.6.5_x64-setup.exe.sig': 'old signature',
  'release/bundle/deb/freally-wavelyne_0.7.0_amd64.deb': 'not built on Windows',
};

const roots = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** A repository holding `target/` with `files`. */
function repository(files) {
  const root = mkdtempSync(join(tmpdir(), 'target-clean-'));
  roots.push(root);
  for (const [path, text] of Object.entries(files)) {
    const at = join(root, 'target', path);
    mkdirSync(dirname(at), { recursive: true });
    writeFileSync(at, text);
  }
  return root;
}

/** Every file under `dir`, relative and with forward slashes. */
function filesIn(dir) {
  const out = [];
  const visit = (current) => {
    for (const entry of readdirSync(current)) {
      const path = join(current, entry);
      if (statSync(path).isDirectory()) visit(path);
      else out.push(relative(dir, path).replaceAll('\\', '/'));
    }
  };
  visit(dir);
  return out.sort();
}

const clean = (root, extra = {}) =>
  cleanTarget({
    root,
    target: join(root, 'target'),
    version: VERSION,
    platform: 'win32',
    formats: ['msi', 'nsis'],
    sidecars: [
      'binaries/wavelyne-hostproc',
      'binaries/wavelyne-room',
      'binaries/wavelyne-mixsir',
    ],
    resources: ['assets/oneshots/*.wav', 'assets/kits/**/*'],
    ...extra,
  });

describe('target:clean', () => {
  it('⛔⛔ leaves only the release app, what it runs with, and this version’s signed installers', () => {
    const root = repository({ ...RELEASE, ...LEFTOVERS });
    const result = clean(root);
    expect(result.refused).toEqual([]);
    expect(filesIn(join(root, 'target'))).toEqual(Object.keys(RELEASE).sort());
  });

  it('⛔⛔ deletes NOTHING when a release artefact is missing, and names it', () => {
    for (const gone of [
      'release/freally-wavelyne.exe',
      'release/bundle/nsis/Freally Wavelyne_0.7.0_x64-setup.exe',
      'release/bundle/msi/Freally Wavelyne_0.7.0_x64_en-US.msi.sig',
    ]) {
      const files = { ...RELEASE, ...LEFTOVERS };
      delete files[gone];
      const root = repository(files);
      const before = filesIn(join(root, 'target'));
      const result = clean(root);
      expect(result.refused.length, gone).toBeGreaterThan(0);
      expect(result.removed, gone).toEqual([]);
      expect(filesIn(join(root, 'target')), gone).toEqual(before);
    }
  });

  it('⛔⛔ keeps the bundled plugins’ pinned builds that release:local stages from (TASK-361A)', () => {
    // ▶ MIDI Master's `v1.0.0RC` is built here, by its own release script, into
    // `target/bundled-plugins-source/` (owner, 2026-10-30): about eight minutes,
    // and pinned by hash. A clean that took it would leave the next
    // `release:local` refusing until somebody rebuilt it.
    const pinned = {
      'bundled-plugins-source/midi-master-v1.0.0RC/Freally MIDI Master.clap': 'plugin',
      'bundled-plugins-source/flipcopy-v1.0.0-beta/Freally Flipcopy.clap': 'plugin',
    };
    const root = repository({
      ...RELEASE,
      ...LEFTOVERS,
      ...pinned,
      'bundled-plugins/stage/x': 'a stage, rebuilt by every release:local',
    });
    const result = clean(root);
    expect(result.refused).toEqual([]);
    expect(result.keep).toContain('bundled-plugins-source');
    expect(filesIn(join(root, 'target'))).toEqual(Object.keys({ ...RELEASE, ...pinned }).sort());
  });

  it('⛔ counts only this version’s installer: the last version’s is not a release of this one', () => {
    const files = { ...RELEASE, ...LEFTOVERS };
    delete files['release/bundle/nsis/Freally Wavelyne_0.7.0_x64-setup.exe'];
    delete files['release/bundle/nsis/Freally Wavelyne_0.7.0_x64-setup.exe.sig'];
    const root = repository(files);
    expect(clean(root).refused.join('\n')).toMatch(/no nsis installer of 0\.7\.0/);
    expect(filesIn(join(root, 'target'))).toContain('debug/deps/x.rlib');
  });

  it('⛔ deletes nothing in a target directory outside the repository', () => {
    const root = repository({ ...RELEASE, ...LEFTOVERS });
    const elsewhere = mkdtempSync(join(tmpdir(), 'shared-target-'));
    roots.push(elsewhere);
    writeFileSync(join(elsewhere, 'another-product.rlib'), 'theirs');
    const result = clean(root, { target: elsewhere });
    expect(result.refused.join('\n')).toMatch(/not inside this repository/);
    expect(readdirSync(elsewhere)).toEqual(['another-product.rlib']);
  });

  it('plans without deleting on a dry run', () => {
    const root = repository({ ...RELEASE, ...LEFTOVERS });
    const before = filesIn(join(root, 'target'));
    const result = clean(root, { dryRun: true });
    expect(result.removed).toContain('debug');
    expect(result.removed).toContain('release/bundle/deb');
    expect(filesIn(join(root, 'target'))).toEqual(before);
  });
});
