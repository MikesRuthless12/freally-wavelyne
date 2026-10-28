import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { KIT, problems, versionOf } from './check-cursor-kit.mjs';
import { ROOT } from './lib/files.mjs';

/**
 * ⛔ **The Freally cursor kit is the source's, byte for byte** — the gate
 * `ci:local` runs as `cursor-kit` (TASK-339; the owner, 2026-10-23: the ring
 * and dot cursor in every Freally app). These hold the comparison itself, so a
 * gate that could no longer see a changed byte goes red here rather than green
 * for ever — the lesson `check-ui-kit.test.mjs` was written from.
 *
 * ⚠ `check-cursor-kit.mjs` is the kit's own file, copied in by its
 * `sync-kit.mjs`: what is tested here is the copy Wavelyne runs.
 */

const made = [];

/** A scratch copy of the committed kit, to mutate. */
function copy() {
  const dir = mkdtempSync(join(tmpdir(), 'wavelyne-cursor-kit-'));
  made.push(dir);
  cpSync(KIT, dir, { recursive: true });
  return dir;
}

/** Flips the last byte of `file` inside `dir`. */
function flip(dir, file) {
  const path = join(dir, file);
  const bytes = readFileSync(path);
  bytes[bytes.length - 1] ^= 0xff;
  writeFileSync(path, bytes);
}

/** The gate as `ci:local` runs it, with the kit's source taken from `source`. */
function gate(source) {
  return spawnSync('node', ['scripts/check-cursor-kit.mjs'], {
    cwd: ROOT,
    encoding: 'utf8',
    env: { ...process.env, FREALLY_CURSOR_KIT_DIR: source },
  });
}

afterEach(() => {
  for (const dir of made.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe('the cursor kit gate', () => {
  it('the committed copy is exactly its manifest', () => {
    expect(problems(KIT)).toEqual([]);
  });

  it('a changed byte in the copy is named', () => {
    const dir = copy();
    flip(dir, 'cursor.css');
    expect(problems(dir)).toEqual(["cursor.css is not the kit's (edited?)"]);
  });

  it('a missing file and a stray file are both named', () => {
    const dir = copy();
    rmSync(join(dir, 'cursor.d.ts'));
    writeFileSync(join(dir, 'local.css'), '');
    expect(problems(dir)).toEqual(['cursor.d.ts is missing', 'local.css is not in the kit']);
  });

  it('a manifest whose version is not the hash of its files is refused', () => {
    const dir = copy();
    const at = join(dir, 'manifest.json');
    const manifest = JSON.parse(readFileSync(at, 'utf8'));
    expect(versionOf(manifest.files)).toBe(manifest.version);
    writeFileSync(at, `${JSON.stringify({ ...manifest, version: '000000000000' }, null, 2)}\n`);
    expect(problems(dir)).toEqual([
      "the manifest's version 000000000000 is not the hash of its files",
    ]);
  });

  it('a kit with no manifest is refused', () => {
    const dir = copy();
    rmSync(join(dir, 'manifest.json'));
    expect(problems(dir)).toEqual([expect.stringMatching(/has no manifest\.json$/)]);
  });

  it('the gate passes on this tree', () => {
    // ⚠ Against the copy as its own source: a sibling `Freally Bugs` that has
    // moved on is the kit's news, not this repository's defect — the next test
    // holds that refusal on a scratch source.
    const run = gate(KIT);
    expect(run.status, run.stderr).toBe(0);
    expect(run.stdout).toMatch(/the Freally cursor kit [0-9a-f]{12} \(3 files\), byte for byte/);
  });

  it('⛔ a source that moved on (a new version) fails the gate', () => {
    const source = copy();
    const at = join(source, 'manifest.json');
    const manifest = JSON.parse(readFileSync(at, 'utf8'));
    writeFileSync(at, `${JSON.stringify({ ...manifest, version: '000000000000' }, null, 2)}\n`);
    const run = gate(source);
    expect(run.status).toBe(1);
    expect(run.stderr).toMatch(/src\/cursor-kit is [0-9a-f]{12}, the kit's source is 000000000000/);
  });
});
