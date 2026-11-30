/**
 * ⛔ **The runner's report reaches its reader whole** (676's ci:linux, 2026-11-22): a failing
 * binary's output stopped at a pipe's 64 KB, and the second failure's never appeared, so the
 * run said *2 FAILED* and showed neither cause. Reproduced in the CI image: one 150 KB write to
 * a Linux pipe, then `process.exit`, delivered 65,586 bytes and the first header only.
 */

import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { describe, expect, it } from 'vitest';

const LIB = pathToFileURL(join(import.meta.dirname, 'end-run.mjs')).href;

/** As the runner ends: each failure's output in one write, the summary, then `endRun`. */
function runChild(after = '') {
  const child = [
    `import { endRun } from ${JSON.stringify(LIB)};`,
    `const dump = ('x'.repeat(1023) + '\\n').repeat(150);`,
    `process.stderr.write('\\n---- first ----\\n');`,
    `process.stderr.write(dump);`,
    `process.stderr.write('\\n---- second ----\\n');`,
    `process.stderr.write(dump);`,
    `process.stdout.write('2 FAILED\\n');`,
    `endRun(1);`,
    after,
  ].join('\n');
  return spawnSync(process.execPath, ['--input-type=module', '-e', child], {
    stdio: ['ignore', 'pipe', 'pipe'],
    maxBuffer: 16 * 1024 * 1024,
  });
}

describe('⛔ the run ends once its report is written', () => {
  it('delivers both 150 KB failure dumps through a pipe, then the exit code', () => {
    const run = runChild();
    const err = run.stderr.toString();
    expect(err).toContain('---- second ----');
    expect(err.length).toBe(2 * 150 * 1024 + '\n---- first ----\n\n---- second ----\n'.length);
    expect(run.stdout.toString()).toBe('2 FAILED\n');
    expect(run.status).toBe(1);
  });

  it('⛔ never cuts off what is still queued: a write queued after it still lands', () => {
    // A Windows pipe takes every write at once, so the cut shows there only as this: work the
    // process still had queued when it was told to end. A Linux pipe's unwritten rest is such work.
    const run = runChild(`setImmediate(() => process.stdout.write('queued\\n'));`);
    expect(run.stdout.toString()).toBe('2 FAILED\nqueued\n');
    expect(run.status).toBe(1);
  });
});
