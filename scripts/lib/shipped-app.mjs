/**
 * ⛔⛔ **DRIVING THE SHIPPED BINARY, WRITTEN ONCE.**
 *
 * ▶ Nine scripts launch `target/release/freally-wavelyne.exe` and attach to it
 * over the Chrome DevTools Protocol: `scripts/live-to-do.mjs`, which photographs
 * it, and the eight `scripts/probe-*.mjs`, which interrogate it. ⚠ The probes
 * were written by copying the first, and the copied part is **the load-bearing
 * detail**: the debugger poll, the `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`
 * spawn, and the `contexts()[0] → pages()[0] ?? waitForEvent` dance that gets a
 * usable page out of a Tauri window.
 *
 * ⛔ **That sequence going subtly wrong is how a harness reports on a build it
 * never attached to.** One copy is the only way it cannot drift. ▶ Three of
 * the eight had hand-copied it anyway — one for the binary's stderr, one
 * because a first run has no transport to wait for, one for no reason at all —
 * which is why `driveShippedApp` now takes the first two as options rather than
 * leaving a reason to copy it again.
 *
 * ⚠ **Windows only, and that is not an oversight.** CDP here rides
 * `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, which is WebView2 — so the macOS and
 * Linux legs of anything built on this are read by a human out of the running
 * application, never assumed. See `Live-To-Do.md`.
 */

import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

// ⚠ `@playwright/test`, which `package.json` declares, rather than bare
// `playwright`, which it does not — that one resolved only because npm happened
// to hoist it out from under `@playwright/test`. Same `chromium`, re-exported.
import { chromium } from '@playwright/test';

import { ROOT } from './files.mjs';

/** ⚠ The application takes a moment: audio devices, the plugin scan, the splash. */
export const READY_MS = 40_000;

/** ⚠ The first thing that is definitely the application rather than the splash. */
const TRANSPORT_PLAY = '[data-testid="transport-play"]';

/** Where the built application is, for every caller. */
export function shippedExe() {
  return join(ROOT, 'target', 'release', 'freally-wavelyne.exe');
}

/** ⚠ The bundle identifier, as `src-tauri/tauri.conf.json` names it. */
const IDENTIFIER = 'com.freally.wavelyne';

/**
 * ⛔⛔ **WHERE A SCRATCH PROFILE PUTS WHAT THE APPLICATION REMEMBERS.**
 *
 * ▶ Wavelyne keeps two folders per machine, and each is found a different
 * way, so each needs its own redirect:
 *
 * - **its own store** (`preferences.json`, the EULA, recent projects, takes,
 *   crash reports): `%APPDATA%\Freally Wavelyne`, read from the variable by
 *   `crates/wavelyne-app/src/store.rs`, so `APPDATA` moves it;
 * - **WebView2's profile** (`EBWebView`: cookies, cache, saved permissions):
 *   Tauri forces it to `app_local_data_dir()`, which is `dirs` asking Windows
 *   for the *known folder*, **not** `%LOCALAPPDATA%`. ⚠ So `LOCALAPPDATA`
 *   alone does not move it. WebView2 reads `WEBVIEW2_USER_DATA_FOLDER` ahead
 *   of the folder the application passes, and that is what moves it.
 *
 * ▶ Both measured on 2026-10-28 by launching the debug build with
 * `WEBVIEW2_USER_DATA_FOLDER` aimed somewhere else: `EBWebView` landed there,
 * nothing landed under the scratch `LOCALAPPDATA`, and the owner's own
 * `EBWebView\Local State` was not touched. ⚠ Tauri still runs
 * `create_dir_all` on the known folder's `com.freally.wavelyne`, so on a
 * machine that has never run Wavelyne an empty folder appears there.
 *
 * `LOCALAPPDATA` is pointed at the scratch folder too, for what reads the
 * variable (the per-user CLAP folder in `wavelyne-host`'s scan) and for
 * whatever reads it next.
 *
 * @param {string} root the scratch folder
 */
export function scratchProfile(root) {
  return {
    roaming: join(root, 'Roaming'),
    local: join(root, 'Local'),
    webview: join(root, 'Local', IDENTIFIER),
  };
}

/**
 * The owner's own two folders, the ones a scratch profile must leave alone.
 * `null` where the variable is not set.
 */
export function ownersProfile(env = process.env) {
  return {
    store: env.APPDATA ? join(env.APPDATA, 'Freally Wavelyne') : null,
    webview: env.LOCALAPPDATA ? join(env.LOCALAPPDATA, IDENTIFIER) : null,
  };
}

/**
 * Sets `key` in `env`, dropping every other spelling of it first.
 *
 * ⚠ **Windows' variables ignore case and a JavaScript object does not.** A
 * parent with `AppData` set would hand the child both `AppData` and `APPDATA`,
 * and which of the two the child then reads is up to the order Windows meets
 * them in — the owner's folder half the time.
 */
function setVar(env, key, value) {
  for (const name of Object.keys(env)) {
    if (name.toUpperCase() === key.toUpperCase()) delete env[name];
  }
  env[key] = value;
}

/**
 * ⛔ **Everything `spawn` is handed: the executable, its argv, its environment.**
 *
 * ⚠ Its own function so a test reads exactly what a launch does, and
 * `driveShippedApp` calls it rather than building a second copy beside it.
 *
 * ⛔ `alone` is whether the launch must be the only Wavelyne running: a
 * profile or a project is what a running one would be handed (see
 * {@link wavelyneIsRunning}). `folders` is the scratch profile's, or `null`.
 *
 * ⚠ `browserArgs` are more WebView2 switches after the debugger port, each one
 * `--switch` or `--switch=value`: the filmed tours' (`scripts/showcase.mjs`,
 * TASK-679B) keep the window painting while another covers it, as Freally MIDI
 * Master's recorder learned to. None by default: every probe's launch is as it
 * was.
 *
 * @param {number} port the port WebView2 opens its debugger on
 * @param {{ exe?: string, args?: string[], profile?: string | null, browserArgs?: string[] }} [options]
 * @param {NodeJS.ProcessEnv} [base] the environment the child inherits
 */
export function launchPlan(
  port,
  { exe = shippedExe(), args = [], profile = null, browserArgs = [] } = {},
  base = process.env,
) {
  for (const arg of browserArgs) {
    if (!/^--[a-z0-9-]+(=\S+)?$/i.test(arg)) {
      throw new Error(`a browser argument must be one switch, --name or --name=value: ${arg}`);
    }
  }
  const env = { ...base };
  setVar(
    env,
    'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS',
    [`--remote-debugging-port=${port}`, ...browserArgs].join(' '),
  );
  const folders = profile === null ? null : scratchProfile(profile);
  if (folders !== null) {
    setVar(env, 'APPDATA', folders.roaming);
    setVar(env, 'LOCALAPPDATA', folders.local);
    setVar(env, 'WEBVIEW2_USER_DATA_FOLDER', folders.webview);
  }
  return { exe, args: [...args], env, folders, alone: folders !== null || args.length > 0 };
}

/**
 * ⚠ The release exe's name, and the installed one's, as `tasklist` prints
 * them (`"name","pid",…`, one a line). Spelled out rather than as a class, so
 * the product-name gate reads both names.
 */
const INSTANCE = /^"(?:freally-wavelyne|Freally Wavelyne)\.exe"/im;

/**
 * Whether an Wavelyne is already running on this machine.
 *
 * ⛔ **Asked before a launch that carries a profile or a project**, because
 * Wavelyne is single-instance (`tauri_plugin_single_instance`, keyed on the
 * identifier and blind to the environment): a second launch hands its argv to
 * the first and exits. The first is the owner's, on the owner's profile, so a
 * probe's scratch project would open in the owner's session and land in their
 * recent list — the one thing a scratch profile exists to prevent.
 */
export function wavelyneIsRunning() {
  if (process.platform !== 'win32') return false;
  return listsWavelyne(execFileSync('tasklist', ['/FO', 'CSV', '/NH'], { encoding: 'utf8' }));
}

/** Whether a `tasklist /FO CSV /NH` listing has an Wavelyne in it. */
export function listsWavelyne(listing) {
  return INSTANCE.test(listing);
}

/**
 * Waits for the webview to open a debugger on `port`.
 *
 * ⚠ Bounded rather than a bare loop: a build that never starts must fail with a
 * sentence rather than hang a CI job for ever.
 */
export async function waitForDebugger(port) {
  const deadline = Date.now() + READY_MS;
  for (;;) {
    try {
      const answer = await fetch(`http://127.0.0.1:${port}/json/version`);
      if (answer.ok) return;
    } catch {
      // ⚠ Not listening yet. The deadline below is what makes this terminate.
    }
    if (Date.now() > deadline) {
      throw new Error(`the webview never opened a debugger on ${port} within ${READY_MS} ms`);
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

/**
 * ⛔ **Ends the application AND everything it started.**
 *
 * ⚠ `child.kill()` alone ends only the process it spawned; WebView2's own
 * processes are that process's children and can outlive it. So on Windows the
 * tree is taken down with `taskkill /F /T` — **first**, while its root still
 * exists to be walked from — and `kill()` stays as the fallback and as the whole
 * answer everywhere else.
 */
function killTree(child) {
  if (process.platform === 'win32') {
    try {
      execFileSync('taskkill', ['/F', '/T', '/PID', String(child.pid)], { stdio: 'ignore' });
    } catch {
      /* already gone — or taskkill could not see it, which the line below covers */
    }
  }
  try {
    child.kill();
  } catch {
    /* already gone */
  }
}

/**
 * ⛔ **Launches the shipped application and hands back a usable page.**
 *
 * ⚠ Waits for `transport-play` by default rather than for `load`: the splash
 * covers everything at start-up and `domcontentloaded` fires long before the
 * application is the application.
 *
 * @param {number} port the port WebView2 is told to open its debugger on
 * @param {object} [options]
 * @param {import('node:child_process').StdioOptions} [options.stdio] `'ignore'`
 *   by default. ⚠ Pass pipes to read the binary's own stderr — and attach to
 *   `child.stdout`/`child.stderr` as soon as this returns: what the process said
 *   while it was starting is held until then.
 * @param {string | null} [options.readySelector] what proves the application is
 *   up; the transport by default. ⛔ `null` on a genuine first run, where the
 *   transport is behind the EULA and waiting for it would time out — which a
 *   fresh `profile` always is.
 * @param {string[]} [options.args] extra argv for the executable: a `.wavelyne`
 *   path opens that project, as a double-click does (`open_from_argv`).
 * @param {string | null} [options.profile] ⛔ a scratch folder the application
 *   keeps everything in, so the owner's settings and projects are never
 *   touched (see `scratchProfile`). Created if it is not there.
 * @param {string} [options.exe] another build to launch. ⚠ Only for proving a
 *   probe against a debug build; a verdict about the product comes from
 *   `shippedExe()`, the default.
 * @param {() => boolean} [options.running] whether an Wavelyne already runs
 *   on this machine; `wavelyneIsRunning` by default. ⚠ Only for the launch's
 *   own tests, which read what a child is handed and must not depend on what
 *   else the machine has open; every probe keeps the default.
 * @param {string[]} [options.browserArgs] more WebView2 switches (`launchPlan`).
 * @returns `{ page, child, kill }` — call `kill()` in a `finally`, always. It is
 *   also called here if attaching fails, so a launch that never answers does not
 *   leave a window behind.
 */
export async function driveShippedApp(
  port,
  {
    stdio = 'ignore',
    readySelector = TRANSPORT_PLAY,
    args = [],
    profile = null,
    exe = shippedExe(),
    running = wavelyneIsRunning,
    browserArgs = [],
  } = {},
) {
  if (!existsSync(exe)) {
    throw new Error(`${exe} does not exist — run \`npm run tauri:build\` first`);
  }
  const plan = launchPlan(port, { exe, args, profile, browserArgs });
  if (plan.alone && running()) {
    throw new Error(
      'an Wavelyne is already running, and a second launch would hand its argv to that one ' +
        "(single instance) — on the owner's profile. Close it first.",
    );
  }
  if (plan.folders !== null) {
    for (const dir of Object.values(plan.folders)) mkdirSync(dir, { recursive: true });
  }

  console.log(`▶ launching ${[exe, ...plan.args].join(' ')}`);
  if (profile !== null) console.log(`  on the scratch profile ${profile}`);
  const child = spawn(plan.exe, plan.args, { env: plan.env, stdio });
  const kill = () => killTree(child);

  try {
    await waitForDebugger(port);
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.waitForEvent('page'));
    await page.waitForLoadState('domcontentloaded');
    if (readySelector !== null) {
      await page.waitForSelector(readySelector, { timeout: READY_MS });
    }
    return { page, child, kill };
  } catch (error) {
    kill();
    throw error;
  }
}

/** ⚠ How long a maximise gets to draw the File Explorer before a probe carries on. */
const MAXIMISE_MS = 10_000;

/**
 * ⛔ **Maximises the window, and waits until the File Explorer is drawn.**
 *
 * ▶ Every caller maximises for the same reason: the default window is under the
 * width at which the explorer region collapses (`COLLAPSE_BREAKPOINTS` in
 * `src/state/layout.ts`), so there is no Add button anywhere on screen — and a
 * probe standing in the wrong place measures nothing and reports it as fast.
 *
 * ⚠ **Waits for the thing, not for a guessed number of seconds.** This was a
 * fixed 1.2 s sleep in three places. It now waits for the viewport to grow AND
 * for the explorer's browser to be in the page — the width alone would not do,
 * because the layout re-renders after the resize lands, not with it.
 *
 * ⚠ **Bounded, and a miss is a warning rather than a throw**, exactly as the
 * sleep never failed: a producer who hid the explorer by preference still gets
 * a probe run, and the probe's own checks say what is not on screen.
 */
export async function maximise(page) {
  const before = await page.evaluate(async () => {
    const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
    if (!invoke || (await invoke('window_is_maximized', {}))) return null;
    const width = globalThis.innerWidth;
    await invoke('window_toggle_maximize', {});
    return width;
  });
  if (before === null) return;

  await page
    .waitForFunction(
      (was) =>
        globalThis.innerWidth > was &&
        globalThis.document.querySelector('[data-testid="browser"]') !== null,
      before,
      { timeout: MAXIMISE_MS, polling: 100 },
    )
    .catch(() => {
      console.log(`  ⚠ maximised, and the File Explorer was not drawn within ${MAXIMISE_MS} ms`);
    });
}

/**
 * ⛔ **Replaces a named section of `Live-To-Do.md`, or adds it at the top.**
 *
 * ⚠ **Matched by a heading pattern rather than by exact text**, so a section is
 * replaced rather than accumulated when the version or the date in its heading
 * changes. ▶ That is how the previous walkthrough would otherwise have survived
 * a version bump and sat under the new one, both looking current.
 */
export function replaceSection(headingPattern, section) {
  const doc = join(ROOT, 'Live-To-Do.md');
  const existing = readFileSync(doc, 'utf8');
  const previous = headingPattern.exec(existing);
  const at = previous === null ? -1 : previous.index;
  const next = at === -1 ? -1 : existing.indexOf('\n## ', at + previous[0].length);
  const updated =
    at === -1
      ? `${section}\n${existing}`
      : existing.slice(0, at) + section + (next === -1 ? '' : existing.slice(next + 1));
  writeFileSync(doc, updated);
}
