#!/usr/bin/env node
/**
 * ⛔⛔ **WRITES `latest.json`, OR FAILS THE RELEASE — TASK-129, § F-32.**
 *
 * ▶ Three modes, and they answer three different questions:
 *
 *   `--extract-notes` the CHANGELOG.md section for exactly this version.
 *   `--build`         given a directory of release artifacts, write the manifest.
 *   `--verify`        given a manifest and a list of published asset names, say
 *                     whether a running Wavelyne could actually use it.
 *
 * ⛔ **None of them ever warns.** § F-32: a missing `.sig` or a missing
 * `latest.json` makes the updater do **nothing at all**, which a producer reads
 * as "there is no update" — so every problem here exits non-zero and the
 * release stops. ⚠ That now includes EMPTY NOTES, which used to be a warning
 * that let a manifest ship with nothing for a producer to read.
 *
 * ## Usage
 *
 * ```
 * node scripts/build-updater-manifest.mjs --extract-notes \
 *   --changelog CHANGELOG.md --version 1.0.0-rc.1 --out notes.md
 *
 * node scripts/build-updater-manifest.mjs --build \
 *   --dir dist/release --version 1.0.0-rc.1 --tag v1.0.0-rc.1 \
 *   --notes-file notes.md --out latest.json \
 *   --platforms windows-x86_64
 *
 * node scripts/build-updater-manifest.mjs --verify \
 *   --manifest latest.json --assets assets.txt --platforms-from-manifest
 * ```
 *
 * ⚠ The decisions live in `scripts/lib/updater-manifest.mjs` and are unit
 * tested. This file is the I/O around them, deliberately thin: a decision that
 * only exists inside a CLI is a decision no test can reach.
 */

import { readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename } from 'node:path';

import {
  REQUIRED_PLATFORMS,
  buildManifest,
  declaredPlatforms,
  releaseNotes,
  verifyManifest,
} from './lib/updater-manifest.mjs';
import { walk } from './lib/files.mjs';

/** The repository the release lives on. ⚠ One place, and the app agrees with it. */
const REPO = 'FreallyProducts/freally-wavelyne';

function argument(name, fallback) {
  const index = process.argv.indexOf(`--${name}`);
  if (index === -1 || index === process.argv.length - 1) return fallback;
  return process.argv[index + 1];
}

function fail(lines) {
  process.stderr.write('\n');
  for (const line of lines) process.stderr.write(`  · ${line}\n`);
  process.stderr.write('\nThe release stops here.\n');
  process.exit(1);
}

/**
 * Every file in a directory, recursively, as `{ name, size, path }`.
 *
 * ⚠ **Flattened deliberately.** A release page has no directories: every asset
 * is a bare name, so the manifest's URLs are built from bare names and two
 * files with the same name in different folders would collide on the release
 * long before they collided here.
 *
 * ⛔ `walk` is `scripts/lib/files.mjs`'s, not a private one. That module's own
 * header says why it exists: the four copies it replaced *had already
 * disagreed*, and a new gate-adjacent script adding a fifth is the thing it was
 * written to stop. ⚠ `skip` is empty here — a release directory has no
 * `node_modules` or `target` to avoid, and skipping by name would silently drop
 * an artifact that happened to share one.
 */
function listFiles(directory) {
  return walk(directory, { skip: new Set() }).map((path) => ({
    name: basename(path),
    size: statSync(path).size,
    path,
  }));
}

function build() {
  const directory = argument('dir');
  const version = argument('version');

  // ⚠ The required arguments are checked FIRST, so the default below cannot be
  // computed from an absent version. It used to carry a `version === undefined`
  // ternary over a line `fail` had already exited on.
  if (directory === undefined) fail(['⛔ --dir is required: where the built artifacts are']);
  if (version === undefined) fail(['⛔ --version is required']);

  const tag = argument('tag', `v${version}`);
  const out = argument('out', 'latest.json');
  const notesFile = argument('notes-file');

  let notes = argument('notes', '');
  if (notesFile !== undefined) {
    try {
      notes = readFileSync(notesFile, 'utf8');
    } catch (error) {
      fail([`⛔ cannot read the notes file ${notesFile}: ${error.message}`]);
    }
  }
  if (notes.trim() === '') {
    // ⛔⛔ **FATAL, AND IT USED TO BE A WARNING.** § F-32 requires the producer
    // to see a changelog before agreeing to an install. The panel can render
    // "This release came with no notes." — but a release pipeline that lets
    // that happen is one where `release.yml`'s extraction matched nothing and
    // a `⚠` scrolled past in a green run. Review, 2026-09-24 (CRH16).
    fail([
      '⛔⛔ this release has NO NOTES. Producers are shown the changelog before they agree to ' +
        'install, and an empty one is somebody forgetting. Give CHANGELOG.md a ' +
        `"## [${version}]" section and extract it with --extract-notes.`,
    ]);
  }

  // ⛔⛔ **WHICH PLATFORMS THIS RELEASE COVERS, STATED BY A HUMAN.**
  //
  // ▶ It defaults to all four, so nothing that was already correct changes.
  // ⛔ It exists because the release stopped being built on three runners:
  // the owner signs locally on Windows and uploads a draft, so `.app.tar.gz`
  // and `.AppImage` cannot exist and the manifest step exited 1 on
  // **every run** — the draft could never be finished at all.
  //
  // ⚠ **A flag, not a scan of the folder.** `REQUIRED_PLATFORMS` records why:
  // a release that silently lost a platform would otherwise publish a valid
  // manifest that leaves everybody on it un-updatable, with a green tick.
  // Narrowing has to be somebody's decision, once, per release.
  const platformList = argument('platforms');
  const platforms =
    platformList === undefined
      ? undefined
      : platformList
          .split(',')
          .map((name) => name.trim())
          .filter((name) => name !== '');

  if (platforms !== undefined) {
    const dropped = REQUIRED_PLATFORMS.filter((name) => !platforms.includes(name));
    if (dropped.length > 0) {
      // ⛔ Loud, and on stderr, because this is the state that cannot be
      // detected afterwards: the manifest is valid and the platform is simply
      // absent, which Tauri reads as "there is no update", for ever.
      process.stderr.write(
        `⚠⚠ THIS RELEASE COVERS ${platforms.join(', ')} AND NOTHING ELSE.\n` +
          `   No update will ever be offered to: ${dropped.join(', ')}.\n` +
          '   That is correct only if no build for those platforms exists.\n',
      );
    }
  }

  let files;
  try {
    files = listFiles(directory);
  } catch (error) {
    fail([`⛔ cannot read ${directory}: ${error.message}`]);
  }
  if (files.length === 0) fail([`⛔ ${directory} contains no files at all`]);

  const byName = new Map(files.map((file) => [file.name, file]));

  const { manifest, problems } = buildManifest({
    version,
    notes,
    pubDate: new Date().toISOString(),
    baseUrl: (name) =>
      `https://github.com/${REPO}/releases/download/${tag}/${encodeURIComponent(name)}`,
    files,
    signatureOf: (name) => {
      const found = byName.get(name);
      if (found === undefined) return undefined;
      return readFileSync(found.path, 'utf8');
    },
    platforms,
  });

  if (problems.length > 0) fail(problems);

  writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`, 'utf8');
  const described = Object.keys(manifest.platforms);
  process.stdout.write(
    `latest.json: ${out} — version ${manifest.version}, ${described.length} platform(s): ` +
      `${described.join(', ')}\n`,
  );
}

function verify() {
  const manifestPath = argument('manifest', 'latest.json');
  const assetsPath = argument('assets');

  let manifest;
  try {
    manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  } catch (error) {
    fail([
      `⛔⛔ ${manifestPath} could not be read or parsed: ${error.message}. ` +
        'Without it every installation reports "no update available" for ever.',
    ]);
  }

  // ⚠ One asset name per line — what `gh release view --json assets` gives when
  // it is piped through `jq -r '.assets[].name'`. An empty list means "do not
  // cross-check", which is what a purely local run wants.
  let published = [];
  if (assetsPath !== undefined) {
    try {
      published = readFileSync(assetsPath, 'utf8')
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter((line) => line !== '');
    } catch (error) {
      fail([`⛔ cannot read the asset list ${assetsPath}: ${error.message}`]);
    }
    if (published.length === 0) {
      fail([
        `⛔⛔ the asset list ${assetsPath} is EMPTY. A release with no assets is a release ` +
          'nobody can install or update from — and an empty list must never read as "nothing ' +
          'to check".',
      ]);
    }
  }

  // ⚠ The same declaration the build used — see `--platforms` in `build`.
  // A release that covers one platform has to be verified against the one it
  // covers, or every narrow release fails for the three it never claimed.
  const expectList = argument('platforms');
  const fromManifest = process.argv.includes('--platforms-from-manifest');
  if (fromManifest && expectList !== undefined) {
    fail(['⛔ pass --platforms OR --platforms-from-manifest, not both — which one decides?']);
  }
  // ⛔⛔ **`--platforms-from-manifest` IS WHAT `verify-downloads.yml` USES.**
  // ▶ It passed nothing, so every Windows-only release was verified against all
  // four platforms and went red for the three it never claimed (CRH3). The
  // release's own `--platforms` was a dispatch input to a workflow that has
  // since finished; what is still on the page is the manifest. So its own keys
  // are verified in full, and `declaredPlatforms` keeps Windows as a floor that
  // no manifest can narrow itself out of.
  const expected = fromManifest
    ? declaredPlatforms(manifest)
    : expectList === undefined
      ? undefined
      : expectList
          .split(',')
          .map((name) => name.trim())
          .filter((name) => name !== '');

  const problems = verifyManifest(manifest, published, expected ?? REQUIRED_PLATFORMS);
  if (problems.length > 0) fail(problems);

  const described = Object.keys(manifest.platforms ?? {});
  process.stdout.write(
    `latest.json: sound — version ${manifest.version}, ${described.length} platform(s) ` +
      `(${described.join(', ')}), verified against ${(expected ?? REQUIRED_PLATFORMS).join(', ')}` +
      `${published.length > 0 ? `, checked against ${published.length} published assets` : ''}\n`,
  );
}

/**
 * ⛔⛔ **THE NOTES, CUT OUT OF CHANGELOG.md BY THE TESTED FUNCTION.**
 *
 * ▶ This was an `awk` one-liner inside `release.yml`, where it matched the
 * version as a prefix with dots as wildcards and warned — rather than failed —
 * when it matched nothing. ⚠ It lives here so `releaseNotes` is the only
 * implementation, and it is unit tested.
 */
function extractNotes() {
  const changelogPath = argument('changelog', 'CHANGELOG.md');
  const version = argument('version');
  const out = argument('out');
  if (version === undefined) fail(['⛔ --version is required']);
  if (out === undefined) fail(['⛔ --out is required: where the notes are written']);

  let changelog;
  try {
    changelog = readFileSync(changelogPath, 'utf8');
  } catch (error) {
    fail([`⛔ cannot read ${changelogPath}: ${error.message}`]);
  }

  const { notes, problems } = releaseNotes(changelog, version);
  if (problems.length > 0) fail(problems);

  writeFileSync(out, `${notes}\n`, 'utf8');
  process.stdout.write(
    `notes: ${out} — the "## [${version}]" section, ${notes.split('\n').length} line(s)\n`,
  );
}

if (process.argv.includes('--verify')) {
  verify();
} else if (process.argv.includes('--build')) {
  build();
} else if (process.argv.includes('--extract-notes')) {
  extractNotes();
} else {
  fail(['⛔ pass --extract-notes, --build or --verify. See the header of this file.']);
}
