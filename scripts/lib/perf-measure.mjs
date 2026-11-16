/**
 * ⛔⛔ **WHAT THE RELEASE APP COSTS, MEASURED — THE ARITHMETIC** — TASK-679D.
 *
 * The owner, 2026-11-14: *"i want this project to be fast and nimble, not slow
 * and hogging the ram and cpu usage across the board e2e"*. `scripts/perf-app.mjs`
 * runs the release app on a scratch profile and reads what it costs; this file
 * is the part of that with no app in it, so every figure the run prints is
 * worked out by something a test holds:
 *
 * - **which process is which** ({@link kindOf}): the app, and WebView2's
 *   browser, one renderer per window, GPU, utility and crash-handler processes;
 * - **CPU between two readings** ({@link cpuBetween}), as a share of one core;
 * - **memory by kind** ({@link ramOf}): each process's private working set;
 * - **the threads that wake** ({@link wakeupsBetween}), by the name the app gave
 *   each;
 * - **growth over a soak** ({@link growthOf}): the trend through the samples,
 *   so one of them caught before a garbage collection is not read as a leak;
 * - **each budget judged** ({@link judge}), a missing figure never a pass.
 *
 * ⚠ The readings themselves come from `perf-tree.ps1` and `perf-threads.ps1`
 * (Windows only: the release app is driven over WebView2's debugger), through
 * {@link readTree} and {@link readThreads}.
 */

import { execFileSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));

/** The app's own process, by name. */
const APP = /^(?:freally-wavelyne|Freally Wavelyne)\.exe$/i;
/** WebView2's processes, every one of them this name. */
const WEBVIEW = /^msedgewebview2\.exe$/i;

/**
 * What a process of the tree is: `app`, `browser`, `renderer`, `gpu`,
 * `utility`, `crashpad`, `sandbox` (a hosted plugin's), `room`, `mixsir`, or
 * `other` with nothing guessed.
 *
 * ⚠ WebView2 names every process the same; its command line says which it is
 * (`--type=renderer`), and the one without a type is the browser process.
 */
export function kindOf(name, commandLine = '') {
  if (APP.test(name)) return 'app';
  if (WEBVIEW.test(name)) {
    const type = /--type=([a-z-]+)/i.exec(commandLine ?? '')?.[1]?.toLowerCase();
    if (type === undefined) return 'browser';
    if (type === 'renderer') return 'renderer';
    if (type === 'gpu-process') return 'gpu';
    if (type === 'utility') return 'utility';
    if (type === 'crashpad-handler') return 'crashpad';
    return 'other';
  }
  if (/^wavelyne-hostproc\.exe$/i.test(name)) return 'sandbox';
  if (/^wavelyne-room\.exe$/i.test(name)) return 'room';
  if (/^wavelyne-mixsir\.exe$/i.test(name)) return 'mixsir';
  return 'other';
}

/** Adds `amount` to `into[key]`. */
function add(into, key, amount) {
  into[key] = (into[key] ?? 0) + amount;
}

/**
 * ⛔ **The CPU the tree used between two readings**, each a share of ONE logical
 * core in percent (100 is one core kept busy the whole time).
 *
 * `before` and `after` are `{ at, rows }` from {@link readTree}. A process in
 * only one of them (started or ended in between) counts what it is known to
 * have used: all of it when it started inside the window, nothing when it left.
 *
 * @returns `{ seconds, total, byKind, processes }`, `processes` heaviest first.
 */
export function cpuBetween(before, after) {
  const seconds = (after.at - before.at) / 1000;
  if (!(seconds > 0)) throw new Error('the second reading must come after the first');
  const was = new Map(before.rows.map((row) => [row.pid, row]));
  const byKind = {};
  const processes = [];
  let total = 0;
  for (const row of after.rows) {
    const earlier = was.get(row.pid);
    // ⚠ The same id under another name is another process: its time is its own.
    const from = earlier !== undefined && earlier.name === row.name ? earlier.cpuMs : 0;
    const percent = (Math.max(0, row.cpuMs - from) / 1000 / seconds) * 100;
    const kind = kindOf(row.name, row.commandLine);
    add(byKind, kind, percent);
    total += percent;
    processes.push({ pid: row.pid, kind, percent });
  }
  processes.sort((a, b) => b.percent - a.percent);
  return { seconds, total, byKind, processes };
}

/**
 * ⛔ **The tree's memory**: each process's private working set, summed by kind.
 * `largest` is the biggest single process of each kind (a renderer per window,
 * so the total alone would hide one heavy window among light ones).
 *
 * ⚠ A process whose figure Windows did not give is left out of the sums and
 * counted in `unread`, never taken for zero. `working` is the whole working
 * sets summed (shared pages counted once per process that maps them): what a
 * reader without the private figure sees.
 */
export function ramOf(tree) {
  const byKind = {};
  const largest = {};
  const counts = {};
  let total = 0;
  let working = 0;
  let unread = 0;
  for (const row of tree.rows) {
    const kind = kindOf(row.name, row.commandLine);
    add(counts, kind, 1);
    if (typeof row.workingBytes === 'number') working += row.workingBytes;
    if (typeof row.privateBytes !== 'number') {
      unread += 1;
      continue;
    }
    add(byKind, kind, row.privateBytes);
    largest[kind] = Math.max(largest[kind] ?? 0, row.privateBytes);
    total += row.privateBytes;
  }
  return { total, working, byKind, largest, counts, unread };
}

/**
 * ⛔ **How often each thread woke between two readings**, by name, busiest
 * first: `{ name, threads, perSecond, cpuPercent }`. Threads of one name are
 * summed (a pool's workers share theirs), and those with none are `(unnamed)`.
 *
 * ⚠ A thread only in the second reading started inside the window; what it has
 * done since is all inside it.
 */
export function wakeupsBetween(before, after) {
  const seconds = (after.at - before.at) / 1000;
  if (!(seconds > 0)) throw new Error('the second reading must come after the first');
  const was = new Map(before.rows.map((row) => [row.id, row]));
  const byName = new Map();
  for (const row of after.rows) {
    const earlier = was.get(row.id);
    const name = row.name === '' ? '(unnamed)' : row.name;
    const entry = byName.get(name) ?? { name, threads: 0, perSecond: 0, cpuPercent: 0 };
    entry.threads += 1;
    entry.perSecond += Math.max(0, row.switches - (earlier?.switches ?? 0)) / seconds;
    entry.cpuPercent += (Math.max(0, row.cpuMs - (earlier?.cpuMs ?? 0)) / 1000 / seconds) * 100;
    byName.set(name, entry);
  }
  return [...byName.values()].sort((a, b) => b.perSecond - a.perSecond);
}

/**
 * ⛔ **Growth over a soak**, from `[{ atMs, value }]`: the trend per hour, and
 * the plain difference between the last and the first.
 *
 * ⚠ The trend is the median of the slopes between every two samples
 * (Theil–Sen), because memory is read between garbage collections: a sample
 * caught just before one sits megabytes above its neighbours, and a fitted
 * line follows it (most of all at either end) where the median does not move.
 * `null` for fewer than three samples or no time between them: two points make
 * a line that says nothing about a trend.
 */
export function growthOf(samples) {
  if (samples.length < 3) return null;
  const slopes = [];
  for (let from = 0; from < samples.length; from += 1) {
    for (let to = from + 1; to < samples.length; to += 1) {
      const elapsed = samples[to].atMs - samples[from].atMs;
      if (elapsed > 0) slopes.push((samples[to].value - samples[from].value) / elapsed);
    }
  }
  if (slopes.length === 0) return null;
  slopes.sort((a, b) => a - b);
  const middle = slopes.length >> 1;
  const perMs =
    slopes.length % 2 === 1 ? slopes[middle] : (slopes[middle - 1] + slopes[middle]) / 2;
  const first = samples[0];
  const last = samples[samples.length - 1];
  return {
    samples: samples.length,
    hours: (last.atMs - first.atMs) / 3_600_000,
    perHour: perMs * 3_600_000,
    lastMinusFirst: last.value - first.value,
  };
}

/** Reads `path` (`a.b.c`) out of `report`, or `undefined`. */
function at(report, path) {
  let here = report;
  for (const key of path.split('.')) {
    if (here === null || typeof here !== 'object') return undefined;
    here = here[key];
  }
  return here;
}

/**
 * ⛔ **Every budget against what was measured.** `budgets` is
 * `{ <id>: { <path into the report>: { max } | { min } } }`; each line answers
 * `{ id, measure, value, limit, sense, ok, why }`.
 *
 * ⛔ **A figure that was not measured fails**, with `why` saying so: a budget
 * whose reading went missing is a hole, never a pass. `skip` names the ids a
 * run did not take (`--only`), which are left out and listed by the caller.
 */
export function judge(report, budgets, skip = []) {
  const lines = [];
  for (const [id, measures] of Object.entries(budgets)) {
    if (skip.includes(id)) continue;
    for (const [measure, limit] of Object.entries(measures)) {
      const value = at(report, measure);
      const sense = 'max' in limit ? 'max' : 'min';
      const bound = limit[sense];
      if (typeof value !== 'number' || !Number.isFinite(value)) {
        lines.push({
          id,
          measure,
          value: null,
          limit: bound,
          sense,
          ok: false,
          why: 'not measured',
        });
        continue;
      }
      const ok = sense === 'max' ? value <= bound : value >= bound;
      lines.push({ id, measure, value, limit: bound, sense, ok, why: '' });
    }
  }
  return lines;
}

/** Megabytes, to one place. */
export const megabytes = (bytes) => Math.round((bytes / (1024 * 1024)) * 10) / 10;

/** Runs one of this folder's PowerShell readers and answers what it printed, parsed. */
function readWith(script, pid) {
  if (process.platform !== 'win32') throw new Error('the process readers are Windows only');
  const said = execFileSync(
    'powershell',
    [
      '-NoProfile',
      '-NonInteractive',
      '-File',
      join(HERE, script),
      '-ProcessId',
      String(Number(pid)),
    ],
    { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 },
  );
  const read = JSON.parse(said);
  // ⚠ PowerShell 5.1 writes a single row as an object, not a list of one.
  const rows = Array.isArray(read.rows) ? read.rows : read.rows == null ? [] : [read.rows];
  return { at: Number(read.at), rows };
}

/** The app's process tree now: `{ at, rows }` (see `perf-tree.ps1`). */
export const readTree = (pid) => readWith('perf-tree.ps1', pid);

/** One process's threads now: `{ at, rows }` (see `perf-threads.ps1`). */
export const readThreads = (pid) => readWith('perf-threads.ps1', pid);

/**
 * ⛔⛔ **A BARE DEBUGGER SESSION ON ONE PAGE** — one WebSocket, no domain enabled, nothing
 * emulated.
 *
 * ▶ **Why not Playwright for a measurement** (found 2026-11-16, measuring this app): attached, it
 * emulates focus, and a page with focus emulated says `document.visibilityState === 'visible'`
 * when its window is minimised — so every poller that rests on visibility kept running, and a
 * minimise that worked read as one that did not. It also turns the Network domain on, whose
 * buffers of every response grew the renderer by megabytes a minute over a soak: a leak that was
 * the instrument's. A page is driven with Playwright and MEASURED without it.
 *
 * `send(method, params)` answers the method's result; `evaluate(expression)` a value (awaited,
 * by value), or throws what the page threw.
 */
export async function bareSession(webSocketDebuggerUrl) {
  const socket = new WebSocket(webSocketDebuggerUrl);
  await new Promise((open, fail) => {
    socket.addEventListener('open', open, { once: true });
    socket.addEventListener('error', () => fail(new Error('the page’s debugger did not open')), {
      once: true,
    });
  });
  let next = 0;
  const waiting = new Map();
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    const settle = waiting.get(message.id);
    if (settle === undefined) return;
    waiting.delete(message.id);
    settle(message);
  });
  const send = (method, params = {}) =>
    new Promise((settle, fail) => {
      next += 1;
      waiting.set(next, (message) => {
        if (message.error) fail(new Error(`${method}: ${message.error.message}`));
        else settle(message.result);
      });
      socket.send(JSON.stringify({ id: next, method, params }));
    });
  const evaluate = async (expression) => {
    const answer = await send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (answer.exceptionDetails) {
      throw new Error(
        answer.exceptionDetails.exception?.description ?? answer.exceptionDetails.text,
      );
    }
    return answer.result?.value;
  };
  return { send, evaluate, close: () => socket.close() };
}

/** ⚠ A window's page, not the splash and not a blank one. */
const isWindowPage = (target) =>
  target.type === 'page' && /^(https?|tauri):/.test(target.url) && !target.url.includes('splash');

/**
 * ⛔ **Every window's page, by the window's label** (`main`, `panel-editor`, …):
 * `[{ label, session }]`. ⚠ Every window loads the same address, so the label (the page's own
 * `__TAURI_INTERNALS__.metadata.currentWindow.label`) is the only thing that tells the main
 * window from a panel; a page not yet far enough to say is left out. Close each session.
 */
export async function barePages(port) {
  const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const pages = [];
  for (const target of targets.filter(isWindowPage)) {
    let session;
    try {
      session = await bareSession(target.webSocketDebuggerUrl);
      const label = await session.evaluate(
        'globalThis.__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? null',
      );
      if (typeof label === 'string') pages.push({ label, session });
      else session.close();
    } catch {
      session?.close();
    }
  }
  return pages;
}

/**
 * ⛔ **Runs `work` with a bare session on the window labelled `label`**, and closes every
 * session after. Answers what `work` answered, or `undefined` when no such window is up.
 */
export async function withPage(port, label, work) {
  const pages = await barePages(port);
  try {
    const page = pages.find((each) => each.label === label);
    return page === undefined ? undefined : await work(page.session);
  } finally {
    for (const each of pages) each.session.close();
  }
}
