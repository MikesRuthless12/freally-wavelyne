/**
 * ⛔⛔ **THE LINUX RELEASE IMAGE: EVERY MEMBER COPIED, AND THE SHARED CRATES
 * FETCHED FROM THE HOST.** `docker/linux-release.Dockerfile` runs `cargo fetch`
 * over the whole workspace, so two things have to hold, and neither showed
 * until a build died:
 *
 * - **every `[workspace] members` folder is copied before the fetch.** The list
 *   drifted twice (it copied a removed `engine/` and missed `factory/`, then
 *   missed `tools/`), and its comment said no gate could notice;
 * - **Freally MIDI Master's crates come from a host checkout.** Its repository
 *   is private, and a clone from inside the build fails to authenticate (code
 *   review, 2026-10-28), exactly as it did in `ci-linux.mjs`'s container.
 *
 * ⚠ Text, not `docker build`: what is checked is what the build would be given.
 */

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { MM_MOUNT, sharedPin } from './lib/shared-crates.mjs';
import { buildArgs, runArgs } from './release-linux.mjs';
import { workspaceMembers } from './version-set.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (...parts) => readFileSync(join(ROOT, ...parts), 'utf8');
const MANIFEST = read('Cargo.toml');
const RELEASE = read('docker', 'linux-release.Dockerfile');
const RUNNER = read('.github', 'runner', 'Dockerfile');

/**
 * A Dockerfile's instructions, each with its `\` continuations joined and the
 * comments between them dropped, as Docker reads them.
 *
 * @param {string} text
 * @returns {{ keyword: string, text: string, line: number }[]}
 */
function instructions(text) {
  const out = [];
  /** @type {{ text: string, line: number } | null} */
  let open = null;
  for (const [index, raw] of text.split(/\r?\n/).entries()) {
    const line = raw.trim();
    if (line.startsWith('#') || (open === null && line === '')) continue;
    const body = line.endsWith('\\') ? line.slice(0, -1).trim() : line;
    open =
      open === null ? { text: body, line: index + 1 } : { ...open, text: `${open.text} ${body}` };
    if (!line.endsWith('\\')) {
      out.push({ ...open, keyword: open.text.split(/\s+/)[0].toUpperCase() });
      open = null;
    }
  }
  return out;
}

const fetchesCrates = (step) => step.keyword === 'RUN' && /\bcargo fetch\b/.test(step.text);

/**
 * What the stage that runs `cargo fetch` has copied before it: each `COPY`'s
 * sources, `./` and a trailing `/` dropped, flags (`--chown=`) skipped.
 *
 * @param {string} dockerfile
 */
function copiedBeforeFetch(dockerfile) {
  const steps = instructions(dockerfile);
  const fetch = steps.findIndex(fetchesCrates);
  if (fetch === -1) throw new Error('⛔ no `RUN … cargo fetch` in the Dockerfile');
  const stage = steps.slice(0, fetch).findLastIndex((step) => step.keyword === 'FROM');
  return steps
    .slice(stage + 1, fetch)
    .filter((step) => step.keyword === 'COPY')
    .flatMap((step) => {
      if (/^COPY\s+\[/i.test(step.text)) throw new Error(`⛔ line ${step.line}: a JSON COPY`);
      const words = step.text
        .split(/\s+/)
        .slice(1)
        .filter((word) => !word.startsWith('--'));
      return words.slice(0, -1).map((word) => word.replace(/^\.\//, '').replace(/\/+$/, '') || '.');
    });
}

/** The members no copied source carries. */
const uncopied = (members, sources) =>
  members.filter(
    (member) =>
      !sources.some(
        (source) => source === '.' || member === source || member.startsWith(`${source}/`),
      ),
  );

describe('⛔⛔ the release image copies every workspace member before `cargo fetch`', () => {
  it('⛔⛔ every `[workspace] members` folder has a COPY above the fetch', () => {
    const members = workspaceMembers(MANIFEST);
    expect(members?.length, 'Cargo.toml has no [workspace] members to read').toBeGreaterThan(0);
    expect(
      uncopied(members ?? [], copiedBeforeFetch(RELEASE)),
      'add a `COPY <folder> ./<folder>` above `cargo fetch` in docker/linux-release.Dockerfile',
    ).toEqual([]);
  });

  it('⛔ copies nothing the tree no longer has (it once copied a removed `engine/`)', () => {
    const gone = copiedBeforeFetch(RELEASE).filter((source) => !existsSync(join(ROOT, source)));
    expect(gone, 'docker/linux-release.Dockerfile COPYs a path that is not in the tree').toEqual(
      [],
    );
  });

  it('⛔ would have caught both drifts it had (the control)', () => {
    // ▶ The file as it stood twice: `engine/` copied after it was removed and
    // `factory/` a member it never copied; then `tools/` added as members.
    const members = ['src-tauri', 'crates/wavelyne-dsp', 'factory', 'tools/drumsynth'];
    const drifted = [
      'FROM ubuntu:22.04',
      'COPY Cargo.toml Cargo.lock ./',
      'COPY crates ./crates',
      'COPY src-tauri ./src-tauri',
      'COPY engine ./engine',
      'RUN cargo fetch',
      'COPY . .',
    ].join('\n');
    expect(copiedBeforeFetch(drifted)).toEqual([
      'Cargo.toml',
      'Cargo.lock',
      'crates',
      'src-tauri',
      'engine',
    ]);
    expect(uncopied(members, copiedBeforeFetch(drifted))).toEqual(['factory', 'tools/drumsynth']);
    // ⚠ `COPY . .` comes after the fetch, so it carries nothing the fetch can read.
    expect(uncopied(members, ['.'])).toEqual([]);
  });

  it('⚠ the CI runner image copies no source, so it has no member list to drift', () => {
    // ⚠ `ci-linux.mjs` rsyncs the tree into a volume at run time; the image
    // holds only its entrypoint. A source COPY here would need the check above.
    const sources = instructions(RUNNER)
      .filter((step) => step.keyword === 'COPY')
      .flatMap((step) => step.text.split(/\s+/).slice(1, -1))
      .filter((word) => !word.startsWith('--'));
    expect(sources).toEqual(['entrypoint.sh']);
  });
});

describe('⛔⛔ the release image fetches the shared crates from the host, never from GitHub', () => {
  const steps = instructions(RELEASE);
  const fetch = steps.find(fetchesCrates);

  it('⛔⛔ mounts the host checkout for the fetch, and sends the repository’s URL to it', () => {
    expect(fetch?.text).toContain(`--mount=type=bind,from=mm,target=${MM_MOUNT} `);
    expect(fetch?.text).toContain(`url."file://${MM_MOUNT}".insteadOf "$WAVELYNE_MM_GIT"`);
    // ⚠ Cargo's own git library ignores `insteadOf`; the git CLI applies it.
    expect(fetch?.text).toMatch(/\bCARGO_NET_GIT_FETCH_WITH_CLI=true cargo fetch\b/);
    const arg = steps.findIndex((step) => step.text === 'ARG WAVELYNE_MM_GIT');
    const stage = steps.findLastIndex((step) => step.keyword === 'FROM');
    expect(arg, 'the URL is a build argument of the stage that fetches').toBeGreaterThan(stage);
    expect(arg).toBeLessThan(steps.indexOf(/** @type {any} */ (fetch)));
  });

  it('⛔ no other step reaches for the crates without the mount', () => {
    const cargo = steps.filter(
      (step) =>
        step.keyword === 'RUN' && /\bcargo\s+(?:fetch|build|test|metadata|tree)\b/.test(step.text),
    );
    expect(cargo).toHaveLength(1);
    expect(cargo[0]).toBe(fetch);
  });

  it('⛔ a plain `docker build` stops at once and says how to build it', () => {
    // ⚠ Named contexts and `RUN --mount` are BuildKit's, from Dockerfile 1.4.
    expect(RELEASE.split(/\r?\n/)[0]).toBe('# syntax=docker/dockerfile:1');
    // ⚠ A `--build-context mm=…` replaces the stage named `mm`; without one,
    // that stage is what the mount reads, and it fails naming the command.
    const fallback = steps.findIndex((step) => /^FROM\s+\S+\s+AS\s+mm$/i.test(step.text));
    expect(fallback, 'no fallback `mm` stage').toBeGreaterThanOrEqual(0);
    expect(steps[fallback + 1]?.text).toMatch(/^RUN .*npm run release:linux.*exit 1$/);
    expect(fallback).toBeLessThan(steps.findLastIndex((step) => step.keyword === 'FROM'));
  });
});

describe('⛔ release-linux.mjs builds it with the host checkout as the `mm` context', () => {
  it('⛔⛔ passes the checkout’s .git as `mm`, the URL as an argument, the tree as the context', () => {
    // ⚠ A manifest that pins MIDI Master by tag, as this one did until TASK-1340.9.
    const pin = sharedPin(
      'engine = { git = "https://github.com/MikesRuthless12/freally-midi-master", tag = "shared-v35", package = "engine" }\n',
    );
    if (!('tag' in pin)) throw new Error('the fixture pins no tag');
    const mm = { ...pin, dir: join(ROOT, 'target', 'ci-linux-mm', pin.tag) };
    const args = buildArgs(ROOT, mm);
    expect(args).toEqual([
      'build',
      '-f',
      join(ROOT, 'docker', 'linux-release.Dockerfile'),
      '--build-context',
      `mm=${join(mm.dir, '.git')}`,
      '--build-arg',
      `WAVELYNE_MM_GIT=${pin.git}`,
      '-t',
      'wavelyne-linux',
      ROOT,
    ]);
    // ⛔ No credential goes in: the host's checkout is the whole of the access.
    expect(args.join(' ')).not.toMatch(/--secret|--ssh|TOKEN/i);
    expect(runArgs(ROOT)).toEqual([
      'run',
      '--rm',
      '-v',
      `${join(ROOT, 'out')}:/out`,
      'wavelyne-linux',
    ]);
  });

  it('⛔⛔ with the crates in the tree (TASK-1340.9): no checkout, an empty URL, the docker folder as `mm`', () => {
    expect(sharedPin(MANIFEST)).toEqual({ inTree: true });
    const args = buildArgs(ROOT, { inTree: true });
    expect(args).toContain(`mm=${join(ROOT, 'docker')}`);
    expect(args).toContain('WAVELYNE_MM_GIT=');
    expect(args.join(' ')).not.toMatch(/ci-linux-mm|--secret|--ssh|TOKEN/i);
    // ⛔ And the Dockerfile writes no `insteadOf` for an empty URL: it would match every url.
    expect(RELEASE).toMatch(/if \[ -n "\$WAVELYNE_MM_GIT" \]; then/);
  });

  it('⛔ both Linux builds read one checkout; neither keeps a copy of the logic', () => {
    for (const script of ['ci-linux.mjs', 'release-linux.mjs']) {
      const text = read('scripts', script);
      expect(text, script).toMatch(
        /import \{[^}]*\bsharedCheckout\b[^}]*\} from '\.\/lib\/shared-crates\.mjs'/,
      );
      expect(text, script).not.toMatch(/function sharedCheckout\b/);
    }
  });

  it('⚠ `npm run release:linux` is the command the Dockerfile names', () => {
    const scripts = JSON.parse(read('package.json')).scripts;
    expect(scripts['release:linux']).toBe('node scripts/release-linux.mjs');
    expect(RELEASE).toMatch(/^# Build and run: {2}npm run release:linux$/m);
  });
});
