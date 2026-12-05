#!/usr/bin/env node
/**
 * ⛔⛔ **THE LINUX RELEASE BUILD, IN `docker/linux-release.Dockerfile` — WITH THE
 * SHARED CRATES FROM THE HOST, NEVER FROM GITHUB.**
 *
 * ▶ Code review, 2026-10-28: the image's `RUN cargo fetch` had to clone Freally
 * MIDI Master's private repository for the four shared crates, and a clone from
 * inside a build fails to authenticate, exactly as it did in `ci-linux.mjs`'s
 * container. Nothing in an image may hold a credential either: a layer keeps
 * whatever a step was given. ▶ So this is `ci-linux.mjs`'s way again
 * (`sharedCheckout`, in `scripts/lib/shared-crates.mjs`): the host, with its own
 * access, makes a shallow clone at the pinned tag; its `.git` goes in as the
 * build context `mm`; the fetch mounts it read-only and git's `insteadOf` sends
 * the repository's URL there. ⚠ `Cargo.lock` is untouched: the commit it pins
 * is the commit cargo checks out.
 *
 * ⚠ **The `.git`, not the checkout.** A build context is filtered by a
 * `.dockerignore` in its own root, and a repository's commonly drops `.git`,
 * which is the one part the fetch reads. A git directory is a repository to
 * fetch from as it stands.
 *
 * ⚠ It cannot answer the audio matrix: see the Dockerfile's header.
 *
 * Usage:
 *     npm run release:linux    # the image, then the bundles and their hashes in ./out
 */

import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

import { refuseWhileFlagged } from './check-legal-flags.mjs';
import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';
import { sharedCheckout } from './lib/shared-crates.mjs';

/** The image the Dockerfile builds. */
export const IMAGE = 'wavelyne-linux';
/** ⚠ The name the Dockerfile's fetch mounts (`from=mm`). */
const MM_CONTEXT = 'mm';

/**
 * `docker build`'s arguments: the Dockerfile, the shared crates' checkout as
 * the `mm` context, its URL for `insteadOf`, and the tree as the context.
 * ▶ With the crates in the tree (`{ inTree: true }`, TASK-1340.9) there is no
 * checkout: the `mm` context is the `docker/` folder, only so the mount has
 * something to read in place of the fallback stage that refuses, and the URL is
 * empty, which the Dockerfile reads as "nothing to redirect".
 *
 * @param {string} root
 * @param {{ git: string, dir: string } | { inTree: true }} mm what `sharedCheckout` returned
 */
export const buildArgs = (root, mm) => [
  'build',
  '-f',
  join(root, 'docker', 'linux-release.Dockerfile'),
  '--build-context',
  `${MM_CONTEXT}=${'inTree' in mm ? join(root, 'docker') : join(mm.dir, '.git')}`,
  '--build-arg',
  `WAVELYNE_MM_GIT=${'inTree' in mm ? '' : mm.git}`,
  '-t',
  IMAGE,
  root,
];

/**
 * `docker run`'s: the bundles and their hashes land in `<root>/out`.
 *
 * @param {string} root
 */
export const runArgs = (root) => ['run', '--rm', '-v', `${join(root, 'out')}:/out`, IMAGE];

/** @param {string} why */
function stop(why) {
  process.stderr.write(`\n⛔ ${why}\n\n`);
  process.exit(1);
}

if (isMain(import.meta.url)) {
  // ⛔ Nothing flagged is released (the global rule *Always legal, always disclosed*).
  refuseWhileFlagged();
  // ⛔ A missing daemon must say so in one line, not in a Docker stack trace.
  if (spawnSync('docker', ['info', '--format', '{{.ServerVersion}}']).status !== 0) {
    stop('Docker is not running. Start Docker Desktop and try again.');
  }
  const mm = sharedCheckout(ROOT);
  if ('problem' in mm) stop(`${mm.problem} Nothing was built.`);
  for (const [what, args] of [
    ['the image', buildArgs(ROOT, mm)],
    ['the bundles', runArgs(ROOT)],
  ]) {
    process.stdout.write(`▶ ${what}: docker ${args.join(' ')}\n`);
    const { status } = spawnSync('docker', args, { stdio: 'inherit' });
    if (status !== 0) stop(`${what} did not build (docker exited ${status}).`);
  }
}
