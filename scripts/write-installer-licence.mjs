#!/usr/bin/env node
/**
 * Writes `target/installer/LICENSE.txt`, the copy of `LICENSE` the installers show, one paragraph
 * a line (`lib/installer-licence.mjs` says why). Tauri's `beforeBundleCommand` runs it before every
 * bundle.
 *
 * Usage: `node scripts/write-installer-licence.mjs`
 */
import { ROOT } from './lib/files.mjs';
import { writeInstallerLicence } from './lib/installer-licence.mjs';

console.log(`installer licence: ${writeInstallerLicence(ROOT)}`);
