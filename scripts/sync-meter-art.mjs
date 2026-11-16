#!/usr/bin/env node
/**
 * ⛔ **The meters are the playbook's** (TASK-865; the owner, 2026-11-15: *"i want
 * realistic vu meters, i don't care if you need to do them in blender or
 * whatever, they need to look "Ultra-realistic""*): the VU meter is modelled and
 * rendered once, in Blender, by the Freally playbook's `blender/vu_meter.py` —
 * its housing, its lit dial card and printed scale, its needle, the needle's
 * shadow, and the glass in front — and copied in here byte for byte, as the
 * hardware set is (`sync-fader-art.mjs`).
 *
 *   npm run art:meters         copy `Freally/renders/meters` into
 *                              `public/ui/meters/` and write the one manifest
 *   node scripts/sync-meter-art.mjs --check
 *                              every file the manifest lists is here, byte for
 *                              byte (sha256), and nothing else is; and, on a
 *                              machine with the playbook, the manifest is the
 *                              playbook's renders exactly
 *
 * ▶ **One set, no variants.** The meter is the same object on a dark panel and
 * a light one, like the knob, so the playbook renders it once.
 *
 * ⚠ The PNGs and the preview stay in the playbook: the app loads the WebP
 * layers, and `meters.json` (the pivot, the needle's and its shadow's sizes, and
 * the angle law the scale was printed by) beside them.
 */

import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import { argv, exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import { isMain, playbookDir, refuseLink, setProblems, sha256 } from './lib/playbook.mjs';

export const DEST = join(ROOT, 'public', 'ui', 'meters');
const ANCHORS = 'meters.json';
const MANIFEST = 'manifest.json';

/** The playbook's renders, if this machine has them. */
export function playbook() {
  const renders = join(playbookDir(), 'renders', 'meters');
  return existsSync(join(renders, ANCHORS)) ? renders : null;
}

/** The files of the set under `dir`: the anchors and the WebP layers, by name. */
export function setFiles(dir) {
  return existsSync(dir)
    ? readdirSync(dir)
        .filter((name) => name === ANCHORS || name.endsWith('.webp'))
        .filter((name) => statSync(join(dir, name)).isFile())
        .sort()
    : [];
}

/** The manifest of the set under `dir`: each file's size and sha256. */
export function manifestOf(dir) {
  return {
    note: "The Freally playbook's meters (blender/vu_meter.py). Written by `npm run art:meters`; held by `sync-meter-art.mjs --check`.",
    files: setFiles(dir).map((path) => {
      const bytes = readFileSync(join(dir, path));
      return { path, bytes: bytes.length, sha256: sha256(bytes) };
    }),
  };
}

/**
 * Everything shipped under `public/ui/meters` but the manifest: the set's
 * files, and anything else lying in the folder (a stray file, or a folder, is
 * not the set).
 */
function shipped(dir) {
  const files = new Map(setFiles(dir).map((path) => [path, readFileSync(join(dir, path))]));
  if (!existsSync(dir)) return files;
  for (const name of readdirSync(dir))
    if (name !== MANIFEST && !files.has(name)) files.set(name, Buffer.alloc(0));
  return files;
}

/** What is wrong with `dir` against `manifest`, as sentences. */
export function problems(manifest, dir) {
  return setProblems(manifest.files, shipped(dir));
}

function sync() {
  const from = playbook();
  if (!from) {
    console.error(
      "art:meters: the Freally playbook's renders/meters are not on this machine (FREALLY_PLAYBOOK_DIR)",
    );
    exit(1);
  }
  // ⛔ Nothing copied is a link (SEC-3), checked before anything is removed.
  for (const path of setFiles(from)) refuseLink(join(from, path));
  rmSync(DEST, { recursive: true, force: true });
  mkdirSync(DEST, { recursive: true });
  for (const path of setFiles(from)) copyFileSync(join(from, path), join(DEST, path));
  writeFileSync(join(DEST, MANIFEST), `${JSON.stringify(manifestOf(from), null, 2)}\n`);
  console.log(`art:meters: ${setFiles(from).length} files from ${from}`);
}

function check() {
  const at = join(DEST, MANIFEST);
  if (!existsSync(at)) {
    console.error('sync-meter-art: public/ui/meters has no manifest — run `npm run art:meters`');
    exit(1);
  }
  const manifest = JSON.parse(readFileSync(at, 'utf8'));
  const found = problems(manifest, DEST);
  const from = playbook();
  if (from) {
    const theirs = manifestOf(from);
    if (JSON.stringify(theirs.files) !== JSON.stringify(manifest.files))
      found.push("the manifest is not the playbook's renders — run `npm run art:meters`");
  }
  if (found.length > 0) {
    console.error(
      `sync-meter-art: the meters are not the playbook's:\n  · ${found.join('\n  · ')}`,
    );
    exit(1);
  }
  console.log(
    `sync-meter-art: ${manifest.files.length} files, byte for byte${from ? " the playbook's" : ' (no playbook here: the manifest)'}`,
  );
}

if (isMain(import.meta.url)) {
  if (argv.includes('--check')) check();
  else sync();
}
