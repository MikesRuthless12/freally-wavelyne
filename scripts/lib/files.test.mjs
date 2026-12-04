/**
 * `withoutIgnored()`: `.gitignore`'s lines decide, tracked or not.
 *
 * ⛔ Since 2026-11-30 the planning documents are committed (the owner: every doc
 * on GitHub, after the folder that kept them only on one PC was lost), and plain
 * `git check-ignore` never calls a tracked file ignored, so `check-product-names`
 * read the roadmap as public again. Pinned on the real tree: the roadmap is
 * tracked and listed in `.gitignore`; the README is public.
 */

import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT, withoutIgnored } from './files.mjs';

describe('withoutIgnored', () => {
  it('drops a document .gitignore lists even when git tracks it, and keeps the README', () => {
    const roadmap = 'docs/product-roadmap.md';
    const tracked = execFileSync('git', ['ls-files', '--', roadmap], {
      cwd: ROOT,
      encoding: 'utf8',
    }).trim();
    expect(tracked, 'the roadmap is committed (2026-11-30)').toBe(roadmap);
    const kept = withoutIgnored([join(ROOT, 'README.md'), join(ROOT, roadmap)]);
    expect(kept).toEqual([join(ROOT, 'README.md')]);
  });
});
