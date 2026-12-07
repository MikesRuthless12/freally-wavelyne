#!/usr/bin/env node
/**
 * ⛔ **The hardware set is the playbook's** (Freally Flipcopy's TASK-083I; owner
 * instructions 53–55, and the fleet-wide instruction of 2026-10-06: *"the
 * exact same images … for all of them"*): the faders, the knobs, the command
 * buttons, the sliders and the switches are rendered once, in Blender, by the
 * Freally playbook's `blender/fader.py` — the same set in every Freally
 * product, in a **dark and a light** variant — and copied in here byte for
 * byte.
 *
 *   npm run art:fader          copy `Freally/renders/hardware/{dark,light}`
 *                              into `public/ui/fader/{dark,light}/` and write
 *                              the one manifest
 *   node scripts/sync-fader-art.mjs --check
 *                              every file the manifest lists is here, byte for
 *                              byte (sha256), and nothing else is; and, on a
 *                              machine with the playbook, the manifest is the
 *                              playbook's renders exactly
 *
 * ▶ Both variants ship: the page picks
 * one by `html[data-theme]` (`src/components/hardware/art.ts`), with no re-render.
 *
 * ⚠ The PNGs stay in the playbook: the app loads the WebP layers, and
 * `hardware.json` (the anchors: the fader's travel and printed marks, the knob
 * atlas's frames and period, the button's frames and slice) beside them. The
 * two variants' anchors are the same but for their `bg` and `variant`
 * (`hardware.test.tsx` holds them so), and the page reads the dark one's.
 */

import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import { argv, exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import { isMain, playbookDir, refuseLink, setProblems, sha256 } from './lib/playbook.mjs';

export const DEST = join(ROOT, 'public', 'ui', 'fader');
/** The two variants, one per theme (owner, 2026-10-06: light and dark only). */
export const VARIANTS = ['dark', 'light'];
const MANIFEST = 'manifest.json';

/** The playbook's renders (one folder per variant), if this machine has every variant. */
export function playbook() {
  const renders = join(playbookDir(), 'renders', 'hardware');
  return VARIANTS.every((variant) => existsSync(join(renders, variant, 'hardware.json')))
    ? renders
    : null;
}

/** The files of the set under `dir`: each variant's anchors and WebP layers, as `variant/name`. */
export function setFiles(dir) {
  return VARIANTS.flatMap((variant) =>
    existsSync(join(dir, variant))
      ? readdirSync(join(dir, variant))
          .filter((name) => name === 'hardware.json' || name.endsWith('.webp'))
          .sort()
          .map((name) => `${variant}/${name}`)
      : [],
  );
}

/** The manifest of the set under `dir`: each file's size and sha256. */
export function manifestOf(dir) {
  return {
    note: "The Freally playbook's hardware set (blender/fader.py), dark and light. Written by `npm run art:fader`; held by `sync-fader-art.mjs --check`.",
    variants: VARIANTS,
    files: setFiles(dir).map((path) => {
      const bytes = readFileSync(join(dir, path));
      return { path, bytes: bytes.length, sha256: sha256(bytes) };
    }),
  };
}

/**
 * Everything shipped under `public/ui/fader` but the manifest: each variant's
 * files, and anything else lying in the folder (a stray file is not the set).
 */
function shipped(dir) {
  const files = new Map(setFiles(dir).map((path) => [path, readFileSync(join(dir, path))]));
  for (const name of readdirSync(dir))
    if (name !== MANIFEST && !VARIANTS.includes(name)) files.set(name, Buffer.alloc(0));
  // ⛔ **And a stray INSIDE a variant** (code review, 2026-10-09, CRF-9):
  // `setFiles` keeps only the set's own kinds, so a stray `dark/old.png` or a
  // subfolder was invisible to the gate and shipped in `dist`.
  for (const variant of VARIANTS) {
    if (!existsSync(join(dir, variant))) continue;
    for (const name of readdirSync(join(dir, variant))) {
      const path = `${variant}/${name}`;
      if (!files.has(path)) files.set(path, Buffer.alloc(0));
    }
  }
  return files;
}

/** What is wrong with `public/ui/fader` against `manifest`, as sentences. */
export function problems(manifest, dir) {
  const found = setProblems(manifest.files, shipped(dir));
  if (JSON.stringify(manifest.variants) !== JSON.stringify(VARIANTS))
    found.push(
      `the manifest's variants are ${JSON.stringify(manifest.variants)}, not dark and light`,
    );
  return found;
}

function sync() {
  const from = playbook();
  if (!from) {
    console.error(
      "art:fader: the Freally playbook's renders/hardware/{dark,light} are not on this machine (FREALLY_PLAYBOOK_DIR)",
    );
    exit(1);
  }
  // ⛔ Nothing copied is a link (SEC-3), checked before anything is removed.
  for (const path of setFiles(from)) refuseLink(join(from, path));
  rmSync(DEST, { recursive: true, force: true });
  for (const path of setFiles(from)) {
    mkdirSync(join(DEST, path, '..'), { recursive: true });
    copyFileSync(join(from, path), join(DEST, path));
  }
  writeFileSync(join(DEST, MANIFEST), `${JSON.stringify(manifestOf(from), null, 2)}\n`);
  console.log(`art:fader: ${setFiles(from).length} files from ${from}`);
}

function check() {
  const at = join(DEST, MANIFEST);
  if (!existsSync(at)) {
    console.error('sync-fader-art: public/ui/fader has no manifest — run `npm run art:fader`');
    exit(1);
  }
  const manifest = JSON.parse(readFileSync(at, 'utf8'));
  const found = problems(manifest, DEST);
  const from = playbook();
  if (from) {
    const theirs = manifestOf(from);
    if (JSON.stringify(theirs.files) !== JSON.stringify(manifest.files))
      found.push("the manifest is not the playbook's renders — run `npm run art:fader`");
  }
  if (found.length > 0) {
    console.error(
      `sync-fader-art: the hardware set is not the playbook's:\n  · ${found.join('\n  · ')}`,
    );
    exit(1);
  }
  console.log(
    `sync-fader-art: ${manifest.files.length} files in ${VARIANTS.length} variants, byte for byte${from ? " the playbook's" : ' (no playbook here: the manifest)'}`,
  );
}

if (isMain(import.meta.url)) {
  if (argv.includes('--check')) check();
  else sync();
}
