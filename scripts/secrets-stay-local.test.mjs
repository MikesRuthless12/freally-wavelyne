/**
 * ⛔⛔ **THE UPDATER SIGNING KEY CANNOT REACH GITHUB.**
 *
 * ▶ **Owner's decision, 2026-09-15: the key stays on this machine.** It is not
 * going into the repository as a secret, so the only thing standing between it
 * and a public history is `.gitignore` — and TRAP 4 is that *".gitignore
 * protects a file only from the moment the pattern exists. If a private
 * document is ever committed, adding the pattern later does nothing — the
 * history is public forever."*
 *
 * ⛔ **So this asks git, rather than reading `.gitignore` and reasoning about
 * it.** `git check-ignore` is the same code path `git add` uses; a test that
 * grepped the file for a pattern would pass on a pattern that was shadowed,
 * misplaced, or negated further down, and every one of those is a real way to
 * write an ignore rule that does not ignore.
 *
 * ⚠ **It also runs where the key does not exist**, which is every machine but
 * one. `check-ignore` answers about a PATH, not about a file, so the rule is
 * testable on a contributor's clone and on CI — and a gate that only ran where
 * the secret was would be a gate nobody but the owner ever ran.
 */

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/** Whether git itself would ignore this path. */
/** ⛔ git could not answer at all — no `.git`, or no `git` on PATH. */
const UNANSWERABLE = 128;

function ignored(path) {
  const done = spawnSync('git', ['check-ignore', '-q', '--', path], { cwd: root });
  // ⚠ 0 is "ignored", 1 is "not ignored", 128 is "git could not answer" — and
  // the third must not read as the second. A tarball with no `.git` would
  // otherwise report every secret as committable and fail the build for a
  // reason that has nothing to do with the secret.
  //
  // ⛔ **`status` is `null`, not 128, when git cannot be SPAWNED** — not on
  // PATH, or a sandbox that blocks it. ▶ Found by `/code-review`: `available`
  // was `status !== 128`, so `null !== 128` was `true`, the guarded tests ran,
  // and `expect(null).toBe(0)` failed — which is precisely the case the comment
  // above says must not read as a failure.
  if (done.error !== undefined || done.status === null) return UNANSWERABLE;
  return done.status;
}

/** Whether git is tracking it right now. */
function tracked(path) {
  const done = spawnSync('git', ['ls-files', '--error-unmatch', '--', path], {
    cwd: root,
    encoding: 'utf8',
  });
  return done.status === 0;
}

const PRIVATE_PATHS = [
  'packaging/secrets/wavelyne-updater.key',
  'packaging/secrets/wavelyne-updater.key.pub',
  // ⚠ Names that do not exist yet and must be ignored anyway — a key generated
  // tomorrow under a different name is the case a rule tied to one filename
  // would miss.
  'packaging/secrets/anything-at-all.txt',
  'packaging/secrets/nested/deeper/key.pem',
  'some-other-place/rotated-2027.key',
];

describe('⛔⛔ the updater signing key stays on this machine', () => {
  const available = ignored('README.md') !== UNANSWERABLE;

  it.runIf(available)('⛔ git itself ignores every private key path', () => {
    for (const path of PRIVATE_PATHS) {
      expect(ignored(path), `${path} is NOT ignored — git would let it be added`).toBe(0);
    }
  });

  it.runIf(available)('⛔⛔ and none of them is tracked, which .gitignore cannot undo', () => {
    // ▶ TRAP 4. An ignore rule added after a commit does nothing at all: the
    // history already has it, and for a signing key that means regenerating it
    // and abandoning every installed copy's ability to update.
    for (const path of PRIVATE_PATHS) {
      expect(tracked(path), `${path} IS tracked — the ignore rule came too late`).toBe(false);
    }
  });

  it('⚠ the negative control: an ordinary file is NOT ignored', () => {
    // ⛔ Without this the whole file passes on a `.gitignore` containing `*`,
    // or on a `check-ignore` that had stopped working — which is trap 15, a
    // gate that selects nothing looking exactly like a gate that passed.
    if (!available) return;
    expect(ignored('package.json')).toBe(1);
  });

  it('⛔ the ignore rules are BOTH still there, by name', () => {
    // ⚠ Belt and braces on top of `check-ignore`, and deliberately so: the
    // behavioural test above would still pass if one of the two rules were
    // deleted, because the other one covers the same path. ▶ Losing the
    // redundancy silently is how the remaining rule becomes a single point of
    // failure nobody noticed.
    const rules = readFileSync(join(root, '.gitignore'), 'utf8');
    expect(rules, '`*.key` is gone from .gitignore').toMatch(/^\*\.key$/m);
    expect(rules, '`/packaging/secrets/` is gone from .gitignore').toMatch(
      /^\/packaging\/secrets\/$/m,
    );
  });

  it('⛔⛔ the key is never named in a committed file as a VALUE', () => {
    // ⚠ Only where it actually is. A test that scanned the whole tree for the
    // key's contents would be a test that read the key into memory and could
    // print it in a failure message — which is the leak it was written to stop.
    const path = join(root, 'packaging', 'secrets', 'wavelyne-updater.key');
    if (!existsSync(path)) return;
    const key = readFileSync(path, 'utf8').trim();
    expect(key.length, 'the key on disk is empty').toBeGreaterThan(0);

    // ▶ The workflow must read it from an environment variable and never carry
    // it. A literal in a committed file is a key in the public history.
    const workflow = readFileSync(join(root, '.github', 'workflows', 'release.yml'), 'utf8');
    expect(workflow.includes(key), 'release.yml contains the private key as a literal').toBe(false);
  });

  it('⛔⛔ the Linux runner never copies the key into its Docker volume', () => {
    // ▶ Found by the v1.0.0 audit, 2026-10-09: `ci-linux.mjs` mounts the whole
    // repository read-only at /src and rsyncs it into the named volume
    // `wavelyne-ci-linux-work`, which OUTLIVES the container. The exclude list
    // named only build output, so every run left the private key in a volume
    // that `docker volume` can copy anywhere. ⚠ An rsync exclude also stops
    // `--delete` from removing a copy an older run left behind, so the recipe
    // has to remove it outright as well.
    const recipe = readFileSync(join(root, 'scripts', 'ci-linux.mjs'), 'utf8');
    expect(recipe, 'ci-linux.mjs rsyncs packaging/secrets into the volume').toContain(
      "--exclude '/packaging/secrets'",
    );
    expect(recipe, 'ci-linux.mjs leaves an older copy of the key in the volume').toContain(
      'rm -rf /work/packaging/secrets',
    );
    // ⛔ And it is not even readable through the read-only /src mount: an empty
    // tmpfs is laid over it, so no build script or test in the container sees it.
    expect(recipe, 'ci-linux.mjs lets the container read the key through /src').toContain(
      'type=tmpfs,destination=/src/packaging/secrets',
    );
    // ⚠ The interactive shell skips the recipe, so it removes the copy itself.
    expect(recipe).toContain('rm -rf /work/packaging/secrets; exec bash -l');
  });
});
