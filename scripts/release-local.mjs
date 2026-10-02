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
 * ## ⛔⛔ A PRE-RELEASE BUILDS NO MSI, AND THAT IS NOT ARBITRARY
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
 * ▶ Owner's decision, 2026-09-19, taken over renumbering the version: the
 * scheme (`v1.0.0RC`, and `v2.0.0b` for betas) is deliberate and documented,
 * and **MSI returns at `1.0.0` final** when the suffix goes away.
 *
 * ⛔⛔ **That promise was false until 2026-09-24 (CRH4).** The first fix pinned
 * the overlay's `targets` to `["nsis"]` — for EVERY version — so the final would
 * have shipped without its MSI and nothing would have said so. ▶ The choice is
 * now `bundlesFor` in `scripts/lib/version.mjs`, from the version, passed as
 * `--bundles` (which overrides the overlay's `targets`): NSIS alone while the
 * version has a suffix, MSI and NSIS at a final. It is unit tested at
 * `1.0.0-rc`, `1.0.0-rc.2`, `1.0.0-b` and `1.0.0`, and CI's `release` job asks
 * the same function through `scripts/tauri-bundles.mjs`.
 *
 * ⚠ **What the pre-release costs:** the MSI is the only artifact that carries
 * both sidecars **by name** — the NSIS payload is compressed, so a name search
 * finds nothing in it at all. That verification path is unavailable until final.
 *
 * ## ⛔ THE ONE-SHOTS ARE BAKED HERE, AS CI BAKES THEM
 *
 * ▶ `assets/oneshots/` is gitignored and declared under `bundle.resources`, so
 * `tauri build` packs **whatever is on disk** — and this script never
 * reproduced it (CRH13). A release built here shipped the clips some earlier
 * command happened to leave behind, stale or missing, which is the
 * "a file some other command left behind" defect `ci.yml` bakes them to avoid.
 *
 * ⚠ **And `--config` rather than editing the committed file.** A script that
 * flipped `createUpdaterArtifacts` in `tauri.conf.json` and flipped it back
 * would leave it `true` on any failure, and the next contributor's build would
 * fail for a reason they could not possibly work out.
 *
 * ## ⛔⛔ THE REPORT KEY GOES IN TOO — owner, 2026-10-01
 *
 * ▶ The release signs its bug reports (`src-tauri/src/report.rs`):
 * `keys.wavelyne.k1` from `~/.freally-bugs/keys.json` goes into the `tauri
 * build`'s environment as `FREALLY_REPORT_KEY`, the way the signing key does —
 * read into a variable, put in the child's environment, **never printed**. See
 * `scripts/lib/reportkey.mjs`. ⚠ Without the file the release is built without
 * one — it offers no Report button and keeps no crash to report — and this says
 * so, loudly, rather than refusing: a release without reports is still a
 * release.
 */

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { buildEnv, reportKey } from './lib/reportkey.mjs';
import { launch } from './lib/spawn.mjs';
import { bundlesFor, readVersions } from './lib/version.mjs';

/**
 * ⛔ **Where the private half lives, and the only place it lives.**
 *
 * ⚠ Ignored by `.gitignore` twice over — `*.key` and `/packaging/secrets/` —
 * and `secrets-stay-local.test.mjs` fails if either rule is ever loosened.
 */
export const KEY_PATH = join('packaging', 'secrets', 'wavelyne-updater.key');

/**
 * Its public half. ⚠ **This FILE is gitignored with the private one** — see the
 * `'absent'` case below. What is committed is the key itself, as
 * `plugins.updater.pubkey` in `tauri.conf.json`, which is baked into every
 * installed copy; this file is what that copy is checked against.
 */
export const PUB_PATH = join('packaging', 'secrets', 'wavelyne-updater.key.pub');

/**
 * ⛔ **Refuses rather than building something unsigned that looks signed.**
 *
 * ⚠ An updater artifact with no `.sig` beside it is worse than no artifact:
 * § F-32 says the updater does **nothing at all** when a signature is missing,
 * and a producer reads that as *"there is no update"*.
 */
function readKey() {
  const path = join(ROOT, KEY_PATH);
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
  const config = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'));
  const inConfig = String(config?.plugins?.updater?.pubkey ?? '').trim();
  // ⛔ **"The .pub is not here" and "the two disagree" are different answers.**
  // ▶ Found by `/code-review`: `packaging/secrets/` is gitignored, so on any
  // clone but the owner's this compared the config against `''` and printed a
  // mismatch — sending the reader hunting for a key conflict that does not
  // exist.
  if (!existsSync(join(ROOT, PUB_PATH))) return 'absent';
  const onDisk = readFileSync(join(ROOT, PUB_PATH), 'utf8').trim();
  return inConfig.length > 0 && inConfig === onDisk ? 'agree' : 'differ';
}

function run(command, args, env) {
  console.log(`\n▶ ${command} ${args.join(' ')}`);
  // ⚠ `launch`, not `spawnSync` with `shell: true` and an args array — that is
  // DEP0190's unescaped concatenation. See `scripts/lib/spawn.mjs`.
  const done = launch(command, args, {
    cwd: ROOT,
    // ⛔ Inherited, so nothing here ever holds the child's output in a buffer
    // this process could print. See the header.
    stdio: 'inherit',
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

// ⛔ **Which installers, decided BEFORE the compile** — a refusal here costs a
// second; the same refusal from the bundler costs the whole release build. See
// the header: NSIS alone while the version has a suffix, MSI back at a final.
const { npm: version, cargo } = readVersions(ROOT);
if (version === undefined || version !== cargo) {
  console.error(
    `\n⛔ package.json says ${String(version)} and Cargo.toml says ${String(cargo)}.\n` +
      '   The installers would carry one of them and the manifest the other.\n',
  );
  process.exit(1);
}
let bundles;
try {
  bundles = bundlesFor({
    version,
    platform: process.platform,
    configured:
      JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'))?.bundle
        ?.targets ?? [],
  });
} catch (error) {
  console.error(`\n${error instanceof Error ? error.message : String(error)}\n`);
  process.exit(1);
}
console.log(`▶ ${version} on ${process.platform}: bundling ${bundles.join(', ')}`);

// ⛔⛔ **The report key — named, never shown.** See the header.
const report = reportKey();
if (report.key !== null) {
  console.log('✅ The report key (keys.wavelyne.k1) goes into this release build.');
} else {
  console.warn(
    `\n⚠⚠⚠ NO REPORT KEY — ${String(report.why)}.\n` +
      '⚠⚠⚠ This release is built WITHOUT one: it offers no Report button and keeps no\n' +
      '    crash to report. Freally Bugs makes the file; see scripts/lib/reportkey.mjs.\n',
  );
}

// ⛔ `buildEnv`: the report key from the file, or none — a stray
// `FREALLY_REPORT_KEY` in this shell never decides what the release carries.
const env = buildEnv(
  {
    ...process.env,
    TAURI_SIGNING_PRIVATE_KEY: key,
    // ⚠ **Empty, not unset.** The key has no passphrase; Tauri prompts
    // interactively when the variable is absent, which hangs a scripted build
    // for ever with no output saying why.
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '',
  },
  report.key,
);

// ⛔ The sidecars first — `externalBin` makes Tauri's build script refuse to
// build `src-tauri` at all without them, and the failure names a resource path
// rather than a missing build step.
// ⛔⛔ **WITHOUT THE KEY IN ITS ENVIRONMENT.** ▶ Found by `/code-review`: this
// used the key-bearing `env`, so every `build.rs` in the dependency graph of an
// unrelated `cargo` build could read the private key. ⚠ `tauri build` genuinely
// needs it — that is Tauri's env-var signing contract — but `hostproc` does not,
// and narrowing the surface the file header claims to narrow costs nothing.
run('npm', ['run', '--silent', 'hostproc'], process.env);
// ⛔ **The one-shots, reproduced — exactly the command `ci.yml` and `ci:local`'s
// `oneshots` gate run.** `bundle.resources` packs whatever `assets/oneshots/`
// holds, and it is gitignored, so without this the release carried clips some
// earlier command left behind (CRH13). ⚠ Also without the key: a `cargo run`
// has no use for it.
run('cargo', ['run', '--release', '-p', 'wavelyne-dsp', '--bin', 'bake-oneshots'], process.env);
run(
  'npm',
  [
    'run',
    '--silent',
    'tauri',
    '--',
    'build',
    '--config',
    'src-tauri/tauri.updater.conf.json',
    // ⛔ Overrides the overlay's `targets` — see the header and `bundlesFor`.
    '--bundles',
    bundles.join(','),
  ],
  env,
);

console.log(
  '\n✅ Signed release artifacts are under target/release/bundle/.\n' +
    '⚠ Each installer has a `.sig` beside it. Both halves travel together or the\n' +
    '  updater does nothing at all — see § F-32.\n',
);
