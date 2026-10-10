import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import { isPlainPath } from './lib/playbook.mjs';
import { DEST, problems, setFiles } from './sync-fader-art.mjs';

/**
 * Whether this tree is a git checkout. ⚠ The Linux leg copies the tree into
 * its container without `.git`, where git has no attributes to report; there
 * this says so and skips, as the other git-bound checks do.
 */
const inGit =
  spawnSync('git', ['rev-parse', '--is-inside-work-tree'], {
    cwd: ROOT,
    encoding: 'utf8',
  }).stdout.trim() === 'true';

/** What git does to `path`'s bytes as it is committed and checked out. */
function textAttribute(path) {
  const out = spawnSync('git', ['check-attr', 'text', '--', path], {
    cwd: ROOT,
    encoding: 'utf8',
  });
  return out.stdout.trim().split(': ').pop();
}

/**
 * ⛔ The hardware set is held to the playbook byte for byte
 * (`sync-fader-art.mjs --check`), so git must keep its bytes as they are
 * (code review, 2026-10-06): `* text=auto eol=lf` turned `hardware.json`'s
 * CRLF into LF on commit, and every fresh clone failed the gate.
 */
describe('the hardware set in git', () => {
  it.skipIf(!inGit)('is never normalised: every file kept as the playbook wrote it', () => {
    const files = [...setFiles(DEST), 'manifest.json'];
    expect(files.filter((f) => f.startsWith('light/')).length).toBeGreaterThan(0);
    for (const name of files) {
      expect(textAttribute(join('public', 'ui', 'fader', name)), name).toBe('unset');
    }
  });
});

/**
 * ⛔ **The gate sees every file it ships** (code review, 2026-10-09, CRF-9): a
 * stray inside `dark/` or `light/` — a `.png` left by a hand copy, a
 * subfolder — used to pass, because only the set's own kinds were listed.
 */
describe('the hardware set gate', () => {
  const manifest = () => JSON.parse(readFileSync(join(DEST, 'manifest.json'), 'utf8'));

  it('the committed set is exactly its manifest', () => {
    expect(problems(manifest(), DEST)).toEqual([]);
  });

  it('a stray inside a variant is named', () => {
    const dir = mkdtempSync(join(tmpdir(), 'wavelyne-fader-'));
    try {
      cpSync(DEST, dir, { recursive: true });
      writeFileSync(join(dir, 'dark', 'old.png'), 'not part of the set');
      expect(problems(manifest(), dir)).toEqual(['dark/old.png is not in the set']);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

/** ⛔ SEC-3: what a sibling manifest names is untrusted. */
describe('a synced name', () => {
  it('is one plain file name', () => {
    expect(isPlainPath('ui_tick.wav')).toBe(true);
    for (const hostile of [
      '../x.wav',
      '..',
      'a/b.wav',
      '/etc/passwd',
      'C:\\x.wav',
      'dark/knob.webp',
      '',
      7,
    ]) {
      expect(isPlainPath(hostile), String(hostile)).toBe(false);
    }
  });
});
