/**
 * ⛔⛔ **WHERE CI TURNS DEBUG INFO OFF, IT TURNS IT OFF FOR THE TESTS TOO** (425.2's review,
 * 2026-11-04).
 *
 * ▶ `.github/workflows/ci.yml` sets `CARGO_PROFILE_DEV_DEBUG: 0` (*"debug info is the majority
 * of the build output and CI never opens a debugger"*), and until TASK-400C the test profile
 * inherited it: `[profile.test]` set only `opt-level`. TASK-400C gave `[profile.test]` its own
 * `debug = "line-tables-only"`, to cut the full debug info a local `ci:local` links — and a
 * profile's own setting beats the one it inherits, so on CI, where the dev override had made it
 * nothing, every test build gained line tables. The speed-up made CI's builds bigger.
 *
 * ⚠ So: when `[profile.test]` names its own `debug`, a CI environment that switches the dev
 * profile's off must switch the test profile's off as well. Read as text, as
 * `cicoverage.test.mjs` reads the same workflow.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const MANIFEST = readFileSync(join(ROOT, 'Cargo.toml'), 'utf8');
const WORKFLOW = readFileSync(join(ROOT, '.github', 'workflows', 'ci.yml'), 'utf8');

/** The body of `[profile.test]` in the workspace manifest, up to the next table. */
function testProfile() {
  const at = MANIFEST.indexOf('\n[profile.test]\n');
  if (at < 0) return '';
  const rest = MANIFEST.slice(at + '\n[profile.test]\n'.length);
  const next = rest.search(/^\[/m);
  return next < 0 ? rest : rest.slice(0, next);
}

/** The value `name` is given in the workflow's top-level `env:` block, if any. */
function workflowEnv(name) {
  const match = new RegExp(`^ {2}${name}: *(\\S+)`, 'm').exec(WORKFLOW);
  return match?.[1];
}

describe('CI builds its tests without debug info', () => {
  it('⛔ finds the dev override it is guarding', () => {
    expect(workflowEnv('CARGO_PROFILE_DEV_DEBUG')).toBe('0');
  });

  it('⛔⛔ turns the test profile off too when it names its own debug', () => {
    const ownDebug = /^debug\s*=/m.test(testProfile());
    expect(
      ownDebug,
      '[profile.test] no longer names its own debug — this test guards nothing',
    ).toBe(true);
    expect(
      workflowEnv('CARGO_PROFILE_TEST_DEBUG'),
      '⛔ [profile.test] sets its own debug, so CARGO_PROFILE_DEV_DEBUG: 0 no longer reaches the ' +
        'test builds: set CARGO_PROFILE_TEST_DEBUG: 0 beside it',
    ).toBe('0');
  });
});
