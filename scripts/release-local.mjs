#!/usr/bin/env node
/**
 * ⛔⛔ **THE SIGNED RELEASE BUILD, ON THIS MACHINE, WITH THE KEY THAT NEVER
 * LEAVES IT.**
 *
 * ▶ **Owner's decision, 2026-09-15: the updater signing key stays LOCAL.** It is
 * not going into GitHub as `TAURI_SIGNING_PRIVATE_KEY`, so the release that
 * carries updater artifacts is built here rather than by a workflow. That is a
 * smaller attack surface and a bigger manual step, and it is the owner's call —
 * `packaging/README.md` records it beside the key itself.
 *
 * ## ⛔ WHAT THIS DOES THAT `npm run tauri:build` DOES NOT
 *
 * `bundle.createUpdaterArtifacts` is **`false`** in the committed config on
 * purpose: with it `true`, an ordinary build fails on every machine that does
 * not hold the private key — which is every machine except this one, including a
 * contributor following `README.md`'s *Building from source*.
 *
 * ▶ So this overlays `src-tauri/tauri.updater.conf.json`, which turns the flag
 * on, **and** supplies the key from the file. Both halves or neither: a build
 * with the overlay and no key fails at the bundling step, after the whole
 * compile.
 *
 * ## ⛔⛔ THE KEY IS NEVER PRINTED, NEVER LOGGED, NEVER WRITTEN ANYWHERE
 *
 * It is read into a variable, put in the child process's environment, and that
 * is the whole of its life in this script. ⚠ **`stdio: 'inherit'`, so nothing
 * here buffers the child's output** — a failing `tauri build` echoing its
 * environment into a log this script had captured is exactly how a key that is
 * "only local" stops being local.
 *
 * ## ⛔⛔ THE OVERLAY ALSO DROPS MSI, AND THAT IS NOT ARBITRARY
 *
 * ⚠ **`1.0.0-rc` cannot produce an MSI at all.** Tauri refuses it outright:
 * *"optional pre-release identifier in app version must be numeric-only and
 * cannot be greater than 65535 for msi target"*. `rc` is not numeric.
 *
 * ⛔ **And `msi` is FIRST in `bundle.targets`, so the whole bundling step
 * aborts before `nsis` is even attempted** — a release build of a pre-release
 * version produced *no installer whatsoever*, after a full four-minute compile
 * that had already succeeded. Found 2026-09-19, the first time anyone asked this
 * repository for an installer at a version carrying a suffix: every MSI on disk
 * is `0.1.0`, `0.3.0`, `0.4.0` or `0.5.5`.
 *
 * ▶ So the overlay pins `targets` to `["nsis"]`. Owner's decision, 2026-09-19,
 * taken over renumbering the version: the scheme (`v1.0.0RC`, and `v2.0.0b` for
 * betas) is deliberate and documented, and **MSI returns by itself at `1.0.0`
 * final** when the suffix goes away. ⚠ **Do not "restore" MSI here** — it will
 * not fail visibly, it will delete the NSIS build along with itself.
 *
 * ⚠ **What that costs:** the MSI is the only artifact that carries both
 * sidecars **by name** — the NSIS payload is compressed, so a name search finds
 * nothing in it at all. That verification path is unavailable until final.
 *
 * ⚠ **And `--config` rather than editing the committed file.** A script that
 * flipped `createUpdaterArtifacts` in `tauri.conf.json` and flipped it back
 * would leave it `true` on any failure, and the next contributor's build would
 * fail for a reason they could not possibly work out.
 */

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * ⛔ **Where the private half lives, and the only place it lives.**
 *
 * ⚠ Ignored by `.gitignore` twice over — `*.key` and `/packaging/secrets/` —
 * and `secrets_stay_local.test.mjs` fails if either rule is ever loosened.
 */
export const KEY_PATH = join('packaging', 'secrets', 'wavelyne-updater.key');

/** Its public half, which IS committed — it is baked into every installed copy. */
export const PUB_PATH = join('packaging', 'secrets', 'wavelyne-updater.key.pub');

/**
 * ⛔ **Refuses rather than building something unsigned that looks signed.**
 *
 * ⚠ An updater artifact with no `.sig` beside it is worse than no artifact:
 * § F-32 says the updater does **nothing at all** when a signature is missing,
 * and a producer reads that as *"there is no update"*.
 */
function readKey() {
  const path = join(root, KEY_PATH);
  if (!existsSync(path)) {
    console.error(
      `\n⛔ The updater signing key is not at ${KEY_PATH}.\n\n` +
        '   This machine is the only one that has ever held it — see\n' +
        '   packaging/README.md. Without it the build would produce installers\n' +
        '   with no signature beside them, which the updater treats as\n' +
        '   "there is no update" rather than as an error.\n\n' +
        '   ⛔ Restore it from the backup before building a release.\n',
    );
    process.exit(1);
  }
  const key = readFileSync(path, 'utf8').trim();
  if (key.length === 0) {
    console.error(`\n⛔ ${KEY_PATH} is empty.\n`);
    process.exit(1);
  }
  return key;
}

/**
 * ⛔ **The public key in the config must be the one this private key belongs
 * to**, or every signature verifies against nothing.
 *
 * ⚠ **Compared, not assumed.** Two keys were generated during Phase 11's
 * development; a build signed with the wrong one produces artifacts that look
 * perfect and that no installed copy will ever accept — and the failure lands on
 * a producer months later, with no way back.
 */
function publicKeysAgree() {
  const config = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
  const inConfig = String(config?.plugins?.updater?.pubkey ?? '').trim();
  // ⛔ **"The .pub is not here" and "the two disagree" are different answers.**
  // ▶ Found by `/code-review`: `packaging/secrets/` is gitignored, so on any
  // clone but the owner's this compared the config against `''` and printed a
  // mismatch — sending the reader hunting for a key conflict that does not
  // exist.
  if (!existsSync(join(root, PUB_PATH))) return 'absent';
  const onDisk = readFileSync(join(root, PUB_PATH), 'utf8').trim();
  return inConfig.length > 0 && inConfig === onDisk ? 'agree' : 'differ';
}

function run(command, args, env) {
  console.log(`\n▶ ${command} ${args.join(' ')}`);
  const done = spawnSync(command, args, {
    cwd: root,
    // ⛔ Inherited, so nothing here ever holds the child's output in a buffer
    // this process could print. See the header.
    stdio: 'inherit',
    shell: process.platform === 'win32',
    env,
  });
  if (done.status !== 0) {
    console.error(`\n⛔ ${command} ${args.join(' ')} failed (${String(done.status)}).\n`);
    process.exit(done.status ?? 1);
  }
}

const key = readKey();

const agreement = publicKeysAgree();
if (agreement === 'absent') {
  console.error(
    `\n⛔ ${PUB_PATH} is not here.\n\n` +
      '   The public half is gitignored along with the private one, so a clone\n' +
      '   does not carry it. Without it this script cannot check that the key it\n' +
      '   is about to sign with is the one every installed copy trusts — and\n' +
      '   signing with the wrong key produces artifacts that look perfect and\n' +
      '   that nothing will ever accept.\n\n' +
      '   ⛔ Restore both halves from the backup before building a release.\n',
  );
  process.exit(1);
}
if (agreement === 'differ') {
  console.error(
    '\n⛔⛔ The public key in src-tauri/tauri.conf.json is NOT the one in\n' +
      `   ${PUB_PATH}.\n\n` +
      '   A build signed with this private key would produce artifacts that no\n' +
      '   installed copy can ever accept, and it would look completely normal.\n' +
      '   ⛔ Work out which key is the real one before going any further.\n',
  );
  process.exit(1);
}

console.log('✅ The public key in the config matches the key on disk.');

const env = {
  ...process.env,
  TAURI_SIGNING_PRIVATE_KEY: key,
  // ⚠ **Empty, not unset.** The key has no passphrase; Tauri prompts
  // interactively when the variable is absent, which hangs a scripted build for
  // ever with no output saying why.
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '',
};

// ⛔ The sidecars first — `externalBin` makes Tauri's build script refuse to
// build `src-tauri` at all without them, and the failure names a resource path
// rather than a missing build step.
// ⛔⛔ **WITHOUT THE KEY IN ITS ENVIRONMENT.** ▶ Found by `/code-review`: this
// used the key-bearing `env`, so every `build.rs` in the dependency graph of an
// unrelated `cargo` build could read the private key. ⚠ `tauri build` genuinely
// needs it — that is Tauri's env-var signing contract — but `hostproc` does not,
// and narrowing the surface the file header claims to narrow costs nothing.
run('npm', ['run', '--silent', 'hostproc'], process.env);
run(
  'npm',
  ['run', '--silent', 'tauri', '--', 'build', '--config', 'src-tauri/tauri.updater.conf.json'],
  env,
);

console.log(
  '\n✅ Signed release artifacts are under target/release/bundle/.\n' +
    '⚠ Each installer has a `.sig` beside it. Both halves travel together or the\n' +
    '  updater does nothing at all — see § F-32.\n',
);
