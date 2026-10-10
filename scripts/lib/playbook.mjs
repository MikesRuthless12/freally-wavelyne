/**
 * ⛔ **The Freally playbook's sets, held byte for byte.** Every Freally app
 * ships the same Blender-rendered hardware (`Freally/renders/hardware`) and the
 * same interface sounds, copied in and never re-made; these are the pieces each
 * sync script shares. Ported from Freally Flipcopy's `scripts/lib/common.mjs`.
 */

import { createHash } from 'node:crypto';
import { lstatSync, realpathSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { argv } from 'node:process';
import { fileURLToPath } from 'node:url';

import { ROOT } from './files.mjs';

/**
 * ⛔⛔ **A NAME FROM ANOTHER REPOSITORY IS UNTRUSTED** (security review,
 * 2026-10-09, SEC-3). The sync scripts copy what a sibling folder's manifest
 * lists into this repository — and `public/` ships inside the app. A listed
 * `../../.github/workflows/ci.yml`, or a symlink pointing at a secret, would
 * write outside the set or copy something private in. So every listed name is
 * a plain file name, and nothing copied is a link.
 */
export const PLAIN_NAME = /^[A-Za-z0-9][A-Za-z0-9_.-]*$/;

/** Whether `path` is one plain file name — no folder, never `..`. */
export function isPlainPath(path) {
  return typeof path === 'string' && PLAIN_NAME.test(path) && !path.includes('..');
}

/** Refuses to copy `from` when it is a symbolic link (or not a plain file). */
export function refuseLink(from) {
  const stat = lstatSync(from);
  if (stat.isSymbolicLink() || !stat.isFile())
    throw new Error(`${from} is a link or not a plain file — the sync copies plain files only`);
}

export const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The Freally playbook's folder: `FREALLY_PLAYBOOK_DIR`, or `../Freally` beside this repo. */
export const playbookDir = () =>
  resolve(process.env.FREALLY_PLAYBOOK_DIR ?? join(ROOT, '..', 'Freally'));

/**
 * Whether the module at `url` is the script node was asked to run.
 *
 * ⛔ **Both sides real paths** (code review, 2026-10-09). Node realpaths the
 * main module's URL, so on a checkout reached through a junction or a symlink
 * the plain `resolve(argv[1])` never matched: the three art and kit gates then
 * ran nothing, printed nothing and exited 0 — a pass ci:local believed.
 */
export const isMain = (url) => {
  if (!argv[1]) return false;
  let main = resolve(argv[1]);
  try {
    main = realpathSync(main);
  } catch {
    // ⚠ A path that cannot be resolved is compared as given.
  }
  return realpathSync(fileURLToPath(url)) === main;
};

/**
 * Every way a shipped set (`files`: a name to its bytes) differs from the
 * playbook's manifest (`listed`: each file's path, size and sha256) — none
 * when it is exactly the set.
 */
export function setProblems(listed, files) {
  const out = [];
  const names = new Set(listed.map((f) => f.path));
  for (const f of listed) {
    const bytes = files.get(f.path);
    if (!bytes) out.push(`${f.path} is missing`);
    else if (bytes.length !== f.bytes || sha256(bytes) !== f.sha256)
      out.push(
        `${f.path} is not the playbook's (${bytes.length} bytes, sha256 ${sha256(bytes).slice(0, 12)})`,
      );
  }
  for (const name of files.keys()) if (!names.has(name)) out.push(`${name} is not in the set`);
  return out;
}
