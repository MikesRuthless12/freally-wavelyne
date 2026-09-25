#!/usr/bin/env node
/**
 * ⛔ **WHICH INSTALLERS THIS WORKSPACE'S VERSION CAN BUILD, ON THIS MACHINE.**
 *
 * ▶ Prints the list for `tauri build --bundles`, comma-separated, on stdout —
 * `nsis` on Windows while the version carries a pre-release suffix, `msi,nsis`
 * at a final — and its reasoning on stderr. The decision is `bundlesFor` in
 * `scripts/lib/version.mjs` and is unit tested; this is the I/O around it.
 *
 * ```
 * npm run tauri:build -- --bundles "$(node scripts/tauri-bundles.mjs)"
 * ```
 *
 * ⛔ **Why it exists (CRH4, 2026-09-24).** CI's `release` job ran a plain
 * `npm run tauri:build`. At `1.0.0-rc` that reaches `msi` first, Tauri refuses a
 * non-numeric pre-release for MSI, and the bundling step aborts before NSIS —
 * no installer at all, after a full release compile. `release-local.mjs` had
 * already hit it and fixed it with an overlay pinned to `["nsis"]` for EVERY
 * version, which broke its own promise that MSI returns at the final. Both now
 * ask this.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { bundlesFor, readVersions } from './lib/version.mjs';

const { npm, cargo } = readVersions(ROOT);
if (npm === undefined || npm !== cargo) {
  process.stderr.write(
    `⛔ package.json says ${String(npm)} and Cargo.toml says ${String(cargo)} — the installers ` +
      'would be named after one of them. Fix the version before building.\n',
  );
  process.exit(1);
}

let configured;
try {
  configured = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'))?.bundle
    ?.targets;
} catch (error) {
  process.stderr.write(`⛔ cannot read src-tauri/tauri.conf.json: ${error.message}\n`);
  process.exit(1);
}
if (!Array.isArray(configured)) {
  process.stderr.write('⛔ src-tauri/tauri.conf.json has no bundle.targets list to choose from.\n');
  process.exit(1);
}

try {
  const bundles = bundlesFor({ version: npm, platform: process.platform, configured });
  process.stderr.write(`▶ ${npm} on ${process.platform}: bundling ${bundles.join(', ')}\n`);
  process.stdout.write(bundles.join(','));
} catch (error) {
  process.stderr.write(`${error.message}\n`);
  process.exit(1);
}
