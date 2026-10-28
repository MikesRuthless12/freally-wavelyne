/**
 * ⛔⛔ **`npm run version:set` — EVERY FILE THAT CARRIES THE VERSION, OR NONE**
 * (TASK-336). Each rule is held on a small planted workspace: the four files
 * set, nothing else in them moved, a member with its own version and a crate of
 * somebody else's left alone, and a version the ladder cannot carry refused
 * with nothing written.
 */

import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import { readVersions } from './lib/version.mjs';
import { planVersion } from './version-set.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

const PACKAGE = `{
  "name": "freally-wavelyne",
  "private": true,
  "version": "1.0.0",
  "scripts": {
    "build": "vite build"
  },
  "dependencies": {
    "react": "^19.0.0"
  }
}
`;

const LOCK = `{
  "name": "freally-wavelyne",
  "version": "1.0.0",
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "": {
      "name": "freally-wavelyne",
      "version": "1.0.0",
      "dependencies": {
        "react": "^19.0.0"
      }
    },
    "node_modules/react": {
      "version": "1.0.0",
      "license": "MIT"
    }
  }
}
`;

const CARGO = `[workspace]
resolver = "2"
members = [
  "src-tauri",
  "crates/own",
]

[workspace.package]
version = "1.0.0"
edition = "2021"

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
`;

const CARGO_LOCK = `version = 4

[[package]]
name = "freally-wavelyne"
version = "1.0.0"
dependencies = [
 "own-crate",
]

[[package]]
name = "own-crate"
version = "0.3.0"

[[package]]
name = "freally-wavelyne"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abc"
`;

const roots = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** A workspace with `files` laid over the defaults. */
function workspace(files = {}) {
  const root = mkdtempSync(join(tmpdir(), 'version-set-'));
  roots.push(root);
  const all = {
    'package.json': PACKAGE,
    'package-lock.json': LOCK,
    'Cargo.toml': CARGO,
    'Cargo.lock': CARGO_LOCK,
    'src-tauri/Cargo.toml':
      '[package]\nname = "freally-wavelyne"\nversion.workspace = true\nrust-version.workspace = true\n',
    'crates/own/Cargo.toml': '[package]\nname = "own-crate"\nversion = "0.3.0"\n',
    'src-tauri/tauri.conf.json': '{ "productName": "Freally Wavelyne" }\n',
    ...files,
  };
  for (const [path, text] of Object.entries(all)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

const written = (plan) => Object.fromEntries(plan.writes.map(({ file, text }) => [file, text]));

describe('version:set', () => {
  it('⛔⛔ sets the four files and moves nothing else in them', () => {
    const plan = planVersion(workspace(), '0.7.0');
    expect(plan.problems).toEqual([]);
    expect(plan.from).toBe('1.0.0');
    const files = written(plan);
    expect(Object.keys(files).sort()).toEqual([
      'Cargo.lock',
      'Cargo.toml',
      'package-lock.json',
      'package.json',
    ]);
    expect(files['package.json']).toBe(PACKAGE.replace('"version": "1.0.0"', '"version": "0.7.0"'));
    // ⚠ The root and packages[""], and not a dependency that happens to be at 1.0.0.
    expect(files['package-lock.json']).toBe(
      LOCK.replace(
        '  "version": "1.0.0",\n  "lockfileVersion"',
        '  "version": "0.7.0",\n  "lockfileVersion"',
      ).replace(
        '"name": "freally-wavelyne",\n      "version": "1.0.0"',
        '"name": "freally-wavelyne",\n      "version": "0.7.0"',
      ),
    );
    expect(JSON.parse(files['package-lock.json']).packages['node_modules/react'].version).toBe(
      '1.0.0',
    );
    expect(files['Cargo.toml']).toBe(CARGO.replace('version = "1.0.0"', 'version = "0.7.0"'));
    // ⛔ The member at the new version; its own-versioned neighbour and the
    // registry crate of the same name untouched.
    expect(files['Cargo.lock']).toBe(CARGO_LOCK.replace('version = "1.0.0"', 'version = "0.7.0"'));
  });

  it('takes the tag spelling, and keeps CRLF where the file has it', () => {
    const crlf = CARGO.replaceAll('\n', '\r\n');
    const plan = planVersion(workspace({ 'Cargo.toml': crlf }), 'v1.0.0-rc.2');
    expect(plan.problems).toEqual([]);
    expect(written(plan)['Cargo.toml']).toBe(
      crlf.replace('version = "1.0.0"', 'version = "1.0.0-rc.2"'),
    );
  });

  it('⛔⛔ refuses a version the ladder cannot carry, and plans no write', () => {
    for (const [given, why] of [
      ['1.0', /cannot carry/],
      ['1.0.0-alpha', /cannot carry/],
      ['1.0.0RC', /shelved spelling.*v1\.0\.0-rc/],
      ['', /no version/],
    ]) {
      const plan = planVersion(workspace(), given);
      expect(plan.writes, given).toEqual([]);
      expect(plan.problems.join('\n'), given).toMatch(why);
    }
  });

  it('⛔ refuses a Tauri config that carries a version of its own', () => {
    const root = workspace({ 'src-tauri/tauri.conf.json': '{ "version": "1.0.0" }\n' });
    const plan = planVersion(root, '0.7.0');
    expect(plan.problems.join('\n')).toMatch(/tauri\.conf\.json carries a "version"/);
  });

  it('⛔ refuses a lockfile it cannot set exactly, rather than writing a guess', () => {
    const root = workspace({ 'package-lock.json': LOCK.replace('    "": {', '    "root": {') });
    expect(planVersion(root, '0.7.0').problems.join('\n')).toMatch(/package-lock\.json/);
  });

  it('says when a member is not in Cargo.lock yet, and does not refuse it', () => {
    const plan = planVersion(
      workspace({
        'Cargo.lock': CARGO_LOCK.replace(
          /name = "freally-wavelyne"\nversion = "1\.0\.0"\ndependencies/,
          'name = "x"\nversion = "1.0.0"\ndependencies',
        ),
      }),
      '0.7.0',
    );
    expect(plan.problems).toEqual([]);
    expect(plan.notes.join('\n')).toMatch(/no entry yet for freally-wavelyne/);
  });

  it('⛔ plans this repository’s own files without a problem (planned only, never written)', () => {
    const { npm } = readVersions(ROOT);
    const other = npm === '0.99.0' ? '0.98.0' : '0.99.0';
    const plan = planVersion(ROOT, other);
    expect(plan.problems).toEqual([]);
    expect(plan.writes.map((write) => write.file).sort()).toEqual([
      'Cargo.lock',
      'Cargo.toml',
      'package-lock.json',
      'package.json',
    ]);
  });

  /**
   * ⛔⛔ **The command itself, on a planted workspace ONLY (`--root=`).** ▶ A
   * sabotage run of the refusal case, pointed at this repository, wrote
   * `1.0.0-alpha` into all four of its files (2026-10-28). A test of a writer
   * never runs it on the tree it is checked out in.
   */
  const command = (root, ...args) =>
    spawnSync(
      process.execPath,
      [join(ROOT, 'scripts', 'version-set.mjs'), ...args, `--root=${root}`],
      {
        encoding: 'utf8',
      },
    );

  it('⛔ writes the four files and reads them back', () => {
    const root = workspace();
    const run = command(root, '0.7.0');
    expect(run.status, run.stderr).toBe(0);
    expect(run.stdout).toMatch(/set Cargo\.lock: 1\.0\.0 → 0\.7\.0/);
    expect(readVersions(root)).toEqual({ npm: '0.7.0', cargo: '0.7.0' });
    expect(readFileSync(join(root, 'Cargo.lock'), 'utf8')).toBe(
      CARGO_LOCK.replace('version = "1.0.0"', 'version = "0.7.0"'),
    );
  });

  it('⛔ exits non-zero and writes nothing for a refused version, nor on a dry run', () => {
    const root = workspace();
    const refused = command(root, '1.0.0-alpha');
    expect(refused.status).toBe(1);
    expect(refused.stderr).toMatch(/wrote nothing/);
    const dry = command(root, '0.7.0', '--dry-run');
    expect(dry.status, dry.stderr).toBe(0);
    expect(dry.stdout).toMatch(/would set package\.json/);
    for (const [file, text] of [
      ['package.json', PACKAGE],
      ['package-lock.json', LOCK],
      ['Cargo.toml', CARGO],
      ['Cargo.lock', CARGO_LOCK],
    ]) {
      expect(readFileSync(join(root, file), 'utf8'), file).toBe(text);
    }
  });

  /**
   * ⛔⛔ **`[workspace] members`, read the way Cargo reads it** — a comment is
   * not the end of the list, and `crates/*` is every crate under `crates/`.
   * Each member that fell out of the reading kept its old version in
   * `Cargo.lock`, and nothing said so. All of it through the command, on a
   * planted workspace (`--root=`), never this one.
   */
  const LATE = '[package]\nname = "late-crate"\nversion.workspace = true\n';
  const LATE_LOCK = `${CARGO_LOCK}\n[[package]]\nname = "late-crate"\nversion = "1.0.0"\n`;
  const LATE_SET = LATE_LOCK.replace('version = "1.0.0"', 'version = "0.7.0"').replace(
    'name = "late-crate"\nversion = "1.0.0"',
    'name = "late-crate"\nversion = "0.7.0"',
  );

  it('⛔ reads past a comment holding a `]`, and never takes a commented-out member', () => {
    const root = workspace({
      'Cargo.toml': CARGO.replace(
        '  "src-tauri",\n  "crates/own",\n',
        '  "src-tauri", # the app [its binary]\n' +
          '  # "crates/retired",  gone since 0.6 ]\n' +
          '  "crates/own",\n' +
          '  "crates/late",\n',
      ),
      'crates/late/Cargo.toml': LATE,
      'Cargo.lock': LATE_LOCK,
    });
    const run = command(root, '0.7.0');
    expect(run.status, run.stderr).toBe(0);
    expect(readFileSync(join(root, 'Cargo.lock'), 'utf8')).toBe(LATE_SET);
  });

  it('⛔ expands a `dir/*` member to every crate under it', () => {
    const root = workspace({
      'Cargo.toml': CARGO.replace('  "crates/own",\n', '  "crates/*",\n'),
      'crates/late/Cargo.toml': LATE,
      // ⚠ A folder under the glob with no manifest is not a crate.
      'crates/notes/README.md': 'not a crate\n',
      'Cargo.lock': LATE_LOCK,
    });
    const run = command(root, '0.7.0');
    expect(run.status, run.stderr).toBe(0);
    // ⛔ And `crates/own`, matched too, keeps a version of its own.
    expect(readFileSync(join(root, 'Cargo.lock'), 'utf8')).toBe(LATE_SET);
  });

  it('⚠ leaves out of a glob what `exclude` names, as Cargo does', () => {
    const root = workspace({
      'Cargo.toml': CARGO.replace(
        '  "crates/own",\n]\n',
        '  "crates/*",\n]\nexclude = ["crates/late"]\n',
      ),
      'crates/late/Cargo.toml': LATE,
      'Cargo.lock': LATE_LOCK,
    });
    const run = command(root, '0.7.0');
    expect(run.status, run.stderr).toBe(0);
    expect(readFileSync(join(root, 'Cargo.lock'), 'utf8')).toBe(
      LATE_LOCK.replace('version = "1.0.0"', 'version = "0.7.0"'),
    );
  });

  it('⛔⛔ refuses a member it cannot find, and writes nothing', () => {
    for (const [member, why] of [
      ['crates/gone', /crates\/gone/],
      ['plugins/*', /plugins\/\*/],
      ['crates/*-x', /crates\/\*-x/],
    ]) {
      const cargo = CARGO.replace('  "crates/own",\n', `  "crates/own",\n  "${member}",\n`);
      const root = workspace({ 'Cargo.toml': cargo });
      const run = command(root, '0.7.0');
      expect(run.status, member).toBe(1);
      expect(run.stderr, member).toMatch(/wrote nothing/);
      expect(run.stderr, member).toMatch(why);
      expect(readFileSync(join(root, 'Cargo.toml'), 'utf8'), member).toBe(cargo);
      expect(readFileSync(join(root, 'Cargo.lock'), 'utf8'), member).toBe(CARGO_LOCK);
    }
  });
});
