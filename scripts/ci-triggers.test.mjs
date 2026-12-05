import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

/**
 * ⛔⛔ **GitHub runs Linux and macOS on every push; Windows stays local** (the owner, 2026-12-02/03,
 * the global rule *The local CI runner stays*: *"since i literally only have a Windows laptop now,
 * that i use the Linux and macOS on github … and i can do all the cdp testing and my own testing
 * for Windows 11"*; and 2026-12-04, night: *"a fully green macOS and Linux run on "real" machines
 * with Githubs ci runners"* once Wavelyne is public). A hosted Windows run is by hand or on a tag
 * only. Until the repository is public every commit carries the skip-CI marker, so this trigger
 * runs nothing before then (memory: no macOS runs until public).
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

  it('⛔ runs the Linux gates and the macOS gates on a push', () => {
    expect(runsOnPush('gates-linux')).toBe(true);
    expect(runsOnPush('macos')).toBe(true);
    expect(runner('gates-linux')).toBe('ubuntu-latest');
    expect(runner('macos')).toBe('macos-latest');
  });

  it('⛔ never runs Windows on a push: that is the owner’s own machine', () => {
    expect(runsOnPush('gates-windows')).toBe(false);
  });

  it('builds installers only on a tag or when asked', () => {
    expect(condition('release')).toMatch(/refs\/tags\/v/);
    expect(runsOnPush('release')).toBe(false);
  });
});
