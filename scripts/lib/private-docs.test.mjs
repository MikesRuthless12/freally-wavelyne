/**
 * ⛔⛔ **THE CLEAN-ROOM DENYLIST IS PRIVATE, FOR GOOD** (the owner, 2026-12-04: *"Keep that
 * document in freally-private-docs and ensure that it never goes public, never ever"*).
 *
 * The list of other companies' names lives in `freally-private-docs\Freally Wavelyne\`, never in
 * this repository: no tracked file holds it, and the gates find it at check time or say SKIPPED.
 */

import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './files.mjs';
import { PRIVATE_DOCS_VARIABLE, denylistAbsent, denylistPath } from './private-docs.mjs';

describe('the private denylist', () => {
  it('is held by no tracked file of this repository', () => {
    const tracked = execFileSync('git', ['ls-files', '-z'], { cwd: ROOT, encoding: 'utf8' })
      .split('\0')
      .filter(Boolean);
    expect(tracked.filter((path) => /clean-room-denylist/i.test(path))).toEqual([]);
    // ⚠ Nor under another name: a JSON file in the list's own shape (a mark, whose it is, and
    // how it is matched) is the list, whatever it is called.
    let shaped = '';
    try {
      shaped = execFileSync(
        'git',
        ['grep', '-l', '-E', '"match": ?"(anywhere|labels|names)"', '--', '*.json'],
        { cwd: ROOT, encoding: 'utf8' },
      );
    } catch (error) {
      // `git grep` exits 1 when nothing matches: the answer wanted.
      if (error.status !== 1) throw error;
    }
    expect(shaped.split('\n').filter(Boolean)).toEqual([]);
  });

  it('is found through the variable, or beside this checkout or a folder above it', () => {
    const base = mkdtempSync(join(tmpdir(), 'wavelyne-private-'));
    const project = join(base, 'Freally Wavelyne');
    const worktree = join(project, '.claude', 'worktrees', 'integration');
    mkdirSync(worktree, { recursive: true });
    const list = join(base, 'freally-private-docs', 'Freally Wavelyne', 'clean-room-denylist.json');
    mkdirSync(join(base, 'freally-private-docs', 'Freally Wavelyne'), { recursive: true });
    writeFileSync(list, '{"marks":[]}');

    expect(denylistPath({}, project)).toBe(list);
    // A worktree inside the main checkout finds the folder beside the main checkout.
    expect(denylistPath({}, worktree)).toBe(list);
    expect(denylistAbsent({}, worktree)).toBeUndefined();
    // The variable wins, and names the private docs' own folder.
    const elsewhere = join(base, 'elsewhere');
    expect(denylistPath({ [PRIVATE_DOCS_VARIABLE]: elsewhere }, project)).toBe(
      join(elsewhere, 'Freally Wavelyne', 'clean-room-denylist.json'),
    );
  });

  it('says why the gates skip where it is absent, never passing quietly', () => {
    const lonely = mkdtempSync(join(tmpdir(), 'wavelyne-public-'));
    const why = denylistAbsent({}, lonely);
    expect(why).toMatch(/private/);
    expect(why).toMatch(/freally-private-docs/);
    expect(why).toMatch(new RegExp(PRIVATE_DOCS_VARIABLE));
    const named = denylistAbsent({ [PRIVATE_DOCS_VARIABLE]: join(lonely, 'nowhere') }, lonely);
    expect(named).toMatch(/nowhere/);
  });
});
