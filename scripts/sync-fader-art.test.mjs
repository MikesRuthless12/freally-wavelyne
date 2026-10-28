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

/**
 * What git does to each path's bytes as it is committed and checked out.
 *
 * ⚠ **One `git check-attr --stdin` for every path**, never one process per
 * file. The per-file form spawned hundreds of gits and crossed vitest's 5 s
 * budget under a full parallel run once the tree grew (Phase M1's imports,
 * 2026-10-28), so a gate went red on time while git's answer was right.
 */
function textAttributes(paths) {
  const out = spawnSync('git', ['check-attr', '--stdin', 'text'], {
    cwd: ROOT,
    encoding: 'utf8',
    input: `${paths.join('\n')}\n`,
  });
  const answers = new Map();
  for (const line of out.stdout.split(/\r?\n/)) {
    const at = line.lastIndexOf(': text: ');
    if (at !== -1) answers.set(line.slice(0, at), line.slice(at + ': text: '.length));
  }
  return paths.map((path) => answers.get(path));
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
    // ⚠ git answers with forward slashes, whatever the platform.
    const paths = files.map((name) => `public/ui/fader/${name}`);
    const attributes = textAttributes(paths);
    files.forEach((name, at) => expect(attributes[at], name).toBe('unset'));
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
