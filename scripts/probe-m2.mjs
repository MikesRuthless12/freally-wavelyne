#!/usr/bin/env node
/**
 * ⛔⛔ **PHASE M2, IN THE RELEASE WINDOW** — what the phase added that a user
 * can see or do, driven over CDP in the binary a user runs, in both themes.
 *
 * ▶ The owner's condition for M2's push and tag (2026-10-30: *"once every gate
 * is green and the release window's CDP probe passes"*), and TASK-353's last
 * Verify: *both themes screenshotted on every surface the phase adds*.
 * ⛔ Reticle cannot see this window (`CLAUDE.md`), so CDP is how it is driven.
 *
 * What it drives, each a `PASS`/`FAIL` line:
 *
 * - **the bundled plugins** (TASK-361A): MIDI Master, Flipcopy and Takelight
 *   listed in the browser's Plugins place as stock, on a fresh profile;
 * - **MIDI Master on a MIDI track** (TASK-361) and **Takelight on the audio
 *   track, its *Sidechain from* picker shown** (TASK-361H), each the real
 *   plugin in its sandbox;
 * - **the tutorial** (TASK-361G): every step's ring on a real, visible
 *   control, to Finish, and *finished* remembered;
 * - **the hit-readiness grade** (TASK-364): View ▸ opens it, Esc closes it;
 * - **Import as parts** on the audio clip (TASK-362), landing MIDI tracks;
 * - **drags out** (TASK-367): a handle on every track header, and a track's
 *   MIDI prepared by the release backend to *ready*;
 * - the guard (console, page errors, refused IPC) and the owner's own folders
 *   untouched.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row:** an OS drop of MIDI
 * Master's song (TASK-361C; the drop's candidates come from the native
 * drag-drop event, which a page cannot raise), the physical drag out, and the
 * plugins' own windows.
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile`, opens a fixture it
 * writes into `<out>/fixture` (`probe_project`), and the run checks the
 * owner's own two folders changed by not one file. It refuses to start while
 * an Wavelyne is open, and it opens the real audio device (no dummy backend
 * until Phase MR).
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m2.mjs <out>
 */

import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import {
  buildFixture,
  checker,
  differences,
  firstRun,
  footprint,
  freshProfile,
  guardLines,
  invoke,
  listen,
  mainWindow,
  openClipMenu,
  parkPointer,
  trackHeaders,
} from './lib/probe-window.mjs';
import { ROOT } from './lib/files.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';
import { driveShippedApp, ownersProfile, scratchProfile, shippedExe } from './lib/shipped-app.mjs';

/** ⚠ Not one the other probes use (9223–9228, 9231, 9232). */
const PORT = 9233;
/** ⚠ A first run on an empty profile: the splash, the EULA, a plugin scan with no cache. */
const BOOT_MS = 120_000;
/** How long a hosted plugin may take to start in its sandbox. */
const PLUGIN_MS = 60_000;
/** How long the intake may take, reading to landing. */
const INTAKE_MS = 180_000;

const BUNDLED = {
  midiMaster: 'com.mikeweaver.freally-midi-master',
  flipcopy: 'com.freallyproducts.flipcopy',
  takelight: 'com.freallyproducts.takelight',
};

const OUT_ARG = process.argv[2];
if (OUT_ARG === undefined || OUT_ARG.startsWith('--')) {
  console.error('usage: node scripts/probe-m2.mjs <out folder>');
  process.exit(2);
}
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const PROFILE = join(OUT, 'profile');
const { results, check } = checker();
/** Where the run is, so a timeout says which section it stopped in. */
let section = 'the start';

/** Opens a top-level menu and presses one of its items. */
async function fromMenu(win, menu, item) {
  await win.getByTestId(`${menu}-menu-button`).click();
  await win.getByTestId(item).click();
}

/** Opens a panel if its key says it is closed. */
async function openPanel(win, id) {
  const key = win.getByTestId(`panel-button-${id}`);
  if ((await key.count()) === 0) return;
  if ((await key.getAttribute('aria-pressed')) !== 'true') await key.click();
}

/** ⛔ Sets the theme through Settings, as a producer does, and waits for it to land. */
async function setTheme(win, theme) {
  await win.getByTestId('panel-button-settings').click();
  await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
  // ⚠ The theme is on Settings ▸ Appearance, not the pane Settings opens on.
  await win.getByTestId('settings-tab-appearance').click();
  await win.getByTestId('settings-theme').selectOption(theme);
  await win.waitForFunction(
    (wanted) => globalThis.document.documentElement.getAttribute('data-theme') === wanted,
    theme,
    { timeout: 5000 },
  );
  // ⛔ OK, never Escape (2026-11-17): Escape is a Cancel now, and puts the theme back.
  await win.getByTestId('settings-ok').click({ timeout: 5000 });
  await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });
}

/** Is an element with this test id on the page and drawn with a size? */
function drawn(win, testId) {
  return win.evaluate((id) => {
    const el = globalThis.document.querySelector(`[data-testid="${id}"]`);
    if (el === null) return false;
    const box = el.getBoundingClientRect();
    return box.width > 0 && box.height > 0;
  }, testId);
}

/**
 * ⚠ **Waits for the walkthrough to hold still**: the card glides between
 * places and a list scrolls its control into view, so a reading taken mid-way
 * is of neither place. Settled is the card and the ring unmoved for two looks.
 */
async function settled(win) {
  const where = () =>
    win.evaluate(() => {
      const box = (id) =>
        globalThis.document.querySelector(`[data-testid="${id}"]`)?.getBoundingClientRect();
      const card = box('tutorial');
      const ring = box('tutorial-ring');
      return JSON.stringify([card?.left, card?.top, ring?.left, ring?.top, ring?.height]);
    });
  let was = await where();
  for (let tries = 0; tries < 20; tries += 1) {
    await win.waitForTimeout(250);
    const now = await where();
    if (now === was) return;
    was = now;
  }
}

/** The device cards on the rack, by id and the name they show. */
function cards(win) {
  return win.evaluate(() =>
    [...globalThis.document.querySelectorAll('[data-testid^="device-card-"]')].map((card) => ({
      id: card.getAttribute('data-testid').slice('device-card-'.length),
      text: (card.textContent ?? '').replace(/\s+/g, ' ').trim(),
    })),
  );
}

/**
 * Opens the browser's Plugins place, unless it is already showing. ⚠ Inside a
 * place the list of places is not drawn, so pressing it again would wait for a
 * row that is not there.
 */
async function showPlugins(win) {
  await openPanel(win, 'explorer');
  if (await drawn(win, 'browser-plugins')) return;
  await win.getByTestId('browser-place-plugins').click();
  await win.getByTestId('browser-plugins').waitFor({ state: 'visible', timeout: BOOT_MS });
}

/** ⛔ Adds a bundled plugin to `track` from the browser's Plugins place; answers its new card. */
async function addPlugin(win, track, uid, name) {
  await win.getByTestId(`track-header-${track}`).click();
  await showPlugins(win);
  const before = new Set((await cards(win)).map((card) => card.id));
  await win.getByTestId(`plugin-add-${uid}`).click();
  const deadline = Date.now() + PLUGIN_MS;
  for (;;) {
    const fresh = (await cards(win)).find(
      (card) => !before.has(card.id) && card.text.toLowerCase().includes(name.toLowerCase()),
    );
    if (fresh !== undefined) return fresh;
    if (Date.now() > deadline) return null;
    await win.waitForTimeout(250);
  }
}

/** Waits for the drag-out's render to end, through the release backend's own status. */
async function dragReady(win) {
  const deadline = Date.now() + 60_000;
  for (;;) {
    const status = await invoke(win, 'drag_status');
    if (status?.state === 'ready' || status?.state === 'failed') return status;
    if (Date.now() > deadline) return status;
    await win.waitForTimeout(200);
  }
}

async function main() {
  const exe = shippedExe();
  const problem = staleExeProblem(exe, ROOT);
  if (problem !== null) {
    console.error(problem);
    process.exit(1);
  }
  mkdirSync(SHOTS, { recursive: true });
  freshProfile(PROFILE, join(PROFILE, '.probe-m2-profile'), 'scripts/probe-m2.mjs');
  const expected = buildFixture(join(OUT, 'fixture'));
  const shot = (name) => join(SHOTS, `${name}.png`);

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };
  const { page, kill } = await driveShippedApp(PORT, {
    exe,
    profile: PROFILE,
    args: [expected.project],
    readySelector: null,
  });

  let ears = { errors: [], calls: [] };
  try {
    const win = await mainWindow(page, BOOT_MS);
    ears = listen(win);
    const scrims = await firstRun(win, BOOT_MS);
    check(
      'the first run asks nothing more once the EULA and updates are answered',
      scrims.length === 0,
      scrims.join(', '),
    );
    const opened = await trackHeaders(win);
    // ⚠ The theme the window opened in — the system's, on a fresh profile —
    // and the other one, which the second pass switches to: both are shot.
    const first = await win.evaluate(
      () => globalThis.document.documentElement.getAttribute('data-theme') ?? 'dark',
    );
    const other = first === 'light' ? 'dark' : 'light';
    const take = opened.find((track) => track.kind === 'audio');
    check(
      'the fixture opened: one audio track',
      take !== undefined,
      opened.map((t) => t.kind).join(', '),
    );
    if (take === undefined) return;

    // ── (a) The bundled plugins, stock in the browser ─────────────────────
    section = '(a) the bundled plugins';
    await showPlugins(win);
    for (const [name, uid] of Object.entries(BUNDLED)) {
      const row = win.getByTestId(`plugin-${uid}`);
      const listed = (await row.count()) > 0;
      check(
        `${name} is in the browser's Plugins place, marked stock`,
        listed && (await row.getAttribute('data-bundled')) === 'true',
        listed ? '' : 'not listed',
      );
      // ⛔ And its name can be read: the first run of this probe found every
      // row squeezed to a badge and an ADD (`browsercard.css.test.ts`).
      const shown = listed
        ? await row.evaluate((element) => {
            const label = element.querySelector('.wavelyne-browser-name');
            return label === null ? 0 : label.getBoundingClientRect().width;
          })
        : 0;
      check(`${name}'s row shows its name`, shown > 40, `${Math.round(shown)} px wide`);
    }

    // ── (b) MIDI Master on a MIDI track, Takelight on the audio track ──────
    section = '(b) MIDI Master and Takelight';
    await fromMenu(win, 'track', 'menu-track-add-midi');
    await win.waitForTimeout(500);
    const midi = (await trackHeaders(win)).find((track) => track.kind === 'midi');
    check('Track ▸ MIDI adds a MIDI track', midi !== undefined);
    await openPanel(win, 'editor');
    if (midi !== undefined) {
      const master = await addPlugin(win, midi.id, BUNDLED.midiMaster, 'MIDI Master');
      check('MIDI Master loads on the MIDI track, a card on its rack', master !== null);
      if (master !== null)
        check(
          'its card says nothing is missing',
          (await win.getByTestId(`device-missing-${master.id}`).count()) === 0,
          master.text.slice(0, 120),
        );
    }
    const takelight = await addPlugin(win, take.id, BUNDLED.takelight, 'Takelight');
    check('Takelight loads on the audio track, a card on its rack', takelight !== null);
    if (takelight !== null) {
      const picker = win.getByTestId(`device-sidechain-${takelight.id}`);
      const shown = await picker
        .waitFor({ state: 'visible', timeout: PLUGIN_MS })
        .then(() => true)
        .catch(() => false);
      check(
        'its *Sidechain from* picker shows, the running plugin reporting a sidechain input',
        shown,
      );
    }

    // ── (c) Import as parts on the audio clip ──────────────────────────────
    section = '(c) Import as parts';
    const before3 = (await trackHeaders(win)).length;
    const menu = await openClipMenu(win, take.id, 'clip-menu-parts');
    check("the audio clip's menu offers Import as parts", menu);
    if (menu) {
      await win.getByTestId('clip-menu-parts').click();
      const ended = win.locator('[data-testid="intake-result"], [data-testid="intake-refused"]');
      const landed = await ended
        .first()
        .waitFor({ state: 'visible', timeout: INTAKE_MS })
        .then(() => true)
        .catch(() => false);
      const outcome = landed ? await ended.first().getAttribute('data-testid') : 'nothing';
      const after = await trackHeaders(win);
      check(
        'Import as parts lands its parts as MIDI tracks',
        outcome === 'intake-result' && after.length > before3,
        `${outcome}; ${before3} → ${after.length} tracks`,
      );
      await win.screenshot({ path: shot(`03-intake-result-${first}`) });
      if ((await win.getByTestId('intake-dismiss').count()) > 0)
        await win.getByTestId('intake-dismiss').click();
    }

    // ── (d) Drags out ─────────────────────────────────────────────────────
    section = '(d) drags out';
    const headers = await trackHeaders(win);
    const handles = await Promise.all(
      headers.map((track) => drawn(win, `drag-handle-${track.id}`)),
    );
    check(
      'every track header has a drag handle',
      handles.every(Boolean),
      `${handles.filter(Boolean).length} of ${headers.length}`,
    );
    const supported = await invoke(win, 'drag_supported');
    check('the release backend can start an OS drag', supported === true);
    const source = headers.find((track) => track.kind === 'midi' && track.id !== midi?.id) ?? midi;
    if (source !== undefined) {
      await invoke(win, 'drag_prepare', { tracks: [source.id], whole: false, format: 'midi' });
      const status = await dragReady(win);
      check(
        "a track's MIDI is prepared to *ready* for the drag",
        status?.state === 'ready',
        JSON.stringify(status),
      );
      await invoke(win, 'drag_cancel');
    }

    // ── (e) The tutorial, every step on a real control ─────────────────────
    section = '(e) the tutorial';
    const steps = [];
    await fromMenu(win, 'help', 'menu-help-tutorial');
    const card = win.getByTestId('tutorial');
    await card.waitFor({ state: 'visible', timeout: 5000 });
    for (let guard = 0; guard < 12; guard += 1) {
      await settled(win);
      const step = await card.getAttribute('data-step');
      const target = (await card.getAttribute('data-target')) ?? '';
      const ring = await drawn(win, 'tutorial-ring');
      const real = target !== '' && (await drawn(win, target));
      steps.push({ step, target, ring, real });
      if (step === 'find') {
        // ⛔ The card never sits on what it points at: the bundled rows the
        // browser shows, each by its box (the probe's screenshots, 2026-10-30,
        // showed the card over the second row).
        const cover = await win.evaluate(() => {
          const doc = globalThis.document;
          const at = (el) => el.getBoundingClientRect();
          const card = at(doc.querySelector('[data-testid="tutorial"]'));
          const ringEl = doc.querySelector('[data-testid="tutorial-ring"]');
          const rows = [...doc.querySelectorAll('span[data-bundled="true"]')].map((row) => {
            const box = at(row);
            const hidden =
              box.left < card.right &&
              box.right > card.left &&
              box.top < card.bottom &&
              box.bottom > card.top;
            return `${row.getAttribute('data-testid')}@${Math.round(box.top)}-${Math.round(box.bottom)}${hidden ? ' UNDER THE CARD' : ''}`;
          });
          const ringBox = ringEl === null ? null : at(ringEl);
          return {
            under: rows.filter((row) => row.endsWith('UNDER THE CARD')).length,
            said: `${rows.join(', ')}; card ${Math.round(card.top)}-${Math.round(card.bottom)}; ring ${ringBox === null ? 'none' : `${Math.round(ringBox.top)}-${Math.round(ringBox.bottom)}`}`,
          };
        });
        check('step 1’s card covers none of the rows it points at', cover.under === 0, cover.said);
      }
      await win.screenshot({ path: shot(`05-tutorial-${steps.length}-${step}-${first}`) });
      // ⚠ Next on the last step is Finish, which closes the card.
      await win.getByTestId('tutorial-next').click();
      await win.waitForTimeout(250);
      if ((await card.count()) === 0) break;
    }
    check(
      `the tutorial walks ${steps.length} steps, each ring round a real, visible control`,
      steps.length === 7 && steps.every((s) => s.ring && s.real),
      steps
        .filter((s) => !(s.ring && s.real))
        .map((s) => `${s.step} → ${s.target || 'none'}`)
        .join(', '),
    );
    check('Finish closes it', (await card.count()) === 0);

    // ── (f) The hit-readiness grade ───────────────────────────────────────
    section = '(f) the grade';
    await fromMenu(win, 'view', 'menu-view-grade');
    const grade = win.getByTestId('grade-panel');
    const shownGrade = await grade
      .waitFor({ state: 'visible', timeout: 10_000 })
      .then(() => true)
      .catch(() => false);
    check('View ▸ Hit-readiness grade opens the grade', shownGrade);
    if (shownGrade) {
      await win
        .getByTestId('grade-body')
        .waitFor({ state: 'visible', timeout: 10_000 })
        .catch(() => {});
      await win.screenshot({ path: shot(`06-grade-${first}`) });
      await win.keyboard.press('Escape');
      check(
        'Esc closes it',
        await grade
          .waitFor({ state: 'detached', timeout: 3000 })
          .then(() => true)
          .catch(() => false),
      );
    }
    await win.screenshot({ path: shot(`02-browser-bundled-${first}`) });

    // ── (g) The same surfaces in the other theme ──────────────────────────
    section = `(g) the ${other} theme`;
    await setTheme(win, other);
    check(
      `Settings ▸ Theme ▸ ${other} lands`,
      (await win.evaluate(() => globalThis.document.documentElement.getAttribute('data-theme'))) ===
        other,
    );
    await parkPointer(win);
    await win.screenshot({ path: shot(`02-browser-bundled-${other}`) });
    await fromMenu(win, 'help', 'menu-help-tutorial');
    await card.waitFor({ state: 'visible', timeout: 5000 });
    await win.screenshot({ path: shot(`05-tutorial-1-${other}`) });
    await win.keyboard.press('Escape');
    check(
      'Esc closes the tutorial',
      await card
        .waitFor({ state: 'detached', timeout: 3000 })
        .then(() => true)
        .catch(() => false),
    );
    await fromMenu(win, 'view', 'menu-view-grade');
    await grade.waitFor({ state: 'visible', timeout: 10_000 }).catch(() => {});
    await win.screenshot({ path: shot(`06-grade-${other}`) });
    await win.keyboard.press('Escape');
    await setTheme(win, first);

    // ── (h) The guard ─────────────────────────────────────────────────────
    section = '(h) the guard';
    await win.waitForTimeout(500);
    guardLines(check, ears);
  } finally {
    kill();
  }

  // ── (i) The profiles ────────────────────────────────────────────────────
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
  const preferences = join(scratch.roaming, 'Freally Wavelyne', 'preferences.json');
  check(
    'the scratch profile held the run, and remembers the tutorial finished',
    existsSync(preferences) &&
      JSON.parse(readFileSync(preferences, 'utf8')).tutorialFinished === true &&
      existsSync(join(scratch.webview, 'EBWebView')),
    PROFILE,
  );
}

try {
  await main();
} catch (error) {
  console.error(`\n⛔ in ${section}: ${error instanceof Error ? error.message : String(error)}`);
  check('the probe ran to its end', false);
}
const failed = results.filter((result) => !result.ok);
console.log(
  `\n${results.length - failed.length}/${results.length} passed  ·  screenshots in ${SHOTS}`,
);
process.exit(failed.length === 0 ? 0 : 1);
