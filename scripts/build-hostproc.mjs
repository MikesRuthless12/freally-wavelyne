#!/usr/bin/env node
// ⛔⛔ **BUILD THE SANDBOX BINARY AND PUT IT WHERE THE BUNDLER LOOKS.**
//
// ▶ **Phase 6 built a plugin host that no installer contained.** `tauri.conf.json`
// declared no `externalBin` and no `bundle.resources`, so `ronin-hostproc` was
// never copied into an `.msi`, an `.nsis`, a `.dmg`, a `.deb` or an
// `.AppImage`. Every VST 3 and every CLAP failed with
//
//     …/ronin-hostproc.exe: The system cannot find the file specified. (os error 2)
//
// and it failed in the *shipped* application only — `scripts/host-conformance.mjs`
// and every test run out of `target/debug/`, where cargo had already put the
// binary beside them. ⛔ This is the answer to "no plugin was ever loaded by
// it": in a bundle, none could be.
//
// ⚠ **Tauri's sidecar naming is the whole reason this script exists.** A
// sidecar is declared without an extension and stored WITH a target triple —
// `binaries/ronin-hostproc-x86_64-pc-windows-msvc.exe` — and is unpacked beside
// the main executable *without* it. `ronin_host::sandbox::hostproc_candidates`
// looks beside the executable first, so the two halves already agree; what was
// missing was anything to do the copy.
//
// ⚠ Run before `tauri build` and before `tauri dev`. `npm run tauri:build` does.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');

/** ⛔ The crate whose binary the sandbox runs. */
const CRATE = 'ronin-hostproc';

/**
 * ⛔ **This machine's target triple**, as `rustc` reports it.
 *
 * ⚠ Asked rather than assumed. A cross-build, an ARM Mac and an x86 Mac all
 * need a different suffix, and a hard-coded one would be a sidecar Tauri
 * silently does not find — which is the failure this script exists to end.
 */
function hostTriple() {
  const report = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
  const line = report.split('\n').find((row) => row.startsWith('host:'));
  if (!line) {
    throw new Error('rustc -vV did not report a host triple');
  }
  return line.slice('host:'.length).trim();
}

const triple = hostTriple();
const windows = triple.includes('windows');
const extension = windows ? '.exe' : '';

// ⛔⛔ **`--debug` EXISTS BECAUSE THE SIDECAR IS A BUILD INPUT NOW, NOT JUST A
// BUNDLE INPUT.**
//
// ▶ An `externalBin` declaration makes Tauri's build script **refuse to build
// `src-tauri` at all** unless the file exists for the host triple — a plain
// `cargo test` or `cargo clippy`, not only `tauri build`. ⚠ That is how PR #16
// failed CI on macOS and Linux with
//
//     resource path `binaries/ronin-hostproc-aarch64-apple-darwin` doesn't exist
//
// while `ci:local` was green on the machine that wrote this: a previous manual
// run had left the Windows sidecar staged, and every local run since had been
// quietly depending on that leftover file.
//
// ⚠ **The quality gates do not care which profile it is** — nothing is bundled
// there and the build script only checks that the path exists — so they stage a
// debug build, which is minutes cheaper. `tauri:build` still stages release.
const debug = process.argv.includes('--debug');
const profile = debug ? 'debug' : 'release';
const args = debug ? ['build', '-p', CRATE] : ['build', '--release', '-p', CRATE];

console.log(`▶ cargo ${args.join(' ')}`);
execFileSync('cargo', args, {
  cwd: root,
  stdio: 'inherit',
});

const built = join(root, 'target', profile, `${CRATE}${extension}`);
if (!existsSync(built)) {
  throw new Error(`the ${profile} build did not produce ${built}`);
}

// ⚠ `src-tauri/binaries/`, because `externalBin` paths are relative to the
// Tauri crate rather than to the workspace.
const into = join(root, 'src-tauri', 'binaries');
mkdirSync(into, { recursive: true });
const sidecar = join(into, `${CRATE}-${triple}${extension}`);
copyFileSync(built, sidecar);
console.log(`✔ sidecar ready: ${sidecar}`);
