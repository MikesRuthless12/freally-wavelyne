import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { KIT, problems, sourceProblems } from './check-ui-kit.mjs';
import { ROOT } from './lib/files.mjs';

/**
 * ⛔ **The Freally UI kit is the source's, byte for byte** — the gate
 * `ci:local` runs as `ui-kit` (TASK-204). These hold the comparison itself, so
 * a gate that could no longer see a changed byte goes red here rather than
 * green for ever. ▶ It had no test until the code review of 2026-10-09 found
 * it passing a source edited without a sync.
 */

const made = [];

/** A scratch copy of the committed kit, to mutate. */
function copy() {
  const dir = mkdtempSync(join(tmpdir(), 'wavelyne-ui-kit-'));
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

afterEach(() => {
  for (const dir of made.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe('the UI kit gate', () => {
  it('the committed copy is exactly its manifest', () => {
    expect(problems(KIT)).toEqual([]);
  });

  it('a changed byte in the copy is named', () => {
    const dir = copy();
    flip(dir, 'theme.css');
    expect(problems(dir)).toEqual(["theme.css is not the kit's (edited?)"]);
  });

  it('a stray file in the copy is named', () => {
    const dir = copy();
    writeFileSync(join(dir, 'extra.css'), ':root {}\n');
    expect(problems(dir)).toEqual(['extra.css is not in the kit']);
  });

  it('an identical source passes', () => {
    expect(sourceProblems(copy(), KIT)).toEqual([]);
  });

  it('a source edited WITHOUT a sync is refused, though its manifest still matches', () => {
    // ⛔ The case the gate used to pass: the source's saved manifest is the
    // copy's, so comparing versions alone said "the same".
    const source = copy();
    flip(source, 'theme.css');
    expect(sourceProblems(source, KIT)).toEqual([
      "the kit's source: theme.css is not the kit's (edited?)",
    ]);
  });

  it('a source that moved on (a new version) is refused', () => {
    const source = copy();
    const at = join(source, 'manifest.json');
    const manifest = JSON.parse(readFileSync(at, 'utf8'));
    manifest.version = '000000000000';
    writeFileSync(at, `${JSON.stringify(manifest, null, 2)}\n`);
    expect(sourceProblems(source, KIT)).toEqual([
      "the kit's source: the manifest's version 000000000000 is not the hash of its files",
      expect.stringMatching(/^src\/ui-kit is \w+, the kit's source is 000000000000/),
    ]);
  });

  it('the gate passes on this tree', () => {
    // ⚠ The copy alone: a sibling source that has moved on is the source's
    // news, not this repository's defect (the source checks have their own
    // tests above, on scratch copies).
    const run = spawnSync('node', ['scripts/check-ui-kit.mjs'], {
      cwd: ROOT,
      encoding: 'utf8',
      env: { ...process.env, FREALLY_UI_KIT_DIR: join(tmpdir(), 'wavelyne-no-kit-source') },
    });
    expect(run.status, run.stderr).toBe(0);
    expect(run.stdout).toContain('the Freally UI kit');
  });
});
