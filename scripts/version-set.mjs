#!/usr/bin/env node
/**
 * ⛔⛔ **`npm run version:set <version>` — THE RUNG'S VERSION, EVERYWHERE THE
 * BUILD READS IT, IN ONE STEP** (THE DEFINITION OF DONE step 3, which said *"no
 * version script in the repo yet: set by hand"*; TASK-336).
 *
 * ▶ By hand it was four files and a lockfile, and the one most often left
 * behind is the one nothing reads until a release: an installer built at the
 * old version updates nobody, because the updater compares the two and never
 * sees a newer build (`WHY_IT_MATTERS` in `scripts/lib/version.mjs`).
 *
 * What carries the version, and what this writes:
 *
 *   package.json          `"version"`
 *   package-lock.json     its root `"version"` and `packages[""].version`
 *   Cargo.toml            `[workspace.package]` `version`: every member
 *                         inherits it, and the binary reports it
 *   Cargo.lock            each workspace member that inherits it
 *                         (`version.workspace = true`), so the next build does
 *                         not rewrite the lock behind the commit
 *
 * ⛔ **`src-tauri/tauri.conf.json` carries NO version, on purpose**: Tauri falls
 * back to the crate's, and `ci-local.mjs`' pre-flight refuses a third copy. So
 * it is checked here (and the updater overlay beside it), never written.
 *
 * ⛔ **Refused, with nothing written:** a version the ladder cannot carry
 * (`versionProblems`, the one rule `check-version.mjs` and the release scripts
 * use), a manifest that cannot be read or would not come out as it went in, and
 * a Tauri config carrying a version. Every file is planned before any is
 * written, so a refusal never leaves a tree that is half one version.
 *
 * Usage:
 *   npm run version:set 0.7.0
 *   node scripts/version-set.mjs v1.0.0-rc.2 --dry-run   (says what it would write)
 */

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { argv, exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';
import {
  readVersions,
  tagOf,
  versionOf,
  versionProblems,
  workspaceVersionLine,
} from './lib/version.mjs';

/** The Tauri configs that must not carry a version of their own. */
const TAURI_CONFIGS = ['src-tauri/tauri.conf.json', 'src-tauri/tauri.updater.conf.json'];

/** `text` split into lines that keep their own endings, so CRLF survives a write. */
const linesOf = (text) => text.split(/(?<=\n)/);

/**
 * The `[workspace.package]` version line of a Cargo.toml set to `version`: the
 * line `readVersions` reads, found by the same scan (`workspaceVersionLine`).
 *
 * @returns {string | undefined} the new text, or undefined when there is no such line
 */
export function setWorkspaceVersion(toml, version) {
  const lines = linesOf(toml);
  const found = workspaceVersionLine(lines);
  if (found === undefined) return undefined;
  lines[found.at] = lines[found.at].replace(/^(version\s*=\s*")[^"]*(")/, `$1${version}$2`);
  return lines.join('');
}

/**
 * ⛔⛔ **`[workspace] members` as Cargo reads it: every string in the array, up
 * to the array's own closing bracket.**
 *
 * ▶ It was a non-greedy `\[([\s\S]*?)\]`, which ends at the first `]` it meets:
 * one inside a comment (`# the app [its binary]`) cut the list short there, and
 * every member below it kept its old version in `Cargo.lock`, silently. ⚠ And a
 * quoted path inside a comment was read as a member. So this walks the array:
 * a `#` outside a string runs to the end of its line, a string is read to its
 * own closing quote, and only the bracket that closes the array ends it.
 *
 * @param {string} manifest the workspace's Cargo.toml
 * @param {'members' | 'exclude'} [key] which of `[workspace]`'s path arrays
 * @returns {string[] | undefined} undefined when the array never closes
 */
export function workspaceMembers(manifest, key = 'members') {
  // ⚠ The `[workspace]` table only, up to the next table header.
  const table = /^\[workspace\][^\S\r\n]*(?:#.*)?$([\s\S]*?)(?=^\s*\[|(?![\s\S]))/m.exec(
    manifest,
  )?.[1];
  const opens = table === undefined ? null : new RegExp(`^\\s*${key}\\s*=\\s*\\[`, 'm').exec(table);
  if (table === undefined || opens === null) return [];
  const paths = [];
  for (let at = opens.index + opens[0].length; at < table.length; at += 1) {
    const char = table[at];
    if (char === ']') return paths;
    if (char === '#') {
      at = table.indexOf('\n', at);
      if (at === -1) return undefined;
    } else if (char === '"' || char === "'") {
      // ⚠ A basic string's `\"` is not its end; a literal string has no escapes.
      let end = at + 1;
      while (end < table.length && table[end] !== char) {
        end += char === '"' && table[end] === '\\' ? 2 : 1;
      }
      if (end >= table.length) return undefined;
      const raw = table.slice(at + 1, end);
      paths.push(char === '"' ? raw.replace(/\\(["\\])/g, '$1') : raw);
      at = end;
    }
  }
  return undefined;
}

/**
 * The workspace members whose version is the workspace's, by package name, and
 * every member that could not be read.
 *
 * ⚠ Read from `[workspace] members` and each member's own `[package]`: a member
 * with a version of its own does not carry the app's and is left alone.
 *
 * ⛔ **A member that cannot be found is a problem, never a skip.** It used to be
 * skipped, which is how `crates/*` — a path no directory has — dropped every
 * crate under `crates/` out of the `Cargo.lock` update without a word. ▶ So a
 * trailing `/*` is expanded to every directory under it that holds a
 * `Cargo.toml` (⚠ Cargo refuses a matched directory with none, so on a tree
 * that builds the two agree), and a path with no manifest, a glob that matches
 * nothing, or a glob of any other shape refuses the run. ⚠ And, as in Cargo,
 * `exclude` takes a crate out of what a glob matched, never out of a path the
 * list names outright.
 *
 * @returns {{ names: string[], problems: string[] }}
 */
export function inheritingMembers(root) {
  const manifest = readFileSync(join(root, 'Cargo.toml'), 'utf8');
  const members = workspaceMembers(manifest);
  const exclude = workspaceMembers(manifest, 'exclude');
  if (members === undefined || exclude === undefined) {
    return { names: [], problems: ['⛔ Cargo.toml: a [workspace] path list never closes its `]`'] };
  }
  const trim = (path) => path.replace(/\/+$/, '');
  const excluded = (dir) =>
    exclude.some((path) => dir === trim(path) || dir.startsWith(`${trim(path)}/`));
  const names = [];
  const problems = [];
  const dirs = [];
  for (const member of members) {
    const glob = /^(.*)\/\*$/.exec(member);
    if (glob !== null && !/[*?[\]{}]/.test(glob[1])) {
      const parent = join(root, glob[1]);
      const found = existsSync(parent)
        ? readdirSync(parent, { withFileTypes: true })
            .filter((entry) => entry.isDirectory())
            .map((entry) => `${glob[1]}/${entry.name}`)
            .filter((dir) => existsSync(join(root, dir, 'Cargo.toml')))
            .sort()
        : [];
      if (found.length === 0) problems.push(`⛔ Cargo.toml: member "${member}" matches no crate`);
      dirs.push(...found.filter((dir) => !excluded(dir)));
    } else if (/[*?[\]{}]/.test(member)) {
      problems.push(
        `⛔ Cargo.toml: member "${member}" is a glob version:set cannot expand (only a trailing /*)`,
      );
    } else if (existsSync(join(root, member, 'Cargo.toml'))) {
      dirs.push(member);
    } else {
      problems.push(`⛔ Cargo.toml: member "${member}" has no ${member}/Cargo.toml`);
    }
  }
  const inherits =
    /^\s*version\s*(?:\.\s*workspace\s*=\s*true|=\s*\{\s*workspace\s*=\s*true\s*\})/m;
  for (const dir of dirs) {
    const own = readFileSync(join(root, dir, 'Cargo.toml'), 'utf8');
    const name = /^\s*name\s*=\s*"([^"]+)"/m.exec(own)?.[1];
    if (name === undefined) problems.push(`⛔ ${dir}/Cargo.toml has no package name`);
    else if (inherits.test(own)) names.push(name);
  }
  return { names, problems };
}

/**
 * ⛔ `Cargo.lock` with every inheriting member at `version`. A member is the
 * `[[package]]` with its name and **no `source`**: a registry or git crate of
 * the same name is somebody else's and keeps its version.
 *
 * @returns {{ text: string, set: string[] }}
 */
export function setLockVersions(lock, members, version) {
  const wanted = new Set(members);
  const lines = linesOf(lock);
  const set = [];
  /** @type {{ name?: string, versionAt?: number, sourced: boolean } | null} */
  let block = null;
  const close = () => {
    if (block?.name === undefined || block.versionAt === undefined || block.sourced) return;
    if (!wanted.has(block.name)) return;
    lines[block.versionAt] = lines[block.versionAt].replace(
      /^(version = ")[^"]*(")/,
      `$1${version}$2`,
    );
    set.push(block.name);
  };
  lines.forEach((line, at) => {
    const bare = line.trimEnd();
    if (bare === '[[package]]') {
      close();
      block = { sourced: false };
      return;
    }
    if (block === null) return;
    if (block.name === undefined && /^name = "/.test(bare)) block.name = /"([^"]+)"/.exec(bare)[1];
    else if (block.versionAt === undefined && /^version = "/.test(bare)) block.versionAt = at;
    else if (/^source = "/.test(bare)) block.sourced = true;
  });
  close();
  return { text: lines.join(''), set };
}

/**
 * A JSON file's text with `paths` (each a list of keys) set to `version`, edited
 * as text so every other byte stays as the formatter left it — then parsed back
 * and compared, so an edit that touched anything else is refused, not written.
 *
 * @returns {string | undefined} undefined when the edit did not come out exactly
 */
function setJsonVersions(text, paths, version) {
  const before = JSON.parse(text);
  let after = text;
  for (const path of paths) {
    // ⚠ A key's own line, found by its indentation: 2 spaces per level.
    const indent = ' '.repeat(2 * path.length);
    const holder = path.slice(0, -1).reduce((object, key) => object?.[key], before);
    const old = holder?.[path.at(-1)];
    if (typeof old !== 'string') return undefined;
    const line = new RegExp(
      `^(${indent}"version": ")${old.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(")`,
      'm',
    );
    // ⚠ The root's key comes first in the file; a nested one is looked for after its parent's key.
    const from =
      path.length === 1
        ? 0
        : after.indexOf(`${' '.repeat(2 * (path.length - 1))}${JSON.stringify(path.at(-2))}: {`);
    if (from === -1) return undefined;
    const head = after.slice(0, from);
    const rest = after.slice(from);
    if (!line.test(rest)) return undefined;
    after = head + rest.replace(line, `$1${version}$2`);
  }
  const expected = structuredClone(before);
  for (const path of paths) {
    path.slice(0, -1).reduce((object, key) => object[key], expected)[path.at(-1)] = version;
  }
  return JSON.stringify(JSON.parse(after)) === JSON.stringify(expected) ? after : undefined;
}

/**
 * ⛔⛔ **EVERYTHING `version:set` WOULD WRITE, OR WHY IT WILL NOT** — planned in
 * full before a byte is written.
 *
 * @param {string} root the repository root
 * @param {string | undefined} given the version as typed: `0.7.0` or `v0.7.0`
 * @returns {{ version: string, from: string | undefined, writes: { file: string, text: string }[],
 *   problems: string[], notes: string[] }}
 */
export function planVersion(root, given) {
  const version = versionOf(String(given ?? '').trim());
  const plan = { version, from: undefined, writes: [], problems: [], notes: [] };
  if (version === '') {
    plan.problems.push('⛔ no version was given: npm run version:set 0.7.0');
    return plan;
  }
  // ⚠ Both manifests are given the version itself, so all `versionProblems`
  // can object to is the version's own spelling, and the first thing it says
  // is that: the ladder's grammar, or the shelved spelling and its successor.
  const [refusal] = versionProblems({ tag: tagOf(version), npm: version, cargo: version });
  if (refusal !== undefined) {
    plan.problems.push(refusal);
    return plan;
  }

  for (const config of TAURI_CONFIGS) {
    const path = join(root, config);
    if (!existsSync(path)) continue;
    if (JSON.parse(readFileSync(path, 'utf8')).version !== undefined) {
      plan.problems.push(
        `⛔ ${config} carries a "version" of its own. Remove it: Tauri falls back to the ` +
          "crate's, and a third copy is a third thing that can be stale on release day.",
      );
    }
  }

  plan.from = readVersions(root).cargo;
  const edit = (file, change, failure) => {
    const path = join(root, file);
    if (!existsSync(path)) {
      plan.problems.push(`⛔ ${file} is not there`);
      return;
    }
    const before = readFileSync(path, 'utf8');
    let after;
    try {
      after = change(before);
    } catch (error) {
      plan.problems.push(
        `⛔ ${file} could not be read: ${error instanceof Error ? error.message : error}`,
      );
      return;
    }
    if (after === undefined) plan.problems.push(`⛔ ${file}: ${failure}`);
    else if (after !== before) plan.writes.push({ file, text: after });
  };

  edit(
    'package.json',
    (text) => setJsonVersions(text, [['version']], version),
    'no "version" to set',
  );
  edit(
    'package-lock.json',
    (text) => setJsonVersions(text, [['version'], ['packages', '', 'version']], version),
    'its root version and packages[""].version could not both be set',
  );
  edit(
    'Cargo.toml',
    (text) => setWorkspaceVersion(text, version),
    'no version line in [workspace.package]',
  );

  const { names: members, problems: unread } = inheritingMembers(root);
  plan.problems.push(...unread);
  if (members.length === 0 && unread.length === 0) {
    plan.problems.push('⛔ no workspace member inherits the version');
  }
  edit(
    'Cargo.lock',
    (text) => {
      const { text: after, set } = setLockVersions(text, members, version);
      // ⚠ A member cargo has not locked yet takes the new version when it does.
      const absent = members.filter((name) => !set.includes(name));
      if (absent.length > 0) {
        plan.notes.push(
          `⚠ Cargo.lock has no entry yet for ${absent.join(', ')}: the next build adds it at ${version}`,
        );
      }
      return after;
    },
    'unreadable',
  );
  return plan;
}

if (isMain(import.meta.url)) {
  const dryRun = argv.includes('--dry-run');
  // ⛔ `--root=` is how its tests run it on a planted workspace. ▶ A sabotage
  // run of the refusal test once ran it here on this repository, at
  // `1.0.0-alpha`, and it wrote all four files: a test of a writer never
  // points at the tree it is checked out in.
  const root = argv.find((arg) => arg.startsWith('--root='))?.slice('--root='.length) ?? ROOT;
  const given = argv.slice(2).find((arg) => !arg.startsWith('--'));
  const plan = planVersion(root, given);
  if (plan.problems.length > 0) {
    console.error('\nversion:set wrote nothing:');
    for (const problem of plan.problems) console.error(`  · ${problem}`);
    exit(1);
  }
  for (const note of plan.notes) console.log(note);
  if (plan.writes.length === 0) {
    console.log(`version:set: already ${plan.version} everywhere; nothing to write`);
    exit(0);
  }
  for (const { file, text } of plan.writes) {
    if (!dryRun) writeFileSync(join(root, file), text);
    console.log(`${dryRun ? 'would set' : 'set'} ${file}: ${plan.from} → ${plan.version}`);
  }
  if (dryRun) exit(0);
  // ⛔ Read back through the release scripts' own reader, not taken on trust.
  const { npm, cargo } = readVersions(root);
  if (npm !== plan.version || cargo !== plan.version) {
    console.error(`⛔ read back: package.json ${npm}, Cargo.toml ${cargo}, wanted ${plan.version}`);
    exit(1);
  }
  console.log(
    `version:set: ${plan.version} (tag ${tagOf(plan.version)}). Next: ` +
      `node scripts/check-version.mjs --tag ${tagOf(plan.version)}, then the documents (step 3).`,
  );
}
