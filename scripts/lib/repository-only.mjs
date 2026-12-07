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
import { existsSync } from 'node:fs';
import { join } from 'node:path';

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
  {
    name: 'The `frontend-design` skill',
    paths: ['.claude/skills/frontend-design/'],
    licence: 'Apache-2.0',
    credit:
      '`.claude/skills/frontend-design/` is the `frontend-design` skill of Anthropic’s skills ' +
      'repository, word for word (both files checked by their SHA-256 on 2026-12-05), under the ' +
      'Apache License 2.0, whose text is beside it in `LICENSE.txt`. Source: ' +
      '<https://github.com/anthropics/skills/tree/main/skills/frontend-design>.',
  },
  {
    name: 'The `security-audit` skill',
    paths: ['.claude/skills/security-audit-skill-main/'],
    licence: 'MIT',
    credit:
      '`.claude/skills/security-audit-skill-main/` is the `security-audit` skill by Cloudflare, Inc., ' +
      'under the MIT License, its text and copyright notice (Copyright (c) 2025-2026 Cloudflare, ' +
      'Inc.) beside it in `LICENSE`. Source: <https://github.com/cloudflare/security-audit-skill>.',
  },
  {
    name: 'The `ui-ux-pro-max` skill',
    paths: ['.claude/skills/ui-ux-pro-max/'],
    licence: 'MIT',
    credit:
      '`.claude/skills/ui-ux-pro-max/` is the `ui-ux-pro-max` skill by Next Level Builder, installed ' +
      'from its commit `ccce51c` (`INSTALLED-FROM.txt`), under the MIT License, its text and ' +
      'copyright notice (Copyright (c) 2024 Next Level Builder) beside it in `LICENSE`. **Modified:** ' +
      'a partial copy, some of whose files (`SKILL.md` and several data tables among them) differ ' +
      'from that commit’s. Source: <https://github.com/nextlevelbuilder/ui-ux-pro-max-skill>.',
  },
  {
    name: 'Reticle’s guidance for Claude Code',
    paths: ['.claude/commands/reticle.md', 'RETICLE.md'],
    licence: 'Apache-2.0',
    credit:
      '`.claude/commands/reticle.md`, `RETICLE.md` and the top of the root `CLAUDE.md` (up to its ' +
      'own section *⛔ Reticle cannot verify this product’s real window*, which is the project’s) ' +
      'were written into the repository by Reticle’s `init` (the `@reticlehq/server` package), ' +
      'under the Apache License 2.0. Its NOTICE: *Reticle, Copyright (c) 2026 Reticle Labs.* The ' +
      'licence’s text: <https://www.apache.org/licenses/LICENSE-2.0> (a copy is also in ' +
      '`.claude/skills/frontend-design/LICENSE.txt`). Source: <https://github.com/reticlehq/reticle>.',
  },
];

const covers = (entryPath, file) =>
  entryPath.endsWith('/') ? file.startsWith(entryPath) : file === entryPath;

/**
 * Every file git tracks under `.claude/` that no entry names. ⚠ Tracked only: what goes public is
 * what is committed, and a working copy's own leftovers (worktrees, recovered copies) are not.
 *
 * @param {string} root the repository root
 * @param {readonly { paths: readonly string[] }[]} [entries]
 * @returns {string[]}
 */
export function uncredited(root, entries = REPOSITORY_ONLY) {
  const tracked = execFileSync('git', ['ls-files', '-z', '--', '.claude'], {
    cwd: root,
    encoding: 'utf8',
  })
    .split('\0')
    .map((path) => path.replaceAll('\\', '/'))
    .filter((path) => path !== '');
  return tracked.filter((file) => !entries.some((e) => e.paths.some((p) => covers(p, file))));
}

/**
 * Every entry path that is no longer on disk.
 *
 * @param {string} root the repository root
 * @param {readonly { paths: readonly string[] }[]} [entries]
 * @returns {string[]}
 */
export function vanished(root, entries = REPOSITORY_ONLY) {
  return entries.flatMap((e) => e.paths).filter((path) => !existsSync(join(root, path)));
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
