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
 * scheme (then `v1.0.0RC`, and `v2.0.0b` for betas; since the merge `v1.0.0-rc.N` and
 * `v1.0.0-beta.N`, `scripts/lib/version.mjs`) is deliberate and documented,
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
 * ## ⛔⛔ THE THREE BUNDLED PLUGINS — TASK-361A, TASK-361B
 *
 * ▶ Owner, 2026-10-27/28: Freally MIDI Master, Flipcopy and Takelight ship
 * inside Wavelyne's installer, for every DAW, and stay when Wavelyne goes;
 * 2026-10-29: per machine, one UAC. ⚠ **Windows only**: the installers that
 * carry them are NSIS and WiX.
 *
 * ⛔ **Each one is the plugin's own release build at the tag
 * `bundled-plugins.lock` pins, never forked here** — its repository's release
 * folder, or (owner, 2026-10-29/30) one in this repository's `target/` that
 * the lock's `provenance` traces to the tag: MIDI Master `v1.0.0RC` built from
 * a clone of its tag with its own release script, Flipcopy `v1.0.0-beta`
 * taken out of its own release archive. Before anything compiles, this:
 *
 *   1. refuses, in one sentence, while any pin is unproven, carries no
 *      third-party notices, or a beta-or-later Wavelyne would carry one before
 *      its own `v1.0.0` (`scripts/check-bundled-pins.mjs`' `releaseRefusal`);
 *   2. copies each pinned file out of its release folder into
 *      `target/bundled-plugins/`, and each plugin's notices — from its
 *      repository at the pinned commit, or generated by Wavelyne from it — into
 *      `target/bundled-plugins/<name>/notices/`, and refuses unless every copy
 *      is the lock's SHA-256 and nothing else is there (`stagedProblems`);
 *   3. writes the NSIS hooks, the WiX fragment and a third `--config` overlay
 *      naming both (`scripts/lib/bundled-plugins.mjs`): the plugins into
 *      Common Files, their notices into Wavelyne's own `licenses\<name>\`.
 *
 * ⛔ **And after the build, the stage again** (369.2): makensis and light read
 * the staged files minutes after step 2 checked them, so `buildThenRecheck`
 * checks them once more when `tauri build` returns. A file that moved fails
 * the release and deletes this version's installers, which nothing may ship.
 *
 * ⚠ **The same reason as the updater overlay**: the committed `tauri.conf.json`
 * names none of it, so a contributor's `tauri build` carries no plugin, and no
 * stage an earlier run left behind is ever bundled by a build that did not
 * check it.
 */

import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';

import { releaseRefusal, stagedProblems } from './check-bundled-pins.mjs';
import { refuseWhileFlagged } from './check-legal-flags.mjs';
import {
  fleetDir,
  LOCK_FILE,
  readLock,
  STAGE_DIR,
  stagePins,
  writeInstallerInputs,
} from './lib/bundled-plugins.mjs';
import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';
import { launch } from './lib/spawn.mjs';
import { carriesVersion } from './lib/updater-manifest.mjs';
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

/** ⚠ Where `tauri build` leaves the installers, as `release-upload.mjs` reads them. */
export const BUNDLE_DIR = join(ROOT, 'target', 'release', 'bundle');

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

/**
 * ⛔ The release stops here, saying why between two blank lines.
 *
 * @param {string} message
 * @returns {never}
 */
function refuse(message) {
  console.error(`\n${message}\n`);
  process.exit(1);
}

/**
 * `decide()`'s answer — or, when it throws, its message and the end of the
 * release. ⚠ For the checks that throw a finished sentence (`bundlesFor`,
 * `readLock`, `stagePins`), so each is one line here rather than a try block.
 *
 * @template T
 * @param {() => T} decide
 * @returns {T}
 */
function orRefuse(decide) {
  try {
    return decide();
  } catch (error) {
    return refuse(error instanceof Error ? error.message : String(error));
  }
}

/**
 * ⛔⛔ **THE BUILD, AND THE STAGE CHECKED AGAIN AFTER IT** — 369.2 (D-6).
 *
 * ▶ The stage is hash-checked before the compile, and makensis and light read
 * it at the very end of `tauri build`, minutes later. A staged file changed in
 * between — by another command, another session's `release:local`, a hand —
 * went into the installers with every check behind it green. ⛔ So the same
 * check (`stagedProblems`) runs again once the build returns. When anything
 * moved, the installers this build made may carry bytes `bundled-plugins.lock`
 * does not pin: **they are deleted** — every file of this version in `nsis/`
 * and `msi/`, the `.sig`s with them, which is exactly what `release-upload.mjs`
 * would pick — and the release fails, naming each one.
 *
 * ⚠ What it cannot see: a file changed and changed back while the build ran.
 * The stage is already a copy only `release:local` writes; that is the guard
 * for the rest.
 *
 * @param {{ build: () => void, lock: { plugins: any[] }, stage: string, bundle: string, version: string }} input
 * @returns {string | null} why the installers cannot be trusted, or `null`
 */
export function buildThenRecheck({ build, lock, stage, bundle, version }) {
  build();
  const moved = stagedProblems({ lock, stage });
  if (moved.length === 0) return null;
  const untrusted = ['nsis', 'msi'].flatMap((kind) => {
    const dir = join(bundle, kind);
    return existsSync(dir)
      ? readdirSync(dir)
          .filter((name) => carriesVersion(name, version))
          .map((name) => join(dir, name))
      : [];
  });
  for (const file of untrusted) rmSync(file, { force: true });
  return (
    `${moved.join('\n')}\n\n` +
    `⛔⛔ release:local fails: the staged plugins changed while tauri build read them, so the ` +
    `installers it made may carry bytes ${LOCK_FILE} does not pin. ` +
    (untrusted.length === 0
      ? `No installer of ${version} was found under ${bundle}.`
      : `Never to be shipped, and deleted:\n${untrusted.map((file) => `  ${file}`).join('\n')}`)
  );
}

/**
 * ⛔ **The release, step by step.** ⚠ Only when this file is what `node` ran:
 * a test imports {@link buildThenRecheck} from it, and an import must never
 * read the key, let alone start a release build.
 */
function main() {
  // ⛔ Nothing flagged is released (the global rule *Always legal, always disclosed*): asked
  // before the key is read or anything is built.
  refuseWhileFlagged();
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
  const bundles = orRefuse(() =>
    bundlesFor({
      version,
      platform: process.platform,
      configured:
        JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'))?.bundle
          ?.targets ?? [],
    }),
  );
  console.log(`▶ ${version} on ${process.platform}: bundling ${bundles.join(', ')}`);

  // ⛔⛔ **The bundled plugins: pinned, staged and checked BEFORE the compile**,
  // for the same reason the installers are chosen before it. See the header.
  /** @type {string | undefined} the third `--config`, on Windows */
  let bundledOverlay;
  /** @type {{ plugins: any[] } | undefined} the lock it was staged from, on Windows */
  let bundledLock;
  if (process.platform === 'win32') {
    const lock = orRefuse(() => readLock(ROOT));
    bundledLock = lock;
    const refusal = releaseRefusal({ lock, wavelyneVersion: version });
    if (refusal !== null) refuse(refusal);
    orRefuse(() => stagePins({ lock, fleet: fleetDir(), stage: STAGE_DIR }));
    const staged = stagedProblems({ lock, stage: STAGE_DIR });
    if (staged.length > 0) {
      refuse(
        `${staged.join('\n')}\n\n` +
          `⛔ release:local will not build: the staged plugins are not the builds ${LOCK_FILE} pins.`,
      );
    }
    bundledOverlay = writeInstallerInputs({ lock, stage: STAGE_DIR });
    console.log(
      `✅ ${lock.plugins.map((pin) => `${pin.name} ${pin.tag}`).join(', ')}: staged with their ` +
        `notices, and every file is the SHA-256 ${LOCK_FILE} pins.`,
    );
  } else {
    console.log(
      `⚠ The bundled plugins ride in the Windows installers only (TASK-361A); ${process.platform} carries none.`,
    );
  }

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
  // ⛔ **The one-shots, reproduced — exactly the command `ci.yml` and `ci:local`'s
  // `oneshots` gate run.** `bundle.resources` packs whatever `assets/oneshots/`
  // holds, and it is gitignored, so without this the release carried clips some
  // earlier command left behind (CRH13). ⚠ Also without the key: a `cargo run`
  // has no use for it.
  run('cargo', ['run', '--release', '-p', 'wavelyne-dsp', '--bin', 'bake-oneshots'], process.env);
  const tauriBuild = () =>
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
        // ⛔ The bundled plugins' hooks and fragment, merged after it — see the
        // header. ⚠ Configs merge in the order given, and the two touch no key in common.
        ...(bundledOverlay === undefined ? [] : ['--config', bundledOverlay]),
        // ⛔ Overrides the overlay's `targets` — see the header and `bundlesFor`.
        '--bundles',
        bundles.join(','),
      ],
      env,
    );
  if (bundledLock === undefined) {
    tauriBuild();
  } else {
    const untrusted = buildThenRecheck({
      build: tauriBuild,
      lock: bundledLock,
      stage: STAGE_DIR,
      bundle: BUNDLE_DIR,
      version,
    });
    if (untrusted !== null) refuse(untrusted);
  }

  console.log(
    '\n✅ Signed release artifacts are under target/release/bundle/.\n' +
      '⚠ Each installer has a `.sig` beside it. Both halves travel together or the\n' +
      '  updater does nothing at all — see § F-32.\n',
  );
}

if (isMain(import.meta.url)) main();
