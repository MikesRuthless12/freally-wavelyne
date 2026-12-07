/**
 * ⛔⛔ **THE IMAGE NEVER CARRIES A SECRET.**
 *
 * ▶ `docker/linux-release.Dockerfile` is a `COPY . .` from the repository root,
 * and `.dockerignore` is all that stands between the build context and an image
 * layer, which is as public as a commit once it is pushed anywhere.
 * `packaging/secrets/` holds the updater's signing key on the owner's machine,
 * and `.dockerignore` did not name it: found by M1's review, 2026-10-28, when
 * `npm run release:linux` first built that image. ⚠ `ci:linux` hides the folder
 * with its own tmpfs mount; a plain image build has only this file.
 *
 * So every secret `.gitignore` keeps out of a commit is kept out of the image
 * here as well.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { ROOT } from './lib/files.mjs';

/** A file's patterns: no comments, no blank lines, no surrounding slashes. */
function patterns(file) {
  return readFileSync(join(ROOT, file), 'utf8')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line !== '' && !line.startsWith('#'))
    .map((line) => line.replace(/^\/+|\/+$/g, ''));
}

/** ⛔ The secrets `.gitignore` names; each is a folder or a file holding a key. */
const SECRETS = patterns('.gitignore').filter((p) => /secret|\.key$|\.pem$|\.p12$|\.pfx$/i.test(p));

describe('.dockerignore', () => {
  it('finds the secrets .gitignore names, so this test reads something', () => {
    expect(SECRETS).toContain('packaging/secrets');
  });

  it('⛔⛔ keeps every one of them out of the image', () => {
    const ignored = new Set(patterns('.dockerignore'));
    const missing = SECRETS.filter((secret) => !ignored.has(secret));
    expect(missing, `in the build context, so in an image layer:\n${missing.join('\n')}`).toEqual(
      [],
    );
  });
});
