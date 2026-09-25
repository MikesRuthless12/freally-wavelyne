#!/usr/bin/env node
/**
 * ⛔ **`npm run docs:shots` — THE ONE DOOR THAT REWRITES `docs/img/`.**
 *
 * ▶ Review, 2026-09-24 (CRH10). The documentation screenshots used to be
 * written by default, so the ordinary `npm run test:e2e` — a bare
 * `playwright test`, every project — silently re-rendered them over the
 * reviewed ones. ⚠ The spec now compares unless `DOCS_SHOTS=write`, and this
 * is where that is set: a script rather than `DOCS_SHOTS=write playwright …` in
 * `package.json`, because that syntax does not exist in `cmd.exe` and this
 * project adds no dependency to paper over it.
 *
 * Extra arguments are passed to Playwright: `npm run docs:shots -- --grep room`.
 */

import { ROOT } from './lib/files.mjs';
import { launch } from './lib/spawn.mjs';

const run = launch(
  'npx',
  ['playwright', 'test', '--project=docs-shots', ...process.argv.slice(2)],
  {
    cwd: ROOT,
    stdio: 'inherit',
    env: { ...process.env, DOCS_SHOTS: 'write' },
  },
);
process.exit(run.status ?? 1);
