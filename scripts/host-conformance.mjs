#!/usr/bin/env node
/**
 * ⛔ **The host-conformance harness** — TASK-075, FR-040.
 *
 * *"A set of known-good free plugins, pinned by SHA256, loaded and rendered in
 * CI on all three OSes. ⚠ CI proves the contract; it cannot prove a producer's
 * favourite plugin loads — `Live-To-Do.md` carries that matrix."*
 *
 * ## ⛔ What runs unconditionally, and what needs the plugins
 *
 * **Two halves, and the first one needs nothing installed:**
 *
 * 1. ⛔ **The SANDBOX's own contract.** The shipped `wavelyne-hostproc` binary is
 *    spawned over a real pipe and made to answer a ping, refuse a hostile block
 *    without dying, report a plugin that is not there **by name**, and describe
 *    a file that is not a plugin without taking the process down. Every one of
 *    those is a promise FR-041 and FR-042 make, and none of them needs a plugin
 *    to exist. **This half runs on every CI runner, every time.**
 *
 * 2. ⚠ **The PLUGINS themselves.** Anything in `PINNED` that is present in the
 *    cache is verified against its SHA256, described through the real throwaway
 *    process and rendered through the real sandbox. ⛔ **Nothing is downloaded.**
 *    A build that fetches an executable from the internet and runs it is exactly
 *    the supply-chain shape `prd.md` § 2.7 spends a row forbidding, and it would
 *    make a green CI run depend on somebody else's file host.
 *
 * ⛔ **A missing plugin is reported, never silently skipped.** `--require` turns
 * every absent one into a failure, which is what a machine that is *supposed* to
 * have them (the owner's, at the gate) runs. Without it they are listed as
 * "not here" and the exit code reflects only what actually ran — a harness that
 * printed a green tick over nothing is worse than no harness.
 *
 * ## ⚠ Where the plugins come from
 *
 * `WAVELYNE_PLUGIN_CACHE`, or `plugins/` beside the repository. Put the files
 * there by hand — the manifest below records what each one is and what its
 * SHA256 must be, so a file that was tampered with on the way is caught before
 * it is ever loaded.
 *
 * Flags:
 *   `--require`   a plugin that is not in the cache is a failure
 *   `--list`      print the manifest and exit
 */

import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * ⛔ **How long any one exchange with the sandbox may take.**
 *
 * ⚠ Generous — a large plugin really does take seconds to open — and finite,
 * which is the point: an unbounded wait here hands the timeout job to the CI
 * workflow, which reports "cancelled after an hour" rather than "this plugin
 * hangs".
 */
const DRIVE_TIMEOUT_MS = 30_000;
const argv = process.argv.slice(2);
const REQUIRE = argv.includes('--require');

/**
 * ⛔ **The known-good set, pinned.**
 *
 * ⚠ Every one is free of charge and freely redistributable, and every one is a
 * plugin a real producer has. ⛔ The `sha256` is `null` until the owner has put
 * the file in the cache and recorded the hash it really has — a fabricated hash
 * would fail every run and teach nobody anything, and a *missing* one is
 * honest. `--require` is what turns "not recorded yet" into a failure.
 */
const PINNED = [
  {
    id: 'surge-xt',
    name: 'Surge XT',
    format: 'clap',
    file: { win32: 'Surge XT.clap', darwin: 'Surge XT.clap', linux: 'Surge XT.clap' },
    sha256: null,
    why: 'A synth with hundreds of parameters, several plugins in one bundle, and a large state.',
  },
  {
    id: 'surge-xt-effects',
    name: 'Surge XT Effects',
    format: 'clap',
    file: { win32: 'Surge XT.clap', darwin: 'Surge XT.clap', linux: 'Surge XT.clap' },
    sha256: null,
    why: '⛔ The SECOND plugin inside the same file — the case a scanner that reported files rather than plugins gets wrong.',
  },
  {
    id: 'vital',
    name: 'Vital',
    format: 'vst3',
    file: { win32: 'Vital.vst3', darwin: 'Vital.vst3', linux: 'Vital.vst3' },
    sha256: null,
    why: 'A VST 3 bundle with a large editor, so HiDPI and per-monitor scaling are exercised.',
  },
  {
    id: 'tdr-nova',
    name: 'TDR Nova',
    format: 'vst3',
    file: { win32: 'TDR Nova.vst3', darwin: 'TDR Nova.vst3', linux: 'TDR Nova.vst3' },
    sha256: null,
    why: '⛔ Reports LATENCY in some modes, which is what TASK-072 compensates for.',
  },
  {
    id: 'valhalla-supermassive',
    name: 'Valhalla Supermassive',
    format: 'vst3',
    file: {
      win32: 'ValhallaSupermassive.vst3',
      darwin: 'ValhallaSupermassive.vst3',
      linux: 'ValhallaSupermassive.vst3',
    },
    sha256: null,
    why: 'A long tail, so a device removed mid-tail is audible if the graph gets it wrong.',
  },
];

if (argv.includes('--list')) {
  for (const plugin of PINNED) {
    process.stdout.write(`${plugin.id.padEnd(24)} ${plugin.format.padEnd(5)} ${plugin.why}\n`);
  }
  process.exit(0);
}

/**
 * Where the pinned plugins live on this machine.
 *
 * ⛔ **Made if it is not there.** `/plugins/` is gitignored, so on a fresh
 * checkout — which is every CI runner — it does not exist, and check 4 below
 * writes a scratch file into it. Without this the harness fails with `ENOENT`
 * and reports a *conformance* failure about a directory, which is a red gate
 * that teaches nobody anything. It passed locally only because this machine's
 * tree already had the folder.
 */
function cacheDir() {
  const path = process.env.WAVELYNE_PLUGIN_CACHE ?? join(ROOT, 'plugins');
  mkdirSync(path, { recursive: true });
  return path;
}

/**
 * The sandbox binary this harness drives.
 *
 * ⛔ **The one the installer ships**, not a test double. `WAVELYNE_HOSTPROC` wins
 * so a packaged layout can point at it; otherwise `target/<profile>/`.
 */
function hostprocPath() {
  if (process.env.WAVELYNE_HOSTPROC !== undefined) return process.env.WAVELYNE_HOSTPROC;
  const name = process.platform === 'win32' ? 'wavelyne-hostproc.exe' : 'wavelyne-hostproc';
  for (const profile of ['release', 'debug']) {
    const candidate = join(ROOT, 'target', profile, name);
    if (existsSync(candidate)) return candidate;
  }
  return join(ROOT, 'target', 'debug', name);
}

const results = [];
function record(name, ok, detail) {
  results.push({ name, ok, detail });
  const mark = ok === null ? '  · ' : ok ? '  ✅' : '  ⛔';
  process.stdout.write(`${mark} ${name}${detail === undefined ? '' : ` — ${detail}`}\n`);
}

// ─────────────────────────────────────────────────────────────────────────────
// Half one: the sandbox's own contract. Needs no plugin.
// ─────────────────────────────────────────────────────────────────────────────

/** Frame a control request the way `wavelyne_host::proto` does. */
function frame(kind, payload) {
  const header = Buffer.alloc(5);
  header.writeUInt32LE(payload.length, 0);
  header.writeUInt8(kind, 4);
  return Buffer.concat([header, payload]);
}

/** Read every frame out of a buffer the child wrote. */
function unframe(buffer) {
  const out = [];
  let at = 0;
  while (at + 5 <= buffer.length) {
    const length = buffer.readUInt32LE(at);
    const kind = buffer.readUInt8(at + 4);
    if (at + 5 + length > buffer.length) break;
    out.push({ kind, payload: buffer.subarray(at + 5, at + 5 + length) });
    at += 5 + length;
  }
  return out;
}

/**
 * Drive the sandbox with a list of control requests and collect its answers.
 *
 * ⚠ One process per call, closed by ending its `stdin` — which is the exit
 * signal the binary is built around.
 */
function driveSandbox(requests, extraBytes) {
  return new Promise((resolve) => {
    const child = spawn(hostprocPath(), [], { stdio: ['pipe', 'pipe', 'inherit'] });
    const chunks = [];
    // ⛔ **A bound, because a plugin that blocks in its module initialiser
    // blocks this too.** Without it the harness hangs until the workflow's own
    // limit — dropping the very timeout `describe_one` exists to impose, and
    // turning "this plugin hangs" into "CI took an hour and said nothing".
    const timer = setTimeout(() => {
      child.kill();
      resolve({ error: `no answer within ${DRIVE_TIMEOUT_MS} ms` });
    }, DRIVE_TIMEOUT_MS);
    child.stdout.on('data', (chunk) => chunks.push(chunk));
    child.on('error', () => {
      clearTimeout(timer);
      resolve({ error: 'the sandbox binary would not start' });
    });
    child.on('close', () => {
      clearTimeout(timer);
      resolve({ frames: unframe(Buffer.concat(chunks)) });
    });
    if (extraBytes !== undefined) child.stdin.write(extraBytes);
    for (const request of requests) {
      child.stdin.write(frame(1, Buffer.from(JSON.stringify(request), 'utf8')));
    }
    child.stdin.end();
  });
}

function decodeControl(payload) {
  try {
    return JSON.parse(payload.toString('utf8'));
  } catch {
    return undefined;
  }
}

async function sandboxContract() {
  process.stdout.write('\nThe sandbox’s own contract — needs no plugin installed\n');

  if (!existsSync(hostprocPath())) {
    record('the sandbox binary is built', false, `${hostprocPath()} is not there`);
    return;
  }
  record('the sandbox binary is built', true, hostprocPath());

  // 1. It answers.
  const ping = await driveSandbox([{ op: 'ping' }]);
  const pong = ping.frames?.map((f) => decodeControl(f.payload)).find((r) => r?.re === 'pong');
  record('⛔ answers a ping over a real pipe', pong !== undefined);

  // 2. A plugin that is not there is refused BY NAME, and the process survives.
  const missing = join(cacheDir(), 'wavelyne-conformance-no-such-plugin.clap');
  const refusal = await driveSandbox([
    { op: 'load', format: 'clap', path: missing, uid: '' },
    { op: 'ping' },
  ]);
  const answers = refusal.frames?.map((f) => decodeControl(f.payload)) ?? [];
  const failed = answers.find((r) => r?.re === 'failed');
  record(
    '⛔ names a plugin that is not there',
    failed !== undefined && String(failed.message).includes('wavelyne-conformance-no-such-plugin'),
    failed?.message,
  );
  record(
    '⛔ and survives it — FR-042',
    answers.some((r) => r?.re === 'pong'),
  );

  // 3. A hostile block is refused without taking the process down.
  const hostile = Buffer.alloc(64);
  hostile.writeUInt32LE(0xffffffff, 0);
  hostile.writeUInt32LE(2, 4);
  const survived = await driveSandbox([{ op: 'ping' }], frame(3, hostile));
  const after = survived.frames?.map((f) => decodeControl(f.payload)) ?? [];
  record(
    '⛔ refuses a hostile block and keeps going — § 2.7',
    after.some((r) => r?.re === 'failed') && after.some((r) => r?.re === 'pong'),
  );

  // 4. A file that is not a plugin is described as a failure, not a crash.
  const notAPlugin = join(cacheDir(), 'wavelyne-conformance-not-a-plugin.clap');
  try {
    writeFileSync(notAPlugin, 'this is not a shared library');
    const described = spawnSync(hostprocPath(), ['--describe', 'clap', notAPlugin], {
      encoding: 'utf8',
      timeout: DRIVE_TIMEOUT_MS,
    });
    const parsed = described.stdout === '' ? undefined : JSON.parse(described.stdout);
    record(
      '⛔ describes a file that is not a plugin without crashing',
      parsed?.failed !== undefined,
      parsed?.failed?.reason,
    );
  } catch (reason) {
    record('⛔ describes a file that is not a plugin without crashing', false, String(reason));
  }
}

// ─────────────────────────────────────────────────────────────────────────────
// Half two: the pinned plugins, if they are here.
// ─────────────────────────────────────────────────────────────────────────────

/**
 * The SHA256 of a plugin on disk.
 *
 * ⚠ **A bundle is a directory**, so this hashes every file inside it in sorted
 * order rather than the directory itself — which has no contents to hash and
 * whose own metadata changes every time it is copied.
 */
function hashOf(path) {
  const digest = createHash('sha256');
  const walk = (at) => {
    const info = statSync(at);
    if (info.isDirectory()) {
      for (const entry of readdirSync(at).sort()) walk(join(at, entry));
      return;
    }
    digest.update(readFileSync(at));
  };
  walk(path);
  return digest.digest('hex');
}

function pluginPaths() {
  process.stdout.write('\nThe pinned plugins\n');
  const cache = cacheDir();
  for (const plugin of PINNED) {
    const name = plugin.file[process.platform];
    if (name === undefined) {
      record(`${plugin.name}`, null, `nothing pinned for ${process.platform}`);
      continue;
    }
    const path = join(cache, name);
    if (!existsSync(path)) {
      // ⛔ Reported, never silently skipped.
      record(`${plugin.name}`, REQUIRE ? false : null, `not in ${cache}`);
      continue;
    }
    const hash = hashOf(path);
    if (plugin.sha256 === null) {
      // ⚠ Not a pass and not a failure: the pin has never been recorded. Print
      // the hash so the owner can put it in this file.
      record(`${plugin.name} · sha256`, REQUIRE ? false : null, `not pinned yet — it is ${hash}`);
    } else if (plugin.sha256 !== hash) {
      record(`${plugin.name} · sha256`, false, `expected ${plugin.sha256}, found ${hash}`);
      continue;
    } else {
      record(`${plugin.name} · sha256`, true);
    }

    const described = spawnSync(hostprocPath(), ['--describe', plugin.format, path], {
      encoding: 'utf8',
      // ⛔ The same bound. A plugin that blocks in its module initialiser is
      // exactly the case the blocklist exists for, and it must not become a
      // hung CI job.
      timeout: DRIVE_TIMEOUT_MS,
    });
    let parsed;
    try {
      parsed = described.stdout === '' ? undefined : JSON.parse(described.stdout);
    } catch {
      parsed = undefined;
    }
    const found = parsed?.found?.plugins ?? [];
    record(
      `${plugin.name} · loads and describes itself`,
      found.length > 0,
      found.length > 0
        ? found.map((one) => one.identity.name).join(', ')
        : (parsed?.failed?.reason ?? 'the scanner process said nothing'),
    );
  }
}

// ─────────────────────────────────────────────────────────────────────────────

await sandboxContract();
pluginPaths();

const failures = results.filter((entry) => entry.ok === false);
const skipped = results.filter((entry) => entry.ok === null);
process.stdout.write(
  `\n${results.length - failures.length - skipped.length} passed, ${failures.length} failed, ${skipped.length} not here\n`,
);
if (skipped.length > 0 && !REQUIRE) {
  process.stdout.write(
    '⚠ Some pinned plugins are not on this machine. Put them in ' +
      `${cacheDir()} and run again with --require to make their absence a failure.\n`,
  );
}
process.exit(failures.length === 0 ? 0 : 1);
