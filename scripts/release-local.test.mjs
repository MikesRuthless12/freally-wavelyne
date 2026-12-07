/**
 * ⛔⛔ **`release:local` CHECKS THE STAGE AGAIN AFTER `tauri build` READ IT** —
 * 369.2 (D-6).
 *
 * ▶ The staged plugins were hash-checked before the compile, and makensis and
 * light read them minutes later, at the end of `tauri build`. Anything that
 * changed a staged file in between — another command, another session's
 * `release:local`, a hand — went into the installers unchecked.
 * `buildThenRecheck` runs the build and checks the stage again after it; when
 * a file moved, the release fails and this version's installers are deleted,
 * so `release:upload` has nothing it could ship.
 *
 * ⚠ The build is stubbed: a test never compiles, never reads the signing key,
 * and never starts a release (importing `release-local.mjs` runs nothing).
 */

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { NOTICES_DIR } from './lib/bundled-plugins.mjs';
import { ROOT } from './lib/files.mjs';
import { buildThenRecheck } from './release-local.mjs';

const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** @type {string[]} */
const made = [];
afterAll(() => {
  for (const dir of made.splice(0)) rmSync(dir, { recursive: true, force: true });
});

const VERSION = '9.9.9';

/**
 * ⚠ A stage of one bundled plugin that the gate passes, and a bundle folder
 * holding an earlier version's installer.
 */
function staged() {
  const dir = mkdtempSync(join(tmpdir(), 'wavelyne-release-local-'));
  made.push(dir);
  const stage = join(dir, 'bundled-plugins');
  const bundle = join(dir, 'bundle');
  const name = 'Freally Takelight';
  const bodies = {
    [`${name}.clap`]: 'the pinned clap',
    [`${name}.vst3/Contents/x86_64-win/${name}.vst3`]: 'the pinned vst3',
  };
  const notices = { 'THIRD-PARTY-NOTICES.md': '# notices\n' };
  for (const [path, body] of Object.entries(bodies)) {
    const file = join(stage, name, ...path.split('/'));
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, body);
  }
  for (const [file, body] of Object.entries(notices)) {
    mkdirSync(join(stage, name, NOTICES_DIR), { recursive: true });
    writeFileSync(join(stage, name, NOTICES_DIR, file), body);
  }
  const lock = {
    plugins: [
      {
        name,
        tag: 'v0.6.1',
        version: '0.6.1',
        files: Object.fromEntries(Object.entries(bodies).map(([path, body]) => [path, hash(body)])),
        notices: {
          source: `${name}@v0.6.1`,
          files: Object.fromEntries(
            Object.entries(notices).map(([file, body]) => [
              file,
              { from: 'tag', path: file, sha256: hash(body) },
            ]),
          ),
        },
      },
    ],
  };
  const earlier = join(bundle, 'nsis', 'Freally Wavelyne_9.9.8_x64-setup.exe');
  mkdirSync(dirname(earlier), { recursive: true });
  writeFileSync(earlier, 'an earlier release, not this build');
  return { stage, bundle, lock, clap: join(stage, name, `${name}.clap`), earlier };
}

/** The four files `tauri build` writes at `VERSION`: two installers and their signatures. */
function installersIn(bundle) {
  return [
    join(bundle, 'nsis', `Freally Wavelyne_${VERSION}_x64-setup.exe`),
    join(bundle, 'nsis', `Freally Wavelyne_${VERSION}_x64-setup.exe.sig`),
    join(bundle, 'msi', `Freally Wavelyne_${VERSION}_x64_en-US.msi`),
    join(bundle, 'msi', `Freally Wavelyne_${VERSION}_x64_en-US.msi.sig`),
  ];
}

/** A stubbed `tauri build`: writes the installers, then does `meanwhile`. */
const buildThat =
  (bundle, meanwhile = () => {}) =>
  () => {
    for (const file of installersIn(bundle)) {
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, 'an installer');
    }
    meanwhile();
  };

describe('⛔⛔ release:local checks the stage again after tauri build has read it', () => {
  it('⛔ a staged file that changed during the build fails the release, names it, and deletes this version’s installers', () => {
    const { stage, bundle, lock, clap, earlier } = staged();
    const untrusted = buildThenRecheck({
      build: buildThat(bundle, () => writeFileSync(clap, 'a different build, mid-release')),
      lock,
      stage,
      bundle,
      version: VERSION,
    });
    expect(untrusted).not.toBeNull();
    expect(untrusted).toContain('Freally Takelight.clap');
    for (const file of installersIn(bundle)) {
      expect(untrusted).toContain(file);
      expect(existsSync(file), file).toBe(false);
    }
    // ⚠ Only this build's: an earlier version's installer is not this build's to judge.
    expect(readFileSync(earlier, 'utf8')).toBe('an earlier release, not this build');
  });

  it('a build that left the stage as the lock pins it keeps its installers', () => {
    const { stage, bundle, lock } = staged();
    expect(
      buildThenRecheck({ build: buildThat(bundle), lock, stage, bundle, version: VERSION }),
    ).toBeNull();
    for (const file of installersIn(bundle)) expect(existsSync(file), file).toBe(true);
  });

  it('⛔ release:local’s own tauri build goes through it, on Windows', () => {
    const source = readFileSync(join(ROOT, 'scripts', 'release-local.mjs'), 'utf8');
    expect(source).toMatch(/buildThenRecheck\(\{\s*build: tauriBuild,/);
    // ⚠ The one other call is the branch with no stage: not Windows.
    const direct = [...source.matchAll(/\btauriBuild\(\)/g)];
    expect(direct).toHaveLength(1);
    expect(source.slice(0, direct[0].index)).toMatch(/if \(bundledLock === undefined\) \{\s*$/);
  });
});
