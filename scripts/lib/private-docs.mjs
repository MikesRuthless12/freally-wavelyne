/**
 * ⛔⛔ **THE CLEAN-ROOM DENYLIST IS PRIVATE, FOR GOOD** (the owner, 2026-12-04: *"Keep that
 * document in freally-private-docs and ensure that it never goes public, never ever"*).
 *
 * The list of other companies' product and brand names the clean-room gate refuses
 * (`check-clean-room.mjs`, its Rust half `the_clean_room.rs`, and `check-flagship-register.mjs`)
 * lives in the owner's private repository, `freally-private-docs\Freally Wavelyne\`, and is read
 * from there at check time. No file of this repository holds it
 * (`private-docs.test.mjs` pins that).
 *
 * Where it is found: the folder `FREALLY_PRIVATE_DOCS` names, else a `freally-private-docs` beside
 * this checkout or beside any folder above it (a worktree sits inside the main checkout). Where it
 * is absent, as on a hosted run or anyone else's clone, its gates say SKIPPED and why: a gate that
 * could not look has not passed.
 */

import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { ROOT } from './files.mjs';

/** The variable naming the private docs' own folder. */
export const PRIVATE_DOCS_VARIABLE = 'FREALLY_PRIVATE_DOCS';

/** The list's place inside the private docs. */
const LIST = ['Freally Wavelyne', 'clean-room-denylist.json'];

/**
 * The private docs' folder, or `undefined` when none is on this machine.
 *
 * @param {NodeJS.ProcessEnv} [env]
 * @param {string} [from] the checkout to look beside
 * @returns {string | undefined}
 */
export function privateDocsRoot(env = process.env, from = ROOT) {
  const named = env[PRIVATE_DOCS_VARIABLE];
  if (named) return named;
  for (let dir = from; ; dir = dirname(dir)) {
    const beside = join(dirname(dir), 'freally-private-docs');
    if (existsSync(beside)) return beside;
    if (dirname(dir) === dir) return undefined;
  }
}

/**
 * Where the denylist is, or `undefined` when no private docs are on this machine.
 *
 * @param {NodeJS.ProcessEnv} [env]
 * @param {string} [from]
 * @returns {string | undefined}
 */
export function denylistPath(env = process.env, from = ROOT) {
  const root = privateDocsRoot(env, from);
  return root === undefined ? undefined : join(root, ...LIST);
}

/**
 * ⛔ **Why the denylist's gates skip here**, or `undefined` when the list is on this machine.
 *
 * @param {NodeJS.ProcessEnv} [env]
 * @param {string} [from]
 * @returns {string | undefined}
 */
export function denylistAbsent(env = process.env, from = ROOT) {
  const path = denylistPath(env, from);
  if (path !== undefined && existsSync(path)) return undefined;
  const looked = path === undefined ? 'no freally-private-docs folder beside it' : `not at ${path}`;
  return (
    `the clean-room denylist is private (freally-private-docs\\${LIST.join('\\')}), ${looked}; ` +
    `set ${PRIVATE_DOCS_VARIABLE} to the private docs' folder. The owner's PC runs it`
  );
}
