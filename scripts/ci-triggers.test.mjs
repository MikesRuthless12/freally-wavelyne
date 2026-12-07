import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

/**
 * ⛔⛔ **GitHub's free standard runners run Windows, macOS and Linux on every push** (the owner,
 * 2026-12-06, the global rule *GitHub's free public runners first*: *"github does the ci runners and
 * only if githubs free public runners cannot be run, then do my own local runners with Windows and
 * Linux"*; *"ensure that all public ci runners pushed to github cannot use actions or my budget"*).
 * Standard runners only, never a "larger" one (billed even on a public repository); installers only
 * on a tag or when asked. The local runners (`ci:local`, `ci:linux`) stay whole as the fallback.
 */

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const TEXT = readFileSync(join(ROOT, '.github', 'workflows', 'ci.yml'), 'utf8').replaceAll(
  '\r\n',
  '\n',
);

/** The workflow's `on:` block: from `on:` to the next top-level key. */
const triggers = /\non:\n([\s\S]*?)\n[a-z]/.exec(TEXT)?.[1] ?? '';

/** One job's block (two-space indented under `jobs:`), up to the next job. */
function job(name) {
  const at = TEXT.indexOf(`\n  ${name}:\n`);
  expect(at, `ci.yml has no job ${name}`).toBeGreaterThan(-1);
  const rest = TEXT.slice(at + name.length + 5);
  const next = rest.search(/\n {2}[a-z][a-z0-9_-]*:\n/);
  return next === -1 ? rest : rest.slice(0, next);
}

/** A job's own `if:` (four spaces in), or undefined when it has none. */
const condition = (name) => /\n {4}if: (.+)/.exec(job(name))?.[1];
const runsOnPush = (name) => {
  const c = condition(name);
  return c === undefined || /github\.event_name == 'push'/.test(c);
};
const runner = (name) => /\n {4}runs-on: (.+)/.exec(job(name))?.[1];

describe('the hosted CI', () => {
  it('⛔ runs on every push and still by hand', () => {
    expect(triggers).toMatch(/^ {2}push:/m);
    expect(triggers).toMatch(/^ {2}workflow_dispatch:/m);
  });

  it('⛔ runs the Windows, Linux and macOS gates on a push', () => {
    expect(runsOnPush('gates-windows')).toBe(true);
    expect(runsOnPush('gates-linux')).toBe(true);
    expect(runsOnPush('macos')).toBe(true);
    expect(runsOnPush('supply-chain')).toBe(true);
    expect(runner('gates-windows')).toBe('windows-latest');
    expect(runner('gates-linux')).toBe('ubuntu-latest');
    expect(runner('macos')).toBe('macos-latest');
  });

  it('⛔ uses only GitHub’s free standard runners, never a larger one that bills', () => {
    const STANDARD = new Set(['ubuntu-latest', 'windows-latest', 'macos-latest']);
    const named = [...TEXT.matchAll(/^\s*(?:runs-on|runner): (.+)$/gm)].map((m) => m[1].trim());
    expect(named.length).toBeGreaterThan(0);
    for (const r of named) {
      if (r.startsWith('${{')) continue; // a matrix variable: its values are named on `runner:` lines
      expect(STANDARD.has(r), `ci.yml names the runner ${r}`).toBe(true);
    }
  });

  it('⛔⛔ runs the Rust tests in shards on all three systems, every one inside 90 minutes', () => {
    // ▶ The owner, 2026-12-07: *"split the Rust tests across parallel jobs so each system
    // finishes inside 90 minutes"*. `cargo-test` lives in the shards and in no gates job.
    const shards = job('rust-tests');
    expect(runsOnPush('rust-tests')).toBe(true);
    expect(shards).toMatch(/\n {8}os: \[linux, windows, macos\]\n/);
    expect(shards).toMatch(/\n {8}shard: \[1, 2, 3, 4\]\n/);
    expect(shards).toMatch(/WAVELYNE_TEST_SHARD: \$\{\{ matrix\.shard \}\}\/4/);
    expect(shards).toMatch(/--only=cargo-test\n/);
    for (const name of ['gates-windows', 'gates-linux', 'macos']) {
      expect(job(name), name).not.toMatch(/--only=[a-z0-9,-]*cargo-test/);
    }
    for (const name of ['gates-windows', 'gates-linux', 'macos', 'rust-tests', 'supply-chain']) {
      const minutes = Number(/\n {4}timeout-minutes: (\d+)/.exec(job(name))?.[1]);
      expect(minutes, `${name}'s time limit`).toBeLessThanOrEqual(90);
    }
  });

  it('builds installers only on a tag or when asked', () => {
    expect(condition('release')).toMatch(/refs\/tags\/v/);
    expect(runsOnPush('release')).toBe(false);
  });
});
