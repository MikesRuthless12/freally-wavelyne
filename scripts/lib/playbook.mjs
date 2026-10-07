/**
 * ⛔ **The Freally playbook's sets, held byte for byte.** Every Freally app
 * ships the same Blender-rendered hardware (`Freally/renders/hardware`) and the
 * same interface sounds, copied in and never re-made; these are the pieces each
 * sync script shares. Ported from Freally Flipcopy's `scripts/lib/common.mjs`.
 */

import { createHash } from 'node:crypto';
import { join, resolve } from 'node:path';
import { argv } from 'node:process';
import { fileURLToPath } from 'node:url';

import { ROOT } from './files.mjs';

export const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** The Freally playbook's folder: `FREALLY_PLAYBOOK_DIR`, or `../Freally` beside this repo. */
export const playbookDir = () =>
  resolve(process.env.FREALLY_PLAYBOOK_DIR ?? join(ROOT, '..', 'Freally'));

/** Whether the module at `url` is the script node was asked to run. */
export const isMain = (url) => !!argv[1] && fileURLToPath(url) === resolve(argv[1]);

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
