import { spawnSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';
import { sha256 } from './lib/playbook.mjs';
import { DEST, TABLE, problems, readManifest } from './sync-ui-sfx.mjs';

/** The committed set: its manifest, every shipped file but the manifest, and the table. */
function committed() {
  const { manifest } = readManifest(DEST);
  const files = new Map(
    readdirSync(DEST)
      .filter((name) => name !== 'manifest.json')
      .map((name) => [name, readFileSync(join(DEST, name))]),
  );
  return { manifest, files, table: readFileSync(TABLE) };
}

/**
 * ⛔ **The interface sounds are the playbook's, byte for byte** — the gate
 * `ci:local` runs as `ui-sfx`. These hold the comparison itself, so a gate that
 * could no longer see a changed byte goes red here rather than green for ever.
 */
describe('the interface sounds are the playbook set', () => {
  it('the committed set is exactly its manifest', () => {
    const { manifest, files, table } = committed();
    expect(manifest.files.length).toBe(7);
    expect(problems(manifest, files, table)).toEqual([]);
  });

  it('a changed byte in a sound is named', () => {
    const { manifest, files, table } = committed();
    const tick = Buffer.from(files.get('ui_tick.wav'));
    tick[tick.length - 1] ^= 0xff;
    files.set('ui_tick.wav', tick);
    expect(problems(manifest, files, table)).toEqual([
      expect.stringMatching(/^ui_tick\.wav is not the playbook's/),
    ]);
  });

  it('a missing sound and a stray file are both named', () => {
    const { manifest, files, table } = committed();
    files.delete('ui_modal_open.wav');
    files.set('ui_extra.wav', Buffer.from('RIFF'));
    expect(problems(manifest, files, table)).toEqual([
      'ui_modal_open.wav is missing',
      'ui_extra.wav is not in the set',
    ]);
  });

  it('a timing table the sounds were not made from is named', () => {
    const { manifest, files, table } = committed();
    expect(sha256(table)).toBe(manifest.motion.sha256);
    const edited = Buffer.from(table.toString('utf8').replace('"ms": 220', '"ms": 221'));
    expect(problems(manifest, files, edited)).toEqual([
      'src/components/motion/motion.json is not the playbook timing table the sounds were made from',
    ]);
    expect(problems(manifest, files, null)).toEqual([
      'src/components/motion/motion.json is missing',
    ]);
  });

  it('a manifest name that is not a plain file name is named (SEC-3)', () => {
    // ⛔ The sync copies what the playbook's manifest lists into public/, which
    // ships in the app: a listed `../` path would write outside the set.
    const { manifest, files, table } = committed();
    const hostile = {
      ...manifest,
      files: [...manifest.files, { path: '../../.github/workflows/ci.yml', bytes: 1, sha256: 'x' }],
    };
    expect(problems(hostile, files, table)).toContain(
      '"../../.github/workflows/ci.yml" is not a plain file name',
    );
  });

  it('the gate passes on this tree', () => {
    const run = spawnSync('node', ['scripts/sync-ui-sfx.mjs', '--check'], {
      cwd: ROOT,
      encoding: 'utf8',
    });
    expect(run.status, run.stderr).toBe(0);
    expect(run.stdout).toContain('7 sounds and the timing table match');
  });
});
