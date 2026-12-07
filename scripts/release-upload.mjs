#!/usr/bin/env node
/**
 * ⛔⛔ **THE SIGNED BUILD LEAVES THIS MACHINE, AND THE KEY DOES NOT.**
 *
 * ▶ **Owner's decision, 2026-09-15: the updater signing key stays local.** So
 * `release.yml` cannot build — Tauri fails the bundling step when
 * `createUpdaterArtifacts` is on and no key is in the environment, and there is
 * no "build unsigned now, sign later" path through `tauri build`. The release
 * is built HERE by `npm run release:local`, and this pushes the result to a
 * **draft** release for the workflow to finish.
 *
 * ```
 * npm run release:local     # build and sign — needs the key
 * npm run release:upload    # this — does NOT need the key
 * ```
 *
 * ## ⛔⛔ IT NEVER READS THE KEY, AND THAT IS DELIBERATE
 *
 * ⚠ `release-local.mjs` holds the key for the length of one `spawnSync`. This
 * script has no reason to ever see it, so it never opens the file — the two
 * halves are separate commands rather than one flag so that the half which runs
 * far more often is the half with no secret in its address space.
 *
 * ## ⛔⛔ A DRAFT, NEVER A PUBLISHED RELEASE
 *
 * ▶ Charter rule 5: nothing this project builds is downloadable before TASK-154
 * says so, and the thing that flips that is a person. A draft release is
 * invisible to anybody without write access and its assets are not servable —
 * so `latest.json`'s URLs do not resolve until somebody publishes, which is
 * exactly the property wanted.
 *
 * ⛔ **There is no `--publish` flag and there should not be one.** Publishing is
 * `gh release edit <tag> --draft=false --prerelease`, typed deliberately, once.
 */

import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { walk } from './lib/files.mjs';
import { UPDATABLE, carriesVersion } from './lib/updater-manifest.mjs';
import { readVersions, tagOf, versionProblems, WHY_IT_MATTERS } from './lib/version.mjs';
import { refuseWhileFlagged } from './check-legal-flags.mjs';

// ⛔⛔ **No installer on GitHub, ever** (the owner, 2026-12-05): this put the signed build on a draft
// release, and a draft is GitHub. It refuses until he says where the update files live; the build
// stays on his PC (`release:local`). `scripts/no-installer-on-github.test.mjs` holds it.
process.stderr.write(
  '⛔ release:upload: no installer goes to GitHub, not even a draft (the owner, 2026-12-05).\n' +
    '   The build stays on this PC; the update files wait for his word on where they live.\n',
);
process.exit(1);

// ⛔ Nothing flagged is released (the global rule *Always legal, always disclosed*): asked before
// anything is collected or uploaded.
refuseWhileFlagged();

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * ⛔ Where `tauri build` leaves things. ⚠ Everything is collected FLAT: a
 * release page has no directories, and `latest.json`'s URLs are built from bare
 * names.
 */
const BUNDLE = join(root, 'target', 'release', 'bundle');

/** Where this gathers them before the upload, so one failed run leaves no mess. */
const STAGING = join(root, 'target', 'release-upload');

/**
 * ⛔ **The extensions that are a release, and nothing else.**
 *
 * ⚠ A `.sig` is taken only beside one of these, because a signature travels
 * WITH its artifact or the updater does nothing at all — § F-32. ▶ Which file
 * the manifest actually selects per platform is `scripts/lib/updater-manifest.mjs`'
 * decision, not this one: this sweeps up everything that could be a release
 * asset and lets the manifest builder refuse what does not add up.
 *
 * ⛔ **No `.nsis.zip`, `.msi.zip` or `.AppImage.tar.gz`.** Those are Tauri v1's
 * updater bundles; this build is v2 with `createUpdaterArtifacts: true`, which
 * signs the installers themselves (CR1). One found in `target/` is a leftover
 * from an older toolchain, not part of this release.
 */
const RELEASE_FILES = /(\.msi|-setup\.exe|\.dmg|\.app\.tar\.gz|\.AppImage|\.deb|\.rpm)(\.sig)?$/;

function fail(lines) {
  process.stderr.write('\n');
  for (const line of lines) process.stderr.write(`  · ${line}\n`);
  process.stderr.write('\nThe upload stops here.\n');
  process.exit(1);
}

function argument(name) {
  const index = process.argv.indexOf(`--${name}`);
  if (index === -1 || index === process.argv.length - 1) return undefined;
  return process.argv[index + 1];
}

/**
 * ⛔⛔ **`--dry-run` EXISTS BECAUSE THE FIRST RUN OF THIS SCRIPT CREATED A
 * RELEASE ON A REAL REPOSITORY.**
 *
 * ▶ 2026-09-16: run once to see what it would pick up, it went straight on to
 * `gh release create`. It failed for an unrelated reason and left nothing
 * behind — but it was one flag away from putting a draft on a repository that
 * has never had a release, while the owner was explicitly waiting to do that
 * themselves.
 *
 * ⚠ A script whose only mode has side effects is a script nobody can safely
 * try. Everything up to the first `gh` write runs either way; past that, this
 * prints what it would have done.
 */
const DRY_RUN = process.argv.includes('--dry-run');

function gh(args, { capture = false, writes = false } = {}) {
  if (writes && DRY_RUN) {
    console.log(`  [dry run] gh ${args.join(' ')}`);
    return { status: 0, stdout: '', stderr: '' };
  }
  // ⛔⛔ **NEVER `shell: true`, AND EVERY PATH HERE PROVES WHY.**
  //
  // ▶ Measured 2026-09-16, because the neighbouring `release-local.mjs` uses
  // `shell: process.platform === 'win32'` and copying that here looked
  // reasonable:
  //
  // ```
  // spawnSync('node', [..., 'a b c.exe'], { shell: true  })  ->  "a"
  // spawnSync('node', [..., 'a b c.exe'], { shell: false })  ->  "a b c.exe"
  // ```
  //
  // ⚠ With `shell: true` the arguments are concatenated and re-parsed by cmd,
  // not escaped -- Node warns DEP0190 about exactly this. Every artifact this
  // script uploads is called `Freally Wavelyne_1.0.0_x64-setup.exe`, and its
  // full path begins `C:\Users\...\Havoc Software\...`, so `gh` would have been
  // handed everything up to the first space and nothing after it.
  //
  // ⚠ **`gh` does not need it** -- verified on this machine, `gh --version`
  // answers identically either way, because it is a real `gh.exe` and not a
  // `.cmd` shim. ▶ `release-local.mjs` is a different case: it spawns `npm`,
  // which on Windows IS a `.cmd` and genuinely needs a shell.
  const done = spawnSync('gh', args, {
    cwd: root,
    stdio: capture ? ['ignore', 'pipe', 'pipe'] : 'inherit',
    shell: false,
    encoding: 'utf8',
  });
  return done;
}

// ── which tag ────────────────────────────────────────────────────────────────
//
// ⛔ **Derived from the workspace, not typed by hand.** ▶ A tag typed at this
// prompt is a tag that can disagree with the thing that was just built, and the
// disagreement is invisible: the upload succeeds, the release looks right, and
// no installation is ever offered it. `--tag` exists to *confirm* rather than
// to choose, and it is checked against the workspace like everything else.
const { npm, cargo } = readVersions(root);

if (npm === undefined || cargo === undefined) {
  fail([
    '⛔ could not read the version from package.json and Cargo.toml.',
    'Run this from inside the repository.',
  ]);
}

const tag = argument('tag') ?? tagOf(npm);
const problems = versionProblems({ tag, npm, cargo });
if (problems.length > 0) {
  process.stderr.write('\n');
  for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
  fail([`⚠ the workspace is ${npm}, so the tag it belongs on is ${tagOf(npm)}.`, WHY_IT_MATTERS]);
}

console.log(`▶ tag ${tag}, version ${npm}`);

// ── what was built ───────────────────────────────────────────────────────────
if (!existsSync(BUNDLE)) {
  fail([
    `⛔ nothing is built — ${BUNDLE} does not exist.`,
    '',
    'Run npm run release:local first. It is the half that holds the signing key',
    'and produces the updater artifacts; this half only moves them.',
  ]);
}

const built = walk(BUNDLE, { skip: new Set(), match: RELEASE_FILES });

if (built.length === 0) {
  fail([
    `\u26d4 ${BUNDLE} exists but holds nothing that looks like a release asset.`,
    '',
    'Run npm run release:local \u2014 an ordinary npm run tauri:build does NOT produce',
    'updater artifacts, because createUpdaterArtifacts is false in the committed',
    'config so that building from source needs no private key.',
  ]);
}

/**
 * \u26d4\u26d4 **`target/` IS NOT EMPTIED BETWEEN BUILDS, AND THAT IS THE WHOLE
 * REASON THIS FILTER EXISTS.**
 *
 * \u25b6 Found by running this script for the first time, 2026-09-16: the bundle
 * directory on the owner's machine held **ten** installers \u2014 0.5.5 beside
 * 0.4.0, 0.3.0 and 0.1.0, four of them still named *Freally Ronin* from before
 * the rename. An unfiltered sweep would have put every one of them on the
 * release page.
 *
 * \u26a0 **Which is not a cosmetic mess.** A producer downloading "the installer"
 * off a v1.0.0 page and getting Freally Wavelyne 0.1.0 has installed a year-old
 * build of a differently-named product, and nothing anywhere would report a
 * fault \u2014 `latest.json` would still be correct, because the manifest only
 * describes the artifact it selected.
 *
 * \u26a0 **The PRODUCT is squashed** rather than compared literally: Windows bundles
 * are `Freally Wavelyne_1.0.0_x64-setup.exe` and Linux's are
 * `freally-wavelyne_1.0.0_amd64.deb`. Case, spaces, underscores and hyphens
 * all vanish on both sides, so one rule covers every platform's naming.
 *
 * \u26d4\u26d4 **THE VERSION IS NOT, AND IT WAS \u2014 REVIEW, 2026-09-24 (CR2).** Squashing
 * the version too made `1.0.0` "match" `1.0.0-rc`, `1.0.0-rc.2`, `1.0.0-b` and
 * `11.0.0`, and `1.0.1` match `1.0.10`: at `1.0.0` final, every RC installer
 * still in `target/` would have gone onto the release page beside the final.
 * \u25b6 `carriesVersion` matches the whole `_<version>_` token Tauri writes, and
 * `build-updater-manifest.test.mjs` holds each of those cases.
 */
const squash = (text) => text.toLowerCase().replace(/[\s_-]/g, '');

const productName = (() => {
  try {
    return JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8')).productName;
  } catch {
    return undefined;
  }
})();

if (typeof productName !== 'string' || productName.trim() === '') {
  fail([
    '\u26d4 src-tauri/tauri.conf.json has no productName, and it is half of what names a build.',
  ]);
}

const wanted = built.filter((path) => {
  const name = basename(path);
  return squash(name).includes(squash(productName)) && carriesVersion(name, npm);
});

const skipped = built.filter((path) => !wanted.includes(path));
if (skipped.length > 0) {
  console.log(
    `\n\u26a0 ignoring ${skipped.length} file(s) in the bundle that are not ${productName} ${npm}:`,
  );
  for (const path of skipped.slice(0, 12)) console.log(`    ${basename(path)}`);
  if (skipped.length > 12) console.log(`    \u2026 and ${skipped.length - 12} more`);
  console.log('  \u25b6 target/ is never emptied between builds. This is that, not a fault.');
}

if (wanted.length === 0) {
  fail([
    `\u26d4\u26d4 the bundle holds ${built.length} artifact(s) and NONE of them is ${productName} ${npm}.`,
    '',
    'Everything there is from an earlier build. Run npm run release:local so there',
    'is something at this version to upload \u2014 uploading what is there now would',
    'publish an older product under this tag.',
  ]);
}

// \u26d4\u26d4 **TWO FILES WITH ONE NAME IS A RELEASE THAT LOSES ONE OF THEM.** A
// release page is flat, so `gh release upload` would take whichever it saw last
// and the manifest would describe a file that is not the one served. \u26a0 Caught
// here rather than discovered as a checksum mismatch by somebody downloading.
const byName = new Map();
for (const path of wanted) {
  const name = basename(path);
  const seen = byName.get(name);
  if (seen !== undefined) {
    fail([
      `\u26d4\u26d4 two different files are both called ${name}:`,
      `    ${seen}`,
      `    ${path}`,
      '',
      'A release page has no directories, so one would silently replace the other',
      'and latest.json would describe a file nobody is served.',
    ]);
  }
  byName.set(name, path);
}

rmSync(STAGING, { recursive: true, force: true });
mkdirSync(STAGING, { recursive: true });
for (const [name, path] of byName) copyFileSync(path, join(STAGING, name));

const staged = readdirSync(STAGING)
  .filter((name) => !name.startsWith('.'))
  .sort();
console.log(`\n▶ ${staged.length} files to upload:`);
for (const name of staged) console.log(`    ${name}`);

// ⚠ **Said out loud rather than refused.** Which artifact each platform needs,
// and whether its signature is there, is `lib/updater-manifest.mjs`' decision —
// it reports every problem at once and the workflow runs it. Duplicating that
// refusal here would be a second opinion that can disagree with the first.
//
// ⛔⛔ **AND THE SUFFIX LIST IS READ FROM IT, NOT RETYPED.** ▶ The first
// version of this file wrote the four extensions out as a regex directly under
// the sentence above, which is the same mistake the sentence is about. Caught by
// `/simplify`, 2026-09-16. `UPDATABLE` is the one place that knows which files
// an updater can actually consume.
// ⚠ **Which is also why this warning was wrong for as long as the table was.**
// Until 2026-09-24 (CR1) `UPDATABLE` named v1's `.nsis.zip` / `.msi.zip`, so a
// v2 `-setup.exe` with no `.sig` beside it was never listed here at all.
const UPDATER_SUFFIXES = Object.values(UPDATABLE).flat();
const unsigned = staged.filter(
  (name) =>
    UPDATER_SUFFIXES.some((suffix) => name.endsWith(suffix)) && !staged.includes(`${name}.sig`),
);
if (unsigned.length > 0) {
  console.log('\n⚠ these updater artifacts have no .sig beside them:');
  for (const name of unsigned) console.log(`    ${name}`);
  console.log(
    '  ▶ The release workflow will refuse the manifest if one of these is the\n' +
      '    artifact a platform needs. See § F-32.',
  );
}

// ── the draft ────────────────────────────────────────────────────────────────
if (gh(['--version'], { capture: true }).status !== 0) {
  fail(['⛔ gh is not on PATH. It is what talks to the release page.']);
}

const exists = gh(['release', 'view', tag], { capture: true }).status === 0;

if (!exists) {
  console.log(`\n▶ creating the DRAFT release ${tag}`);
  // ⛔⛔ **`--notes-file` OVER AN EMPTY FILE, NOT `--notes ''`.**
  //
  // ▶ Found the first time this ran on Windows, 2026-09-16: `gh` reported
  // *"flag needs an argument: --notes"*. `spawnSync` is given `shell: true` on
  // Windows, so cmd re-parses the arguments and an empty string simply
  // disappears — taking the NEXT argument's place as `--notes`' value, or
  // nothing at all. ⚠ Every empty-string argument on this platform is that bug.
  //
  // ⚠ The file is empty on purpose: `release.yml` writes the real notes out of
  // CHANGELOG.md, and a placeholder here would be a second source for the text
  // a producer reads before agreeing to install.
  const emptyNotes = join(STAGING, '.empty-notes.md');
  writeFileSync(emptyNotes, '');
  const created = gh(
    [
      'release',
      'create',
      tag,
      '--draft',
      '--title',
      `${productName} ${npm}`,
      '--notes-file',
      emptyNotes,
    ],
    { writes: true },
  );
  if (created.status !== 0) fail([`⛔ could not create the draft release ${tag}.`]);
} else {
  // ⛔⛔ **A PUBLISHED RELEASE IS NOT A DRAFT AND MUST NOT BE FED LIKE ONE.**
  // ⚠ Uploading over a published release puts downloads in front of people the
  // moment the asset lands — no confirmation, no way back, and charter rule 5
  // broken by a command that looked like a retry.
  const draft = gh(['release', 'view', tag, '--json', 'isDraft', '--jq', '.isDraft'], {
    capture: true,
  });
  if (draft.stdout?.trim() !== 'true') {
    fail([
      `⛔⛔ the release ${tag} already exists and is NOT a draft.`,
      '',
      'Uploading to it would put downloads in front of people immediately, which',
      'is charter rule 5 and is not undoable — anything that fetched latest.json',
      'in the meantime has already acted on it.',
      '',
      `▶ If that is genuinely what you want, delete it first: gh release delete ${tag}`,
    ]);
  }
  console.log(`\n▶ the draft ${tag} already exists — uploading over it`);
}

const uploaded = gh(
  ['release', 'upload', tag, ...staged.map((name) => join(STAGING, name)), '--clobber'],
  { writes: true },
);
if (uploaded.status !== 0) fail([`⛔ the upload to ${tag} failed.`]);

// ⛔ **A dry run says what it did, which is nothing.** ⚠ Printing the success
// banner either way is how a rehearsal gets mistaken for the real thing -- and
// this script's whole purpose is to be safe to rehearse.
if (DRY_RUN) {
  console.log(
    `\n▶ DRY RUN -- nothing was created, nothing was uploaded, ${tag} does not exist.\n` +
      `  ${staged.length} file(s) are staged under ${STAGING}.\n` +
      '  Run again without --dry-run to actually upload.\n',
  );
  process.exit(0);
}

const url = gh(['release', 'view', tag, '--json', 'url', '--jq', '.url'], { capture: true });

console.log(
  `\n✅ ${staged.length} files are on the DRAFT release ${tag}.\n` +
    `   ${url.stdout?.trim() ?? ''}\n\n` +
    '⚠ Nothing is downloadable by anybody yet. Next:\n\n' +
    `    gh workflow run Release -f tag=${tag}\n\n` +
    '  builds latest.json, hashes everything, and proves the release can update\n' +
    '  somebody — and leaves it a draft for a person to publish.\n',
);
