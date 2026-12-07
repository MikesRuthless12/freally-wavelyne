#!/usr/bin/env node
/**
 * ⛔ **The Freally UI kit is synced, never edited** (Freally Flipcopy's TASK-083S; the
 * owner, 2026-10-06: light and dark on Freally green, *"just like Flipcopy"*,
 * in every app). `src/ui-kit/` is a copy of `Freally Bugs/ui-kit/kit/`, written
 * by that folder's `sync-kit.mjs`, and this gate refuses:
 *
 *   - a file the manifest lists that is missing or not its bytes (sha256);
 *   - a file in `src/ui-kit/` the manifest does not list;
 *   - a manifest whose version is not the hash of its files;
 *   - on a machine with the kit's source, a source whose files are not its own
 *     manifest's (edited without a sync), or a manifest that is not the
 *     source's (the copy is behind).
 *
 *   node scripts/check-ui-kit.mjs
 */

import { existsSync, readFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { env, exit } from 'node:process';

import { ROOT, walk } from './lib/files.mjs';
import { isMain, sha256 } from './lib/playbook.mjs';

export const KIT = join(ROOT, 'src', 'ui-kit');
const MANIFEST = 'manifest.json';

/** Where the kit's source is: `FREALLY_UI_KIT_DIR`, else beside this repo. */
export const sourceDir = () =>
  resolve(env.FREALLY_UI_KIT_DIR ?? join(ROOT, '..', 'Freally Bugs', 'ui-kit', 'kit'));

/** The version a manifest's files hash to (`sync-kit.mjs`'s rule). */
export const versionOf = (files) =>
  sha256(
    Object.entries(files)
      .map(([path, hash]) => `${path} ${hash}`)
      .join('\n'),
  ).slice(0, 12);

/** Everything wrong with the kit in `dir` against its own manifest, as sentences. */
export function problems(dir = KIT) {
  const at = join(dir, MANIFEST);
  if (!existsSync(at)) return [`${relative(ROOT, dir)} has no ${MANIFEST}`];
  const manifest = JSON.parse(readFileSync(at, 'utf8'));
  const out = [];
  const present = walk(dir, { skip: new Set() })
    .map((file) => relative(dir, file).split('\\').join('/'))
    .filter((path) => path !== MANIFEST);
  for (const [path, hash] of Object.entries(manifest.files)) {
    const file = join(dir, ...path.split('/'));
    if (!existsSync(file)) out.push(`${path} is missing`);
    else if (sha256(readFileSync(file)) !== hash) out.push(`${path} is not the kit's (edited?)`);
  }
  for (const path of present) if (!(path in manifest.files)) out.push(`${path} is not in the kit`);
  if (versionOf(manifest.files) !== manifest.version)
    out.push(`the manifest's version ${manifest.version} is not the hash of its files`);
  return out;
}

/**
 * Everything that says `kit` is not the kit's `source` — none when they are
 * the same, file for file.
 *
 * ⛔⛔ **The source's FILES, not only its saved manifest** (code review,
 * 2026-10-09). Comparing the two manifests' versions alone passed a source
 * edited without `sync-kit.mjs` being run — its manifest still named the old
 * bytes — and printed *"byte for byte, the source's"* over a copy that no
 * longer was. So the source is held to its own manifest first, exactly as the
 * copy is, and only then are the two compared.
 */
export function sourceProblems(source, kit = KIT) {
  const out = problems(source).map((problem) => `the kit's source: ${problem}`);
  const theirs = JSON.parse(readFileSync(join(source, MANIFEST), 'utf8'));
  const ours = JSON.parse(readFileSync(join(kit, MANIFEST), 'utf8'));
  if (theirs.version !== ours.version)
    out.push(
      `src/ui-kit is ${ours.version}, the kit's source is ${theirs.version} — run node "Freally Bugs/ui-kit/sync-kit.mjs" "<this repo>"`,
    );
  return out;
}

function check() {
  const found = problems();
  const source = sourceDir();
  let from = '';
  if (existsSync(join(source, MANIFEST))) {
    found.push(...sourceProblems(source));
    from = ", the source's";
  }
  if (found.length > 0) {
    console.error(
      `check-ui-kit: src/ui-kit is not the Freally UI kit:\n  · ${found.join('\n  · ')}`,
    );
    exit(1);
  }
  const { version, files } = JSON.parse(readFileSync(join(KIT, MANIFEST), 'utf8'));
  console.log(
    `check-ui-kit: the Freally UI kit ${version} (${Object.keys(files).length} files), byte for byte${from || ' (no source here: the manifest)'}`,
  );
}

if (isMain(import.meta.url)) check();
