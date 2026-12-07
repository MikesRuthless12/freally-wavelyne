#!/usr/bin/env node
/**
 * ⛔⛔ **THE SAME GATES, ON LINUX, ON THIS MACHINE — AND NOTHING LEAVES IT.**
 *
 * ▶ Owner instruction, 2026-09-02: *"i want to try and do both local ci runners
 * serially and ensure that they work e2e before even attempting to push"*, and
 * *"i only want to push the ci runners to github actions if I absolutely HAVE
 * to"*.
 *
 * ⚠ **This script never contacts GitHub.** No token, no runner registration, no
 * Actions minutes. It is `scripts/ci-local.mjs` — the identical gate list, from
 * the identical file — executed inside a container that looks like
 * `ubuntu-latest`.
 *
 * ## ⛔ WHY A CONTAINER AND NOT WSL
 *
 * The environment is a **file** (`.github/runner/Dockerfile`), which is the
 * argument `rust-toolchain.toml` already makes about the compiler. ⚠ A
 * hand-installed distro accumulates whatever its owner apt-got at 2am — and a
 * gate that passes because of something a previous command left behind is this
 * project's signature defect. See `wavelyne-externalbin-is-a-build-input`.
 *
 * ## ⛔⛔ WHY THE BUILD RUNS IN A VOLUME AND NOT IN A BIND MOUNT
 *
 * ⚠ The obvious version — mount the repository at `/work` and build in place —
 * **is the slow trap**. A Windows directory reaches a Linux container over a 9p
 * / virtiofs translation layer, and `cargo` is the worst possible workload for
 * it: hundreds of thousands of small stats and writes into `target/`. It does
 * not fail, it just crawls, and then the measurement says *"my machine cannot
 * keep up"* when what cannot keep up is the filesystem.
 *
 * ▶ So the source is **rsynced** across that boundary once — 1,168 tracked
 * files and a 37 MB `.git`, incremental on every run after the first — into a
 * **named Docker volume** that is native ext4 inside the VM. ⛔ `target/` and
 * `node_modules/` live in that volume and are deliberately NOT synced or
 * deleted, which is what makes the second run fast.
 *
 * ⚠ **`.git` IS synced, and that is load-bearing**: the `bindings` gate
 * regenerates ts-rs output and asks *git* whether anything moved. Without a real
 * repository it cannot answer, and a drift gate that cannot detect drift is
 * worse than no gate.
 *
 * ## ⚠ The caps, and where they came from
 *
 * ▶ Measured on the owner's sibling project, same machine: **5.03 GiB peak in a
 * 7 GB cap**, 765% average CPU of 12 allocated. ⛔ **So run this serially with
 * the Windows gates, never beside them** — `npm run ci:all` does exactly that.
 * 5 GB Linux + 5–6 GB Windows + Windows itself is 14–15 GB of 16, which leaves
 * the owner's own machine with nothing.
 *
 * ⚠⚠ Wavelyne's workspace is larger than the project those numbers came from.
 * Treat 7 GB as a validated starting point, not a proven ceiling — this script
 * reports the peak it actually saw, so the second run is measured rather than
 * assumed.
 *
 * ## ⛔⛔ IF YOU PASS `--only=` AND ANY RUST GATE IS IN IT, INCLUDE `hostproc`
 *
 * ⚠ `--only=fmt,clippy` looks harmless and **fails**:
 *
 *     resource path `binaries/wavelyne-hostproc-x86_64-unknown-linux-gnu` doesn't exist
 *
 * ▶ The `externalBin` declaration in `tauri.conf.json` makes Tauri's build script
 * refuse to build `src-tauri` **at all** unless the sidecar is staged for the
 * host triple — a plain `cargo clippy` or `cargo test`, not only `tauri build`.
 * ⛔ A full run works because `hostproc` is gate one; a selection that omits it
 * has removed a *build input*, not a check. `--only=hostproc,clippy`.
 *
 * ⚠ This is the same defect that made PR #16 fail on all three operating systems
 * while `ci:local` stayed green — see `wavelyne-externalbin-is-a-build-input`.
 *
 * Usage:
 *     npm run ci:linux
 *     npm run ci:linux -- --only=hostproc,clippy,cargo-test
 *     npm run ci:linux -- --playwright     # …and the Playwright gates, off by default
 *     npm run ci:linux -- --rebuild        # rebuild the image first
 *     npm run ci:linux -- --shell          # a prompt inside, for poking at it
 */

import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

import { needsBrowser } from './lib/ci-plan.mjs';
import { noGateLine, streamTail, summaryFrom, summaryLine } from './lib/ci-report.mjs';
import { sharedCheckout } from './lib/shared-crates.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** The image `.github/runner/Dockerfile` produces. */
const IMAGE = 'wavelyne-ci-linux:latest';
/** ⛔ Where `target/` and `node_modules/` survive between runs. Deleting this
 *  volume is the "clean checkout" button, and costs a full cold build. */
const VOLUME = 'wavelyne-ci-linux-work';
/** ⚠ Playwright's Chromium, kept out of the image on purpose — see the
 *  Dockerfile. Downloaded once into this volume, a no-op every run after. */
const PW_VOLUME = 'wavelyne-ci-linux-playwright';
/** ⚠ Cargo's downloaded crate index and sources. `target/` lives in the work
 *  volume; THIS is the other half, and without it every run re-downloads the
 *  registry. Separate so a cold-build wipe does not discard it. */
const CARGO_VOLUME = 'wavelyne-ci-linux-cargo';
/** ⚠ Named so `docker stats` can find it while it runs. */
const CONTAINER = 'wavelyne-ci-linux-run';

/** ⚠ See the header. Not the 32 `nproc` reports — that is the VM's view. */
const MEMORY = '7g';
const CPUS = '12';

const argv = process.argv.slice(2);
const REBUILD = argv.includes('--rebuild');
const SHELL = argv.includes('--shell');
/** ⚠ Everything else is handed to `ci-local.mjs` untouched, so `--only=` and
 *  `--slow` behave exactly as they do on Windows. */
const PASSTHROUGH = argv.filter((a) => a !== '--rebuild' && a !== '--shell');
/** ⚠ Playwright is off by default (`PLAYWRIGHT_BY_DEFAULT`), and installing its
 *  browser's system libraries is an apt run every time — the container is
 *  `--rm`, so they never persist. Only a run that opens a browser pays for it. */
const BROWSER = needsBrowser(PASSTHROUGH);

const say = (s) => process.stdout.write(`${s}\n`);

/**
 * ⛔⛔ **A LEG THAT STOPS BEFORE ITS FIRST GATE STILL ENDS ON ITS LAST LINE.**
 * Code review, 2026-10-28: Docker down, the image not building, the shared
 * crates' tag unreadable or their checkout failing each wrote a `⛔` to stderr
 * and exited, so `ci-gates.mjs watch` never saw a `ci:linux:` summary in a log
 * that had already ended, and polled it forever. ▶ `ci-local.mjs` was fixed
 * the same way (`noGateRan` there): the caller says why on stderr, this prints
 * 0 of 0 and why, and the leg exits. `scripts/ci-report.test.mjs` holds every
 * `process.exit` here to it.
 *
 * @param {string} reason a few words; the whole refusal is on stderr above it
 * @param {number} [code]
 * @returns {never}
 */
function noGateRan(reason, code = 1) {
  process.stdout.write(`\n${noGateLine('ci:linux', reason, process.uptime())}\n`);
  process.exit(code);
}

/**
 * Run a command in the terminal and resolve with its exit code.
 *
 * ⛔ **`capture`: the gates' run, passed through as it comes and read as it
 * goes** — TASK-336. Every byte of the container's stdout is written straight
 * on, so the owner's watcher sees each gate the moment it finishes; the last
 * 64 KB are kept as `tail` so the leg can read the count from the gates' own
 * summary line afterwards. ⛔ Kept by `streamTail`, which decodes across the
 * chunks: a `·` a pipe cut in half, decoded chunk by chunk, made the line
 * unreadable, and the leg said "no gate reported" over a run that reported.
 * ⚠ `docker run` here has no `-t`, so the container's output was never a
 * terminal: piping it changes nothing it prints. stdin and stderr stay
 * inherited. Without `capture` the terminal is inherited whole and `tail` is
 * empty.
 *
 * @param {string} command
 * @param {string[]} args
 * @param {{ capture?: boolean }} [options]
 * @returns {Promise<{ code: number, tail: string }>}
 */
function run(command, args, { capture = false } = {}) {
  return new Promise((resolve) => {
    const tail = streamTail();
    const stdio = capture ? ['inherit', 'pipe', 'inherit'] : 'inherit';
    const child = spawn(command, args, { stdio });
    child.stdout?.on('data', (chunk) => {
      process.stdout.write(chunk);
      tail.push(chunk);
    });
    child.on('close', (code) => resolve({ code: code ?? 1, tail: tail.end() }));
    child.on('error', () => resolve({ code: 127, tail: tail.end() }));
  });
}

/** ⛔ A missing daemon must say so in one line, not in a Docker stack trace. */
function dockerIsUp() {
  const probe = spawnSync('docker', ['info', '--format', '{{.ServerVersion}}'], {
    encoding: 'utf8',
  });
  return probe.status === 0;
}

/**
 * ⛔⛔ **THE RECIPE'S FINGERPRINT — WHY "DOES THE IMAGE EXIST" IS NOT ENOUGH.**
 *
 * ▶ On 2026-09-02 `rsync` was added to the Dockerfile, the image on disk was two
 * hours older than that, and this function used to ask only whether an image
 * *existed*. It did, so nothing rebuilt, and the Linux gates ran inside an
 * environment that predated the change — dying at `rsync: command not found`
 * one second in.
 *
 * ⛔ **That is `externalBin` again**: a run that depends on what an earlier
 * command left behind is not this run. ⚠ So the image carries a label with the
 * digest of the two files that define it, and a mismatch is a rebuild.
 */
function recipeSha() {
  const hash = createHash('sha256');
  for (const file of ['Dockerfile', 'entrypoint.sh']) {
    hash.update(readFileSync(path.join(ROOT, '.github', 'runner', file)));
  }
  return hash.digest('hex').slice(0, 16);
}

/** The digest baked into the image on disk, or `null` if there is no image. */
function imageSha() {
  const out = spawnSync(
    'docker',
    ['image', 'inspect', '--format', '{{index .Config.Labels "wavelyne.recipe"}}', IMAGE],
    { encoding: 'utf8' },
  );
  return out.status === 0 ? out.stdout.trim() : null;
}

/**
 * ⛔⛔ **A WORKTREE'S `.git` IS A POINTER FILE, AND IT POINTS AT A WINDOWS PATH.**
 *
 * In an ordinary clone `.git` is a directory and rsyncing the tree carries the
 * whole repository with it. In a **worktree** it is an 89-byte file holding
 * `gitdir: C:/Users/.../.git/worktrees/<name>` — an absolute host path that
 * means nothing at `/work`. The container then has no repository at all, and
 * `check-product-names.mjs` dies on `git check-ignore --stdin` with
 * *"fatal: not a git repository"*. ⚠ 18 gates green, one dead, run RED.
 *
 * ⚠ **The main checkout never shows this**, which is why the Linux leg was
 * built without noticing — and this project lives in worktrees.
 *
 * ▶ **What this returns** is the *common* directory (`<main>/.git`), because it
 * already contains `worktrees/<name>`: one mount and one rsync carry both the
 * object store and the worktree's own HEAD, index and refs.
 *
 * ⛔ **Not fixed by letting the gate swallow the error.** `check-product-names`
 * uses `check-ignore` to decide which files are PUBLIC; a silent fallback would
 * walk the private planning documents.
 */
function worktree() {
  if (statSync(path.join(ROOT, '.git')).isDirectory()) return null;
  const ask = (flag) =>
    spawnSync('git', ['-C', ROOT, 'rev-parse', flag], { encoding: 'utf8' }).stdout.trim();
  const common = path.resolve(ROOT, ask('--git-common-dir'));
  const own = path.resolve(ROOT, ask('--git-dir'));
  return { common, name: path.basename(own) };
}

function volumeExists(name) {
  return spawnSync('docker', ['volume', 'inspect', name], { stdio: 'ignore' }).status === 0;
}

/**
 * ⛔ **What actually runs inside.** Written here rather than baked into the
 * image so that changing the recipe does not mean rebuilding 900 MB.
 *
 * ⚠ `rsync --delete` with `target` and `node_modules` **excluded**: an excluded
 * path is not deleted either, which is precisely the behaviour wanted — the
 * source tree mirrors the host, the build outputs persist.
 */
const RECIPE = String.raw`
set -euo pipefail

# The mount point, not its contents. A named volume Docker created before the
# image declared /work is owned by root, and this container runs as the runner
# user — so rsync cannot write even one file into it. Non-recursive on purpose:
# everything underneath is created by runner once the top is, and a recursive
# chown over a warm target/ would walk a hundred thousand files every run for
# nothing.
#
# NOTE: no backticks in this string. It is a String.raw template literal and a
# backtick closes it — that cost a syntax error once already.
sudo chown runner:runner /work

echo "── syncing the working tree into the volume ─────────────────────────────"
# The one-shots are excluded too (2026-11-03): they are gitignored build output,
# and the Windows clips copied over the container's own every run made its bake
# (scripts/bake-oneshots.mjs) re-render all of them, 5.5 minutes, each time.
rsync -a --delete \
  --exclude '/target' --exclude '/node_modules' \
  --exclude '/src-tauri/target' --exclude '/playwright-report' \
  --exclude '/test-results' --exclude '/dist' \
  --exclude '/packaging/secrets' \
  --exclude '/src-tauri/assets/oneshots' \
  /src/ /work/

# The updater's private key never lands in the volume, which outlives every
# container (v1.0.0 audit, 2026-10-09). An excluded path is not deleted by
# --delete either, so a copy an older run left behind is removed outright.
# Nothing in the gates signs anything: the key is release-local.mjs's alone.
rm -rf /work/packaging/secrets

# ⛔⛔ **REBUILD A REAL REPOSITORY WHEN THE SOURCE IS A WORKTREE.**
#
# The rsync above copied .git faithfully - and in a worktree that is a pointer
# file naming a Windows path, so /work has no repository and check-ignore dies.
# check-product-names needs it to know which files are public.
#
# NOTE: no backticks in this comment. This is the String.raw literal the header
# warns about, and a backtick closes it - that is now twice.
#
# ⚠ Three files, and all three are paths that only make sense on the host:
#   .git                        -> where the repository lives
#   <common>/worktrees/<wt>/commondir -> where the object store lives
#   <common>/worktrees/<wt>/gitdir    -> back-reference, for git worktree list
# NOTE: no dollar-brace in this string either - String.raw still interpolates
# it, which is why WAVELYNE_WT is always passed (empty for an ordinary clone)
# rather than defaulted here under set -u.
if [ -n "$WAVELYNE_WT" ]; then
  echo "── rebuilding the repository (source is a worktree) ─────────────────────"
  rsync -a --delete /srcgit/ /work/.gitcommon/
  printf 'gitdir: /work/.gitcommon/worktrees/%s
' "$WAVELYNE_WT" > /work/.git
  printf '/work/.gitcommon
' > "/work/.gitcommon/worktrees/$WAVELYNE_WT/commondir"
  printf '/work/.git
' > "/work/.gitcommon/worktrees/$WAVELYNE_WT/gitdir"
fi

cd /work

# ⚠ Proves the repository is real before a gate depends on it, and says so in
# one line rather than as a stack trace 200 lines later.
git rev-parse --is-inside-work-tree > /dev/null

echo "── the shared crates, from the host's checkout ──────────────────────────"
# Freally MIDI Master's repository is private and nothing in here holds a
# credential: cargo's fetch of it goes to the read-only checkout at /mm (see
# sharedCheckout). WAVELYNE_MM_GIT is always passed, because of set -u.
# The mount belongs to another user, so git is told it is safe - by the path a
# fetch from it names, /mm/.git, as well as /mm.
# ⛔ Empty since TASK-1340.9 (the crates are in the tree): nothing to redirect, and
# an empty insteadOf would match EVERY url, so it is never written then.
if [ -n "$WAVELYNE_MM_GIT" ]; then
  git config --global --add safe.directory /mm
  git config --global --add safe.directory /mm/.git
  git config --global url."file:///mm".insteadOf "$WAVELYNE_MM_GIT"
fi

echo "── npm ci ───────────────────────────────────────────────────────────────"
# ⚠ Linux's own node_modules. The host's are Windows binaries and are excluded
# from the sync above for exactly that reason.
npm ci --prefer-offline --no-audit --fund=false

# Only when a gate in this run opens a browser: Playwright is off by default,
# and WAVELYNE_PLAYWRIGHT is always passed (1 or 0) because of set -u.
if [ "$WAVELYNE_PLAYWRIGHT" = 1 ]; then
  echo "── playwright's browser ───────────────────────────────────────"
  # The system libraries go in as root; the browser goes in as runner, so it
  # lands in the cache volume rather than root's home.
  sudo npx playwright install-deps chromium
  npx playwright install chromium
else
  echo "── playwright is off: no browser installed (run with --playwright) ──────"
fi

echo "── the gates ────────────────────────────────────────────────────────────"
# ⛔ scripts/ci-local.mjs — the SAME FILE, not a second list. The gate set is
# defined once; this is selection, not definition.
exec node scripts/ci-local.mjs "$@"
`;

/**
 * ⚠ **Poll the container's memory while it works.** The number the owner asked
 * for is the peak, and it is gone the moment the container exits — so it has to
 * be sampled live. ⛔ `docker stats --no-stream` costs a fraction of a second
 * and runs every two, which is nothing against a build measured in minutes.
 */
function watchMemory(state) {
  const timer = setInterval(() => {
    const out = spawnSync(
      'docker',
      ['stats', '--no-stream', '--format', '{{.MemUsage}}|{{.CPUPerc}}', CONTAINER],
      { encoding: 'utf8' },
    );
    if (out.status !== 0 || !out.stdout) return;
    const [mem, cpu] = out.stdout.trim().split('|');
    // "5.03GiB / 7GiB" → 5.03
    const used = /^([\d.]+)\s*([KMG])iB/.exec(mem ?? '');
    if (used) {
      const scale = { K: 1 / 1024 / 1024, M: 1 / 1024, G: 1 }[used[2]] ?? 1;
      state.peakMemGiB = Math.max(state.peakMemGiB, Number(used[1]) * scale);
    }
    const pct = Number.parseFloat(cpu ?? '');
    if (Number.isFinite(pct)) {
      state.peakCpu = Math.max(state.peakCpu, pct);
      state.cpuSamples.push(pct);
    }
  }, 2000);
  timer.unref?.();
  return () => clearInterval(timer);
}

async function main() {
  if (!dockerIsUp()) {
    process.stderr.write(
      '\n⛔ Docker is not running.\n\n' +
        '   Start Docker Desktop and try again. This gate needs a Linux kernel and\n' +
        '   there is no way to fake one — it must not silently pass without it.\n\n',
    );
    noGateRan('Docker is not running');
  }

  const wanted = recipeSha();
  const have = imageSha();
  if (REBUILD || have !== wanted) {
    // ⛔ Say WHICH of the three reasons it is, so a rebuild is never a mystery.
    const why =
      have === null
        ? 'no image yet'
        : REBUILD
          ? '--rebuild asked for it'
          : `⛔ THE RECIPE CHANGED — image has ${have}, files hash to ${wanted}`;
    say(`\n▶ building ${IMAGE} — ${why}. First time is several minutes.\n`);
    const { code } = await run('docker', [
      'build',
      '--build-arg',
      `RECIPE_SHA=${wanted}`,
      '-t',
      IMAGE,
      path.join(ROOT, '.github', 'runner'),
    ]);
    if (code !== 0) {
      process.stderr.write('\n⛔ the image did not build. No gate ran.\n\n');
      noGateRan(`${IMAGE} did not build`, code);
    }
  }

  if (!volumeExists(VOLUME)) {
    say(`▶ creating volume ${VOLUME} — the first run will be a cold build`);
    spawnSync('docker', ['volume', 'create', VOLUME], { stdio: 'ignore' });
  }
  if (!volumeExists(CARGO_VOLUME)) {
    say(`▶ creating volume ${CARGO_VOLUME} — the crate registry, downloaded once`);
    spawnSync('docker', ['volume', 'create', CARGO_VOLUME], { stdio: 'ignore' });
  }
  if (!volumeExists(PW_VOLUME)) {
    // ⚠ Separate from the work volume on purpose: wiping the build tree to force
    // a clean checkout should not also throw away a 130 MB browser download.
    say(`▶ creating volume ${PW_VOLUME} — chromium downloads once into it`);
    spawnSync('docker', ['volume', 'create', PW_VOLUME], { stdio: 'ignore' });
  }

  // ⚠ A container left behind by an interrupted run would take the name.
  spawnSync('docker', ['rm', '-f', CONTAINER], { stdio: 'ignore' });

  // ⚠ Computed before the argument list because it decides two of its entries.
  const WT = worktree();
  // ⛔ The shared crates, from the host's checkout: see `scripts/lib/shared-crates.mjs`.
  const MM = sharedCheckout(ROOT, say);
  if ('problem' in MM) {
    process.stderr.write(`\n⛔ ${MM.problem} No gate ran.\n\n`);
    noGateRan(MM.reason);
  }

  const args = [
    'run',
    '--rm',
    '--name',
    CONTAINER,
    `--memory=${MEMORY}`,
    `--cpus=${CPUS}`,
    // ⛔ Read-only. The container must never be able to write to the owner's
    // working tree — a gate that edits the thing it is checking is not a gate.
    '-v',
    `${ROOT}:/src:ro`,
    // ⛔⛔ **THE UPDATER KEY IS NOT EVEN VISIBLE IN HERE** (security review of
    // 2026-10-09, SEC-1). The read-only mount above would otherwise hand
    // `packaging/secrets/` to every npm postinstall, cargo build script and test
    // the gates run. An empty tmpfs laid over it hides it from all of them, and
    // nothing in the gates signs anything. ⚠ Only where the directory exists:
    // on every machine but one there is nothing to hide, and the mount point
    // has to exist inside a read-only bind.
    ...(existsSync(path.join(ROOT, 'packaging', 'secrets'))
      ? ['--mount', 'type=tmpfs,destination=/src/packaging/secrets']
      : []),
    '-v',
    `${VOLUME}:/work`,
    '-v',
    `${PW_VOLUME}:/home/runner/.cache/ms-playwright`,
    '-v',
    // ⚠ `registry` and `git`, not all of `.cargo` — the toolchain and the
    // binaries the image installed live there too, and mounting over them
    // would hide rustup, cargo and every component from the container.
    `${CARGO_VOLUME}:/home/runner/.cargo/registry`,
    // ⛔ **A worktree's repository, when this IS one.** See `worktree()`: the
    // common dir already contains `worktrees/<name>`, so one read-only mount
    // carries the object store and this worktree's HEAD, index and refs alike.
    // ⚠ Absent for an ordinary clone, where `.git` rsyncs with the tree.
    ...(WT ? ['-v', `${WT.common}:/srcgit:ro`] : []),
    // ⛔ The shared crates' checkout, read-only — see `sharedCheckout`. ⚠ With
    // the git CLI doing cargo's fetch, so `insteadOf` applies to it. ▶ None since
    // TASK-1340.9 (the crates are in the tree): no mount, and an empty URL, which the
    // recipe reads as "nothing to redirect".
    ...('inTree' in MM ? [] : ['-v', `${MM.dir}:/mm:ro`]),
    '-e',
    `WAVELYNE_MM_GIT=${'inTree' in MM ? '' : MM.git}`,
    '-e',
    'CARGO_NET_GIT_FETCH_WITH_CLI=true',
    // ⚠ Always passed, empty for an ordinary clone: the recipe runs under
    // `set -u`, where reading an unset variable is a fatal error.
    '-e',
    `WAVELYNE_WT=${WT ? WT.name : ''}`,
    '-e',
    `WAVELYNE_PLAYWRIGHT=${BROWSER ? 1 : 0}`,
    // ⚠ The gates' summary carries the container's label, not `ci:local:`, so
    // the owner's watcher waits for this leg's own last line (TASK-336).
    '-e',
    'WAVELYNE_CI_LEG=container',
    // ⚠ The cores the container may use (2026-11-03). `--cpus` is a quota, which
    // no core count inside can see, so `cargo-test-parallel.mjs` sized its lanes
    // for every core of the VM and ran several threads per core it had.
    '-e',
    `WAVELYNE_CI_CORES=${CPUS}`,
    // ⛔ The image's ENTRYPOINT registers a GitHub Actions runner. That is the
    // OTHER use of this image; here it is overridden away entirely, which is
    // what keeps this script incapable of talking to GitHub at all.
    '--entrypoint',
    'bash',
    IMAGE,
  ];
  if (SHELL) {
    // ⚠ The shell skips the recipe, so it would also skip the recipe's removal
    // of a key an older run left in the volume.
    args.push(
      '-lc',
      'if [ -n "$WAVELYNE_MM_GIT" ]; then ' +
        'git config --global --add safe.directory /mm; ' +
        'git config --global --add safe.directory /mm/.git; ' +
        'git config --global url."file:///mm".insteadOf "$WAVELYNE_MM_GIT"; fi; ' +
        'rm -rf /work/packaging/secrets; exec bash -l',
    );
  } else {
    args.push('-lc', RECIPE, '--', ...PASSTHROUGH);
  }

  const state = { peakMemGiB: 0, peakCpu: 0, cpuSamples: [] };
  const stop = SHELL ? () => {} : watchMemory(state);
  const started = Date.now();

  // ⚠ The shell is interactive and has no gates to count, so it keeps the
  // terminal whole, and its exit is the leg's: no report follows it.
  const { code, tail } = await run('docker', args, { capture: !SHELL });
  stop();
  if (SHELL) process.exit(code);

  const wall = ((Date.now() - started) / 1000).toFixed(0);
  const meanCpu = state.cpuSamples.length
    ? (state.cpuSamples.reduce((a, b) => a + b, 0) / state.cpuSamples.length).toFixed(0)
    : '?';

  say('');
  say('─'.repeat(74));
  say(
    `  linux gates: ${code === 0 ? '✅ green' : '⛔ RED'}   ` +
      `${wall}s wall   peak ${state.peakMemGiB.toFixed(2)} GiB of ${MEMORY}   ` +
      `cpu ${meanCpu}% avg / ${state.peakCpu.toFixed(0)}% peak of ${CPUS}00%`,
  );
  // ⛔ Headroom is the number that decides whether this can ever run beside the
  // Windows gates rather than after them. Say it out loud.
  const cap = Number.parseFloat(MEMORY);
  const headroom = cap - state.peakMemGiB;
  if (state.peakMemGiB > 0) {
    say(
      `  headroom: ${headroom.toFixed(2)} GiB` +
        (headroom < 1
          ? '  ⛔ tight — lower CARGO_BUILD_JOBS in the Dockerfile'
          : '  — serial is comfortable'),
    );
  }
  say('─'.repeat(74));
  say('');

  // ⛔⛔ **THE LEG'S LAST LINE: THE GATES' COUNT AND THE LEG'S MINUTES** —
  // TASK-336. The minutes are the whole leg's, image, sync and `npm ci`
  // included, because that is what the owner waits for. ⚠ A container that
  // died before its gates reported (the sync, `npm ci`) has no count, and the
  // line says so rather than making one up. ⛔ In the summary's shape, 0 of 0
  // and why: the free-text line it printed before was no summary shape, and
  // `watch` never stopped (code review, 2026-10-28).
  const gates = summaryFrom(tail);
  const seconds = (Date.now() - started) / 1000;
  const last =
    gates === undefined
      ? noGateLine('ci:linux', `the container exited ${code} before its gates reported`, seconds)
      : summaryLine('ci:linux', gates, seconds);
  say(last);
  process.exit(code);
}

// ⛔ A throw is a stop too: the leg still ends on its last line, never on a
// stack trace alone.
await main().catch((error) => {
  process.stderr.write(`\n⛔ ci-linux.mjs stopped: ${error?.stack ?? error}\n\n`);
  noGateRan(`ci-linux.mjs threw: ${String(error?.message ?? error).split(/\r?\n/)[0]}`);
});
