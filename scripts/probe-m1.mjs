#!/usr/bin/env node
/**
 * ⛔⛔ **PHASE M1, IN THE RELEASE WINDOW** — what the phase changed that a
 * user can see, driven over CDP in the binary a user runs.
 *
 * ▶ TASK-337, TASK-150C's last Verify: *a right-clicked audio clip becomes its
 * notes in the release app*. And the release-window looks of TASK-339 (the
 * fleet cursor), TASK-340 (toggles under the pointer) and TASK-342 (the
 * About). ⛔ Reticle cannot see this window (`CLAUDE.md`: `freezePrototype`
 * stops its SDK loading), so CDP is how it is driven.
 *
 * Every check is one `PASS`/`FAIL` line, and so are the guard (console errors,
 * page errors, failed IPC calls) and the scratch profile's proof of itself.
 * Exits 1 on any `FAIL`.
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * - The application runs on a **scratch profile** in `<out>/profile`
 *   (`driveShippedApp`'s `profile`): its preferences, the EULA it accepts,
 *   its recent list, its takes and WebView2's profile all land there. The run
 *   then checks the owner's own two folders changed by not one file.
 * - The project it opens is a fixture written into `<out>/fixture` by
 *   `crates/wavelyne-app/examples/probe_project.rs`: a melody it renders
 *   itself, never a downloaded or a user's file.
 * - ⚠ It refuses to start while an Wavelyne is open: Wavelyne is single
 *   instance, and the open one would be handed the project.
 * - ⚠ It plays nothing, but the engine opens the real audio device: the app
 *   has no dummy backend to ask for (Phase MR's app leg needs one).
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it. A missing exe, or one older than the newest file the
 * release build reads (the code, `public/`, the splash, the icons, the
 * sidecars and what `tauri.conf.json` bundles: `scripts/lib/release-inputs.mjs`),
 * is said in a sentence and nothing is driven: a verdict about a stale binary
 * is a verdict about a different product.
 *
 * Usage:
 *   node scripts/probe-m1.mjs <out>                 the release app
 *   node scripts/probe-m1.mjs <out> --debug-build   ⚠ the debug exe over
 *     `npm run dev`: proves the probe, never the product
 */

import { spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';

import { ROOT } from './lib/files.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';
import {
  driveShippedApp,
  maximise,
  ownersProfile,
  scratchProfile,
  shippedExe,
} from './lib/shipped-app.mjs';

/** ⚠ Not one the other probes use (9223–9228, 9231). */
const PORT = 9232;

/** ⚠ A first run on an empty profile: the splash, the EULA, a plugin scan with no cache. */
const BOOT_MS = 120_000;

/** How long one conversion may take, reading to writing. */
const CONVERT_MS = 120_000;

/** The ring over something pressable, and pressed (`HOVER`, `PRESS` in `src/cursor-kit/cursor.js`). */
const HOVER = 1.45;
const PRESS = 0.78;

const PPQ = 960;

// ── The arguments ──────────────────────────────────────────────────────────

const OUT_ARG = process.argv[2];
const DEBUG_BUILD = process.argv.includes('--debug-build');
if (OUT_ARG === undefined || OUT_ARG.startsWith('--')) {
  console.error('usage: node scripts/probe-m1.mjs <out folder> [--debug-build]');
  process.exit(2);
}
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const FIXTURE = join(OUT, 'fixture');
const PROFILE = join(OUT, 'profile');
/** ⛔ What makes `PROFILE` this probe's to delete. See `freshProfile`. */
const MARK = join(PROFILE, '.probe-m1-profile');

const results = [];
const check = (name, ok, detail = '') => {
  results.push({ name, ok });
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `  — ${detail}` : ''}`);
};

// ── Before anything is launched ────────────────────────────────────────────

/**
 * ⛔ **An empty profile, so the run is a first run every time.**
 *
 * ⚠ A folder is only ever deleted when it carries this probe's mark: `<out>`
 * comes from the command line, and `<out>/profile` could be somebody's.
 */
function freshProfile() {
  if (existsSync(PROFILE)) {
    if (!existsSync(MARK)) {
      throw new Error(`${PROFILE} is there and this probe did not make it: choose another <out>`);
    }
    rmSync(PROFILE, { recursive: true, force: true });
  }
  mkdirSync(PROFILE, { recursive: true });
  writeFileSync(MARK, 'scripts/probe-m1.mjs made this folder and deletes it on its next run\n');
}

/** ⛔ The fixture, built and run through cargo. Answers its `expected.json`. */
function buildFixture() {
  console.log('▶ the fixture: cargo run -p wavelyne-app --example probe_project');
  const made = spawnSync(
    'cargo',
    ['run', '-p', 'wavelyne-app', '--example', 'probe_project', '--', FIXTURE],
    {
      cwd: ROOT,
      stdio: 'inherit',
      // ⚠ Four jobs unless the caller says otherwise: this machine is shared
      // with other sessions' CI (`~/.claude/CLAUDE.md`).
      env: { ...process.env, CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS ?? '4' },
    },
  );
  if (made.status !== 0) throw new Error(`the fixture was not made (cargo exited ${made.status})`);
  return JSON.parse(readFileSync(join(FIXTURE, 'expected.json'), 'utf8'));
}

/**
 * Every file and folder under `dir`, with its size and time: what "not one
 * file changed" is measured against.
 */
function footprint(dir) {
  const seen = new Map();
  if (dir === null || !existsSync(dir)) return seen;
  const visit = (at) => {
    let entries = [];
    try {
      entries = readdirSync(at, { withFileTypes: true });
    } catch {
      return; // ⚠ A folder locked or gone mid-walk; what was read is still compared.
    }
    for (const entry of entries) {
      const path = join(at, entry.name);
      if (entry.isDirectory()) {
        seen.set(path, 'folder');
        visit(path);
        continue;
      }
      try {
        const { size, mtimeMs } = statSync(path);
        seen.set(path, `${size}:${mtimeMs}`);
      } catch {
        /* gone between the listing and the stat */
      }
    }
  };
  visit(dir);
  return seen;
}

/** What differs between two footprints, as sentences. */
function differences(before, after) {
  const out = [];
  for (const [path, was] of after) {
    if (!before.has(path)) out.push(`new ${path}`);
    else if (before.get(path) !== was) out.push(`changed ${path}`);
  }
  for (const path of before.keys()) if (!after.has(path)) out.push(`gone ${path}`);
  return out;
}

/** The strings a check expects, in the language the window chose. */
function catalog(lang) {
  const at = (code) => join(ROOT, 'src', 'i18n', 'locales', `${code}.json`);
  const file = existsSync(at(lang)) ? at(lang) : at('en');
  if (file === at('en') && lang !== 'en') console.log(`  ⚠ no catalog for "${lang}"; English used`);
  return JSON.parse(readFileSync(file, 'utf8'));
}

// ── In the window ──────────────────────────────────────────────────────────

/**
 * ⛔ **The main window, not the splash.** Both are pages of one WebView2
 * browser on a first run, and which one `pages()[0]` is depends on which
 * opened first.
 */
async function mainWindow(page) {
  const context = page.context();
  const deadline = Date.now() + BOOT_MS;
  for (;;) {
    const main = context.pages().find((candidate) => !candidate.url().includes('splash'));
    if (main !== undefined) return main;
    if (Date.now() > deadline) throw new Error(`no main window within ${BOOT_MS} ms`);
    await context.waitForEvent('page', { timeout: 1000 }).catch(() => {});
  }
}

/** Calls a command from the page, through the runtime the page really uses. */
function invoke(page, command, args) {
  return page.evaluate(
    ({ command, args }) => globalThis.__TAURI_INTERNALS__.invoke(command, args),
    { command, args },
  );
}

/** The tracks the arrangement draws: `{ id, kind }`, top to bottom. */
function trackHeaders(page) {
  return page.evaluate(() =>
    [...globalThis.document.querySelectorAll('[data-testid^="track-header-"]')].map((header) => ({
      id: header.getAttribute('data-testid').slice('track-header-'.length),
      kind: header.getAttribute('data-kind'),
    })),
  );
}

/** Every clip on a track, as the arrangement reads them. */
function clipsOn(page, track) {
  return invoke(page, 'arrangement_clips', { tracks: [track], fromTick: 0, toTick: PPQ * 4 * 512 });
}

/**
 * ⛔ **Right-clicks the first clip on `track` and leaves its menu open.**
 *
 * ⚠ The arrangement is one canvas, so a clip has no element to click. The row
 * is the track header's height (the two scroll together), and the clip starts
 * at the first bar, so a few points along the row find it whatever the zoom.
 * Answers whether a menu with a *convert* entry opened.
 */
async function openClipMenu(page, track) {
  const header = await page.getByTestId(`track-header-${track}`).boundingBox();
  const canvas = await page.getByTestId('arrangement-canvas').boundingBox();
  if (header === null || canvas === null) return false;
  const y = header.y + header.height / 2;
  for (const dx of [40, 80, 140, 220, 320]) {
    await page.mouse.click(canvas.x + dx, y, { button: 'right' });
    const menu = page.getByTestId('clip-menu');
    const open = await menu
      .waitFor({ state: 'visible', timeout: 1500 })
      .then(() => true)
      .catch(() => false);
    if (open && (await page.getByTestId('clip-menu-convert').count()) > 0) return true;
    if (open) await page.keyboard.press('Escape');
  }
  return false;
}

/**
 * ⛔ **Presses the open menu's convert entry and waits for the conversion to
 * end.** Answers `{ label, byMouse, sawProgress, outcome, said }`.
 *
 * ⛔⛔ **The mouse first, as a producer presses it, and the keyboard only if
 * the mouse did nothing.** ▶ The first dry run (2026-10-28, the debug build)
 * found the click never reaching the entry: the menu is drawn inside the
 * arrangement's surface, so the press bubbles to its `onPointerDown`, which
 * selects the clip under the menu and takes `setPointerCapture` — and the
 * `click` then lands on the surface, not on the button. The menu stays open
 * and nothing is converted. ⚠ `byMouse` says which it was, as its own line;
 * the keyboard (focus is in the menu, Enter presses it) carries the run on, so
 * the conversion itself is still checked.
 *
 * ⚠ The bar is up only while the engine converts, and a short clip can be
 * read and heard between two polls, so seeing it is said rather than required.
 * ⛔ The end is the result or the error: `ConvertBar` draws one of them only
 * once the step is gone.
 */
async function convert(page) {
  const menu = page.getByTestId('clip-menu');
  const entry = page.getByTestId('clip-menu-convert');
  const label = ((await entry.textContent()) ?? '').trim();
  // ⚠ Choosing closes the menu (`ClipMenu`'s `convert`), so a menu still open
  // is a press that never arrived.
  const closes = () =>
    menu
      .waitFor({ state: 'detached', timeout: 2000 })
      .then(() => true)
      .catch(() => false);
  await entry.click();
  const byMouse = await closes();
  if (!byMouse) {
    await entry.focus();
    await page.keyboard.press('Enter');
    await closes();
  }
  const bar = page.locator(
    '[data-testid="convert-progress"], [data-testid="convert-result"], [data-testid="convert-error"]',
  );
  await bar
    .first()
    .waitFor({ state: 'visible', timeout: 10_000 })
    .catch(() => {});
  const sawProgress = (await page.getByTestId('convert-progress').count()) > 0;
  const ended = page.locator('[data-testid="convert-result"], [data-testid="convert-error"]');
  await ended.first().waitFor({ state: 'visible', timeout: CONVERT_MS });
  const outcome = (await ended.first().getAttribute('data-testid')) ?? '';
  const said = ((await ended.first().textContent()) ?? '').trim();
  return { label, byMouse, sawProgress, outcome, said };
}

/** ⚠ Clears the last result, so the next conversion's is not mistaken for it. */
async function dismissResult(page) {
  const bar = page.locator('[data-testid="convert-result"], [data-testid="convert-error"]');
  if ((await bar.count()) === 0) return;
  await bar.first().locator('button').last().click();
  await bar.first().waitFor({ state: 'detached', timeout: 5000 });
}

/**
 * ⛔ **How a toggle is painted right now, beside the colours it may be.**
 *
 * ⚠ The palette is resolved by a span in the toggle's own parent, so it is
 * the variables as they stand there (the theme, any override on the way
 * down), not a guess at what `tokens.css` says. ⚠ And it waits for the
 * toggle's own transitions to finish: a colour read mid-fade is neither.
 */
function paint(page, testId) {
  return page.evaluate(async (id) => {
    const doc = globalThis.document;
    const toggle = doc.querySelector(`[data-testid="${id}"]`);
    await Promise.all(toggle.getAnimations().map((a) => a.finished.catch(() => {})));
    const swatch = doc.createElement('span');
    toggle.parentElement.append(swatch);
    const colour = (variable) => {
      swatch.style.color = `var(${variable})`;
      return globalThis.getComputedStyle(swatch).color;
    };
    const palette = {
      gray: colour('--color-text-2'),
      white: colour('--color-text'),
      ink: colour('--color-primary-ink'),
      primary: colour('--color-primary'),
    };
    swatch.remove();
    const style = globalThis.getComputedStyle(toggle);
    return {
      pressed: toggle.getAttribute('aria-pressed'),
      color: style.color,
      background: style.backgroundColor,
      palette,
    };
  }, testId);
}

/** ⛔ The ring's own state and its two scales, once its transitions settle. */
function ring(page) {
  return page.evaluate(async () => {
    const doc = globalThis.document;
    const box = doc.querySelector('.freally-cursor');
    if (box === null) return null;
    const grow = box.querySelector('.freally-cursor-grow');
    const press = box.querySelector('.freally-cursor-press');
    await Promise.all(
      [grow, press].flatMap((el) => el.getAnimations().map((a) => a.finished.catch(() => {}))),
    );
    const scale = (el) => {
      const t = globalThis.getComputedStyle(el).transform;
      return t === 'none' ? 1 : new globalThis.DOMMatrixReadOnly(t).a;
    };
    return {
      shown: box.hasAttribute('data-shown'),
      native: box.hasAttribute('data-native'),
      hover: box.hasAttribute('data-hover'),
      pressed: box.hasAttribute('data-pressed'),
      grow: scale(grow),
      press: scale(press),
    };
  });
}

/** A neutral place for the pointer: the empty ground low on the arrangement. */
async function parkPointer(page) {
  const canvas = await page.getByTestId('arrangement-canvas').boundingBox();
  if (canvas !== null)
    await page.mouse.move(canvas.x + canvas.width * 0.6, canvas.y + canvas.height - 12);
}

const near = (a, b) => Math.abs(a - b) < 0.02;

// ── The run ────────────────────────────────────────────────────────────────

async function main() {
  const exe = DEBUG_BUILD ? join(ROOT, 'target', 'debug', 'freally-wavelyne.exe') : shippedExe();
  if (DEBUG_BUILD) {
    console.log(
      '⚠ DRY RUN on the debug build over `npm run dev`: it proves the probe, NOT the product.',
    );
    const served = await fetch('http://127.0.0.1:1420/').then(
      (answer) => answer.ok,
      () => false,
    );
    if (!served)
      throw new Error('--debug-build loads http://127.0.0.1:1420: start `npm run dev` first');
  } else {
    const problem = staleExeProblem(exe, ROOT);
    if (problem !== null) {
      console.error(problem);
      process.exit(1);
    }
  }

  mkdirSync(SHOTS, { recursive: true });
  freshProfile();
  const expected = buildFixture();
  const shot = (name) => join(SHOTS, `${name}.png`);

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };

  const { page, kill } = await driveShippedApp(PORT, {
    exe,
    profile: PROFILE,
    args: [expected.project],
    // ⛔ A fresh profile is a first run: the transport is behind the EULA.
    readySelector: null,
  });

  const errors = [];
  const calls = [];
  try {
    const win = await mainWindow(page);

    // ── The guard's ears, before anything is pressed ──
    // ⚠ Attached once the window is found, so a console error from the first
    // moments of the boot is not heard; everything this probe does is.
    win.on('console', (message) => {
      if (message.type() === 'error') errors.push(`console: ${message.text()}`);
    });
    win.on('pageerror', (error) => errors.push(`page: ${String(error)}`));
    // ▶ Tauri 2 posts each command to http://ipc.localhost/<command> and says
    // a refusal in a `Tauri-Response: error` header, with a 200.
    const commandOf = (url) =>
      decodeURIComponent(url.split('ipc.localhost/')[1]?.split('?')[0] ?? '');
    win.on('response', async (response) => {
      const url = response.url();
      if (!url.includes('ipc.localhost/') || response.request().method() !== 'POST') return;
      const headers = await response.allHeaders().catch(() => ({}));
      const ok = response.status() < 400 && headers['tauri-response'] !== 'error';
      const body = await response.text().catch(() => '');
      calls.push({ command: commandOf(url), ok, status: response.status(), body });
    });
    win.on('requestfailed', (request) => {
      if (!request.url().includes('ipc.localhost/')) return;
      const why = request.failure()?.errorText ?? 'failed';
      calls.push({ command: commandOf(request.url()), ok: false, status: 0, body: why });
    });
    const answerTo = async (command) => {
      const deadline = Date.now() + CONVERT_MS;
      for (;;) {
        const call = calls.findLast((c) => c.command === command);
        if (call !== undefined) return call;
        if (Date.now() > deadline) return null;
        await win.waitForTimeout(100);
      }
    };

    // ── The first run: the splash hands over, the EULA is agreed ──
    const splash = win
      .context()
      .pages()
      .find((candidate) => candidate.url().includes('splash'));
    if (splash !== undefined)
      await splash.waitForEvent('close', { timeout: 30_000 }).catch(() => {});
    await win.waitForSelector('[data-testid="eula"], [data-testid="transport-play"]', {
      timeout: BOOT_MS,
    });
    if ((await win.getByTestId('eula').count()) > 0) {
      // ⚠ *Agree* waits for the text to be read to its end (§ F-27).
      await win.getByTestId('eula-text').evaluate((body) => {
        body.scrollTop = body.scrollHeight;
      });
      const agree = win.getByTestId('eula-agree');
      await win.waitForFunction(
        () => globalThis.document.querySelector('[data-testid="eula-agree"]')?.disabled === false,
        null,
        { timeout: 10_000 },
      );
      await agree.click();
    }
    await win.waitForSelector('[data-testid="transport-play"]', { timeout: BOOT_MS });
    // ⛔ **And the update question, answered No** — the first run asks it next
    // (TASK-128), and *No* is the answer that contacts nothing: a probe must
    // never be what sends this machine's first request to the update server.
    const updates = win.getByTestId('update-consent-no');
    if (
      await updates
        .waitFor({ state: 'visible', timeout: 5000 })
        .then(() => true)
        .catch(() => false)
    ) {
      await updates.click();
      await win.getByTestId('update-consent').waitFor({ state: 'detached', timeout: 5000 });
    }
    await maximise(win);
    await win.waitForTimeout(1500);
    // ⚠ Anything else a first run puts over the window would take every press
    // below, so it is a line of its own rather than thirty seconds of timeouts.
    const scrims = await win.evaluate(() =>
      [...globalThis.document.querySelectorAll('.wavelyne-modal-scrim')].map(
        (scrim) => scrim.getAttribute('data-testid') ?? scrim.className,
      ),
    );
    check(
      'the first run asks nothing more once the EULA and updates are answered',
      scrims.length === 0,
      scrims.join(', '),
    );
    const lang = await win.evaluate(() => globalThis.document.documentElement.lang || 'en');
    const words = catalog(lang);
    await win.screenshot({ path: shot('01-opened') });

    // ── (a) Convert to MIDI, and back ──────────────────────────────────────
    /** ⚠ The line `convert`'s `byMouse` becomes, when it is false. */
    const MOUSE_MISSED =
      'the press went to the arrangement under the menu (pointer capture); driven on by the keyboard';
    const opened = await trackHeaders(win);
    const take = opened.find((track) => track.kind === 'audio');
    check(
      'the fixture opened from the command line: one audio track',
      opened.length === 1 && take !== undefined,
      opened.map((track) => track.kind).join(', ') || 'no tracks',
    );
    if (take !== undefined) {
      const menu = await openClipMenu(win, take.id);
      check('right-clicking the audio clip opens its menu, with a convert entry', menu);
      if (menu) {
        await win.screenshot({ path: shot('02-clip-menu') });
        const toMidi = await convert(win);
        check(
          `the entry reads "${words.convert.toMidi}"`,
          toMidi.label === words.convert.toMidi,
          toMidi.label,
        );
        check(
          `a mouse click on "${toMidi.label}" chooses it`,
          toMidi.byMouse,
          toMidi.byMouse ? '' : MOUSE_MISSED,
        );
        const answered = await answerTo('clip_to_midi');
        const converted = answered?.ok ? JSON.parse(answered.body) : null;
        check(
          'Convert to MIDI ends in a result, not an error',
          toMidi.outcome === 'convert-result' && converted !== null,
          `${toMidi.said}${toMidi.sawProgress ? ' (the bar was seen)' : ' (too quick for the bar)'}`,
        );
        await win.screenshot({ path: shot('03-converted-to-midi') });

        const after = await trackHeaders(win);
        const keys = after.find((track) => track.kind === 'midi');
        const patterns = keys === undefined ? [] : await clipsOn(win, keys.id);
        const pattern = patterns.find((clip) => clip.content === 'midi');
        const view =
          pattern === undefined ? null : await invoke(win, 'editor_view', { clip: pattern.id });
        const notes = view?.notes ?? [];
        check(
          'a MIDI clip appears on a new track, with notes (read back by editor_view)',
          pattern !== undefined && notes.length > 0,
          `${notes.length} notes; the command said ${converted?.notes ?? '?'}`,
        );
        // ⛔ **Held to what this build's extractor hears**, worked out by the
        // fixture through `clip_to_midi`'s own steps: a sorted multiset, so a
        // tie in time cannot reorder it.
        const heard = notes.map((note) => note.pitch).sort((a, b) => a - b);
        const wanted = [...expected.pitches].sort((a, b) => a - b);
        check(
          "the notes are the ones the shared extractor hears in the fixture's melody",
          JSON.stringify(heard) === JSON.stringify(wanted),
          `window ${heard.join(' ')}; expected ${wanted.join(' ')}`,
        );
        check(
          'every written note of the melody is among them',
          expected.written.every((key) => heard.includes(key)),
          `written ${expected.written.join(' ')}`,
        );

        // ── …and the MIDI clip back to audio ──
        await dismissResult(win);
        let back = keys === undefined ? false : await openClipMenu(win, keys.id);
        // ⛔⛔ **Drawn as it lands, or not at all.** ▶ The first dry run
        // (2026-10-28) found the new track drawn and its clip missing:
        // `convert.ts`'s `run` absorbs the seam (the tracks) but never refetches
        // the clips, which `edit()` does (`reloadClips(true)`), so the canvas
        // has nothing to draw or hit until something else refetches. ⚠ Its own
        // line; then one zoom out, which widens the window past the one the
        // clips were fetched for, so the reverse is still checked.
        check(
          'the converted MIDI clip is drawn on its track as it lands',
          back,
          back ? '' : 'the arrangement did not refetch its clips after the conversion',
        );
        if (!back && keys !== undefined) {
          await win.getByTestId('arrangement-zoom-out').click();
          await win.waitForTimeout(800);
          back = await openClipMenu(win, keys.id);
        }
        check('right-clicking the MIDI clip offers the reverse', back);
        if (back) {
          const toAudio = await convert(win);
          check(
            `the entry reads "${words.convert.toAudio}"`,
            toAudio.label === words.convert.toAudio,
            toAudio.label,
          );
          check(
            `a mouse click on "${toAudio.label}" chooses it`,
            toAudio.byMouse,
            toAudio.byMouse ? '' : MOUSE_MISSED,
          );
          const rendered = await answerTo('clip_to_audio');
          check(
            'Render to audio ends in a result, not an error',
            toAudio.outcome === 'convert-result' && rendered?.ok === true,
            toAudio.said,
          );
          const now = await trackHeaders(win);
          const takes = now.filter((track) => track.kind === 'audio' && track.id !== take.id);
          const clips = takes.length === 0 ? [] : await clipsOn(win, takes[0].id);
          check(
            'an audio clip appears on a new track',
            clips.some((clip) => clip.content === 'audio'),
            `${now.length} tracks: ${now.map((track) => track.kind).join(', ')}`,
          );
          await win.screenshot({ path: shot('04-rendered-to-audio') });
          await dismissResult(win);
        }
      }
    }

    // ── (c) The toggles: gray, white, green ────────────────────────────────
    const METRONOME = 'transport-metronome';
    const metronome = win.getByTestId(METRONOME);
    const toggleShot = async (name) => {
      const box = await metronome.boundingBox();
      if (box === null) return;
      const pad = 24;
      await win.screenshot({
        path: shot(name),
        clip: {
          x: box.x - pad,
          y: box.y - pad,
          width: box.width + pad * 2,
          height: box.height + pad * 2,
        },
      });
    };
    await parkPointer(win);
    if ((await metronome.getAttribute('aria-pressed')) === 'true') {
      await metronome.click();
      await parkPointer(win);
    }
    let look = await paint(win, METRONOME);
    check(
      'a toggle off, at rest, is gray (--color-text-2)',
      look.pressed === 'false' && look.color === look.palette.gray,
      `${look.color} vs ${look.palette.gray}`,
    );
    await toggleShot('05-toggle-off');
    await metronome.hover();
    await win.waitForTimeout(80);
    look = await paint(win, METRONOME);
    check(
      'off, under the pointer, it is white (--color-text)',
      look.color === look.palette.white,
      `${look.color} vs ${look.palette.white}`,
    );
    await toggleShot('06-toggle-off-hover');
    await metronome.click();
    await win.waitForTimeout(80);
    look = await paint(win, METRONOME);
    const green = (seen) =>
      seen.color === seen.palette.ink || seen.background === seen.palette.primary;
    check(
      'on, under the pointer, it is Freally green, never white',
      look.pressed === 'true' && green(look),
      `${look.color} vs ink ${look.palette.ink}`,
    );
    await toggleShot('07-toggle-on-hover');
    await parkPointer(win);
    await win.waitForTimeout(80);
    look = await paint(win, METRONOME);
    check(
      'on, at rest, it is Freally green',
      look.pressed === 'true' && green(look),
      `${look.color} vs ink ${look.palette.ink}`,
    );
    await toggleShot('08-toggle-on');
    // ⚠ Back off, as it was found.
    await metronome.click();
    await parkPointer(win);

    // ── (b) The fleet cursor ───────────────────────────────────────────────
    const mounted = await win.evaluate(() => {
      const doc = globalThis.document;
      const box = doc.querySelector('.freally-cursor');
      return {
        ring: box?.querySelector('.freally-cursor-ring') != null,
        dot: box?.querySelector('.freally-cursor-dot') != null,
        on: doc.documentElement.classList.contains('freally-cursor-on'),
      };
    });
    check(
      'the ring and its dot are on the page, and the kit has taken the arrow',
      mounted.ring && mounted.dot && mounted.on,
      JSON.stringify(mounted),
    );
    // ⛔ **The arrow and the hand never asked for**: no stylesheet rule still
    // names them (the kit takes each one over as it mounts) and no inline
    // style does (TASK-339: asked for in stylesheets, never inline).
    const asked = await win.evaluate(() => {
      const doc = globalThis.document;
      const arrowOrHand = (value) => value === 'default' || value === 'pointer';
      const rules = [];
      const visit = (list) => {
        for (const rule of list) {
          const cursor = rule.style?.getPropertyValue('cursor').trim() ?? '';
          if (arrowOrHand(cursor)) rules.push(`${rule.selectorText} { cursor: ${cursor} }`);
          let inner = null;
          try {
            inner = rule.cssRules ?? null;
          } catch {
            inner = null;
          }
          if (inner) visit(inner);
        }
      };
      for (const sheet of doc.styleSheets) {
        try {
          visit(sheet.cssRules);
        } catch {
          /* another origin's sheet */
        }
      }
      const inline = [...doc.querySelectorAll('[style]')]
        .filter((el) => arrowOrHand(el.style.cursor))
        .map((el) => el.getAttribute('data-testid') ?? el.className);
      return {
        body: globalThis.getComputedStyle(doc.body).cursor,
        root: globalThis.getComputedStyle(doc.documentElement).cursor,
        rules,
        inline,
      };
    });
    check(
      'the page itself asks for no cursor: the body computes `none`',
      asked.body === 'none' && asked.root === 'none',
      `body ${asked.body}, html ${asked.root}`,
    );
    check(
      'no stylesheet rule asks for the arrow or the hand',
      asked.rules.length === 0,
      asked.rules.slice(0, 3).join(' | '),
    );
    check(
      'no inline style asks for the arrow or the hand',
      asked.inline.length === 0,
      asked.inline.slice(0, 5).join(', '),
    );

    const settingsKey = win.getByTestId('panel-button-settings');
    await settingsKey.hover();
    await win.waitForTimeout(250);
    const overKey = await settingsKey.evaluate((el) => ({
      cursor: globalThis.getComputedStyle(el).cursor,
      asked: globalThis.getComputedStyle(el).getPropertyValue('--freally-cursor-asked').trim(),
    }));
    const grown = await ring(win);
    check(
      'over a key, the key asks for no cursor and the ring stands in',
      overKey.cursor === 'none' && grown?.shown === true && grown.native === false,
      `${overKey.cursor} (asked: ${overKey.asked || 'nothing'})`,
    );
    check(
      `over a key, the ring grows (×${HOVER})`,
      grown?.hover === true && near(grown.grow, HOVER),
      `×${grown?.grow?.toFixed(2)}`,
    );
    await win.screenshot({ path: shot('09-cursor-over-a-key') });
    await win.mouse.down();
    await win.waitForTimeout(60);
    const pressed = await ring(win);
    check(
      `pressed, it shrinks (×${PRESS})`,
      pressed?.pressed === true && near(pressed.press, PRESS),
      `×${pressed?.press?.toFixed(2)}`,
    );
    await win.screenshot({ path: shot('10-cursor-pressed') });
    // ⚠ Let go on the key: that press opens Settings, which (d) reads.
    await win.mouse.up();

    // ── (d) Settings → About ───────────────────────────────────────────────
    await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
    await win.getByTestId('settings-tab-about').click();
    const noDownloads = ((await win.getByTestId('about-no-downloads').textContent()) ?? '').trim();
    const version = ((await win.getByTestId('about-version').textContent()) ?? '').trim();
    const stamped = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')).version;
    check(
      `About says "${words.app.noDownloads}"`,
      noDownloads === words.app.noDownloads,
      noDownloads,
    );
    check(`About shows the version, ${stamped}`, version.startsWith(`${stamped} `), version);
    await win.screenshot({ path: shot('11-about') });
    await win.keyboard.press('Escape');

    // ── (e) The guard ──────────────────────────────────────────────────────
    await win.waitForTimeout(500);
    // ⚠ One short line each: a React warning is a page of text.
    const brief = (text) => text.replace(/\s+/g, ' ').slice(0, 160);
    check(
      'no console error and no uncaught page error',
      errors.length === 0,
      errors.length === 0 ? '' : `${errors.length}: ${errors.slice(0, 4).map(brief).join(' | ')}`,
    );
    const failed = calls.filter((call) => !call.ok);
    check(
      `no failed IPC call (${calls.length} on the wire)`,
      failed.length === 0,
      failed
        .slice(0, 5)
        .map((call) => `${call.command}: ${call.body.slice(0, 120)}`)
        .join(' | '),
    );
  } finally {
    kill();
  }

  // ── (f) The scratch profile held the run ─────────────────────────────────
  // ⚠ After the kill, and a moment more, so a write on the way out is counted.
  await new Promise((settle) => setTimeout(settle, 2000));
  const after = { store: footprint(owner.store), webview: footprint(owner.webview) };
  const touched = [
    ...differences(before.store, after.store),
    ...differences(before.webview, after.webview),
  ];
  check(
    `the owner's profile is untouched (${after.store.size + after.webview.size} entries compared)`,
    touched.length === 0,
    touched.slice(0, 5).join(' | '),
  );
  const scratch = scratchProfile(PROFILE);
  check(
    'the scratch profile held the run: its preferences and its WebView2 profile',
    existsSync(join(scratch.roaming, 'Freally Wavelyne', 'preferences.json')) &&
      existsSync(join(scratch.webview, 'EBWebView')),
    PROFILE,
  );
}

try {
  await main();
} catch (error) {
  console.error(`\n⛔ ${error instanceof Error ? error.message : String(error)}`);
  check('the probe ran to its end', false);
}
const failed = results.filter((result) => !result.ok);
console.log(
  `\n${results.length - failed.length}/${results.length} passed  ·  screenshots in ${SHOTS}`,
);
if (DEBUG_BUILD)
  console.log('⚠ DRY RUN on the debug build: this proves the probe, NOT the product.');
process.exit(failed.length === 0 ? 0 : 1);
