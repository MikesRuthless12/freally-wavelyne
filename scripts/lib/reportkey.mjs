/**
 * ⛔⛔ **THE REPORT KEY A RELEASE CARRIES** (owner, 2026-10-01).
 *
 * ▶ A release build signs its bug reports (`src-tauri/src/report.rs`) with
 * Wavelyne's report key, `keys.wavelyne.k1` in `~/.freally-bugs/keys.json`
 * — the file Freally Bugs' `deploy.py` makes, on this machine only. It reaches
 * the compiler as `FREALLY_REPORT_KEY` (`k1:<64 hex>`), which `report.rs` reads
 * with `option_env!` and nothing else does.
 *
 * ⛔ **Never printed, never logged, never written anywhere.** It goes into the
 * one build's environment and that is its whole life in a script — the same
 * rule `release-local.mjs` keeps for the updater signing key. A reason it is
 * missing names the file and never its contents: a JSON parse error quotes the
 * text it choked on.
 *
 * ⚠ **Without the file, the release is built without a key** — and so offers
 * no Report button and keeps no crash to report — and the release script says
 * so, loudly. Every development and CI build is built that way on purpose.
 *
 * Flipcopy's `scripts/release-local.mjs`, `reportKey` and `buildEnv`, here.
 */

import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

/** This product's slug in the keys file. */
export const PRODUCT = 'wavelyne';

/** Where Freally Bugs keeps the products' report keys. */
export const KEYS_FILE = join(process.env.USERPROFILE ?? homedir(), '.freally-bugs', 'keys.json');

/**
 * This product's report key from `file`, as `FREALLY_REPORT_KEY` takes it
 * (`k1:<64 hex>`), or `null` and why not.
 *
 * @param {string} [file]
 * @returns {{ key: string | null, why: string | null }}
 */
export function reportKey(file = KEYS_FILE) {
  let keys;
  try {
    keys = JSON.parse(readFileSync(file, 'utf8'));
  } catch {
    return { key: null, why: `${file} could not be read` };
  }
  const hex = keys?.keys?.[PRODUCT]?.k1;
  if (typeof hex !== 'string' || !/^[0-9a-f]{64}$/i.test(hex))
    return { key: null, why: `${file} has no keys.${PRODUCT}.k1 of 64 hex characters` };
  return { key: `k1:${hex}`, why: null };
}

/**
 * The environment a release build runs in: `base`, with the report key — or,
 * without one, with none at all (a stray `FREALLY_REPORT_KEY` from the shell
 * never decides what a release carries).
 *
 * @param {Record<string, string | undefined>} base
 * @param {string | null} key
 */
export function buildEnv(base, key) {
  const out = { ...base };
  delete out.FREALLY_REPORT_KEY;
  if (key) out.FREALLY_REPORT_KEY = key;
  return out;
}
