/**
 * ⛔ **What is in the repository and never in the app: other people's files that help work on it.**
 *
 * The guidance Claude Code reads (`.claude/`) and the skills beside it are not built, linked or
 * installed: no lockfile names them, so the notices generator would never find them. They are still
 * other people's work in a repository that goes public, so each is credited under its own licence
 * (the owner, 2026-12-05: *Licensed and credited*; nothing of anyone else's without permission).
 *
 * ⛔ `uncredited` is the guard: a file git tracks under `.claude/` that no entry names fails the
 * notices, so a skill dropped in later is credited the day it arrives, or never committed.
 * `vanished` is its other half: an entry whose files have gone is a credit for nothing.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './files.mjs';

const MIT_TEXT = [
  'Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated',
  'documentation files (the "Software"), to deal in the Software without restriction, including without limitation',
  'the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to',
  'permit persons to whom the Software is furnished to do so, subject to the following conditions:',
  '',
  'The above copyright notice and this permission notice shall be included in all copies or substantial portions of',
  'the Software.',
  '',
  'THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE',
  'WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR',
  'COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR',
  'OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.',
].join('\n');

/**
 * Each entry: its `paths` (a file, or a folder ending in `/`), its licence, and the credit as it
 * is written. ⚠ `text`: a licence's text reproduced under the credit, for a file that carries no
 * licence file of its own.
 */
export const REPOSITORY_ONLY = [
  {
    name: 'Behaviour guidelines for Claude Code',
    paths: ['.claude/CLAUDE.md'],
    licence: 'MIT',
    credit:
      '`.claude/CLAUDE.md` is the `CLAUDE.md` of *andrej-karpathy-skills* by forrestchang, word for ' +
      'word (checked by its SHA-256 on 2026-12-05), under the MIT License as that project states it ' +
      '(its README’s *License* section and its `.claude-plugin/plugin.json`; the project has no ' +
      '`LICENSE` file and gives no copyright line). Source: ' +
      '<https://github.com/multica-ai/andrej-karpathy-skills> (formerly ' +
      '`forrestchang/andrej-karpathy-skills`). The MIT License’s text, as it applies to that file:',
    text: MIT_TEXT,
  },
  // The three skills of `.claude/skills/` and `.claude/commands/reticle.md` were untracked on
  // 2026-12-06 at the owner's word (still on his disk, never in the repository again), so their
  // credits went with them (docs/legal-review.md › *Local copies removed*).
  {
    name: 'Reticle’s guidance for Claude Code',
    paths: ['RETICLE.md'],
    licence: 'Apache-2.0',
    credit:
      '`RETICLE.md` and the top of the root `CLAUDE.md` (up to its own section *⛔ Reticle cannot ' +
      'verify this product’s real window*, which is the project’s) were written into the ' +
      'repository by Reticle’s `init` (the `@reticlehq/server` package), under the Apache License ' +
      '2.0. Its NOTICE: *Reticle, Copyright (c) 2026 Reticle Labs.* Source: ' +
      '<https://github.com/reticlehq/reticle>. The licence’s text, from ' +
      '<https://www.apache.org/licenses/LICENSE-2.0.txt> (SHA-256 `cfc7749b…bc523d30`, ' +
      '2026-12-07), also in `LICENSES/Apache-2.0.txt`:',
    text: readFileSync(join(ROOT, 'LICENSES', 'Apache-2.0.txt'), 'utf8')
      .replace(/\r\n/g, '\n')
      .trimEnd(),
  },
];

const covers = (entryPath, file) =>
  entryPath.endsWith('/') ? file.startsWith(entryPath) : file === entryPath;

/** The files git tracks (under `pathspecs`, or all), `/`-separated. */
const trackedFiles = (root, ...pathspecs) =>
  execFileSync('git', ['ls-files', '-z', '--', ...pathspecs], { cwd: root, encoding: 'utf8' })
    .split('\0')
    .map((path) => path.replaceAll('\\', '/'))
    .filter((path) => path !== '');

/**
 * Every file git tracks under `.claude/` that no entry names. ⚠ Tracked only: what goes public is
 * what is committed, and a working copy's own leftovers (worktrees, recovered copies) are not.
 *
 * @param {string} root the repository root
 * @param {readonly { paths: readonly string[] }[]} [entries]
 * @returns {string[]}
 */
export function uncredited(root, entries = REPOSITORY_ONLY) {
  return trackedFiles(root, '.claude').filter(
    (file) => !entries.some((e) => e.paths.some((p) => covers(p, file))),
  );
}

/**
 * Every entry path git no longer tracks. ⚠ Tracked, not on disk: a file untracked but left in the
 * working copy is gone from what goes public, and GitHub's fresh checkout never has it.
 *
 * @param {string} root the repository root
 * @param {readonly { paths: readonly string[] }[]} [entries]
 * @returns {string[]}
 */
export function vanished(root, entries = REPOSITORY_ONLY) {
  const tracked = trackedFiles(root);
  return entries
    .flatMap((e) => e.paths)
    .filter((path) => !tracked.some((file) => covers(path, file)));
}

/** The notices' last section: the entries, each with its credit and any licence text. */
export function repositoryOnlySection(entries = REPOSITORY_ONLY) {
  return [
    `## In the repository, never in the app (${entries.length})`,
    '',
    'Guidance and skills for working on Freally Wavelyne with Claude Code: never compiled, never ' +
      'linked, never in the installed application.',
    '',
    '| Component | Licence |',
    '|---|---|',
    ...entries.map((e) => `| ${e.name} | ${e.licence} |`),
    '',
    ...entries.flatMap((e) => [
      `- **${e.name}** — ${e.credit}`,
      ...(e.text === undefined
        ? []
        : ['', ...e.text.split('\n').map((line) => (line === '' ? '  >' : `  > ${line}`)), '']),
    ]),
    '',
  ].join('\n');
}
