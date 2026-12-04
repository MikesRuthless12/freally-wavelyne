/**
 * ⛔⛔ **NOTHING FLAGGED IS RELEASED** — the global rule *Always legal, always disclosed* (owner,
 * 2026-11-30): the release and publish scripts refuse while `docs/legal-review.md`'s register holds
 * a flagged row, and a test pins that refusal. Freally MIDI Master's `check-legal-flags.mjs` is the
 * reference; this is the same gate over Wavelyne's register (TASK-LEGAL1, 2026-12-04).
 */

import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { describe, expect, it } from 'vitest';

import { openFlags, REVIEW } from './check-legal-flags.mjs';
import { ROOT } from './lib/files.mjs';

const register = (rows) =>
  [
    '# A review',
    '',
    '## The register',
    '',
    '| Feature or part | Verdict | Why | Date |',
    '|---|---|---|---|',
    ...rows,
    '',
    '## The history',
    '',
    '| Not | the | register | table |',
    '|---|---|---|---|',
    '| a row here | flagged | outside the register | 2026-12-04 |',
  ].join('\n');

describe('the legal-flags gate', () => {
  it('finds a flagged row, plain or in bold, and names it', () => {
    const text = register([
      '| The engine | cleared | own code | 2026-12-04 |',
      '| **The lesson starts** | **flagged** | provenance asked | 2026-12-04 |',
      '| AAC decoding | flagged | patents unsearched | 2026-12-04 |',
    ]);
    expect(openFlags(text)).toEqual(['The lesson starts', 'AAC decoding']);
  });

  it('lets cleared, changed and held rows through', () => {
    const text = register([
      '| A | cleared | x | d |',
      '| B | changed (renamed) | x | d |',
      '| C | held | x | d |',
    ]);
    expect(openFlags(text)).toEqual([]);
  });

  it('reads only the register, never a table further down', () => {
    expect(openFlags(register(['| A | cleared | x | d |']))).toEqual([]);
  });

  it('⛔ refuses a review with no register at all (a gate that reads nothing passes everything)', () => {
    expect(() => openFlags('# A review\n\nNo table.\n')).toThrow(/register/);
  });

  it('reads the real review', () => {
    const text = readFileSync(join(ROOT, REVIEW), 'utf8');
    expect(Array.isArray(openFlags(text))).toBe(true);
  });

  it('⛔ exits 1 naming the flag, as a script, when the register holds one', () => {
    const root = mkdtempSync(join(tmpdir(), 'wavelyne-legal-'));
    mkdirSync(join(root, 'docs'));
    writeFileSync(
      join(root, 'docs', 'legal-review.md'),
      register(['| The lesson starts | flagged | provenance | 2026-12-04 |']),
    );
    const run = spawnSync(
      process.execPath,
      [
        '--input-type=module',
        '-e',
        `import { refuseWhileFlagged } from ${JSON.stringify(
          pathToFileURL(join(ROOT, 'scripts', 'check-legal-flags.mjs')).href,
        )}; refuseWhileFlagged(${JSON.stringify(root)}); console.log('went on');`,
      ],
      { encoding: 'utf8' },
    );
    expect(run.status).toBe(1);
    expect(run.stderr).toMatch(/The lesson starts/);
    expect(run.stdout).not.toMatch(/went on/);
  });

  it('⛔ every release script refuses before it builds, signs or uploads anything', () => {
    // Each script's own start, and the first thing it does there.
    for (const [script, start, work] of [
      ['release-local.mjs', 'function main() {', 'readKey()'],
      ['release-linux.mjs', 'if (isMain(import.meta.url)) {', "spawnSync('docker'"],
      ['release-upload.mjs', "from './check-legal-flags.mjs';", 'staged.length'],
    ]) {
      const text = readFileSync(join(ROOT, 'scripts', script), 'utf8');
      const from = text.indexOf(start);
      expect(from, `${script}: its start was not found`).toBeGreaterThan(-1);
      const gate = text.indexOf('refuseWhileFlagged()', from);
      const firstWork = text.indexOf(work, from);
      expect(gate, `${script} never asks`).toBeGreaterThan(-1);
      expect(firstWork, `${script}: its first work was not found`).toBeGreaterThan(-1);
      expect(gate, `${script} asks only after it has started`).toBeLessThan(firstWork);
    }
    // The release workflow builds nothing (the release is built on the key-holding machine); its
    // first job reads the tag, and the gate runs before that, so no later job starts.
    const workflow = readFileSync(join(ROOT, '.github/workflows/release.yml'), 'utf8');
    const gate = workflow.indexOf('run: node scripts/check-legal-flags.mjs');
    expect(gate, 'the release workflow never asks').toBeGreaterThan(-1);
    expect(gate).toBeLessThan(workflow.indexOf('node scripts/check-version.mjs'));
    expect(gate).toBeLessThan(workflow.indexOf('gh release download'));
  });
});
