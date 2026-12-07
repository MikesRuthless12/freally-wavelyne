/**
 * What the gate scripts share: one answer to "which files are ours", one
 * answer to "what is in the two lockfiles".
 *
 * ⛔ **These were four separate copies and they had already disagreed.** Each
 * gate hard-coded its own skip list; one missed `playwright-report`, another
 * missed `src-tauri/gen`, a third treated `docs/` as private wholesale while
 * `.gitignore` does not. A gate that scans a different set of files from the
 * gate beside it is a gate whose result nobody can reason about.
 *
 * ⚠ Deliberately dependency-free — Node built-ins only. A gate that needs
 * something installed is a gate that stops running on the day it is needed.
 */

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join, relative } from 'node:path';

/** The repository root, from this file's own location. */
export const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

/**
 * Directories no gate ever wants to look inside.
 *
 * ⚠ Build output and vendored trees only. ⛔ **Privacy is NOT decided here** —
 * that is `.gitignore`'s job and `withoutIgnored()` asks git. A second private
 * list would be a second thing to keep in step with the first.
 */
export const BUILD_DIRECTORIES = new Set([
  'node_modules',
  'target',
  'dist',
  '.git',
  'playwright-report',
  'test-results',
  'gen', // src-tauri/gen — Tauri regenerates it on every build
  // ⚠ `.claude/worktrees/<agent>/`: whole other checkouts of this repository that parallel
  // builder agents work in (M12–M14). Scanning them reports every file twice and their
  // half-built work as ours; they are git-excluded locally, and the walk skips them too.
  'worktrees',
]);

/** A repo-relative path with forward slashes, on every platform. */
export const repoPath = (path) => relative(ROOT, path).replaceAll('\\', '/');

/**
 * Every file under `dir`, recursively.
 *
 * @param {string} dir
 * @param {{ skip?: Set<string>, match?: RegExp }} [options]
 */
export function walk(dir, options = {}) {
  const skip = options.skip ?? BUILD_DIRECTORIES;
  const { match } = options;
  const out = [];
  const visit = (current) => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      if (skip.has(entry.name)) continue;
      const path = join(current, entry.name);
      if (entry.isDirectory()) visit(path);
      else if (match === undefined || match.test(entry.name)) out.push(path);
    }
  };
  visit(dir);
  return out;
}

/**
 * Drops the files `.gitignore` excludes — i.e. everything that would never
 * reach the public repository.
 *
 * ⛔ One `git check-ignore` for the whole list, not one per file: the per-file
 * form spawns a process per candidate and turns a one-second gate into a
 * thirty-second one, which is how a gate gets moved out of the fast path.
 *
 * ⚠ Forward slashes on **both** sides. `path.relative` returns backslashes on
 * Windows and git echoes back exactly what it was given; comparing one spelling
 * against the other matches nothing, so every private document sails through
 * the filter and gets checked as if it were public. It looks like the filter is
 * working right up until it reports the roadmap.
 */
export function withoutIgnored(paths) {
  if (paths.length === 0) return [];

  // ⛔ `--no-index`: `.gitignore`'s lines decide, tracked or not. Since
  // 2026-11-30 the planning documents are committed (the owner: every doc on
  // GitHub, after the folder that kept them only on one PC was lost), and plain
  // `check-ignore` never calls a tracked file ignored, so the roadmap was read
  // as public again. They are still what `.gitignore` lists, and never published.
  let ignored = new Set();
  try {
    const out = execFileSync('git', ['check-ignore', '--no-index', '--stdin'], {
      cwd: ROOT,
      input: paths.map(repoPath).join('\n'),
      encoding: 'utf8',
    });
    ignored = new Set(out.split(/\r?\n/).filter((line) => line !== ''));
  } catch (error) {
    // git exits 1 when **nothing** matched, which is a success for us.
    if (error.status === 1 && typeof error.stdout === 'string') {
      ignored = new Set(error.stdout.split(/\r?\n/).filter((line) => line !== ''));
    } else {
      throw error;
    }
  }
  return paths.filter((path) => !ignored.has(repoPath(path)));
}

/**
 * ⛔ **Every file a commit would carry**, as git sees it rather than the
 * filesystem: tracked, and untracked but not ignored (one `git add -A` away).
 * Repository paths, forward slashes, sorted, each once.
 *
 * ⚠ `-z`, so git never quotes a path it finds unusual. ⚠ A file deleted from
 * the tree but still in the index leaves with the next commit, so it is not
 * listed.
 *
 * @param {string} [root] the repository root
 * @param {readonly string[]} [pathspec] what to list (`['docs']`); everything by default
 * @returns {string[]}
 */
export function committableFiles(root = ROOT, pathspec = []) {
  const list = (args) =>
    execFileSync('git', [...args, '-z', '--', ...pathspec], {
      cwd: root,
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    })
      .split('\0')
      .map((path) => path.replaceAll('\\', '/'))
      .filter((path) => path !== '');
  const files = new Set([
    ...list(['ls-files']),
    ...list(['ls-files', '--others', '--exclude-standard']),
  ]);
  return [...files].filter((path) => existsSync(join(root, path))).sort();
}

/**
 * The resolved Cargo dependency graph.
 *
 * ⚠ **No `--filter-platform`, deliberately.** Unfiltered is cargo's *widest*
 * view — every target, not the host's — which is what a supply-chain gate
 * needs: a crate linked only on Linux is still linked, and a gate that answered
 * a different question on each of the three CI runners would be worse than no
 * gate. `--all-features` for the same reason: behind a feature flag is still in.
 *
 * ⛔ Both gates call **this**, not `execFileSync` of their own. The flag set is
 * load-bearing, and two copies of it are two gates that can quietly start
 * answering different questions about the same graph.
 *
 * ⚠ `root` and `locked` are for `check-licences.mjs --for`, a bundled plugin's
 * tree (TASK-361B): `--locked`, so its own `Cargo.lock` is read and never
 * re-resolved. ⚠ Wavelyne's own call passes neither, and is unchanged.
 *
 * @param {{ root?: string, locked?: boolean }} [options]
 */
export function cargoGraph({ root = ROOT, locked = false } = {}) {
  const raw = execFileSync(
    'cargo',
    ['metadata', '--format-version', '1', '--all-features', ...(locked ? ['--locked'] : [])],
    { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 },
  );
  return JSON.parse(raw);
}

/** Every crate name in `Cargo.lock`, including duplicates at different versions. */
export function cargoLockNames() {
  const lock = readFileSync(join(ROOT, 'Cargo.lock'), 'utf8');
  return [...lock.matchAll(/^name = "([^"]+)"$/gm)].map((m) => m[1]);
}

/**
 * Every package in `package-lock.json`, deduplicated by name and version.
 *
 * ⚠ The lock's keys are *paths*, and a nested install reads
 * `node_modules/a/node_modules/@scope/b`. The package is the part after the
 * last `node_modules/`, which is the one rule both gates need and neither
 * should be deciding for itself.
 *
 * ⚠ `root` is for `check-licences.mjs --for`, a bundled plugin's tree
 * (TASK-361B), which had grown a copy of this loop of its own.
 *
 * @param {string} [root] the tree whose `package-lock.json` is read
 */
export function npmLockPackages(root = ROOT) {
  const lock = JSON.parse(readFileSync(join(root, 'package-lock.json'), 'utf8'));
  const out = new Map();
  for (const [path, entry] of Object.entries(lock.packages ?? {})) {
    if (path === '' || entry.link === true) continue;
    const index = path.lastIndexOf('node_modules/');
    const name = index === -1 ? path : path.slice(index + 'node_modules/'.length);
    const key = `${name}@${entry.version}`;
    if (!out.has(key)) {
      out.set(key, {
        name,
        version: entry.version ?? '0.0.0',
        licence: entry.license,
        url: entry.resolved ?? `https://www.npmjs.com/package/${name}`,
        dev: entry.dev === true,
      });
    }
  }
  return [...out.values()];
}
