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
 * project's signature defect. See `ronin-externalbin-is-a-build-input`.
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
 * ⚠⚠ Ronin's workspace is larger than the project those numbers came from.
 * Treat 7 GB as a validated starting point, not a proven ceiling — this script
 * reports the peak it actually saw, so the second run is measured rather than
 * assumed.
 *
 * ## ⛔⛔ IF YOU PASS `--only=` AND ANY RUST GATE IS IN IT, INCLUDE `hostproc`
 *
 * ⚠ `--only=fmt,clippy` looks harmless and **fails**:
 *
 *     resource path `binaries/ronin-hostproc-x86_64-unknown-linux-gnu` doesn't exist
 *
 * ▶ The `externalBin` declaration in `tauri.conf.json` makes Tauri's build script
 * refuse to build `src-tauri` **at all** unless the sidecar is staged for the
 * host triple — a plain `cargo clippy` or `cargo test`, not only `tauri build`.
 * ⛔ A full run works because `hostproc` is gate one; a selection that omits it
 * has removed a *build input*, not a check. `--only=hostproc,clippy`.
 *
 * ⚠ This is the same defect that made PR #16 fail on all three operating systems
 * while `ci:local` stayed green — see `ronin-externalbin-is-a-build-input`.
 *
 * Usage:
 *     npm run ci:linux
 *     npm run ci:linux -- --only=hostproc,clippy,cargo-test
 *     npm run ci:linux -- --rebuild        # rebuild the image first
 *     npm run ci:linux -- --shell          # a prompt inside, for poking at it
 */

import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** The image `.github/runner/Dockerfile` produces. */
const IMAGE = 'ronin-ci-linux:latest';
/** ⛔ Where `target/` and `node_modules/` survive between runs. Deleting this
 *  volume is the "clean checkout" button, and costs a full cold build. */
const VOLUME = 'ronin-ci-linux-work';
/** ⚠ Playwright's Chromium, kept out of the image on purpose — see the
 *  Dockerfile. Downloaded once into this volume, a no-op every run after. */
const PW_VOLUME = 'ronin-ci-linux-playwright';
/** ⚠ Cargo's downloaded crate index and sources. `target/` lives in the work
 *  volume; THIS is the other half, and without it every run re-downloads the
 *  registry. Separate so a cold-build wipe does not discard it. */
const CARGO_VOLUME = 'ronin-ci-linux-cargo';
/** ⚠ Named so `docker stats` can find it while it runs. */
const CONTAINER = 'ronin-ci-linux-run';

/** ⚠ See the header. Not the 32 `nproc` reports — that is the VM's view. */
const MEMORY = '7g';
const CPUS = '12';

const argv = process.argv.slice(2);
const REBUILD = argv.includes('--rebuild');
const SHELL = argv.includes('--shell');
/** ⚠ Everything else is handed to `ci-local.mjs` untouched, so `--only=` and
 *  `--slow` behave exactly as they do on Windows. */
const PASSTHROUGH = argv.filter((a) => a !== '--rebuild' && a !== '--shell');

const say = (s) => process.stdout.write(`${s}\n`);

/** Run a command, inherit the terminal, resolve with its exit code. */
function run(command, args, options = {}) {
  return new Promise((resolve) => {
    const child = spawn(command, args, { stdio: 'inherit', ...options });
    child.on('close', (code) => resolve(code ?? 1));
    child.on('error', () => resolve(127));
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
    ['image', 'inspect', '--format', '{{index .Config.Labels "ronin.recipe"}}', IMAGE],
    { encoding: 'utf8' },
  );
  return out.status === 0 ? out.stdout.trim() : null;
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
rsync -a --delete \
  --exclude '/target' --exclude '/node_modules' \
  --exclude '/src-tauri/target' --exclude '/playwright-report' \
  --exclude '/test-results' --exclude '/dist' \
  /src/ /work/

cd /work

echo "── npm ci ───────────────────────────────────────────────────────────────"
# ⚠ Linux's own node_modules. The host's are Windows binaries and are excluded
# from the sync above for exactly that reason.
npm ci --prefer-offline --no-audit --fund=false

echo "── playwright's browser ───────────────────────────────────────"
# The system libraries go in as root; the browser goes in as runner, so it lands
# in the cache volume rather than root's home. Both are no-ops once warm.
sudo npx playwright install-deps chromium
npx playwright install chromium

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
    process.exit(1);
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
    const code = await run('docker', [
      'build',
      '--build-arg',
      `RECIPE_SHA=${wanted}`,
      '-t',
      IMAGE,
      path.join(ROOT, '.github', 'runner'),
    ]);
    if (code !== 0) {
      process.stderr.write('\n⛔ the image did not build. No gate ran.\n\n');
      process.exit(code);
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
    '-v',
    `${VOLUME}:/work`,
    '-v',
    `${PW_VOLUME}:/home/runner/.cache/ms-playwright`,
    '-v',
    // ⚠ `registry` and `git`, not all of `.cargo` — the toolchain and the
    // binaries the image installed live there too, and mounting over them
    // would hide rustup, cargo and every component from the container.
    `${CARGO_VOLUME}:/home/runner/.cargo/registry`,
    // ⛔ The image's ENTRYPOINT registers a GitHub Actions runner. That is the
    // OTHER use of this image; here it is overridden away entirely, which is
    // what keeps this script incapable of talking to GitHub at all.
    '--entrypoint',
    'bash',
    IMAGE,
  ];
  if (SHELL) {
    args.push('-l');
  } else {
    args.push('-lc', RECIPE, '--', ...PASSTHROUGH);
  }

  const state = { peakMemGiB: 0, peakCpu: 0, cpuSamples: [] };
  const stop = SHELL ? () => {} : watchMemory(state);
  const started = Date.now();

  const code = await run('docker', args, { stdio: 'inherit' });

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

  process.exit(code);
}

await main();
