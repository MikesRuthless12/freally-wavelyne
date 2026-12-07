/**
 * ⛔ **Other people's files in the repository are credited, every one** (the owner, 2026-12-05:
 * *Licensed and credited*). `.claude/CLAUDE.md` and the skills beside it are no dependency, so
 * no lockfile names them; `repository-only.mjs` does, and the notices carry it.
 */

import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './files.mjs';
import {
  REPOSITORY_ONLY,
  repositoryOnlySection,
  uncredited,
  vanished,
} from './repository-only.mjs';

describe('⛔ other people’s files in the repository are credited', () => {
  it('names every file git tracks under .claude/, and every file it names is there', () => {
    expect(uncredited(ROOT)).toEqual([]);
    expect(vanished(ROOT)).toEqual([]);
  });

  it('⛔ a skill committed without a credit is named, and a credit for it clears it', () => {
    const repo = mkdtempSync(join(tmpdir(), 'wavelyne-repo-only-'));
    try {
      mkdirSync(join(repo, '.claude', 'skills', 'new-skill'), { recursive: true });
      writeFileSync(join(repo, '.claude', 'skills', 'new-skill', 'SKILL.md'), 'someone else’s\n');
      writeFileSync(join(repo, '.claude', 'CLAUDE.md'), 'guidance\n');
      execFileSync('git', ['init', '-q'], { cwd: repo });
      execFileSync('git', ['add', '-A'], { cwd: repo });
      const only = [{ paths: ['.claude/CLAUDE.md'] }];
      expect(uncredited(repo, only)).toEqual(['.claude/skills/new-skill/SKILL.md']);
      expect(uncredited(repo, [...only, { paths: ['.claude/skills/new-skill/'] }])).toEqual([]);
      expect(vanished(repo, [{ paths: ['.claude/skills/gone/'] }])).toEqual([
        '.claude/skills/gone/',
      ]);
      // ⛔ On disk is not in the repository: a skill untracked but left in the working copy is gone
      // from what goes public, and GitHub's fresh checkout never has it (2026-12-07: the first
      // public CI run was red on four credits this check had passed locally).
      mkdirSync(join(repo, '.claude', 'skills', 'untracked'), { recursive: true });
      writeFileSync(join(repo, '.claude', 'skills', 'untracked', 'SKILL.md'), 'left on disk\n');
      writeFileSync(join(repo, 'LEFT.md'), 'left on disk\n');
      expect(
        vanished(repo, [
          { paths: ['.claude/CLAUDE.md', '.claude/skills/untracked/', 'LEFT.md'] },
          { paths: ['.claude/skills/new-skill/'] },
        ]),
      ).toEqual(['.claude/skills/untracked/', 'LEFT.md']);
    } finally {
      rmSync(repo, { recursive: true, force: true });
    }
  });

  it('⛔ the notices carry the section, the MIT text under the file that has no licence file', () => {
    const notices = readFileSync(join(ROOT, 'THIRD-PARTY-NOTICES.md'), 'utf8').replace(
      /\r\n/g,
      '\n',
    );
    expect(notices.endsWith(repositoryOnlySection())).toBe(true);
    const claude = REPOSITORY_ONLY.find((e) => e.paths.includes('.claude/CLAUDE.md'));
    expect(claude?.licence).toBe('MIT');
    expect(notices).toContain('multica-ai/andrej-karpathy-skills');
    expect(notices).toContain('  > Permission is hereby granted, free of charge');
  });
});
