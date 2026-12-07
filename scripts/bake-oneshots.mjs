#!/usr/bin/env node
/**
 * ⛔ **The instrument one-shots, baked only when what is on disk is not this bake's.**
 *
 * `cargo run --release -p wavelyne-dsp --bin bake-oneshots` renders 248 clips from Secretarium's
 * engines into `src-tauri/assets/oneshots/` (gitignored; `tauri.conf.json` bundles them, and two
 * gates read them). ▶ The owner, 2026-11-03: *"optimize my ci:local and ci:linux for speed"*. Every
 * `ci:local` paid the whole render (1.6 min, 5.5 in `ci:linux`'s container) to rewrite the same
 * bytes.
 *
 * ⚠ **The bake is deterministic**: each clip is a function of its instrument and the binary alone
 * (`testing::in_parallel` gives every instrument its own buffer and file). So after the build:
 *
 * - the binary and every clip match the stamp's SHA-256s → the clips ARE this bake's, said and
 *   skipped;
 * - anything else (no stamp, a rebuilt binary, a clip changed, missing or added) → the folder's
 *   clips are removed, the bake runs, and a new stamp is written. ⛔ Never a leftover from an
 *   earlier bake (`ci-local.mjs`' `oneshots` gate says why that matters).
 *
 * ⚠ The stamp lives in cargo's target folder, never beside the clips: `assets/oneshots/*.wav` is
 * what the installer bundles. `target:clean` removing it costs one bake.
 */

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { isCurrent, stampOf } from './lib/oneshots-stamp.mjs';
import { launch } from './lib/spawn.mjs';

const CLIPS = join(ROOT, 'src-tauri', 'assets', 'oneshots');
const TARGET = process.env.CARGO_TARGET_DIR ?? join(ROOT, 'target');
const EXE = join(
  TARGET,
  'release',
  process.platform === 'win32' ? 'bake-oneshots.exe' : 'bake-oneshots',
);
const STAMP = join(TARGET, 'oneshots-stamp.json');

const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

/** Each clip in the folder, by name, with its SHA-256. */
function clipsOnDisk() {
  if (!existsSync(CLIPS)) return new Map();
  return new Map(
    readdirSync(CLIPS)
      .filter((name) => name.endsWith('.wav'))
      .map((name) => [name, sha256(join(CLIPS, name))]),
  );
}

function readStamp() {
  try {
    return JSON.parse(readFileSync(STAMP, 'utf8'));
  } catch {
    return undefined;
  }
}

const built = launch(
  'cargo',
  ['build', '--release', '-p', 'wavelyne-dsp', '--bin', 'bake-oneshots'],
  {
    cwd: ROOT,
    stdio: 'inherit',
  },
);
if (built.status !== 0) process.exit(built.status ?? 1);

const exe = sha256(EXE);
const onDisk = clipsOnDisk();
if (isCurrent(readStamp(), exe, onDisk)) {
  process.stdout.write(
    `one-shots up to date: ${onDisk.size} clips, each byte for byte what this bake binary ` +
      `(sha256 ${exe.slice(0, 12)}) wrote last time — not re-baked\n`,
  );
  process.exit(0);
}

// ⛔ From an empty folder, so a clip the roster no longer makes cannot outlive it.
rmSync(STAMP, { force: true });
mkdirSync(CLIPS, { recursive: true });
for (const name of readdirSync(CLIPS)) {
  if (name.endsWith('.wav')) rmSync(join(CLIPS, name));
}
const baked = launch(EXE, [], { cwd: ROOT, stdio: 'inherit' });
if (baked.status !== 0) process.exit(baked.status ?? 1);

const made = clipsOnDisk();
if (made.size === 0) {
  process.stderr.write('⛔ the bake wrote no clips at all\n');
  process.exit(1);
}
writeFileSync(STAMP, `${JSON.stringify(stampOf(exe, made), null, 2)}\n`);
process.stdout.write(`stamped ${made.size} clips (bake binary sha256 ${exe.slice(0, 12)})\n`);
