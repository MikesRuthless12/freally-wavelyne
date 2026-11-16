/**
 * ⛔⛔ **A bindings run that fails, or is killed, leaves `src/bindings` exactly as it was** —
 * 2026-11-15.
 *
 * ▶ `check-bindings.mjs` emptied `src/bindings` and then ran cargo over the whole workspace to
 * write it again. Killed mid-run that night, it left the folder EMPTY — every type the page
 * imports gone — and it came back from git. ⚠ Its restore-on-failure could not help: a killed
 * process runs no `finally`.
 *
 * So these run the gate itself, on a scratch tree, with a fake cargo in `CARGO_WRAPPER`'s place
 * that does what ts-rs does — writes `../../../src/bindings/<Type>.ts` from its crate's folder
 * (`../../src/bindings/` from `src-tauri`'s), relative to `TS_RS_EXPORT_DIR` — and then fails,
 * dies, writes nothing, or finishes a drifted set.
 */
import { spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { cargoCommand } from './lib/cargo.mjs';

const GATE = join(import.meta.dirname, 'check-bindings.mjs');

/** What ts-rs does, run by `cargo test` from each crate's folder. */
const FAKE_CARGO = `
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const write = (crate, up, name, text) => {
  const base = resolve(join(process.cwd(), crate), process.env.TS_RS_EXPORT_DIR ?? './bindings');
  const out = resolve(base, up, 'src', 'bindings');
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, name), text);
};
const crate = (name, text) => write(join('crates', 'fake'), '../../..', name, text);
const mode = process.env.FAKE_CARGO_MODE;
if (mode === 'empty') process.exit(0);
// Half the workspace: one binding changed, one new.
crate('A.ts', 'export type A = "half a run";\\n');
crate('D.ts', 'export type D = number;\\n');
if (mode === 'fail') process.exit(101);
if (mode === 'killed') {
  process.kill(process.ppid, 'SIGKILL');
  // ⚠ Lingers a beat so the gate cannot see cargo end before the kill lands (Windows'
  // TerminateProcess returns before the process is gone), and only a beat: this process holds
  // the test's pipes, which spawnSync waits on, and a 5 s linger timed the tests out on Linux
  // (2026-11-15), where spawnSync waits for every holder of the pipes to let go.
  setTimeout(() => process.exit(1), 1000);
} else {
  // The whole workspace, drifted: A back as it was, B changed, C no longer made, D and the
  // app's T new.
  crate('A.ts', 'export type A = string;\\n');
  crate('B.ts', 'export type B = "changed";\\n');
  write('src-tauri', '../..', 'T.ts', 'export type T = "the app";\\n');
}
`;

/** The tree's own bindings before every run. */
const COMMITTED = {
  'A.ts': 'export type A = string;\n',
  'B.ts': 'export type B = string;\n',
  'C.ts': 'export type C = boolean;\n',
};

/** A day long gone, so a file written again is seen to have been. */
const LONG_AGO = new Date('2026-01-01T00:00:00Z');

let root = '';
let fake = '';

/** Every file in `src/bindings`: its contents and when it was last written. */
function bindings() {
  const dir = join(root, 'src', 'bindings');
  if (!existsSync(dir)) return {};
  return Object.fromEntries(
    readdirSync(dir)
      .sort()
      .map((name) => [
        name,
        { text: readFileSync(join(dir, name), 'utf8'), at: statSync(join(dir, name)).mtimeMs },
      ]),
  );
}

/** The gate on the scratch tree, cargo played by the fake in `mode`. */
function gate(mode) {
  return spawnSync(process.execPath, [GATE, `--root=${root}`], {
    cwd: root,
    env: { ...process.env, CARGO_WRAPPER: fake, FAKE_CARGO_MODE: mode },
    encoding: 'utf8',
    timeout: 60_000,
  });
}

/** What is left in the gate's staging folder. */
function staged() {
  const dir = join(root, 'target', 'bindings-stage');
  return existsSync(dir) ? readdirSync(dir) : [];
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'wavelyne-bindings-'));
  const dir = join(root, 'src', 'bindings');
  mkdirSync(dir, { recursive: true });
  for (const [name, text] of Object.entries(COMMITTED)) {
    writeFileSync(join(dir, name), text);
    utimesSync(join(dir, name), LONG_AGO, LONG_AGO);
  }
  fake = join(root, 'fake-cargo.mjs');
  writeFileSync(fake, FAKE_CARGO);
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

// ⚠ Every case spawns Node twice or more, which a loaded CI machine does slower than vitest's 5 s.
describe(
  'check-bindings: the tree’s bindings are swapped only for a whole run',
  { timeout: 30_000 },
  () => {
    it('⛔ a run whose cargo fails halfway leaves src/bindings exactly as it was', () => {
      const before = bindings();
      const run = gate('fail');
      expect(run.status).toBe(1);
      expect(bindings()).toEqual(before);
      expect(run.stderr).toMatch(/export tests failed/);
      expect(staged()).toEqual([]);
    });

    it('⛔ a run killed halfway leaves src/bindings exactly as it was', () => {
      const before = bindings();
      const run = gate('killed');
      expect(run.status).not.toBe(0);
      expect(bindings()).toEqual(before);
    });

    it('a killed run’s staging is cleared by the next run', () => {
      gate('killed');
      gate('fail');
      expect(staged()).toEqual([]);
    });

    it('⛔ a run that writes nothing is a failure, and leaves src/bindings as it was', () => {
      const before = bindings();
      const run = gate('empty');
      expect(run.status).toBe(1);
      expect(run.stderr).toMatch(/produced no src\/bindings/);
      expect(bindings()).toEqual(before);
    });

    it('a whole run that drifted puts exactly what the Rust wrote in place, and says so', () => {
      const run = gate('drift');
      expect(run.status).toBe(1);
      expect(run.stderr).toMatch(/THE BINDINGS ARE OUT OF DATE/);
      expect(run.stderr).toMatch(/B\.ts — changed/);
      expect(run.stderr).toMatch(/C\.ts — stale/);
      expect(run.stderr).toMatch(/D\.ts — new/);
      expect(run.stderr).toMatch(/T\.ts — new/);
      const after = bindings();
      expect(Object.keys(after)).toEqual(['A.ts', 'B.ts', 'D.ts', 'T.ts']);
      expect(after['A.ts']?.text).toBe(COMMITTED['A.ts']);
      // ⚠ A binding that did not change is not even written again.
      expect(after['A.ts']?.at).toBe(LONG_AGO.getTime());
      expect(after['B.ts']?.text).toBe('export type B = "changed";\n');
      expect(staged()).toEqual([]);
    });
  },
);

describe('cargoCommand: cargo, or the wrapper CARGO_WRAPPER names', () => {
  it('is plain cargo when none is named', () => {
    expect(cargoCommand(['test'], {})).toEqual({ command: 'cargo', args: ['test'], shell: false });
    expect(cargoCommand(['test'], { CARGO_WRAPPER: '  ' }).command).toBe('cargo');
  });

  it('runs a PowerShell wrapper through PowerShell, with cargo’s arguments after it', () => {
    const { command, args } = cargoCommand(['test', '-p', 'x'], {
      CARGO_WRAPPER: 'C:\\a b\\cargo-gate.ps1',
    });
    expect(command).toMatch(/^(powershell\.exe|pwsh)$/);
    expect(args).toEqual([
      '-NoProfile',
      '-ExecutionPolicy',
      'Bypass',
      '-File',
      'C:\\a b\\cargo-gate.ps1',
      'test',
      '-p',
      'x',
    ]);
  });

  it('runs a script through this Node, and anything else as an executable', () => {
    expect(cargoCommand(['test'], { CARGO_WRAPPER: '/x/fake.mjs' })).toEqual({
      command: process.execPath,
      args: ['/x/fake.mjs', 'test'],
      shell: false,
    });
    expect(cargoCommand(['test'], { CARGO_WRAPPER: '/x/cargo-slot' })).toEqual({
      command: '/x/cargo-slot',
      args: ['test'],
      shell: false,
    });
  });

  it('runs a .cmd through cmd.exe as one quoted line', () => {
    expect(cargoCommand(['test', '--lib'], { CARGO_WRAPPER: 'C:\\a b\\cargo-half.cmd' })).toEqual({
      command: '"C:\\a b\\cargo-half.cmd" test --lib',
      args: [],
      shell: true,
    });
  });
});
