/**
 * ⛔ **The stage's art is the art Handscore built, byte for byte** — Phase M3, TASK-371.
 *
 * `public/models/*.glb` and `public/env/*.hdr` came from Freally Handscore at `7949472`, with the
 * manifests its art scripts write (`scripts/build-models.mjs`, `build-renders.mjs`): each file's
 * size and sha256. Handscore held them with its `art:models:check`; Wavelyne builds no art, so
 * this holds them instead — a model a line-ending rule or a bad copy changed fails here, not as
 * a stage that will not parse in the release app. Vite copies `public/` into `dist/` and Tauri
 * embeds every file of `dist/` in the binary, so these are exactly the files the app serves.
 *
 * ⚠ `wavelyne-score`'s Rust tests read the same models' manifest from a copy of their own
 * (`crates/wavelyne-score/tests/page/models-manifest.json`, `fretted_models.rs`, Phase M1);
 * the two must not drift apart.
 */

import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const ROOT = join(__dirname, '..', '..');

interface Manifest {
  /** By name: its file, size and hash (the models'), or by file (the studios'). */
  [name: string]: { file?: string; bytes: number; sha256: string };
}

const read = (path: string) => readFileSync(join(ROOT, path));
const sha256 = (bytes: Buffer) => createHash('sha256').update(bytes).digest('hex');

describe('⛔ the stage’s models and studios (TASK-371)', () => {
  const models = JSON.parse(read('public/models/manifest.json').toString('utf8')) as {
    models: Manifest;
  };
  const studios = JSON.parse(read('public/env/manifest.json').toString('utf8')) as {
    files: Manifest;
  };

  it('are each the bytes their manifest names', () => {
    const named = Object.entries(models.models).map(([id, entry]) => [
      `public/models/${entry.file ?? `${id}.glb`}`,
      entry,
    ]);
    const lit = Object.entries(studios.files).map(([file, entry]) => [`public/env/${file}`, entry]);
    // ⛔ The stage's first sixteen (TASK-371), then Phase M14.2's: the synth (TASK-951) and the
    // keys family's nine (TASK-952), the mallets' four (TASK-956), the brass's first two (TASK-959).
    expect(named).toHaveLength(32);
    expect(lit).toHaveLength(2);
    for (const [path, entry] of [...named, ...lit] as [string, Manifest[string]][]) {
      const bytes = read(path);
      expect(bytes.byteLength, path).toBe(entry.bytes);
      expect(sha256(bytes), path).toBe(entry.sha256);
    }
  });

  it('are every file there is: nothing beside them the manifests do not name', () => {
    const glbs = readdirSync(join(ROOT, 'public', 'models')).filter((f) => f.endsWith('.glb'));
    expect(glbs.sort()).toEqual(
      Object.entries(models.models)
        .map(([id, entry]) => entry.file ?? `${id}.glb`)
        .sort(),
    );
    const hdrs = readdirSync(join(ROOT, 'public', 'env')).filter((f) => f.endsWith('.hdr'));
    expect(hdrs.sort()).toEqual(Object.keys(studios.files).sort());
  });

  it('are described the same to wavelyne-score’s Rust tests as to the page', () => {
    expect(read('crates/wavelyne-score/tests/page/models-manifest.json')).toEqual(
      read('public/models/manifest.json'),
    );
  });
});
