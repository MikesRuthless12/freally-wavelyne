#!/usr/bin/env node
/**
 * ⛔ **The Freally family's interface sounds, copied in from the playbook and
 * never made here** — or checked against what was copied.
 *
 *   npm run art:ui-sfx                     copy the set and the timing table in
 *   node scripts/sync-ui-sfx.mjs --check   the gate (`ci:local`'s `ui-sfx`)
 *
 * ▶ Owner, 2026-10-06: *"steal the sounds for the panels opening and hiding and
 * the modals for opening and hiding too from Freally Flipcopy"*. They are not
 * Flipcopy's to give: the playbook's `blender/ui_sfx.py` synthesises the set
 * once, from one timing table (`Freally/ui-kit/src/fx/motion.json`), into
 * `Freally/renders/sfx/ui/` with a `manifest.json` — every file's path, bytes
 * and SHA-256, and the table's own — and every Freally app copies it byte for
 * byte. This is Flipcopy's script with Wavelyne's folders: the WAVs and the
 * manifest go to `public/ui/sfx/ui/`, and the table to
 * `src/components/motion/motion.json`, beside the cut it times. *Consume, never
 * fork*: a sound Wavelyne needs changed is changed in the playbook, made once,
 * and every app re-syncs.
 *
 * ⚠ **The engine embeds these very files** (`wavelyne_app::uisfx`,
 * `include_bytes!`), and its tests hold each one to its row of the table — so a
 * WAV swapped here without the table, or the table without the WAVs, is red in
 * Rust as well as here.
 *
 * The gate (`--check`), on every machine:
 * 1. every file the committed manifest lists is in `public/ui/sfx/ui/` with
 *    exactly those bytes, and nothing else is there;
 * 2. `src/components/motion/motion.json` is exactly the table the manifest
 *    names;
 * 3. on a machine with the playbook (`FREALLY_PLAYBOOK_DIR`, or `../Freally`
 *    beside this repository), the playbook's manifest and table are byte for
 *    byte the ones committed here — and where it is absent it says so, never
 *    passing in silence.
 */

import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { argv, exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import {
  isMain,
  isPlainPath,
  playbookDir,
  refuseLink,
  setProblems,
  sha256,
} from './lib/playbook.mjs';

export const DEST = join(ROOT, 'public', 'ui', 'sfx', 'ui');
export const TABLE = join(ROOT, 'src', 'components', 'motion', 'motion.json');
/** Where the table is named in a sentence. */
const TABLE_NAME = 'src/components/motion/motion.json';

/** The playbook, if this machine has it. */
export function playbook() {
  const dir = playbookDir();
  return existsSync(join(dir, 'renders', 'sfx', 'ui', 'manifest.json')) ? dir : null;
}

/** The set in `dir` (the playbook's `renders/sfx/ui` or `public/ui/sfx/ui`): its manifest, parsed and raw. */
export function readManifest(dir) {
  const raw = readFileSync(join(dir, 'manifest.json'));
  return { raw, manifest: JSON.parse(raw.toString('utf8')) };
}

/**
 * Every way the shipped set differs from its manifest — an empty list when it
 * is exactly the set. `files` maps a name in `public/ui/sfx/ui/` to its bytes;
 * `table` is the timing table's bytes, or `null` when it is missing.
 */
export function problems(manifest, files, table) {
  const out = manifest.files
    .filter((f) => !isPlainPath(f.path))
    .map((f) => `${JSON.stringify(f.path)} is not a plain file name`);
  out.push(...setProblems(manifest.files, files));
  if (!table) {
    out.push(`${TABLE_NAME} is missing`);
  } else if (table.length !== manifest.motion.bytes || sha256(table) !== manifest.motion.sha256) {
    out.push(`${TABLE_NAME} is not the playbook timing table the sounds were made from`);
  }
  return out;
}

/** The files shipped in `public/ui/sfx/ui/`, manifest aside. */
function shipped() {
  const files = new Map();
  if (!existsSync(DEST)) return files;
  for (const name of readdirSync(DEST)) {
    if (name !== 'manifest.json') files.set(name, readFileSync(join(DEST, name)));
  }
  return files;
}

function sync(from) {
  const src = join(from, 'renders', 'sfx', 'ui');
  const { manifest } = readManifest(src);
  // ⛔ Every name checked, and every source refused if it is a link, BEFORE
  // anything here is removed or written (SEC-3).
  const bad = manifest.files.filter((f) => !isPlainPath(f.path));
  if (bad.length > 0) {
    console.error(
      `art:ui-sfx: the playbook manifest lists names that are not plain file names: ${bad.map((f) => JSON.stringify(f.path)).join(', ')}`,
    );
    exit(1);
  }
  const missing = manifest.files.filter((f) => !existsSync(join(src, f.path)));
  if (missing.length > 0) {
    console.error(
      `art:ui-sfx: the playbook manifest lists sounds it does not have: ${missing.map((f) => f.path).join(', ')}`,
    );
    exit(1);
  }
  for (const f of manifest.files) refuseLink(join(src, f.path));
  rmSync(DEST, { recursive: true, force: true });
  mkdirSync(DEST, { recursive: true });
  for (const f of manifest.files) copyFileSync(join(src, f.path), join(DEST, f.path));
  copyFileSync(join(src, 'manifest.json'), join(DEST, 'manifest.json'));
  mkdirSync(join(TABLE, '..'), { recursive: true });
  copyFileSync(join(from, 'ui-kit', 'src', 'fx', 'motion.json'), TABLE);
  console.log(
    `art:ui-sfx: ${manifest.files.length} sounds and the timing table copied from ${from}`,
  );
}

function check() {
  if (!existsSync(join(DEST, 'manifest.json'))) {
    console.error(
      'sync-ui-sfx: public/ui/sfx/ui/manifest.json is missing — run `npm run art:ui-sfx`',
    );
    return 1;
  }
  const { raw, manifest } = readManifest(DEST);
  const table = existsSync(TABLE) ? readFileSync(TABLE) : null;
  const found = problems(manifest, shipped(), table);
  const from = playbook();
  if (from) {
    const theirs = readManifest(join(from, 'renders', 'sfx', 'ui')).raw;
    if (!theirs.equals(raw)) {
      found.push(
        `the playbook's set has moved on (${from}) — run \`npm run art:ui-sfx\` to adopt it`,
      );
    }
    const theirTable = readFileSync(join(from, 'ui-kit', 'src', 'fx', 'motion.json'));
    if (table && !theirTable.equals(table)) {
      found.push(`${TABLE_NAME} is not the playbook's timing table`);
    }
  }
  if (found.length > 0) {
    console.error('sync-ui-sfx: the interface sounds are not the playbook set:');
    for (const p of found) console.error(`  · ${p}`);
    return 1;
  }
  console.log(
    `sync-ui-sfx: ${manifest.files.length} sounds and the timing table match the committed manifest; ` +
      (from
        ? `the playbook (${from}) has the same set`
        : 'the playbook is not on this machine, so it was SKIPPED — only the committed manifest was compared'),
  );
  return 0;
}

if (isMain(import.meta.url)) {
  if (argv.includes('--check')) {
    exit(check());
  }
  const from = playbook();
  if (!from) {
    console.error(
      'art:ui-sfx: the Freally playbook is not on this machine (set FREALLY_PLAYBOOK_DIR)',
    );
    exit(1);
  }
  sync(from);
}
