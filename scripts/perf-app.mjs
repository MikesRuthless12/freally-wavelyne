#!/usr/bin/env node
/**
 * ⛔⛔ **WHAT THE RELEASE APP COSTS, MEASURED** — TASK-679D.
 *
 * The owner, 2026-11-14: *"can we also ensure that my entire DAW is optimized
 * for RAM/CPU usage and performance … i want this project to be fast and
 * nimble, not slow and hogging the ram and cpu usage across the board e2e"*.
 *
 * This runs the release build (the binary a producer runs, never the dev
 * server) on a scratch profile and reads what it costs, section by section:
 *
 * 1. `startup`: a first run answered, then warm starts: the process's start to
 *    a usable window;
 * 2. `ram`: every process's private working set after start-up, after the
 *    session is built, and after every face was opened and closed;
 * 3. `idle`: an empty project, stopped, the window shown: CPU of every process
 *    of the tree, each window's main and compositor threads, what the page
 *    polls, the app's threads that wake, and the app's own performance meter
 *    held against the readings (TASK-638);
 * 4. `hidden`: the same with the window minimised;
 * 5. `session`: a session built through the app's own commands (eight tracks,
 *    an instrument and effects on each, sixteen bars of notes), then idle again;
 * 6. `play`: that session playing: the audio thread's share of its block, the
 *    page's long tasks and long frames, the tree's CPU;
 * 7. `faces`: every stock device added, its panel opened, and removed, twice
 *    over: what the second round leaves behind is a leak, and what each face
 *    asks for at rest;
 * 8. `soak`: the session looping for `--soak=<minutes>`, memory read every
 *    half minute: its trend per hour.
 *
 * The figures go to `<out>/perf.json` and are printed as a table. With
 * `--check` each is held to `e2e/app/perf-budgets.json` and a figure over its
 * line (or one that went unmeasured) exits 1.
 *
 * # ⛔⛔ DRIVEN WITH PLAYWRIGHT, MEASURED WITHOUT IT
 *
 * ▶ The first baseline (2026-11-16) read a minimised window as still visible
 * and a renderer growing 1.4 GB an hour. Both were the instrument: Playwright,
 * attached, emulates focus (so a hidden page says it is visible and every
 * poller that rests on visibility keeps running) and turns on the Network
 * domain (whose buffers of every response are the growth). So the app is DRIVEN
 * with Playwright — the first run, the session, the faces — and every quiet
 * window is measured with it disconnected (`apart`, below): the process tree
 * and its threads read from outside by Windows, and what only the page knows
 * asked over a bare debugger socket with no domain enabled
 * (`lib/perf-measure.mjs` › `withPage`).
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile`; the owner's own two
 * folders are compared before and after. It refuses to start while an
 * Wavelyne is open. ⚠ It opens the real audio device (the release build has no
 * dummy one) and plays through it with the master at −40 dB.
 *
 * ⚠ **A measurement, so keep the machine quiet while it runs.** A build or a CI
 * run beside it makes start-up and frames worse than they are, and the run
 * says how busy the rest of the machine was so a noisy figure is not trusted.
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing exe is said and nothing is driven.
 *
 * Usage: node scripts/perf-app.mjs <out> [--only=<section,…>] [--soak=<minutes>]
 *        [--idle=<seconds>] [--play=<seconds>] [--rounds=<n>] [--check] [--port=<n>]
 */

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { chromium } from '@playwright/test';

import { ROOT } from './lib/files.mjs';
import {
  cpuBetween,
  growthOf,
  judge,
  kindOf,
  megabytes,
  ramOf,
  readThreads,
  readTree,
  wakeupsBetween,
  withPage,
} from './lib/perf-measure.mjs';
import {
  differences,
  firstRun,
  footprint,
  freshProfile,
  invoke,
  loadStats,
  openPanelCard,
  pause,
  poll,
  processStart,
  selectTrack,
  shows,
} from './lib/probe-window.mjs';
import {
  driveShippedApp,
  wavelyneIsRunning,
  ownersProfile,
  scratchProfile,
  shippedExe,
} from './lib/shipped-app.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));

/** The sections, in the order they run. */
export const SECTIONS = ['startup', 'ram', 'idle', 'hidden', 'session', 'play', 'faces', 'soak'];

/**
 * Which sections each budget's figures come from. ⚠ The ids are the coverage
 * list's own (`e2e/app/coverage.json`): one feature, one budget, one name.
 */
export const BUDGET_SECTIONS = {
  'perf.startup': ['startup'],
  'perf.ram': ['ram', 'session'],
  'perf.idle': ['idle', 'hidden', 'session'],
  'perf.ui-frames': ['play'],
  'perf.ram-growth': ['faces', 'soak'],
};

/** Where the budgets are kept. */
export const BUDGETS = join(ROOT, 'e2e', 'app', 'perf-budgets.json');

/** Reads the command line: `{ out, only, soak, idle, play, rounds, check, port }`. */
export function parseArgs(argv) {
  const args = {
    out: null,
    only: null,
    soak: 5,
    idle: 60,
    play: 60,
    rounds: 2,
    check: false,
    port: 9247,
  };
  for (const arg of argv) {
    const [key, value] = arg.startsWith('--') ? arg.slice(2).split('=') : [null, arg];
    if (key === null) args.out = value;
    else if (key === 'check') args.check = true;
    else if (key === 'only') {
      args.only = String(value ?? '')
        .split(',')
        .filter(Boolean);
      const unknown = args.only.filter((each) => !SECTIONS.includes(each));
      if (unknown.length > 0) throw new Error(`no such section: ${unknown.join(', ')}`);
    } else if (['soak', 'idle', 'play', 'rounds', 'port'].includes(key)) {
      const number = Number(value);
      if (!Number.isFinite(number) || number < 0) throw new Error(`--${key} takes a number`);
      args[key] = number;
    } else throw new Error(`unknown option --${key}`);
  }
  return args;
}

/** The budget ids a run leaves out: those with a section it did not take. */
export function budgetsSkipped(only) {
  if (only === null) return [];
  return Object.entries(BUDGET_SECTIONS)
    .filter(([, sections]) => !sections.every((each) => only.includes(each)))
    .map(([id]) => id);
}

// ── The session the run builds ────────────────────────────────────────────

const PPQ = 960;
const BAR = PPQ * 4;
const BARS = 16;
/** ⚠ The master, so a measuring run is never loud. */
const MASTER_DB = -40;
const BOOT_MS = 120_000;
/** The main window's label. */
const MAIN = 'main';

/** A chord on each beat, a bass note each bar, a high line off the beat: sixteen bars. */
function phrase(shift = 0) {
  const notes = [];
  const chords = [
    [48, 60, 64, 67],
    [45, 57, 60, 64],
    [41, 53, 57, 60],
    [43, 55, 59, 62],
  ];
  for (let beat = 0; beat < BARS * 4; beat += 1) {
    const chord = chords[Math.floor(beat / 4) % chords.length];
    const at = beat * PPQ;
    if (beat % 4 === 0) notes.push([at, BAR - 120, chord[0] + shift, 100]);
    for (const pitch of chord.slice(1)) {
      notes.push([at, PPQ - 120, pitch + shift, beat % 2 === 0 ? 112 : 64]);
    }
    if (beat % 2 === 1) notes.push([at, PPQ / 2, chord[3] + 24 + shift, 90]);
  }
  return notes;
}

/** Kick, snare and hats, sixteen bars. */
function beat() {
  const notes = [];
  for (let step = 0; step < BARS * 16; step += 1) {
    const at = (step * PPQ) / 4;
    if (step % 8 === 0) notes.push([at, PPQ / 4, 36, 118]);
    if (step % 8 === 4) notes.push([at, PPQ / 4, 38, 108]);
    if (step % 2 === 0) notes.push([at, PPQ / 8, 42, step % 4 === 0 ? 96 : 70]);
  }
  return notes;
}

/** ⛔ The session: eight tracks, an instrument and its effects on each. */
export const SESSION = [
  { name: 'Keys', devices: ['modelled_synth', 'eq', 'compressor', 'reverb'], notes: phrase() },
  { name: 'Wavetable', devices: ['wavetable', 'chorus', 'delay'], notes: phrase(12) },
  { name: 'Bass', devices: ['modelled_synth', 'tube_saturator', 'compressor'], notes: phrase(-12) },
  { name: 'Drums', devices: ['drum_machine', 'transient_shaper', 'bus_compressor'], notes: beat() },
  { name: 'Pad', devices: ['wavetable', 'phaser', 'plate'], notes: phrase(-12) },
  { name: 'Lead', devices: ['modelled_synth', 'tape_echo', 'limiter'], notes: phrase(12) },
  { name: 'Perc', devices: ['fm_percussion', 'room'], notes: beat() },
  { name: 'Strings', devices: ['modelled_synth', 'echo_reverb', 'multiband'], notes: phrase() },
];

/** Every stock device's type id, read from the roster itself. */
export function rosterTypes(source) {
  return [...source.matchAll(/\btype_id:\s*"([a-z0-9_]+)"/g)].map((found) => found[1]);
}

/**
 * ⛔ **The devices the roster has BUILT**, by type id — each entry's own `status`. ⚠ A device
 * the roster only declares cannot be added to a rack, so a face that "did not open" for one is
 * no finding: the faces section opens these, and names the declared ones apart.
 */
export function builtTypes(source) {
  return [...source.matchAll(/\btype_id:\s*"([a-z0-9_]+)"[^}]*?\bstatus:\s*Status::(\w+)/g)]
    .filter((found) => found[2] === 'Built')
    .map((found) => found[1]);
}

/**
 * ⛔ **How long a stopped, silent device is still run before it rests**, in seconds —
 * `wavelyne-audio`'s `rack::REST_AFTER_SECONDS`, read from the source so the two cannot part.
 */
export function restAfterSeconds(source) {
  const found = /\bpub const REST_AFTER_SECONDS: f64 = ([0-9.]+);/.exec(source);
  if (found === null) throw new Error('rack.rs no longer says how long a silent device is run');
  return Number(found[1]);
}

// ── What runs inside the page ─────────────────────────────────────────────

/**
 * ⛔ **The page's own counters**: animation-frame callbacks, requests by where
 * they go, bridge commands by name, tasks and frames that ran long. Installed
 * once per page (an expression, so a bare debugger session can install it),
 * counting only while `on`.
 */
const COUNTERS = `(() => {
  if (globalThis.__perf) return true;
  const state = {
    on: false, raf: 0, at: 0, fetches: new Map(), invokes: new Map(), wrappedInvoke: false,
    longTasks: [], longFrames: [],
  };
  const bump = (map, key) => map.set(key, (map.get(key) || 0) + 1);
  const realRaf = globalThis.requestAnimationFrame.bind(globalThis);
  globalThis.requestAnimationFrame = (callback) =>
    realRaf((time) => {
      if (state.on) state.raf += 1;
      callback(time);
    });
  const realFetch = globalThis.fetch.bind(globalThis);
  globalThis.fetch = (input, init) => {
    if (state.on) {
      try {
        const url = new URL(typeof input === 'string' ? input : input.url, globalThis.location.href);
        bump(state.fetches, url.host + url.pathname);
      } catch {}
    }
    return realFetch(input, init);
  };
  try {
    const internals = globalThis.__TAURI_INTERNALS__;
    const realInvoke = internals.invoke.bind(internals);
    internals.invoke = (command, args, options) => {
      if (state.on) bump(state.invokes, String(command));
      return realInvoke(command, args, options);
    };
    state.wrappedInvoke = true;
  } catch {}
  // A task or a frame the page's main thread held for over 50 ms: seen by the browser itself,
  // so nothing is added to the page to find them.
  for (const [type, into] of [['longtask', state.longTasks], ['long-animation-frame', state.longFrames]]) {
    try {
      new globalThis.PerformanceObserver((list) => {
        if (!state.on) return;
        for (const entry of list.getEntries()) into.push(entry.duration);
      }).observe({ type, buffered: false });
    } catch {}
  }
  globalThis.__perf = state;
  return true;
})()`;

/** Starts the count. */
const COUNT = `(() => {
  const state = globalThis.__perf;
  state.raf = 0;
  state.fetches.clear();
  state.invokes.clear();
  state.longTasks.length = 0;
  state.longFrames.length = 0;
  state.at = globalThis.performance.now();
  state.on = true;
  return true;
})()`;

/** Ends the count and answers rates a second. */
const COUNTED = `(() => {
  const state = globalThis.__perf;
  state.on = false;
  const took = (globalThis.performance.now() - state.at) / 1000;
  const two = (value) => Math.round(value * 100) / 100;
  const rates = (map) =>
    Object.fromEntries([...map.entries()].map(([key, count]) => [key, two(count / took)]).sort((a, b) => b[1] - a[1]));
  const fetches = rates(state.fetches);
  const invokes = rates(state.invokes);
  const sum = (object) => Object.values(object).reduce((total, each) => total + each, 0);
  return {
    seconds: two(took),
    rafPerSecond: two(state.raf / took),
    fetchesPerSecond: two(sum(fetches)),
    meterPerSecond: two(sum(Object.fromEntries(Object.entries(fetches).filter(([key]) => key.startsWith('meter.'))))),
    invokesPerSecond: two(sum(invokes)),
    fetches,
    invokes,
    wrappedInvoke: state.wrappedInvoke,
    visibility: globalThis.document.visibilityState,
    longTasks: state.longTasks.length,
    longestTaskMs: two(Math.max(0, ...state.longTasks)),
    longFrames: state.longFrames.length,
    longestFrameMs: two(Math.max(0, ...state.longFrames)),
  };
})()`;

/**
 * ⛔ **What the window labelled `label` asks for over `seconds`**, counted inside
 * the page and read over a bare debugger socket. `null` when no such window.
 */
async function countOver(port, seconds, label = MAIN) {
  const started = await withPage(port, label, async (page) => {
    await page.evaluate(COUNTERS);
    return page.evaluate(COUNT);
  });
  if (started !== true) return null;
  await pause(seconds * 1000);
  return (await withPage(port, label, (page) => page.evaluate(COUNTED))) ?? null;
}

/** A bridge command asked from the main window over a bare socket; `null` when it fails. */
function ask(port, command, args = {}) {
  return withPage(port, MAIN, (page) =>
    page.evaluate(
      `globalThis.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`,
    ),
  )
    .then((answer) => answer ?? null)
    .catch(() => null);
}

/** A window's heap after a forced collection, and its nodes; `null` when it fails. */
function heapNow(port, label = MAIN) {
  return withPage(port, label, async (page) => {
    await page.send('HeapProfiler.enable').catch(() => {});
    await page.send('HeapProfiler.collectGarbage').catch(() => {});
    await pause(300);
    await page.send('HeapProfiler.collectGarbage').catch(() => {});
    const { usedSize } = await page.send('Runtime.getHeapUsage');
    await page.send('HeapProfiler.disable').catch(() => {});
    const nodes = await page.evaluate('globalThis.document.getElementsByTagName("*").length');
    return { heapBytes: usedSize, nodes };
  })
    .then((answer) => answer ?? null)
    .catch(() => null);
}

// ── The readings ──────────────────────────────────────────────────────────

const round = (value, places = 2) =>
  typeof value === 'number' && Number.isFinite(value)
    ? Math.round(value * 10 ** places) / 10 ** places
    : null;

/** The tree's memory, in megabytes. */
function ramNow(pid) {
  const ram = ramOf(readTree(pid));
  const inMb = (object) =>
    Object.fromEntries(Object.entries(object).map(([kind, bytes]) => [kind, megabytes(bytes)]));
  return {
    totalMb: megabytes(ram.total),
    workingMb: megabytes(ram.working),
    byKindMb: inMb(ram.byKind),
    largestMb: inMb(ram.largest),
    counts: ram.counts,
    unread: ram.unread,
  };
}

/** A renderer's threads the browser names: the page's main thread and its compositor. */
function rendererThreads(woke) {
  const of = (name) => woke.find((each) => each.name === name)?.cpuPercent ?? 0;
  return { main: of('CrRendererMain'), compositor: of('Compositor') };
}

/**
 * ⛔ **What the app costs over a quiet window**, read from outside: the tree's
 * CPU, each window's main and compositor threads, the app's threads that woke,
 * and how busy the rest of the machine was meanwhile.
 */
export async function costOver(pid, seconds) {
  const cores = os.cpus().length;
  const machineBefore = os.cpus();
  const treeBefore = readTree(pid);
  const threadsBefore = readThreads(pid);
  const renderers = treeBefore.rows
    .filter((row) => kindOf(row.name, row.commandLine) === 'renderer')
    .map((row) => ({ pid: row.pid, before: readThreads(row.pid) }));
  await pause(seconds * 1000);
  const treeAfter = readTree(pid);
  const threadsAfter = readThreads(pid);
  const pages = renderers.map((each) =>
    rendererThreads(wakeupsBetween(each.before, readThreads(each.pid))),
  );
  const machineAfter = os.cpus();

  const cpu = cpuBetween(treeBefore, treeAfter);
  const woke = wakeupsBetween(threadsBefore, threadsAfter);
  // The whole machine's busy share over the window, as a share of ONE core, for comparison.
  let busy = 0;
  let all = 0;
  machineAfter.forEach((core, index) => {
    const was = machineBefore[index].times;
    const now = core.times;
    const total = ['user', 'nice', 'sys', 'idle', 'irq'].reduce(
      (sum, key) => sum + (now[key] - was[key]),
      0,
    );
    busy += total - (now.idle - was.idle);
    all += total;
  });
  const machinePercent = all > 0 ? (busy / all) * cores * 100 : Number.NaN;
  return {
    seconds: round(cpu.seconds, 1),
    cpu: {
      total: round(cpu.total),
      byKind: Object.fromEntries(
        Object.entries(cpu.byKind).map(([kind, percent]) => [kind, round(percent)]),
      ),
    },
    // ⚠ Everything else on the machine: a figure taken beside a build is not the app's.
    restOfMachine: round(machinePercent - cpu.total, 1),
    // ⛔ The busiest window's main thread and compositor, each a share of one core.
    mainThread: {
      busyPercent: round(Math.max(0, ...pages.map((each) => each.main))),
      compositorPercent: round(Math.max(0, ...pages.map((each) => each.compositor))),
      windows: pages.length,
    },
    wakeupsPerSecond: round(
      woke.reduce((sum, each) => sum + each.perSecond, 0),
      1,
    ),
    threads: woke.slice(0, 14).map((each) => ({
      name: each.name,
      threads: each.threads,
      perSecond: round(each.perSecond, 1),
      cpuPercent: round(each.cpuPercent),
    })),
  };
}

const PRINT = [];
const say = (line = '') => {
  console.log(line);
  PRINT.push(line);
};

/**
 * ⛔ **The app's own performance meter against what was measured** — TASK-638:
 * `perf_reading` after a quiet window of `cost`. Its CPU is the mean of its own
 * last-minute history, as a share of one core, beside the tree's; its memory is
 * beside the tree's working sets (what its reader sums) and the private figure
 * Task Manager shows.
 */
export function meterAgainst(reading, cost, ram) {
  if (reading === null || reading === undefined) return null;
  const threads = reading.cpu?.threads ?? 0;
  const history = (reading.history?.cpuApp ?? []).slice(-Math.max(1, Math.round(cost.seconds)));
  const mean =
    history.length === 0 ? null : history.reduce((sum, each) => sum + each, 0) / history.length;
  const cpuPercent = mean === null ? null : mean * threads * 100;
  const memoryMb = megabytes(reading.memory?.app ?? 0);
  return {
    cpuPercent: round(cpuPercent),
    measuredCpuPercent: cost.cpu.total,
    // ⚠ Within one percent of a core, or half the figure: the meter reads once a second and
    // the two windows only overlap.
    cpuAgrees:
      cpuPercent !== null &&
      Math.abs(cpuPercent - cost.cpu.total) <= Math.max(1, cost.cpu.total * 0.5),
    memoryMb,
    workingMb: ram.workingMb,
    privateMb: ram.totalMb,
    memoryAgrees: Math.abs(memoryMb - ram.workingMb) <= Math.max(30, ram.workingMb * 0.15),
    processes: (reading.processes ?? []).length,
    audio: reading.audio?.load ?? null,
    rate: reading.audio?.sampleRate ?? null,
  };
}

/** Prints a quiet window's figures. */
function sayCost(title, cost, rates = null) {
  const kinds = Object.entries(cost.cpu.byKind)
    .sort((a, b) => b[1] - a[1])
    .map(([kind, percent]) => `${kind} ${percent}`)
    .join(', ');
  say(`  ${title}: CPU ${cost.cpu.total} % of one core (${kinds}) over ${cost.seconds} s`);
  say(`    the rest of the machine meanwhile: ${cost.restOfMachine} % of one core`);
  say(
    `    the busiest window: its main thread ${cost.mainThread.busyPercent} %, its compositor ${cost.mainThread.compositorPercent} % (${cost.mainThread.windows} window(s))`,
  );
  say(
    `    the app's threads woke ${cost.wakeupsPerSecond} times a second: ` +
      cost.threads
        .filter((each) => each.perSecond >= 0.5)
        .slice(0, 8)
        .map((each) => `${each.name} ${each.perSecond}`)
        .join(', '),
  );
  if (rates !== null) {
    say(
      `    the page: ${rates.rafPerSecond} frame callbacks, ${rates.meterPerSecond} meter reads, ` +
        `${rates.invokesPerSecond} bridge calls a second (${Object.entries(rates.invokes)
          .slice(0, 6)
          .map(([name, rate]) => `${name} ${rate}`)
          .join(', ')}); it says it is ${rates.visibility}`,
    );
  }
}

// ── Building through the app's own commands ───────────────────────────────

async function addDevice(win, track, uid) {
  const before = new Set(
    (await invoke(win, 'device_rack', { track })).cards.map((card) => card.id),
  );
  await invoke(win, 'device_add', { track, uid, at: before.size });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track }),
    (view) => view.cards.some((card) => !before.has(card.id)),
    30_000,
  );
  return rack.cards.find((card) => !before.has(card.id)) ?? null;
}

export async function addTrack(win, { name, devices, notes }) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'midi' && each.name === name)
    .at(-1);
  if (made === undefined) throw new Error(`no track called ${name} was made`);
  const failed = [];
  for (const uid of devices) {
    const card = await addDevice(win, made.id, uid).catch(() => null);
    if (card === null) failed.push(uid);
  }
  if (notes.length > 0) {
    await invoke(win, 'arrangement_edit', {
      edit: {
        do: 'placePattern',
        track: made.id,
        startTick: 0,
        lengthTicks: BARS * BAR,
        source: null,
      },
    });
    const { arrangement } = await invoke(win, 'arrangement_state');
    const clips = await invoke(win, 'arrangement_clips', {
      tracks: [made.id],
      fromTick: 0,
      toTick: Math.max(1, arrangement.lengthTicks, 64 * BAR),
    });
    const clip = clips.find((each) => each.startTick === 0);
    if (clip === undefined) throw new Error(`no pattern landed on ${name}`);
    await invoke(win, 'editor_edit', {
      edit: {
        do: 'addNotes',
        source: clip.sourceId,
        notes: notes.map(([startTick, lengthTicks, pitch, velocity]) => ({
          startTick,
          lengthTicks,
          pitch,
          velocity,
        })),
      },
    });
  }
  return { id: made.id, failed };
}

/** The window's label, as its own page says it; `null` while it cannot. */
const labelOf = (page) =>
  page
    .evaluate(() => globalThis.__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? null)
    .catch(() => null);

/**
 * ⛔ **The page of the window labelled `label`.** ⚠ By its label, never by its
 * address: every window loads the same one, and the first page a debugger
 * lists is as often a panel as the main window.
 */
export async function pageOf(browser, label, timeout = BOOT_MS) {
  const deadline = Date.now() + timeout;
  for (;;) {
    for (const context of browser.contexts()) {
      for (const page of context.pages()) {
        if ((await labelOf(page)) === label) return page;
      }
    }
    if (Date.now() > deadline) return null;
    await pause(250);
  }
}

/** Whether `card`'s panel is the one open on the rack. */
async function panelOpen(page, card) {
  const order = await page.evaluate(() =>
    [
      ...globalThis.document.querySelectorAll(
        '[data-testid="device-rack"] [data-testid^="device-card-"], [data-testid="device-rack"] [data-testid^="device-panel-"]',
      ),
    ].map((element) => element.getAttribute('data-testid')),
  );
  return openPanelCard(order) === card;
}

/** Ends a process and everything it started. */
function killTree(pid) {
  try {
    execFileSync('taskkill', ['/F', '/T', '/PID', String(pid)], { stdio: 'ignore' });
  } catch {
    /* already gone */
  }
}

// ── The run ───────────────────────────────────────────────────────────────

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.out === null) {
    console.error('usage: node scripts/perf-app.mjs <out> [--only=…] [--soak=<minutes>] [--check]');
    process.exit(2);
  }
  if (process.platform !== 'win32') {
    console.log(
      'SKIPPED: the release app is driven over WebView2’s debugger, which is Windows only.',
    );
    return;
  }
  const exe = shippedExe();
  if (!existsSync(exe)) {
    console.error(`⛔ ${exe} is not built: run \`npm run tauri:build\` first`);
    process.exit(1);
  }
  if (wavelyneIsRunning()) {
    console.error('⛔ an Wavelyne is open: close it first (a launch would reach its profile)');
    process.exit(1);
  }
  const wanted = (section) => args.only === null || args.only.includes(section);
  const OUT = resolve(args.out);
  const PROFILE = join(OUT, 'profile');
  mkdirSync(OUT, { recursive: true });
  freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'scripts/perf-app.mjs');
  process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
  mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

  const owner = ownersProfile();
  const ownerBefore = { store: footprint(owner.store), webview: footprint(owner.webview) };

  const built = statSync(exe);
  const report = {
    at: new Date().toISOString(),
    exe: { path: exe, megabytes: megabytes(built.size), built: built.mtime.toISOString() },
    machine: {
      cpu: os.cpus()[0]?.model ?? '?',
      cores: os.cpus().length,
      memoryGb: round(os.totalmem() / 1024 ** 3, 1),
      windows: os.release(),
    },
    sections: args.only ?? SECTIONS,
  };
  say(`▶ ${exe}`);
  say(`  built ${report.exe.built}, ${report.exe.megabytes} MB`);
  say(`  ${report.machine.cpu}, ${report.machine.cores} threads, ${report.machine.memoryGb} GB`);

  let port = args.port;
  const launch = async () => {
    for (let attempt = 0; ; attempt += 1) {
      try {
        return await driveShippedApp(port, { exe, profile: PROFILE, readySelector: null });
      } catch (error) {
        if (attempt === 2) throw error;
        say(
          `  ⚠ launch ${attempt + 1} failed (${String(error?.message ?? error).split('\n')[0]}): once more`,
        );
        port += 1;
        await pause(5000);
      }
    }
  };

  // ── The first run ──
  let app = await launch();
  const pid = app.child.pid;
  let browser = app.page.context().browser();
  let win = null;
  /**
   * ⛔ **Runs `work` with Playwright disconnected**, and connects it again after
   * — see the header: a quiet window is measured without it.
   */
  const apart = async (work) => {
    await browser.close().catch(() => {});
    // ⚠ Whatever the work did, the driver is connected again before it is answered or thrown.
    let outcome;
    try {
      outcome = { value: await work() };
    } catch (error) {
      outcome = { error };
    }
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    win = await pageOf(browser, MAIN);
    if (win === null) throw new Error('the main window did not come back');
    if ('error' in outcome) throw outcome.error;
    return outcome.value;
  };

  try {
    win = await pageOf(browser, MAIN);
    if (win === null) throw new Error(`no main window within ${BOOT_MS} ms`);
    const startedAt = processStart(pid);
    const scrims = await firstRun(win, BOOT_MS);
    if (scrims.length > 0) say(`  ⚠ the first run still asks: ${scrims.join(', ')}`);
    report.startup = { firstRunMs: startedAt === null ? null : Date.now() - startedAt };
    await invoke(win, 'mixer_set_gain', { track: null, gainDb: MASTER_DB });
    say(
      `\n── the first run answered (${report.startup.firstRunMs ?? '—'} ms with its questions) ──`,
    );

    if (wanted('ram') || wanted('idle')) {
      say('  settling for 30 s before anything is read…');
      await apart(() => pause(30_000));
    }
    report.ram = {};
    if (wanted('ram')) {
      report.ram.startup = await apart(async () => ramNow(pid));
      say('\n── memory after start-up ──');
      say(
        `  ${report.ram.startup.totalMb} MB in all: ` +
          Object.entries(report.ram.startup.byKindMb)
            .sort((a, b) => b[1] - a[1])
            .map(
              ([kind, mb]) =>
                `${kind} ${mb}${report.ram.startup.counts[kind] > 1 ? ` (${report.ram.startup.counts[kind]})` : ''}`,
            )
            .join(', '),
      );
    }

    if (wanted('idle')) {
      say('\n── idle: an empty project, stopped, the window shown ──');
      const { cost, rates, meter } = await apart(async () => {
        const quiet = await costOver(pid, args.idle);
        const reading = await ask(port, 'perf_reading');
        return {
          cost: quiet,
          rates: await countOver(port, 10),
          meter: meterAgainst(reading, quiet, ramNow(pid)),
        };
      });
      report.idle = { ...cost, rates, meter };
      sayCost('idle', cost, rates);
      if (meter === null) say('    ⚠ the app’s own meter answered nothing');
      else {
        say(
          `    the app’s own meter: CPU ${meter.cpuPercent} % of one core (measured ${meter.measuredCpuPercent}) ` +
            `${meter.cpuAgrees ? 'agrees' : '⛔ DISAGREES'}; memory ${meter.memoryMb} MB ` +
            `(working sets ${meter.workingMb}, private ${meter.privateMb}) ${meter.memoryAgrees ? 'agrees' : '⛔ DISAGREES'}; ` +
            `${meter.processes} processes listed`,
        );
      }
    }

    if (wanted('hidden')) {
      say('\n── minimised ──');
      await invoke(win, 'window_minimize');
      const hidden = await apart(async () => {
        await pause(5000);
        const cost = await costOver(pid, Math.min(30, args.idle));
        const rates = await countOver(port, 10);
        const ram = ramNow(pid);
        // ⚠ Restored by Windows, as a click on the taskbar does, before anything attaches again.
        execFileSync('powershell', [
          '-NoProfile',
          '-NonInteractive',
          '-File',
          join(HERE, 'lib', 'perf-restore.ps1'),
          '-ProcessId',
          String(pid),
        ]);
        const restored = await poll(
          () => withPage(port, MAIN, (page) => page.evaluate('document.visibilityState')),
          (state) => state === 'visible',
          10_000,
        );
        return { cost, rates, ram, restored };
      });
      report.hidden = {
        ...hidden.cost,
        rates: hidden.rates,
        visibility: hidden.rates?.visibility ?? null,
        ram: hidden.ram,
        restored: hidden.restored ?? null,
      };
      sayCost('minimised', hidden.cost, hidden.rates);
      say(
        `    ${hidden.ram.totalMb} MB in all while minimised; restored, the page says it is ${hidden.restored}`,
      );
      await pause(2000);
    }

    // ── The session ──
    const tracks = [];
    if (wanted('session') || wanted('play') || wanted('soak')) {
      say('\n── the session: eight tracks, an instrument and effects on each ──');
      const began = Date.now();
      const failed = [];
      for (const track of SESSION) {
        const made = await addTrack(win, track);
        tracks.push(made.id);
        failed.push(...made.failed.map((uid) => `${track.name}: ${uid}`));
      }
      await invoke(win, 'arrangement_edit', {
        edit: { do: 'setLoop', start: 0, end: BARS * BAR, enabled: true },
      }).catch((error) => say(`  ⚠ the loop was not set: ${String(error).split('\n')[0]}`));
      const listening = await invoke(win, 'transport_listening').catch(() => null);
      if (listening?.mode !== 'song') {
        await invoke(win, 'transport_listen', { mode: 'song', pattern: null }).catch(() => {});
      }
      report.session = {
        tracks: tracks.length,
        devices: SESSION.reduce((sum, each) => sum + each.devices.length, 0) - failed.length,
        notes: SESSION.reduce((sum, each) => sum + each.notes.length, 0),
        builtMs: Date.now() - began,
        failed,
      };
      say(
        `  ${report.session.tracks} tracks, ${report.session.devices} devices, ${report.session.notes} notes, built in ${report.session.builtMs} ms` +
          (failed.length > 0 ? `; ⚠ not added: ${failed.join(', ')}` : ''),
      );
      if (wanted('session')) {
        // ⛔ Twice: straight after the last edit, every device still run on silence; and once
        // the engine has rested them (`REST_AFTER_SECONDS` after the last thing that woke one),
        // which is what a session left open costs.
        const rest = restAfterSeconds(
          readFileSync(join(ROOT, 'crates', 'wavelyne-audio', 'src', 'rack.rs'), 'utf8'),
        );
        const window = Math.min(30, args.idle);
        const stopped = await apart(async () => {
          const began = Date.now();
          await pause(10_000);
          const ram = ramNow(pid);
          const awake = await costOver(pid, Math.min(window, Math.max(5, rest - 20)));
          // ⚠ Ten seconds past the wait, counted from before the first reading.
          await pause(Math.max(0, (rest + 10) * 1000 - (Date.now() - began)));
          const cost = await costOver(pid, window);
          return { ram, awake, cost, rates: await countOver(port, 10) };
        });
        report.ram.session = stopped.ram;
        report.session.awake = stopped.awake;
        sayCost('the session, stopped, its devices still run', stopped.awake);
        say(
          `  memory with the session: ${stopped.ram.totalMb} MB in all (app ${stopped.ram.byKindMb.app}, renderers ${stopped.ram.byKindMb.renderer})`,
        );
        report.session.idle = { ...stopped.cost, rates: stopped.rates };
        sayCost(
          `the session, stopped, ${rest} s on: its devices at rest`,
          stopped.cost,
          stopped.rates,
        );
      }
    }

    if (wanted('play')) {
      say('\n── playing the session ──');
      await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
      await invoke(win, 'transport_play');
      const played = await apart(async () => {
        await pause(3000);
        const statusBefore = await ask(port, 'audio_status');
        const loads = [];
        const sampler = setInterval(() => {
          void ask(port, 'audio_status').then((status) => loads.push(status?.load ?? null));
        }, 2000);
        // ⚠ The page's counters run across the whole window: its long tasks and long frames.
        const counting = countOver(port, args.play);
        const cost = await costOver(pid, args.play);
        const rates = await counting;
        clearInterval(sampler);
        const statusAfter = await ask(port, 'audio_status');
        return { cost, rates, loads, statusBefore, statusAfter };
      });
      const load = loadStats(played.loads);
      report.play = {
        ...played.cost,
        rates: played.rates,
        moved: (played.statusAfter?.position ?? 0) !== (played.statusBefore?.position ?? 0),
        audio:
          load === null
            ? null
            : {
                windows: load.windows,
                blocks: load.blocks,
                late: load.late,
                meanPercent: round(load.meanShare * 100),
                peakPercent: round(load.peakShare * 100),
                budgetUs: load.budgetUs,
              },
        xruns: (played.statusAfter?.xruns ?? 0) - (played.statusBefore?.xruns ?? 0),
        longTasks: played.rates?.longTasks ?? null,
        longestTaskMs: played.rates?.longestTaskMs ?? null,
        longFrames: played.rates?.longFrames ?? null,
        longestFrameMs: played.rates?.longestFrameMs ?? null,
      };
      sayCost('playing', played.cost, played.rates);
      say(
        `    the audio thread: mean ${report.play.audio?.meanPercent ?? '—'} % of its block, peak ${report.play.audio?.peakPercent ?? '—'} %, ` +
          `${report.play.audio?.late ?? '—'} late blocks, ${report.play.xruns} dropouts${report.play.moved ? '' : ' ⚠ THE PLAYHEAD DID NOT MOVE'}`,
      );
      say(
        `    the page while it played: ${report.play.longTasks ?? '—'} long tasks (longest ${report.play.longestTaskMs ?? '—'} ms), ` +
          `${report.play.longFrames ?? '—'} long frames (longest ${report.play.longestFrameMs ?? '—'} ms)`,
      );
      await invoke(win, 'transport_stop').catch(() => {});
      await pause(2000);
    }

    if (wanted('faces')) {
      say('\n── every face opened and closed ──');
      const roster = readFileSync(
        join(ROOT, 'crates', 'wavelyne-dsp', 'src', 'registry.rs'),
        'utf8',
      );
      const types = builtTypes(roster);
      // ⚠ Declared in the roster and not built yet: nothing to open, and said so.
      const declared = rosterTypes(roster).filter((type) => !types.includes(type));
      const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name: 'Faces' });
      const host = seam.arrangement.tracks.filter((each) => each.name === 'Faces').at(-1);
      const selected = await selectTrack(win, host.id).catch(() => false);
      // ⚠ The Editor: its own window, or docked in the main one.
      let page = null;
      if (selected) {
        for (let press = 0; press < 3 && page === null; press += 1) {
          page = await pageOf(browser, 'panel-editor', 500);
          const docked = win.getByTestId('region-editor');
          if (page === null && (await docked.count()) > 0 && (await docked.first().isVisible())) {
            page = win;
          }
          if (page !== null) break;
          await win
            .getByTestId('panel-button-editor')
            .click({ timeout: 10_000 })
            .catch(() => {});
          page = await pageOf(browser, 'panel-editor', press === 0 ? 25_000 : 12_000);
        }
      }
      if (page === null) {
        say('  ⚠ the Editor’s rack was never shown: this section measured nothing');
        report.faces = { devices: 0, rounds: [], why: 'the Editor’s rack was never shown' };
      } else {
        const editor = page === win ? MAIN : 'panel-editor';
        const tab = page.getByTestId('editor-tab-rack');
        if (await shows(tab, 'visible', 5000)) await tab.click({ timeout: 5000 }).catch(() => {});
        // ⚠ The Editor's own counters, installed and read through the driver here: a face is
        // on screen for three seconds, and what it asks for does not depend on who counts.
        await page.evaluate(COUNTERS);
        const rounds = [];
        const missed = new Set();
        const atRest = [];
        const noteOf = async () => {
          const heap = await heapNow(port, editor);
          const ram = ramNow(pid);
          return {
            heapMb: heap === null ? null : megabytes(heap.heapBytes),
            nodes: heap?.nodes ?? null,
            rendererMb: ram.byKindMb.renderer ?? null,
            appMb: ram.byKindMb.app ?? null,
            totalMb: ram.totalMb,
          };
        };
        const before = await noteOf();
        for (let turn = 0; turn < args.rounds; turn += 1) {
          const began = Date.now();
          let opened = 0;
          for (const type of types) {
            const card = await addDevice(win, host.id, type).catch(() => null);
            if (card === null) {
              missed.add(type);
              continue;
            }
            const drawn = await shows(
              page.getByTestId(`device-card-${card.id}`),
              'visible',
              10_000,
            );
            if (drawn) {
              // ⚠ A new device's panel may open by itself a moment after its card is drawn, and a
              // press that lands just then CLOSES it (after-2's one "not opened"). So: look, press
              // only a panel still closed, and look again for two seconds — three times.
              let open = false;
              for (let press = 0; press < 3 && !open; press += 1) {
                open = await poll(
                  () => panelOpen(page, card.id),
                  (yes) => yes,
                  press === 0 ? 400 : 2000,
                );
                if (open) break;
                await page
                  .getByTestId(`device-open-${card.id}`)
                  .click({ timeout: 5000 })
                  .catch(() => {});
              }
              open ||= await poll(
                () => panelOpen(page, card.id),
                (yes) => yes,
                2000,
              );
              if (open) opened += 1;
              else missed.add(type);
              if (turn === 0) {
                // ⚠ A second to settle (the face's first frames, its first fetches), then two
                // counted: what it asks for with nothing to show.
                await pause(1000);
                await page.evaluate(COUNT);
                await pause(2000);
                const rates = await page.evaluate(COUNTED);
                atRest.push({
                  type,
                  rafPerSecond: rates.rafPerSecond,
                  invokesPerSecond: rates.invokesPerSecond,
                  fetchesPerSecond: rates.fetchesPerSecond,
                  asks: Object.entries({ ...rates.invokes, ...rates.fetches })
                    .sort((a, b) => b[1] - a[1])
                    .slice(0, 3)
                    .map(([name, rate]) => `${name} ${rate}`)
                    .join(', '),
                });
              } else {
                // ⚠ A moment drawn, so a face's first frames and its fetches happen.
                await pause(250);
              }
            } else missed.add(type);
            await invoke(win, 'device_remove', { track: host.id, device: card.id }).catch(() => {});
          }
          await pause(2000);
          const after = await noteOf();
          rounds.push({ opened, seconds: round((Date.now() - began) / 1000, 1), ...after });
          say(
            `  round ${turn + 1}: ${opened} of ${types.length} panels opened in ${rounds.at(-1).seconds} s; ` +
              `heap ${after.heapMb} MB, ${after.nodes} nodes; renderers ${after.rendererMb} MB, app ${after.appMb} MB`,
          );
        }
        const first = rounds[0];
        const last = rounds.at(-1);
        // ⚠ What a face asks for at rest, heaviest first: its frames, its reads and its calls.
        const weight = (each) => each.rafPerSecond + each.invokesPerSecond + each.fetchesPerSecond;
        atRest.sort((a, b) => weight(b) - weight(a));
        const worst = (key) => atRest.reduce((most, each) => Math.max(most, each[key] ?? 0), 0);
        report.faces = {
          devices: types.length,
          declared,
          missed: [...missed],
          // ⛔ A built device whose panel did not open is a hole, and a budget holds it at none.
          missedCount: missed.size,
          atRest,
          // The heaviest face at rest, by each measure.
          restRafPerSecond: atRest.length === 0 ? null : worst('rafPerSecond'),
          restInvokesPerSecond: atRest.length === 0 ? null : worst('invokesPerSecond'),
          restFetchesPerSecond: atRest.length === 0 ? null : worst('fetchesPerSecond'),
          before,
          rounds,
          // ⛔ What a round after the first leaves behind: the first loads code and caches by
          // design; a later one that still grows is a leak.
          heapGrowthMb: rounds.length > 1 ? round(last.heapMb - first.heapMb, 1) : null,
          nodesGrowth: rounds.length > 1 ? last.nodes - first.nodes : null,
          appGrowthMb: rounds.length > 1 ? round(last.appMb - first.appMb, 1) : null,
        };
        if (missed.size > 0) say(`  ⛔ not opened: ${[...missed].join(', ')}`);
        if (declared.length > 0) {
          say(`  declared in the roster and not built, so not opened: ${declared.join(', ')}`);
        }
        if (atRest.length > 0) {
          say(
            `  each face at rest (silent, stopped): at most ${report.faces.restRafPerSecond} frame callbacks, ` +
              `${report.faces.restInvokesPerSecond} bridge calls and ${report.faces.restFetchesPerSecond} reads a second`,
          );
          for (const each of atRest.slice(0, 10)) {
            say(
              `    ${each.type}: ${each.rafPerSecond} frames/s, ${each.invokesPerSecond} calls/s, ` +
                `${each.fetchesPerSecond} reads/s (${each.asks})`,
            );
          }
        }
        if (rounds.length > 1) {
          say(
            `  a later round left: heap ${report.faces.heapGrowthMb} MB, ${report.faces.nodesGrowth} nodes, app ${report.faces.appGrowthMb} MB`,
          );
        }
        report.ram.afterFaces = ramNow(pid);
      }
      await invoke(win, 'mixer_remove_track', { track: host.id }).catch(() => {});
    }

    if (wanted('soak') && args.soak > 0) {
      say(`\n── the session looping for ${args.soak} minutes ──`);
      await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
      await invoke(win, 'transport_play');
      const soaked = await apart(async () => {
        const statusBefore = await ask(port, 'audio_status');
        const heapBefore = await heapNow(port);
        const samples = [];
        const until = Date.now() + args.soak * 60_000;
        for (;;) {
          // ⚠ From outside only: nothing is asked of the page while it soaks.
          const ram = ramOf(readTree(pid));
          samples.push({
            atMs: Date.now(),
            app: ram.byKind.app ?? 0,
            renderer: ram.byKind.renderer ?? 0,
            gpu: ram.byKind.gpu ?? 0,
            total: ram.total,
          });
          if (Date.now() >= until) break;
          await pause(Math.min(30_000, Math.max(1000, until - Date.now())));
        }
        const heapAfter = await heapNow(port);
        const statusAfter = await ask(port, 'audio_status');
        return { samples, heapBefore, heapAfter, statusBefore, statusAfter };
      });
      await invoke(win, 'transport_stop').catch(() => {});
      const { samples } = soaked;
      // ⚠ The first tenth is the warm-up (caches fill, the first loop is planned): left out.
      const settled = samples.slice(Math.floor(samples.length / 10));
      const trend = (key) => {
        const growth = growthOf(settled.map((each) => ({ atMs: each.atMs, value: each[key] })));
        return growth === null
          ? null
          : {
              perHourMb: round(megabytes(growth.perHour), 1),
              lastMinusFirstMb: round(megabytes(growth.lastMinusFirst), 1),
            };
      };
      const both = soaked.heapBefore !== null && soaked.heapAfter !== null;
      report.soak = {
        minutes: args.soak,
        samples: samples.length,
        xruns: (soaked.statusAfter?.xruns ?? 0) - (soaked.statusBefore?.xruns ?? 0),
        app: trend('app'),
        renderer: trend('renderer'),
        gpu: trend('gpu'),
        total: trend('total'),
        // ⚠ The page's heap, collected, at the start and at the end: two readings, not a trend.
        heapGrowthMb: both
          ? round(megabytes(soaked.heapAfter.heapBytes - soaked.heapBefore.heapBytes), 1)
          : null,
        nodesGrowth: both ? soaked.heapAfter.nodes - soaked.heapBefore.nodes : null,
        firstMb: megabytes(samples[0].total),
        lastMb: megabytes(samples.at(-1).total),
      };
      say(
        `  ${samples.length} samples: the whole tree ${report.soak.firstMb} → ${report.soak.lastMb} MB; trend per hour: ` +
          `tree ${report.soak.total?.perHourMb ?? '—'} MB, app ${report.soak.app?.perHourMb ?? '—'} MB, ` +
          `renderers ${report.soak.renderer?.perHourMb ?? '—'} MB, GPU ${report.soak.gpu?.perHourMb ?? '—'} MB; ` +
          `the page's heap ${report.soak.heapGrowthMb ?? '—'} MB and ${report.soak.nodesGrowth ?? '—'} nodes over the soak; ${report.soak.xruns} dropouts`,
      );
    }
  } finally {
    await browser.close().catch(() => {});
    app.kill();
    killTree(pid);
  }

  // ── Warm starts ──
  if (wanted('startup')) {
    say('\n── warm starts ──');
    const times = [];
    for (let turn = 0; turn < 3; turn += 1) {
      await poll(
        () => wavelyneIsRunning(),
        (running) => !running,
        30_000,
      );
      await pause(3000);
      port += 1;
      app = await launch();
      const started = app.child.pid;
      try {
        const startedAt = processStart(started);
        await app.page
          .context()
          .browser()
          .close()
          .catch(() => {});
        // ⚠ Usable, not only drawn: the transport is on the page and the bridge answers. Asked
        // over the bare socket, so nothing but the app is being timed.
        const usable = await poll(
          () =>
            withPage(port, MAIN, async (page) => {
              const there = await page.evaluate(
                '!!document.querySelector(\'[data-testid="transport-play"]\')',
              );
              if (!there) return null;
              await page.evaluate('globalThis.__TAURI_INTERNALS__.invoke("audio_status")');
              return Date.now();
            }).catch(() => null),
          (at) => typeof at === 'number',
          BOOT_MS,
        );
        const took = startedAt === null || typeof usable !== 'number' ? null : usable - startedAt;
        times.push(took);
        say(`  start ${turn + 1}: ${took ?? '—'} ms to a usable window`);
      } finally {
        app.kill();
        killTree(started);
      }
    }
    const sorted = times.filter((each) => each !== null).sort((a, b) => a - b);
    report.startup = {
      ...(report.startup ?? {}),
      warmMs: times,
      warmMedianMs: sorted.length === 0 ? null : sorted[sorted.length >> 1],
    };
    say(`  the median: ${report.startup.warmMedianMs ?? '—'} ms`);
  }

  // ── The owner's folders ──
  const ownerAfter = { store: footprint(owner.store), webview: footprint(owner.webview) };
  const touched = [
    ...differences(ownerBefore.store, ownerAfter.store),
    ...differences(ownerBefore.webview, ownerAfter.webview),
  ];
  report.ownerUntouched = touched.length === 0;
  say(
    touched.length === 0
      ? '\n  the owner’s own profile is untouched'
      : `\n  ⛔ the owner’s own profile changed: ${touched.slice(0, 5).join('; ')}`,
  );
  const crashes = join(scratchProfile(PROFILE).roaming, 'Freally Wavelyne', 'crashes');
  report.crashReports = existsSync(crashes) ? footprint(crashes).size : 0;
  if (report.crashReports > 0)
    say(`  ⛔ ${report.crashReports} crash report(s) in the scratch profile`);

  // ── The budgets ──
  let red = 0;
  if (existsSync(BUDGETS)) {
    const { budgets } = JSON.parse(readFileSync(BUDGETS, 'utf8'));
    const skipped = budgetsSkipped(args.only);
    const lines = judge(report, budgets, skipped);
    report.budgets = lines;
    say('\n── against the budgets ──');
    for (const line of lines) {
      if (!line.ok) red += 1;
      say(
        `  ${line.ok ? 'PASS' : 'FAIL'}  @${line.id}  ${line.measure}: ${line.value ?? line.why} ` +
          `(${line.sense === 'max' ? 'at most' : 'at least'} ${line.limit})`,
      );
    }
    if (skipped.length > 0)
      say(`  SKIPPED (their sections were not run): ${skipped.map((id) => `@${id}`).join(', ')}`);
  }
  if (!report.ownerUntouched || report.crashReports > 0) red += 1;

  writeFileSync(join(OUT, 'perf.json'), `${JSON.stringify(report, null, 1)}\n`);
  writeFileSync(join(OUT, 'perf.txt'), `${PRINT.join('\n')}\n`);
  say(`\n  written: ${join(OUT, 'perf.json')}`);
  if (args.check && red > 0) process.exit(1);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error);
    process.exit(1);
  });
}
