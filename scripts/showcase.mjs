#!/usr/bin/env node
/**
 * ⛔⛔ **EVERY FEATURE FILMED IN THE REAL APP** (the standing rule of 2026-10-05,
 * *"Wavelyne adopts MIDI Master's recorder … when it next documents a
 * feature"*; TASK-679B, the owner, 2026-11-14: *"ensure that you create a demo
 * video like Freally MIDI Master just got done doing for Wavelyne"*).
 *
 * For each tour in `showcase/`, starts the **release** application — the
 * binary a producer runs, its WebView2, its engine — on a scratch profile,
 * answers its first run off camera, and hands the window to the tour, a
 * Playwright test that drives it over the Chrome DevTools Protocol with a drawn
 * hand (`showcase/director.ts`). Each tour writes one looping WebM, with a
 * poster, to `target/showcase/videos/`; a promo tour writes its marks beside it
 * for `npm run promo`.
 *
 *   npm run showcase                    every feature tour (not the promos)
 *   npm run showcase -- eq limiter      the tours whose file names hold a word
 *   npm run showcase -- promo           the three promo stories (`npm run promo` films these)
 *   npm run showcase -- --dry-run       say every step, start nothing
 *   npm run showcase -- --audible       film even when the app's sound could not be muted
 *
 * Freally MIDI Master's recorder (its `scripts/showcase.mjs`, `showcase/`),
 * ported. ▶ What is Wavelyne's own is reused, never copied a second time:
 * the launch, the attach and the scratch profile's folders are
 * `scripts/lib/shipped-app.mjs`' (`driveShippedApp`, `scratchProfile`,
 * `ownersProfile`); the empty profile, the main window, the first run (the
 * splash, the EULA read to its end and agreed, the update question answered
 * *No*, the window maximised), the theme through Settings, the guard's ears
 * and the owner's folders measured before and after are
 * `scripts/lib/probe-window.mjs`' (`freshProfile`, `mainWindow`, `firstRun`,
 * `setTheme`, `listen`, `guardLines`, `footprint`, `differences`).
 *
 * ⚠ **A fresh app for every tour**, so each video opens on a first launch's
 * defaults rather than on whatever the tour before it left behind.
 *
 * ⛔ **A SCRATCH PROFILE, NEVER THE OWNER'S** (`target/showcase/profile`): the
 * application's store, WebView2's profile, its `TEMP`, and — where a story
 * opens Freally MIDI Master inside Wavelyne — MIDI Master's store and web view
 * all land there (`launchVars`). The run ends by checking his own folders
 * (`ownerFolders`: Wavelyne's two and MIDI Master's two) changed by not one
 * file. It refuses to start while an Wavelyne is open: Wavelyne is
 * single-instance, and the open one — his — would be handed the launch.
 *
 * ⛔ **The panels docked, off camera.** Since TASK-398B the Explorer and the
 * Editor start as windows of their own, each a page of its own; a take films
 * one page. So each is docked into the main window by its own ⇲ before the
 * camera rolls (`DOCKED`), as a producer may — on the scratch profile only.
 *
 * ⛔ **Silent.** Wavelyne's release build has no dummy audio backend, so the
 * application's own audio sessions are muted in Windows for the whole take and
 * put back before it closes (`scripts/lib/mute-app.mjs`); a tour does not start
 * until its session is muted. **English**: one video per feature, shared by
 * every language of the site.
 *
 * ⛔ **Every take is guarded** (TASK-679B's *Verify*: *"with no guard line"*):
 * a console error, an uncaught page error, a failed IPC call or a crash report
 * (`crash_list`) while it was filmed fails the tour, and says which.
 *
 * ⚠ **Started maximised, before the camera rolls.** The window is maximised by
 * the first run (`firstRun`, as every probe does) and the layout waits for the
 * File Explorer to draw; the camera starts afterwards, so no take shows it.
 *
 * ⚠ Windows only: CDP rides WebView2 (`shipped-app.mjs`).
 * ⚠ It never builds the application: build the release app first
 * (`npm run tauri:build`). A stale one is refused, as the probes refuse it.
 */

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { pathToFileURL } from 'node:url';

import { ROOT } from './lib/files.mjs';
import { PAGE_SILENT, muteApp } from './lib/mute-app.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';

/** ⚠ Not one the probes use (9223–9238). `SHOWCASE_CDP_PORT` moves it. */
export const PORT = Number(process.env.SHOWCASE_CDP_PORT ?? 9244);
/**
 * ⛔ **Freally MIDI Master's own debugger, inside Wavelyne** (the promo of a
 * beat to a song films its window). Its editor is a native window of the
 * plugin sandbox (`wavelyne-hostproc`) drawn by its own WebView2, never a page
 * of Wavelyne's: MIDI Master opens a debugger on `FMM_WEBVIEW_CDP_PORT`
 * (`nih-plug-webview`, its `cdp` feature, in the pinned build), which the
 * sandbox inherits from the application. `SHOWCASE_PLUGIN_CDP_PORT` moves it.
 */
export const PLUGIN_PORT = Number(process.env.SHOWCASE_PLUGIN_CDP_PORT ?? 9245);
/**
 * ⛔ **The window keeps painting while another covers it** (Freally MIDI
 * Master's recorder, 2026-10-12): a covered window is otherwise backgrounded,
 * and a screencast of it stops — the owner may use the screen during a take,
 * and MIDI Master's own window covers Wavelyne's in the song's story. ⚠ Three
 * switches of their own, never a `--disable-features` list, so nothing here
 * collides with the one the application gives its windows (TASK-679A).
 */
export const PAINT_WHEN_COVERED = Object.freeze([
  '--disable-backgrounding-occluded-windows',
  '--disable-renderer-backgrounding',
  '--disable-background-timer-throttling',
]);

/** The panels docked into the main window before the camera rolls, so one page holds the story. */
export const DOCKED = Object.freeze(['explorer', 'editor']);
/** The first run: the splash, the EULA, the audio device. */
const BOOT_MS = 120_000;
/** How long the app's audio session gets to appear to be muted. */
const MUTE_MS = 30_000;

export const SHOWCASE = join(ROOT, 'target', 'showcase');
export const VIDEOS = join(SHOWCASE, 'videos');
const PROFILE = join(SHOWCASE, 'profile');
const PROFILE_MARK = join(SHOWCASE, '.showcase-profile');
const HOLD = join(SHOWCASE, '.mute-hold');
const TOURS = join(ROOT, 'showcase');
const CONFIG = 'playwright.showcase.config.ts';
const PLAYWRIGHT = join(ROOT, 'node_modules', '@playwright', 'test', 'cli.js');

/**
 * ⛔ **Which tours run**: every `*.tour.ts` but the promos when no word is
 * given; otherwise each whose file name holds one of the words.
 *
 * @param {readonly string[]} names the files in `showcase/`
 * @param {readonly string[]} words
 */
export function tourFiles(names, words) {
  return names
    .filter((name) => name.endsWith('.tour.ts'))
    .filter((name) =>
      words.length === 0 ? !name.startsWith('promo-') : words.some((word) => name.includes(word)),
    )
    .sort();
}

/** The tour's video's name: its file's, without `.tour.ts`. */
export const takeName = (tour) => tour.replace(/\.tour\.ts$/, '');

/**
 * ⛔ **What one tour's filming does, step by step** — printed by `--dry-run`
 * and by `npm run promo -- --dry-run`, and the order `film` keeps.
 *
 * @param {string} tour
 * @param {{ exe: string, port?: number, audible?: boolean }} options
 */
export function tourSteps(tour, { exe, port = PORT, audible = false }) {
  const at = (path) => relative(ROOT, path).replaceAll('\\', '/');
  return [
    `an empty scratch profile: ${at(PROFILE)} (only ever deleted while ${at(PROFILE_MARK)} says this script made it)`,
    audible
      ? '⚠ --audible: the app is NOT muted; its sound reaches the speakers'
      : `mute the app's own audio sessions in Windows while it runs (scripts/lib/mute-app.ps1 -Exe ${exe})`,
    `launch ${exe}, WebView2's debugger on port ${port}, on the scratch profile (driveShippedApp),`,
    `  its TEMP and TMP in the profile too, and MIDI Master's debugger on ${PLUGIN_PORT} (FMM_WEBVIEW_CDP_PORT)`,
    `  painting while covered: ${PAINT_WHEN_COVERED.join(' ')}`,
    'the main window, past the splash; the guard listens from here (listen)',
    audible
      ? 'no mute to wait for'
      : `wait up to ${MUTE_MS / 1000} s for the app's audio session to be muted, else refuse the take`,
    'the first run, off camera: the EULA read to its end and agreed, updates answered No, the window maximised (firstRun)',
    'the dark theme through Settings ▸ Appearance (setTheme)',
    `the ${DOCKED.join(' and ')} docked into the main window, off camera (each window's ⇲, panel-attach)`,
    `the tour: node ${at(PLAYWRIGHT)} test --config ${CONFIG} showcase/${tour}`,
    `  (SHOWCASE_CDP=http://127.0.0.1:${port}, SHOWCASE_PLUGIN_CDP=http://127.0.0.1:${PLUGIN_PORT},`,
    `   SHOWCASE_PAGE=<the main window>, SHOWCASE_OUT=${at(VIDEOS)}, SHOWCASE_SCRATCH=${at(PROFILE)})`,
    `  → ${at(join(VIDEOS, `${takeName(tour)}.webm`))} and .jpg${tour.startsWith('promo-') ? ', and its marks in .json' : ''}`,
    'the guard: no console or page error, no failed IPC call, no crash report (crash_list)',
    'the transport stopped, every note off, the sound put back as it was, the app and its children closed',
  ];
}

/**
 * A plan's lines, numbered: a line that starts with a space goes on the step
 * above it, unnumbered.
 *
 * @param {readonly string[]} lines
 * @param {string} indent
 */
export function numbered(lines, indent) {
  let n = 0;
  return lines.map((line) =>
    line.startsWith(' ') ? `${indent}   ${line}` : `${indent}${(n += 1)}. ${line}`,
  );
}

/** The release app's state in a line: present and current, or why not. */
export function exeSaid(exe) {
  const problem = staleExeProblem(exe, ROOT);
  if (problem !== null) return problem;
  return `the release app: ${exe} (built ${new Date(statSync(exe).mtimeMs).toISOString()}, current)`;
}

/** Waits `ms`. */
const pause = (ms) => new Promise((settle) => setTimeout(settle, ms));

/**
 * The profile emptied for the next tour. ⚠ Retried: WebView2's helpers let go
 * of it a moment after the application's own process is gone.
 */
async function emptyProfile(freshProfile) {
  for (let attempt = 0; ; attempt++) {
    try {
      freshProfile(PROFILE, PROFILE_MARK, 'scripts/showcase.mjs');
      return;
    } catch (error) {
      if (attempt >= 20 || !/EPERM|EBUSY|ENOTEMPTY/.test(String(error))) throw error;
      await pause(500);
    }
  }
}

/** Runs the tour's Playwright test, with the event loop free for the guard's ears. */
function runTour(tour, env) {
  return new Promise((resolve) => {
    const child = spawn(
      process.execPath,
      [PLAYWRIGHT, 'test', '--config', CONFIG, `showcase/${tour}`],
      { cwd: ROOT, stdio: 'inherit', env },
    );
    child.on('close', (code) => resolve(code ?? 1));
    child.on('error', () => resolve(1));
  });
}

/**
 * ⛔ **Every folder of the owner's a run must leave alone**, measured before and
 * after: Wavelyne's store and WebView2 profile (`ownersProfile`), and — since
 * the promo of a beat to a song opens Freally MIDI Master inside Wavelyne —
 * MIDI Master's own store and the legacy profile its web view would otherwise
 * MOVE into a fresh one (`nih-plug-webview`'s `web_data_dir_named`, which reads
 * `%TEMP%`: the reason the launch's `TEMP` is the scratch profile's too).
 *
 * @param {{ store: string | null, webview: string | null }} wavelyne
 * @param {NodeJS.ProcessEnv} [env] the environment as the run found it
 */
export function ownerFolders(wavelyne, env = process.env) {
  return [
    wavelyne.store,
    wavelyne.webview,
    env.APPDATA ? join(env.APPDATA, 'Freally MIDI Master') : null,
    env.TEMP ? join(env.TEMP, 'freally-midi-master-webview') : null,
  ].filter((dir) => dir !== null);
}

/**
 * ⛔ **The variables the launch adds to what `launchPlan` sets**, for the
 * scratch profile at `profile`: `TEMP` and `TMP` (MIDI Master's web view moves
 * a legacy `%TEMP%` profile into a fresh one; the plugin sandbox works in
 * `temp_dir()`), and MIDI Master's debugger port.
 *
 * ⚠ `WEBVIEW2_USER_DATA_FOLDER` stays `launchPlan`'s, and stays set: Tauri
 * pins Wavelyne's WebView2 profile to the Windows known folder
 * (`app_local_data_dir()` → `dirs::data_local_dir()`, tauri 2.12.5's
 * `manager/webview.rs`), which no `LOCALAPPDATA` moves — without it the run
 * would open the owner's own `EBWebView`. The plugin sandbox no longer inherits
 * it (`wavelyne-host`'s `HOST_ONLY_ENV`), so MIDI Master's web view keeps its
 * own profile, under the scratch `APPDATA`.
 *
 * @param {string} profile
 * @param {number} pluginPort
 */
export function launchVars(profile, pluginPort) {
  const temp = join(profile, 'Temp');
  return { TEMP: temp, TMP: temp, FMM_WEBVIEW_CDP_PORT: String(pluginPort) };
}

/**
 * Sets `vars` in this process's environment — where `launchPlan` copies the
 * child's from — and answers how to put them back.
 */
function withVars(vars) {
  const was = Object.fromEntries(Object.keys(vars).map((key) => [key, process.env[key]]));
  Object.assign(process.env, vars);
  return () => {
    for (const [key, value] of Object.entries(was)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  };
}

/**
 * ⛔ **Docks a panel into the main window, off camera**, the way a producer
 * does: its titlebar key shows its window, and that window's ⇲ docks it
 * (`dockPanel`: remembered, and shown). Only ever on the scratch profile.
 */
async function dockIn(win, id, { openPanel, windowOf, poll }) {
  if (
    await win
      .getByTestId(`region-${id}`)
      .isVisible()
      .catch(() => false)
  )
    return;
  await openPanel(win, id);
  const panel = await poll(
    () => windowOf(win, id),
    (found) => found !== null,
    15_000,
  );
  if (panel === null) throw new Error(`the ${id} window never appeared to be docked`);
  await panel.page.getByTestId('panel-attach').click();
  await win.getByTestId(`region-${id}`).waitFor({ state: 'visible', timeout: 15_000 });
}

/**
 * ⛔ **One tour**: a fresh profile, the app muted and started, its first run,
 * the panels docked, the tour, the guard, the app closed. Answers whether it
 * was filmed clean.
 */
async function film(tour, { exe, audible, lib }) {
  const window = lib.window;
  const { driveShippedApp } = lib.shipped;
  const name = takeName(tour);
  const video = join(VIDEOS, `${name}.webm`);
  const started = Date.now();
  console.log(`\nshowcase: ${tour}`);

  await emptyProfile(window.freshProfile);
  const vars = launchVars(PROFILE, PLUGIN_PORT);
  mkdirSync(vars.TEMP, { recursive: true });
  // ⛔ From before the launch to after the close: the application, its plugin
  // sandbox and this run's own temporary files all take the scratch TEMP.
  const restoreVars = withVars(vars);
  const quiet = audible ? null : muteApp({ exe, hold: HOLD });
  let launch = null;
  let win = null;
  try {
    launch = await driveShippedApp(PORT, {
      exe,
      profile: PROFILE,
      readySelector: null,
      // ⛔ The page silenced by the browser (mute-app leaves WebView2's shared runtime alone).
      browserArgs: [...PAINT_WHEN_COVERED, ...(audible ? [] : [PAGE_SILENT])],
    });
    win = await window.mainWindow(launch.page, BOOT_MS);
    const ears = window.listen(win);
    if (quiet !== null) await quiet.firstMuted(MUTE_MS);
    const scrims = await window.firstRun(win, BOOT_MS);
    if (scrims.length > 0)
      throw new Error(`the first run left ${scrims.join(', ')} over the window`);
    await window.setTheme(win, 'dark');
    for (const id of DOCKED) await dockIn(win, id, window);

    const code = await runTour(tour, {
      ...process.env,
      SHOWCASE_CDP: `http://127.0.0.1:${PORT}`,
      SHOWCASE_PLUGIN_CDP: `http://127.0.0.1:${PLUGIN_PORT}`,
      SHOWCASE_PAGE: win.url(),
      SHOWCASE_OUT: VIDEOS,
      // where a tour may write (its export folder): inside the scratch profile
      SHOWCASE_SCRATCH: PROFILE,
    });
    if (code !== 0 && launch.child.exitCode !== null) {
      console.error(`showcase: ${tour}: the app's window was closed during the take`);
    }

    const { results, check } = window.checker();
    check(`${name}: the tour ran to its end`, code === 0, `Playwright exited ${code}`);
    check(
      `${name}: the video was written`,
      existsSync(video) && statSync(video).mtimeMs >= started,
      video,
    );
    window.guardLines(check, ears);
    const crashes = await window.invoke(win, 'crash_list').catch((error) => String(error));
    check(
      `${name}: no crash report (crash_list)`,
      Array.isArray(crashes) && crashes.length === 0,
      Array.isArray(crashes) ? `${crashes.length} report(s)` : crashes,
    );
    return results.every((result) => result.ok);
  } finally {
    if (win !== null) {
      // ⚠ Silence first, then the sound put back: a take left playing would be heard.
      await window.invoke(win, 'transport_stop').catch(() => {});
      await window.invoke(win, 'note_all_off').catch(() => {});
    }
    if (quiet !== null) {
      const restored = await quiet.restore();
      if (quiet.sessions() > 0 && restored === null) {
        console.error(
          "⛔ showcase: the app's sound may still be muted in Windows: run " +
            'scripts/lib/mute-app.ps1 -Exe <the release exe> -List, and unmute it in the volume mixer',
        );
      }
    }
    launch?.kill();
    // the window lets go of the profile a beat after its process is gone
    await pause(1500);
    restoreVars();
  }
}

async function main() {
  const argv = process.argv.slice(2);
  const dryRun = argv.includes('--dry-run');
  const audible = argv.includes('--audible');
  const words = argv.filter((word) => !word.startsWith('--'));
  const tours = tourFiles(readdirSync(TOURS), words);
  if (tours.length === 0) {
    console.error(`showcase: no tour matches ${words.join(', ') || '(any)'}`);
    process.exit(1);
  }

  const shipped = await import('./lib/shipped-app.mjs');
  const exe = shipped.shippedExe();
  const mine = ownerFolders(shipped.ownersProfile());

  if (dryRun) {
    console.log('showcase --dry-run: nothing is started\n');
    console.log(exeSaid(exe));
    console.log(`the owner's folders, measured before and after: ${mine.join(', ')}`);
    for (const tour of tours) {
      console.log(`\n${tour}`);
      for (const line of numbered(tourSteps(tour, { exe, audible }), '  ')) console.log(line);
    }
    console.log(`\nthen: the owner's folders compared; ${tours.length} tour(s) to ${VIDEOS}`);
    return;
  }

  if (process.platform !== 'win32') {
    console.error(
      `showcase: the tours drive WebView2 over CDP, which needs Windows (this is ${process.platform})`,
    );
    process.exit(1);
  }
  const problem = staleExeProblem(exe, ROOT);
  if (problem !== null) {
    console.error(problem);
    process.exit(1);
  }
  if (shipped.wavelyneIsRunning()) {
    console.error(
      '⛔ showcase: an Wavelyne is open: close it first (a launch would reach its profile)',
    );
    process.exit(1);
  }

  const window = await import('./lib/probe-window.mjs');
  const before = mine.map((dir) => window.footprint(dir));
  mkdirSync(VIDEOS, { recursive: true });

  let failed = 0;
  for (const tour of tours) {
    try {
      if (!(await film(tour, { exe, audible, lib: { window, shipped } }))) failed += 1;
    } catch (error) {
      console.error(`showcase: ${tour}: ${error instanceof Error ? error.message : String(error)}`);
      failed += 1;
    }
  }
  rmSync(HOLD, { force: true });

  await pause(2000);
  const after = mine.map((dir) => window.footprint(dir));
  const touched = mine.flatMap((_, i) => window.differences(before[i], after[i]));
  if (touched.length > 0) {
    console.error(
      `\n⛔ showcase: the owner's own folders changed during the run: ${touched.slice(0, 5).join(' | ')}`,
    );
  } else {
    const entries = after.reduce((sum, seen) => sum + seen.size, 0);
    console.log(
      `\nshowcase: the owner's own folders are untouched (${mine.length} folders, ${entries} entries compared)`,
    );
  }
  console.log(`showcase: ${tours.length - failed} of ${tours.length} filmed clean, in ${VIDEOS}`);
  process.exit(failed === 0 && touched.length === 0 ? 0 : 1);
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main();
}
