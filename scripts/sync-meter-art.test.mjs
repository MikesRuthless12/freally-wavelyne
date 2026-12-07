import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import { DEST, problems, setFiles } from './sync-meter-art.mjs';

/**
 * Whether this tree is a git checkout. ⚠ The Linux leg copies the tree into its
 * container without `.git`; there this says so and skips, as the hardware
 * set's own test does.
 */
const inGit =
  spawnSync('git', ['rev-parse', '--is-inside-work-tree'], {
    cwd: ROOT,
    encoding: 'utf8',
  }).stdout.trim() === 'true';

const manifest = () => JSON.parse(readFileSync(join(DEST, 'manifest.json'), 'utf8'));

/**
 * ⛔ **The meters are the playbook's, byte for byte** (TASK-865): the VU meter is
 * rendered once, in Blender, and copied in. The gate (`sync-meter-art.mjs
 * --check`) holds every file to the manifest; these hold the gate.
 */
describe('the meters set', () => {
  it('ships the anchors and the four layers the meter is stacked from', () => {
    expect(setFiles(DEST)).toEqual([
      'meters.json',
      'vu_cover.webp',
      'vu_face.webp',
      'vu_needle.webp',
      'vu_needle_shadow.webp',
    ]);
    const { vu } = JSON.parse(readFileSync(join(DEST, 'meters.json'), 'utf8'));
    // ⚠ Every layer the anchors name is one of the files shipped.
    for (const part of [vu.face, vu.cover, vu.needle, vu.shadow]) {
      expect(setFiles(DEST)).toContain(part.file);
    }
    // ⚠ The scale's law: −20 VU and +3 VU are where the art printed them.
    const at = (value) => vu.zeroDeg + vu.degPerUnit * 10 ** (value / 20);
    for (const mark of vu.marks) expect(at(mark.vu)).toBeCloseTo(mark.deg, 3);
    expect(vu.marks.map((mark) => mark.vu)).toEqual([-20, -10, -7, -5, -3, -2, -1, 0, 1, 2, 3]);
  });

  it('the committed set is exactly its manifest', () => {
    expect(problems(manifest(), DEST)).toEqual([]);
  });

  it('a changed layer, a missing one and a stray are each named', () => {
    const dir = mkdtempSync(join(tmpdir(), 'wavelyne-meters-'));
    try {
      cpSync(DEST, dir, { recursive: true });
      writeFileSync(join(dir, 'vu_needle.webp'), 'not the needle');
      rmSync(join(dir, 'vu_cover.webp'));
      writeFileSync(join(dir, 'old.png'), 'not part of the set');
      mkdirSync(join(dir, 'preview'));
      const found = problems(manifest(), dir);
      expect(found).toContain('vu_cover.webp is missing');
      expect(
        found.some((problem) => problem.startsWith("vu_needle.webp is not the playbook's")),
      ).toBe(true);
      expect(found).toContain('old.png is not in the set');
      expect(found).toContain('preview is not in the set');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it.skipIf(!inGit)('is never normalised by git: every file kept as the playbook wrote it', () => {
    const files = [...setFiles(DEST), 'manifest.json'];
    const out = spawnSync('git', ['check-attr', '--stdin', 'text'], {
      cwd: ROOT,
      encoding: 'utf8',
      input: `${files.map((name) => `public/ui/meters/${name}`).join('\n')}\n`,
    });
    const answers = out.stdout.split(/\r?\n/).filter((line) => line.includes(': text: '));
    expect(answers).toHaveLength(files.length);
    for (const line of answers) expect(line.endsWith(': text: unset'), line).toBe(true);
  });
});
