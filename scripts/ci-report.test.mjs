/**
 * ⛔⛔ **THE RUNNER'S REPORT, GATE BY GATE — TASK-336.** `ci-local.mjs` and
 * `ci-linux.mjs` print every gate the moment it finishes and a last line with
 * the count and the minutes, in the shapes `~/.claude/ci-gates.mjs` reads.
 *
 * ⚠ Both runners run CI at import time, so what they print is built in
 * `scripts/lib/ci-report.mjs` and driven here. Where this machine has the
 * fleet's parser (the owner's; never on CI or in the Linux container), the
 * lines are put through it as well: a gate printed live AND in the table must
 * be counted once, and the container's own summary must not end the leg.
 */

import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import {
  IN_THE_CONTAINER,
  countsOf,
  gateLine,
  legOf,
  noGateLine,
  startLine,
  streamTail,
  summaryFrom,
  summaryLine,
  tableRow,
} from './lib/ci-report.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CI_GATES = join(homedir(), '.claude', 'ci-gates.mjs');

/** A run of four: two green, one red, one skipped. */
const RESULTS = [
  { id: 'fmt', title: 'cargo fmt', state: 'passed', seconds: 1.2 },
  { id: 'cargo-test', title: 'cargo test', state: 'passed', seconds: 311.5 },
  { id: 'clippy', title: 'clippy -D warnings', state: 'failed', seconds: 42, note: 'exit 101' },
  {
    id: 'e2e',
    title: 'Playwright e2e',
    state: 'skipped',
    note: 'Playwright is off — run with --playwright',
  },
];

/** What `ci-local.mjs` prints for that run: each gate live, a gate's own noise, the table, the last line. */
function runLog(leg = 'ci:local') {
  const lines = [];
  for (const result of RESULTS) {
    if (result.state !== 'skipped') lines.push(startLine(result.title), '   Compiling things');
    lines.push(gateLine(result));
  }
  const width = Math.max(...RESULTS.map((r) => r.title.length), 24);
  lines.push('─'.repeat(width + 30), ...RESULTS.map((r) => tableRow(r, width)));
  lines.push('─'.repeat(width + 30), '', summaryLine(leg, countsOf(RESULTS), 370));
  return `${lines.join('\n')}\n`;
}

const dirs = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** `ci-gates.mjs report` over `text`, logged under a ci-gates log name in a fresh folder. */
function report(text, name = 'ci-local-full-20261028-0000.log') {
  const dir = mkdtempSync(join(tmpdir(), 'ci-gates-'));
  dirs.push(dir);
  writeFileSync(join(dir, name), text);
  const run = spawnSync(process.execPath, [CI_GATES, 'report', join(dir, name)], {
    encoding: 'utf8',
  });
  return `${run.stdout}${run.stderr}`;
}

describe('the lines a gate prints', () => {
  it('⛔ says each gate as it finishes, passed, red or skipped, with its seconds', () => {
    expect(gateLine(RESULTS[1])).toBe('▶ cargo test … pass (311.5s)');
    expect(gateLine(RESULTS[2])).toBe('▶ clippy -D warnings … FAIL (42.0s) — exit 101');
    expect(gateLine(RESULTS[3])).toBe(
      '▶ Playwright e2e … skip (0.0s) — Playwright is off — run with --playwright',
    );
    expect(startLine('cargo test')).toBe('▶ cargo test …');
  });

  it('⛔ refuses a state no gate can be in, rather than printing it as something', () => {
    expect(() => gateLine({ title: 'x', state: 'pending' })).toThrow(/pending/);
  });

  it('keeps the table row the runner has always printed', () => {
    expect(tableRow(RESULTS[1], 24)).toBe(`  ok    ${'cargo test'.padEnd(24)}   311.5s`);
    // ⚠ No time, so the fleet's parser reads nothing here: the live line counts it.
    expect(tableRow(RESULTS[3], 24)).toBe(
      ` skip   ${'Playwright e2e'.padEnd(24)}${' '.repeat(11)}Playwright is off — run with --playwright`,
    );
  });
});

describe('the last line: the count and the minutes', () => {
  it('⛔ counts every gate the run reached, names the red by id, says the skipped', () => {
    expect(summaryLine('ci:local', countsOf(RESULTS), 370)).toBe(
      'ci:local: 2 of 4 gates green · 1 red (clippy) · 1 skipped · 6.2 min',
    );
    const green = RESULTS.filter((r) => r.state !== 'failed');
    expect(summaryLine('ci:local', countsOf(green), 30)).toBe(
      'ci:local: 2 of 3 gates green · 0 red · 1 skipped · 0.5 min',
    );
  });

  it('⛔ reads its own line back, the last one in the text, through the colours', () => {
    const inner = summaryLine(IN_THE_CONTAINER, countsOf(RESULTS), 370);
    expect(summaryFrom(`${runLog()}\n\x1b[32m${inner}\x1b[0m\n`)).toEqual({
      leg: IN_THE_CONTAINER,
      green: 2,
      total: 4,
      redIds: ['clippy'],
      skipped: 1,
      minutes: 6.2,
    });
  });

  it('⛔⛔ finds the summary when a pipe splits the line inside a `·`', () => {
    // ⚠ `·` is two bytes in UTF-8 (C2 B7), and a pipe cuts wherever its buffer
    // ends. Each half decoded on its own is U+FFFD, the line stops matching,
    // and the leg says "no gate reported" over a run that reported. The log's
    // only summary is its last line, so no intact copy elsewhere can answer.
    const bytes = Buffer.from(runLog(IN_THE_CONTAINER), 'utf8');
    const line = `${summaryLine(IN_THE_CONTAINER, countsOf(RESULTS), 370)}\n`;
    const dot = Buffer.from('·', 'utf8');
    const lineAt = bytes.length - Buffer.byteLength(line);
    expect(bytes.subarray(lineAt).toString('utf8')).toBe(line);
    for (const at of [bytes.indexOf(dot, lineAt), bytes.lastIndexOf(dot)]) {
      const tail = streamTail();
      tail.push(bytes.subarray(0, at + 1));
      tail.push(bytes.subarray(at + 1));
      const text = tail.end();
      expect(summaryFrom(text), `cut inside the · at byte ${at}`).toMatchObject({
        green: 2,
        total: 4,
        redIds: ['clippy'],
      });
      expect(text, `cut inside the · at byte ${at}`).not.toContain('\uFFFD');
    }
    // ⚠ And a byte at a time: every cut a pipe could make, at once.
    const trickle = streamTail();
    for (const byte of bytes) trickle.push(Buffer.from([byte]));
    expect(trickle.end()).toBe(bytes.toString('utf8'));
  });

  it('keeps only the last `limit` characters of what it was fed', () => {
    const tail = streamTail(8);
    tail.push(Buffer.from('0123456789'));
    tail.push('ab');
    expect(tail.end()).toBe('456789ab');
  });

  it('⛔ has no count for a run that never reported one', () => {
    expect(summaryFrom('── npm ci ──\nnpm ERR! network\n')).toBeUndefined();
  });

  it('⛔ reads a stopped run’s line back with its reason, and ci:linux says it on', () => {
    const why = 'no gate ran: the version number disagrees with itself';
    const line = noGateLine(IN_THE_CONTAINER, 'the version number disagrees with itself', 3);
    expect(line).toBe(`the container: 0 of 0 gates green · 0 red · 0 skipped · 0.1 min — ${why}`);
    const read = summaryFrom(`── the gates ──\n${line}\n`);
    expect(read).toEqual({
      leg: IN_THE_CONTAINER,
      green: 0,
      total: 0,
      redIds: [],
      skipped: 0,
      minutes: 0.1,
      reason: why,
    });
    expect(summaryLine('ci:linux', read, 90)).toBe(
      `ci:linux: 0 of 0 gates green · 0 red · 0 skipped · 1.5 min — ${why}`,
    );
  });

  it('labels the container’s run so it is not mistaken for a leg', () => {
    expect(legOf({})).toBe('ci:local');
    expect(legOf({ WAVELYNE_CI_LEG: 'container' })).toBe(IN_THE_CONTAINER);
  });

  it('⛔ is what both runners print last', () => {
    // ⚠ Text, not import: both run CI at import time.
    const local = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
    expect(local).toMatch(/summaryLine\(legOf\(process\.env\), countsOf\(results\), total\)/);
    expect(local).toMatch(/flakyLines\(\);\n {2}lastLine\(\);\n {2}process\.exit\(1\);/);
    expect(local.trimEnd().endsWith('lastLine();')).toBe(true);
    const linux = readFileSync(join(ROOT, 'scripts', 'ci-linux.mjs'), 'utf8');
    expect(linux).toContain("'WAVELYNE_CI_LEG=container'");
    expect(linux).toMatch(/summaryLine\('ci:linux', gates, seconds\)/);
  });
});

/**
 * `ci-local.mjs` run for real, on a stop that is cheap to plant: an `--only` id
 * that names no gate, or `--list`. ⚠ Both exit before the version pre-flight
 * and before any gate, so nothing is built, run or written.
 */
function ciLocal(...args) {
  const env = { ...process.env };
  delete env.WAVELYNE_CI_LEG;
  return spawnSync(process.execPath, [join(ROOT, 'scripts', 'ci-local.mjs'), ...args], {
    cwd: ROOT,
    env,
    encoding: 'utf8',
    timeout: 60_000,
  });
}

/**
 * `ci-linux.mjs` run for real on the one stop that is cheap to plant and touches
 * nothing: a PATH with no `docker` on it. ⚠ Its first check asks Docker and
 * stops there, before an image, a volume, a checkout or a container.
 */
function ciLinuxWithoutDocker() {
  const bare = mkdtempSync(join(tmpdir(), 'ci-linux-no-docker-'));
  dirs.push(bare);
  // ⚠ Windows spells it `Path`, and a `PATH` added beside it replaces nothing.
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => key.toUpperCase() !== 'PATH'),
  );
  env.PATH = bare;
  return spawnSync(process.execPath, [join(ROOT, 'scripts', 'ci-linux.mjs')], {
    cwd: ROOT,
    env,
    encoding: 'utf8',
    timeout: 60_000,
  });
}

describe('⛔⛔ a run stopped before its first gate still ends on its last line', () => {
  it('⛔ an unknown --only id: nothing runs, and the last line says so and why', () => {
    const run = ciLocal('--only=no-such-gate');
    expect(run.status, run.stderr).toBe(1);
    expect(run.stderr).toMatch(/do not exist: no-such-gate/);
    const last = run.stdout.trimEnd().split(/\r?\n/).at(-1);
    expect(summaryFrom(last ?? '')).toMatchObject({
      leg: 'ci:local',
      green: 0,
      total: 0,
      redIds: [],
      skipped: 0,
    });
    expect(last).toMatch(/no gate ran: .*no-such-gate/);
  });

  it('⛔ every failing exit prints it first: the pre-flight, the Playwright list, an id, the plan', () => {
    // ⚠ Text, not import: the other three stops cannot be planted without
    // editing the real tree (its manifests, GATES, ci-plan.mjs).
    const local = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
    const exits = [...local.matchAll(/^(.*)\n\s*process\.exit\(1\);/gm)].map(([, line]) =>
      line.trim(),
    );
    expect(exits.length).toBeGreaterThanOrEqual(2);
    for (const line of exits) expect(line).toMatch(/^lastLine\(\);$|noGateLine\(/);
    const stops = [...local.matchAll(/^\s*noGateRan\(/gm)];
    expect(stops).toHaveLength(4);
  });

  it('⛔ ci:linux: no Docker, nothing starts, and its own last line says so and why', () => {
    const run = ciLinuxWithoutDocker();
    expect(run.status, run.stderr).toBe(1);
    expect(run.stderr).toMatch(/Docker is not running/);
    const last = run.stdout.trimEnd().split(/\r?\n/).at(-1);
    expect(summaryFrom(last ?? ''), `last line: ${last}`).toMatchObject({
      leg: 'ci:linux',
      green: 0,
      total: 0,
      redIds: [],
      skipped: 0,
    });
    expect(last).toMatch(/no gate ran: .*Docker/);
  });

  it('⛔ ci:linux: every exit prints it first: Docker, the image, the shared crates, a throw, a silent container', () => {
    // ⚠ Text, not import: the runner runs at import time, and the other stops
    // cannot be planted without a broken image, a bad tag or a dead container.
    // ⚠ The interactive shell is the one exit with no line: it has no gates,
    // and nobody watches it.
    const linux = readFileSync(join(ROOT, 'scripts', 'ci-linux.mjs'), 'utf8');
    const exits = [...linux.matchAll(/^(.*)\n(.*process\.exit\(.*)$/gm)]
      .map(([, before, exit]) => ({ before: before.trim(), exit: exit.trim() }))
      .filter(({ exit }) => exit !== 'if (SHELL) process.exit(code);');
    expect(exits.length).toBeGreaterThanOrEqual(2);
    for (const { before, exit } of exits) {
      expect(before, `before ${exit}`).toMatch(/noGateLine\(|^say\(last\);$/);
    }
    const stops = [...linux.matchAll(/^\s*noGateRan\(/gm)];
    expect(stops).toHaveLength(4);
    // ⛔ A container that died before its gates reported (rsync, `npm ci`) ends
    // on a summary shape too: `ci:linux: no gate reported — …` was none, and
    // `watch` polled the finished log forever.
    expect(linux).not.toMatch(/`ci:linux: no gate reported/);
    expect(linux).toMatch(/gates === undefined\s*\?\s*noGateLine\('ci:linux'/);
  });

  it('⚠ --list is not a run: it prints the gates and no summary', () => {
    const run = ciLocal('--list');
    expect(run.status, run.stderr).toBe(0);
    expect(run.stdout).toMatch(/^hostproc +Stage the plugin sandbox/m);
    expect(summaryFrom(run.stdout)).toBeUndefined();
  });
});

/**
 * ⚠ The fleet's parser lives in the owner's home, so these run on the owner's
 * machine only. Anywhere else they are skipped, and vitest says so.
 */
describe.skipIf(!existsSync(CI_GATES))('through ~/.claude/ci-gates.mjs', () => {
  it('⛔⛔ counts a gate printed live and in the table ONCE, and reads the minutes', () => {
    const out = report(runLog());
    expect(out).toMatch(/this run: 2 of 4 green in 6\.2 min/);
    expect(out).toMatch(/FAIL: clippy -D warnings/);
    expect(out).toMatch(/SKIP: Playwright e2e/);
    expect(out).toMatch(/cargo test: 5\.2 min/);
  });

  it('⛔ does not end ci:linux at the container’s summary; the leg’s own line does', () => {
    const inner = runLog(IN_THE_CONTAINER);
    // The container has reported and the leg has not: no minutes yet.
    expect(report(inner, 'ci-linux-full-20261028-0000.log')).toMatch(/this run: 2 of 4 green\n/);
    const leg = `${inner}\n${summaryLine('ci:linux', summaryFrom(inner), 555)}\n`;
    expect(report(leg, 'ci-linux-full-20261028-0001.log')).toMatch(
      /this run: 2 of 4 green in 9\.3 min/,
    );
  });

  it('⛔⛔ stops watching a run that stopped before its first gate', () => {
    const run = ciLocal('--only=no-such-gate');
    const dir = mkdtempSync(join(tmpdir(), 'ci-gates-'));
    dirs.push(dir);
    const log = join(dir, 'ci-local-only-20261028-0000.log');
    writeFileSync(log, `${run.stdout}${run.stderr}`);
    // ⚠ `watch` polls until it sees the summary; without one it never exits,
    // and the timeout is what says so.
    const watch = spawnSync(process.execPath, [CI_GATES, 'watch', log], {
      encoding: 'utf8',
      timeout: 15_000,
    });
    expect(watch.status, `${watch.stdout}${watch.stderr}`).toBe(0);
    expect(watch.stdout).toMatch(/^DONE ci:local: 0 of 0 gates green .*no-such-gate/m);
  });
});
