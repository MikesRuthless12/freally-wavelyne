#!/usr/bin/env node
/**
 * ⛔⛔ **PHASE M11, IN THE RELEASE WINDOW** — the low-end pair (Wavelyne Sub and Wavelyne
 * Width), linked, inserted together, and the phone's door, driven over CDP in the binary a user
 * runs.
 *
 * ▶ The owner's check of a phase is the shipped window (`CLAUDE.md`: Reticle cannot see it), and
 * this is M11's as `probe-m7.mjs` was M7 to M10's. Each check is a `PASS`/`FAIL` line, named by
 * its `e2e/app/coverage.json` id where it has one; a check that cannot run on this machine is a
 * `SKIP` line that says why, never a pass.
 *
 * What it drives, in order:
 *
 * 1. **the first run**: the EULA and the update question answered, nothing left over the window;
 * 2. **Wavelyne Sub's face** (`@devices.sub.face`): a track with the grand and a bass line, Sub
 *    added through the device command, its face opened on the rack in the Editor's window — the
 *    analyser and its readings drawn and read live (`sub_view`), every control of its panel and
 *    its face named in words by the engine's own accessibility tree, a factory preset chosen on
 *    its picker sets its controls and one Undo puts every one back, and the face photographed in
 *    both themes;
 * 3. **Wavelyne Width's face** (`@devices.width.face`): the same on a second track — its bands
 *    and their readouts, the names, a preset and one Undo, both themes;
 * 4. **the pair** (`@devices.pair`): the Width linked to the Sub on the other track through its
 *    face's *Linked Sub* picker, `pair_view` saying so from each side; the Sub's Crossover moved
 *    (`device_set_param`) and the Width's Crossover 1 read back following it, then one Undo
 *    putting both back with the link kept; a pair preset from the Width's face setting both, and
 *    one Undo; both faces photographed linked in both themes (the Sub's marking the Width's
 *    crossovers, the Width's shading the Sub's band); then *Insert the pair* from the File
 *    Explorer's row on a third track — two new cards, Sub then Width, linked;
 * 5. **the phone's door** (`@mixsir.generate`): MixSir paired as `probe-m7.mjs` pairs it, then
 *    `/door` asked over the LAN address with the pairing's token — shut, since no MIDI Master with
 *    the command door is hosted — and refused without it, the page's *Generate* row hidden in the
 *    HTML it serves, and *Stop* ending the pairing;
 * 6. **the guard** over the whole run: no console error, no failed IPC call, no bridge refusal the
 *    probe did not ask for, no crash report; and the owner's folders untouched.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row or the owner's eye:** the door OPEN — the
 * phone's *Generate* shown while the desk's MIDI Master has the command door, and a press passed
 * to it (it needs that build of MIDI Master hosted, and a phone); a real phone on the network (the
 * page and the door are fetched from this machine over the LAN address instead); the pair judged
 * by ear on a phone's speaker; the physical drag of a browser row into the rack (the row's keys
 * are pressed instead); and macOS's and Linux's WebKit (THE WEBKIT LEG).
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile` (Handscore's stores looked for in an empty
 * folder there, `HANDSCORE_DATA_DIR`); the owner's own two folders are compared before and after.
 * It refuses to start while an Wavelyne is open. ⚠ It opens the real audio device (the release
 * build has no dummy one), and MixSir's sidecar binds port 7434 for as long as the pairing lasts
 * (Windows may ask whether to allow it the first time). Screenshots go to `<out>/shots/<theme>/`.
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m11.mjs <out>
 */

import { existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import { ROOT } from './lib/files.mjs';
import {
  axWithin,
  coverageGaps,
  domSubtree,
  idsIn,
  lanUrl,
  namesVerdict,
  tally,
  tokenGuarded,
} from './lib/probe-layout.mjs';
import {
  attribute,
  auditionsSince,
  bridgeCommandOf,
  bridgeRefusals,
  checker,
  closePanel,
  differences,
  firstRun,
  footprint,
  freshProfile,
  fromMenu,
  guardLines,
  invoke,
  listen,
  mainWindow,
  newestAsked,
  openPanel,
  openPanelCard,
  pause,
  poll,
  selectTrack,
  setTheme,
  shows,
  windowOf,
} from './lib/probe-window.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';
import {
  driveShippedApp,
  wavelyneIsRunning,
  ownersProfile,
  scratchProfile,
  shippedExe,
} from './lib/shipped-app.mjs';

/** ⚠ Not one the other probes use (9223–9228, 9231–9237). */
const PORT = 9238;
/** The first run: the splash, the EULA, the audio device. */
const BOOT_MS = 120_000;
/** A render: the phone's stems. */
const RENDER_MS = 300_000;
/** MixSir's sidecar listens here (`crates/wavelyne-link`'s `serve.rs`). */
const MIXSIR_PORT = 7434;
/** ⛔ Light first, so every photograph leaves the window dark, as the run began. */
const THEMES = ['light', 'dark'];
/** ⚠ How many of Sub's live reads (`sub_view`, every 100 ms while shown) prove the face reads live. */
const LIVE_READS = 3;
const NO_CURSOR = readFileSync(join(ROOT, 'e2e', 'screenshot.css'), 'utf8');

const OUT_ARG = process.argv[2];
if (OUT_ARG === undefined || OUT_ARG.startsWith('--')) {
  console.error('usage: node scripts/probe-m11.mjs <out>');
  process.exit(2);
}
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const PROFILE = join(OUT, 'profile');
/** ⛔ Handscore's stores are looked for here, and there are none: the owner's are never read. */
const HANDSCORE = join(PROFILE, 'Handscore');
/** Wavelyne's own data folder on the scratch profile (`store::data_dir`). */
const DATA = join(scratchProfile(PROFILE).roaming, 'Freally Wavelyne');
const CRASHES = join(DATA, 'crashes');

const { results, check } = checker();
/** The checks that could not run here, each with why: never a pass. */
const skipped = [];
const skip = (name, why) => {
  skipped.push({ name, why });
  console.log(`SKIP  ${name}  — ${why}`);
};
let section = '(start)';
const message = (error) => (error instanceof Error ? error.message : String(error));
/** What `read` answers, or `null` where it throws (a body that is not JSON). */
const orNull = (read) => {
  try {
    return read();
  } catch {
    return null;
  }
};

// ── The song ──────────────────────────────────────────────────────────────
const PPQ = 960;
const BAR = PPQ * 4;
/** ⛔ A bass line for Sub to hear, C2 then F2 a beat each: two bars, so the phone has a song. */
const BASS = [0, 2, 4, 6].map((beat) => [beat * PPQ, PPQ - 60, beat < 4 ? 36 : 41, 96]);
const BASS_BARS = 2;

/** ⛔ The ids this probe exists to drive (Phase M11's); any never named nor skipped is a hole. */
const WANTED = ['devices.sub.face', 'devices.width.face', 'devices.pair', 'mixsir.generate'];

// ── The guard's ears, over every window ───────────────────────────────────

/** The pages already heard, and the launches whose new pages are, so none is heard twice. */
const heardPages = new WeakSet();
const watchedLaunches = new WeakSet();

/**
 * ⛔ **Where a red line came from, said as it happens**: the section, the window and the error's
 * own stack — so a guard's FAIL names its moment (probe-m7's `traceErrors`).
 */
function traceErrors(page, name) {
  const where = async () =>
    name ??
    (await page
      .evaluate(
        () =>
          globalThis.document
            .querySelector('[data-testid="panel-window"]')
            ?.getAttribute('data-panel') ?? 'a window with no region',
      )
      .catch(() => 'a closed window'));
  page.on('pageerror', (error) => {
    const during = section;
    void where().then((window) => {
      console.log(`  ⚠ uncaught in ${window}, during ${during}: ${error.stack ?? String(error)}`);
    });
  });
  page.on('console', (said) => {
    if (said.type() !== 'error') return;
    const during = section;
    void where().then((window) => {
      console.log(`  ⚠ console error in ${window}, during ${during}: ${said.text().slice(0, 400)}`);
    });
  });
}

/** The main window of a launch, heard from its first moment, into `ears` (a new set if none). */
function hearMain(win, ears) {
  const heard = listen(win, ears);
  traceErrors(win, 'the main window');
  return heard;
}

/**
 * ⛔ **One set of ears over every window of a launch** — the main one, every page there is now,
 * and every page made after (a panel window is a page of the same WebView2).
 */
function hearEverywhere(win, ears) {
  heardPages.add(win);
  const attach = (page) => {
    if (heardPages.has(page)) return;
    heardPages.add(page);
    listen(page, ears);
    traceErrors(page, null);
  };
  const context = win.context();
  for (const page of context.pages()) attach(page);
  if (!watchedLaunches.has(context)) {
    watchedLaunches.add(context);
    context.on('page', attach);
  }
}

/** The refusals this probe ASKS for, each excused by its own check, never by kind (M4's rule). */
const excused = new Set();

/** The newest call to `command` asked since place `from`, once answered — or `null` by `timeout`. */
async function answerSince(ears, from, command, timeout) {
  return poll(
    () => newestAsked(auditionsSince(ears, from, command).answered, command),
    (call) => call !== null,
    timeout,
  );
}
/** A call's answer as JSON, or `null`. */
const answerOf = (call) =>
  call === null || call?.ok !== true ? null : orNull(() => JSON.parse(call.body));
/** The first refusals of a guard's reading, each its bridge command and what it said. */
const refusalsSaid = (refusals) =>
  refusals
    .slice(0, 4)
    .map((each) => `${bridgeCommandOf(each.call) ?? '?'}: ${JSON.stringify(each.refusal)}`)
    .join(' | ');

// ── Small readings and presses ────────────────────────────────────────────

const shotPath = (theme, at, name) => {
  const dir = join(SHOTS, theme);
  mkdirSync(dir, { recursive: true });
  return join(dir, `${String(at).padStart(2, '0')}-${name}.png`);
};
const textOf = async (page, testId) =>
  (
    (await page
      .getByTestId(testId)
      .first()
      .textContent()
      .catch(() => '')) ?? ''
  ).trim();
const undo = (win) => fromMenu(win, 'edit', 'menu-undo');
/** What Undo would take back now: the project's undo label key. */
const undoLabel = async (win) => (await invoke(win, 'arrangement_state')).summary.undoLabelKey;
/** Moves the pointer to a corner of the window where nothing is hovered. */
const parkIn = (page) => page.mouse.move(2, 2);
/** Whether two readings are one value, within `slack` (a control's own rounding). */
const near = (a, b, slack = 0.5) =>
  typeof a === 'number' && typeof b === 'number' && Math.abs(a - b) <= slack;

/**
 * ⛔ **Chooses on a kit control as a producer does** (`src/test/kit.ts`' `kitPick`, over CDP;
 * probe-m7's): a segment of a `Segmented` (`role="radiogroup"`), or an option of a `Dropdown`'s
 * list (`<testId>-list`, portalled to the window's body) — the first whose `data-value` `wanted`
 * accepts (a value, or a test of one). Answers the value chosen, or `null`.
 */
async function kitPick(page, testId, wanted) {
  const accepts = typeof wanted === 'function' ? wanted : (value) => value === String(wanted);
  const field = page.getByTestId(testId).first();
  if ((await field.count()) === 0) return null;
  if ((await field.getAttribute('role')) === 'radiogroup') {
    const values = await field
      .locator('[role="radio"]')
      .evaluateAll((radios) => radios.map((radio) => radio.getAttribute('data-value')));
    const at = values.findIndex((value) => value !== null && accepts(value));
    if (at < 0) return null;
    await field.locator('[role="radio"]').nth(at).click();
    return values[at];
  }
  const list = page.getByTestId(`${testId}-list`);
  if ((await list.count()) === 0) await field.click();
  if (!(await shows(list, 'visible', 5000))) return null;
  const options = list.locator('[role="option"][data-value]');
  const values = await options.evaluateAll((all) =>
    all.map((option) => option.getAttribute('data-value')),
  );
  const at = values.findIndex((value) => value !== null && accepts(value));
  if (at < 0) {
    await page.keyboard.press('Escape');
    return null;
  }
  await options.nth(at).click();
  return values[at];
}

/** ⚠ Every value a kit `Dropdown` offers, its list opened and closed again (probe-m7's). */
async function kitOptions(page, testId) {
  if ((await page.getByTestId(testId).first().count()) === 0) return [];
  const list = page.getByTestId(`${testId}-list`);
  const wasOpen = (await list.count()) > 0;
  if (!wasOpen) await page.getByTestId(testId).first().click();
  if (!(await shows(list, 'visible', 5000))) return [];
  const values = await list
    .locator('[role="option"][data-value]')
    .evaluateAll((all) => all.map((option) => option.getAttribute('data-value')));
  if (!wasOpen) await page.keyboard.press('Escape');
  return values;
}

/** Whether a kit control takes a press: neither `disabled` nor `aria-disabled`. */
const pressableNow = (page, testId) =>
  page
    .getByTestId(testId)
    .first()
    .evaluate(
      (element) => element.disabled !== true && element.getAttribute('aria-disabled') !== 'true',
    )
    .catch(() => false);

// ── Building through the app's own commands ───────────────────────────────

/** Every clip on `tracks`. */
async function clipsOf(win, tracks) {
  const { arrangement } = await invoke(win, 'arrangement_state');
  return invoke(win, 'arrangement_clips', {
    tracks,
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks, 64 * BAR),
  });
}

/**
 * ⛔ A device added through the device command, as the browser's Add does — at the end of the
 * rack. Answers its card once the rack lists a card it did not, or `null` (probe-m7's).
 */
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

/**
 * ⛔ A MIDI track with its rack and one pattern of `notes` (`[start, length, pitch, velocity]`),
 * as the browser's Add, the arrangement's Place and the roll's pencil do (probe-m7's). Answers
 * `{ id, clip }` — the track and its pattern clip (`null` with no notes).
 */
async function addTrack(win, { name, devices = [], notes = [], length = BAR }) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'midi' && each.name === name)
    .at(-1);
  if (made === undefined) throw new Error(`Track ▸ MIDI made no track called ${name}`);
  for (const uid of devices) await addDevice(win, made.id, uid);
  if (notes.length === 0) return { id: made.id, clip: null };
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: length, source: null },
  });
  const clip = (await clipsOf(win, [made.id])).find((each) => each.startTick === 0);
  if (clip === undefined) throw new Error(`no pattern landed on ${name}`);
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'addNotes',
      source: clip.sourceId,
      notes: notes.map(([at, lengthTicks, pitch, velocity]) => ({
        startTick: at,
        lengthTicks,
        pitch,
        velocity,
      })),
    },
  });
  return { id: made.id, clip };
}

/** A device's every control's value, from its own panel's answer, as one line (probe-m7's). */
async function paramsOf(win, track, device) {
  const panel = await invoke(win, 'device_panel', { track, device }).catch(() => null);
  return (panel?.params ?? []).map((param) => `${param.id}=${param.value}`).join(' ');
}

/** A device's controls by id, from its own panel's answer: `{ id: value }`. */
async function valuesOf(win, track, device) {
  const panel = await invoke(win, 'device_panel', { track, device }).catch(() => null);
  return Object.fromEntries((panel?.params ?? []).map((param) => [param.id, param.value]));
}

/** ⛔ The pair as the face of (`track`, `device`) sees it (`pair_view`), or `null`. */
const pairOf = (win, track, device) =>
  invoke(win, 'pair_view', { track, device }).catch(() => null);

/**
 * ⛔ `id`'s panel window opened by its key, once it is made (by 15 s) — or `null` — and every page
 * of the launch heard into `ears` (probe-m7's `openWindow`).
 */
async function openWindow(win, id, ears) {
  await openPanel(win, id);
  const made = await poll(
    () => windowOf(win, id),
    (each) => each !== null,
    15_000,
  );
  if (made !== null) hearEverywhere(win, ears);
  return made;
}

/**
 * ⛔ **Wherever the Editor is**: its own window (`panel-window` holding `region-editor`) or docked
 * in the main window (`region-editor` there). ⚠ Its key says what the layout holds, not what is on
 * screen: pressed once, and once more if nothing shows (a key lit for a window that is not up turns
 * it off with the first press). Answers the page that holds it, or `null`.
 */
async function editorPage(win, ears) {
  const find = async () => {
    const own = await windowOf(win, 'editor');
    if (own !== null) return own.page;
    const docked = win.getByTestId('region-editor');
    return (await docked.count()) > 0 && (await docked.first().isVisible()) ? win : null;
  };
  const already = await find();
  if (already !== null) return already;
  for (let press = 0; press < 2; press += 1) {
    await win.getByTestId('panel-button-editor').click();
    const page = await poll(find, (each) => each !== null, 10_000);
    if (page !== null) {
      hearEverywhere(win, ears);
      return page;
    }
  }
  return null;
}

/**
 * ⛔ **The Editor's window on `track`'s rack**: the track selected in the arrangement, the
 * window opened by its key, its Rack tab. Answers the window's page once `card` is on it, or
 * `null` (probe-m7's `editorRack`).
 */
async function editorRack(win, track, card, ears) {
  // ⚠ The library's click aims at the header's open ground; where it misses (a layout the
  // pass changed), any press on the header selects it (`TrackHeader`'s pointer-down).
  if (!(await selectTrack(win, track))) {
    const header = win.getByTestId(`track-header-${track}`);
    await header.scrollIntoViewIfNeeded().catch(() => {});
    await header.click({ position: { x: 3, y: 3 } }).catch(() => {});
    const picked = await poll(
      () => header.getAttribute('data-selected').catch(() => null),
      (value) => value === 'true',
      5000,
    );
    if (picked !== 'true') console.log(`  ▶ the track ${track} could not be selected`);
  }
  const page = await editorPage(win, ears);
  if (page === null) {
    console.log("  ▶ the Editor's window was not found after its key was pressed twice");
    return null;
  }
  const tab = page.getByTestId('editor-tab-rack');
  const tabShown = await shows(tab, 'visible', 10_000);
  if (tabShown) await tab.click();
  if (!(await shows(page.getByTestId(`device-card-${card}`), 'visible', 15_000))) {
    // ⚠ Which rack it shows instead, and a picture of the Editor itself.
    const cards = await page
      .locator('[data-testid^="device-card-"]')
      .evaluateAll((each) => each.map((element) => element.getAttribute('data-testid')))
      .catch(() => []);
    console.log(
      `  ▶ the Editor's rack: its tab ${tabShown ? 'shown' : 'not shown'}; ` +
        `${cards.length} card(s) there (${cards.join(', ')}), none of them ${card}`,
    );
    await page
      .screenshot({ path: shotPath('flows', 91, `editor-${card}`), style: NO_CURSOR })
      .catch(() => {});
    return null;
  }
  return page;
}

/** ⛔ Opens `card`'s panel on the rack in `page`, never pressing *Open* on one already open. */
async function openCard(page, card) {
  const open = page.getByTestId(`device-open-${card}`);
  if (!(await shows(open, 'visible', 10_000))) return false;
  const openNow = async () => {
    await page.evaluate(
      () =>
        new Promise((done) => {
          globalThis.requestAnimationFrame(() => globalThis.requestAnimationFrame(done));
        }),
    );
    const order = await page.evaluate(() =>
      [
        ...globalThis.document.querySelectorAll(
          '[data-testid="device-rack"] [data-testid^="device-card-"], [data-testid="device-rack"] [data-testid^="device-panel-"]',
        ),
      ].map((element) => element.getAttribute('data-testid')),
    );
    return openPanelCard(order) === card;
  };
  if (!(await openNow())) await open.click();
  return poll(openNow, (yes) => yes, 10_000);
}

/**
 * ⛔ **A low-end device's face, open on the rack in the Editor's window**: its panel
 * (`device-panel-<uid>`, `DevicePanel.tsx`) and, under it, the face (`<uid>-face-<card>`,
 * `LowEndFaces.tsx`, mounted by `DeviceRack.tsx`'s `DeviceFace`). Answers `{ page, panel, face }`
 * — `page` `null` where the window or the card never showed.
 */
async function openFace(win, ears, track, card, uid) {
  const page = await editorRack(win, track, card, ears);
  const opened = page !== null && (await openCard(page, card));
  const panel = opened && (await shows(page.getByTestId(`device-panel-${uid}`), 'visible', 10_000));
  const face =
    panel && (await shows(page.getByTestId(`${uid}-face-${card}`).first(), 'visible', 10_000));
  return { page, opened, panel, face };
}

/** ⛔ The panel's controls as the engine names them: one DOM snapshot and one tree, over CDP. */
async function controlsIn(page, root) {
  const session = await page.context().newCDPSession(page);
  try {
    await session.send('Accessibility.enable').catch(() => {});
    const { root: document } = await session.send('DOM.getDocument', { depth: -1 });
    const subtree = domSubtree(document, root);
    const { nodes } = await session.send('Accessibility.getFullAXTree', {});
    return axWithin(nodes, subtree);
  } finally {
    await session.detach().catch(() => {});
  }
}

/**
 * ⛔ **Photographed in both themes**: the theme set through Settings in the main window, as a
 * producer sets it, and waited for in `page` (a panel window follows the main one's, `windows.ts`)
 * — then the window, and the element `alone` names by itself, into `<out>/shots/<theme>/`.
 * Answers each theme with what `page` said it was.
 */
async function photograph(win, page, at, name, alone) {
  const said = [];
  for (const theme of THEMES) {
    await setTheme(win, theme);
    const landed = await poll(
      () =>
        page
          .evaluate(() => globalThis.document.documentElement.getAttribute('data-theme'))
          .catch(() => null),
      (now) => now === theme,
      5000,
    );
    await parkIn(page);
    await pause(300);
    await page.screenshot({ path: shotPath(theme, at, name), style: NO_CURSOR });
    await page
      .getByTestId(alone)
      .first()
      .screenshot({ path: shotPath(theme, at, `${name}-alone`), style: NO_CURSOR })
      .catch(() => {});
    said.push({ theme, landed });
  }
  return said;
}
/** Whether every theme a photograph asked for is the one its window drew. */
const themesLanded = (said) =>
  said.length === THEMES.length && said.every((each) => each.landed === each.theme);
const themesSaid = (said) => said.map((each) => `${each.theme}→${each.landed}`).join(', ');

// ── The run ───────────────────────────────────────────────────────────────

/** ⛔ Runs one section; a throw is a FAIL of that section, and the run goes on to the next. */
async function runSection(name, body) {
  section = name;
  try {
    await body();
  } catch (error) {
    console.error(`\n⛔ in ${section}: ${message(error)}`);
    check(`${name} ran to its end`, false, message(error).split('\n')[0]);
  }
}

async function main() {
  const exe = shippedExe();
  const problem = staleExeProblem(exe, ROOT);
  if (problem !== null) {
    console.error(problem);
    process.exit(1);
  }
  // ⛔ Asked before anything is written: a second launch would hand its argv to the open one.
  if (wavelyneIsRunning()) {
    console.error('⛔ an Wavelyne is open: close it first (a launch would reach its profile)');
    process.exit(1);
  }
  mkdirSync(OUT, { recursive: true });
  // ⚠ The marks live beside each folder, so a later run may delete what this one made — and only that.
  freshProfile(PROFILE, join(OUT, '.probe-m11-profile'), 'scripts/probe-m11.mjs');
  freshProfile(SHOTS, join(OUT, '.probe-m11-shots'), 'scripts/probe-m11.mjs');
  mkdirSync(HANDSCORE, { recursive: true });
  // ⛔ The child inherits it (`launchPlan` copies the environment).
  process.env.HANDSCORE_DATA_DIR = HANDSCORE;

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };

  const launch = await driveShippedApp(PORT, { exe, profile: PROFILE, readySelector: null });
  try {
    const win = await mainWindow(launch.page, BOOT_MS);
    const ears = hearMain(win);

    await runSection('(1) the first run', async () => {
      const scrims = await firstRun(win, BOOT_MS);
      check(
        'the first run asks nothing more once the EULA and updates are answered',
        scrims.length === 0,
        scrims.join(', '),
      );
    });
    hearEverywhere(win, ears);

    await runSection('(1) a new project', async () => {
      await fromMenu(win, 'file', 'menu-new');
      await pause(800);
    });

    let sub = null;
    let width = null;
    await runSection('(2) Wavelyne Sub’s face', async () => {
      sub = await subFace(win, ears);
    });
    await runSection('(3) Wavelyne Width’s face', async () => {
      width = await widthFace(win, ears);
    });
    if (sub !== null && width !== null) {
      await runSection('(4) the pair', () => pair(win, ears, sub, width));
    } else {
      check(
        '@devices.pair: a Sub and a Width on the rack to pair',
        false,
        `${sub === null ? 'no Sub' : 'a Sub'}, ${width === null ? 'no Width' : 'a Width'} (sections 2 and 3)`,
      );
    }
    await runSection('(4) Insert the pair', () => insertPair(win, ears));
    await runSection('(5) the phone’s door', () => phoneDoor(win, ears, exe));

    await runSection('(6) the guard', async () => {
      await pause(1000);
      guardLines(check, ears, (call) => excused.has(call));
      const refusals = bridgeRefusals(ears.calls, (call) => excused.has(call));
      const scoreCalls = ears.calls.filter((call) => call.command === 'score').length;
      check(
        `no bridge refusal the probe did not ask for (${scoreCalls} score calls)`,
        refusals.length === 0,
        refusalsSaid(refusals),
      );
      const crashes = await invoke(win, 'crash_list').catch((error) => message(error));
      check(
        'no crash report (the app’s own fault reports, `crash_list`)',
        Array.isArray(crashes) && crashes.length === 0,
        Array.isArray(crashes) ? `${crashes.length} report(s)` : crashes,
      );
    });
  } finally {
    launch.kill();
  }

  // ── (6) The profiles ──────────────────────────────────────────────────
  section = '(6) the profiles';
  await pause(2000);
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
  const preferences = join(DATA, 'preferences.json');
  check(
    'the scratch profile held the run (its preferences written there)',
    existsSync(preferences),
    preferences,
  );
  const crashFiles = existsSync(CRASHES) ? readdirSync(CRASHES) : [];
  check(
    'no crash report in the scratch profile',
    crashFiles.length === 0,
    crashFiles.slice(0, 3).join(', '),
  );
}

// ── (2) and (3) A low-end device's face (TASK-607, TASK-611) ──────────────

/**
 * ⛔⛔ **ONE FACE, AS A PRODUCER MEETS IT** — a track with the grand (`notes` on it, if any), the
 * device added after it through the device command, its face opened on the rack, its pictures
 * drawn, every control named in words, a preset from its picker and one Undo, and the face
 * photographed in both themes. `spec`: `{ id, uid, name, track, notes, pictures, live, picker,
 * at }`. Answers `{ track, card }`, or `null` where it never reached the rack.
 */
async function faceFlow(win, ears, spec) {
  const host = await addTrack(win, {
    name: spec.track,
    devices: ['factory.grandpiano'],
    notes: spec.notes,
    length: BASS_BARS * BAR,
  });
  const card = await addDevice(win, host.id, spec.uid);
  check(
    `@${spec.id}: ${spec.name} added through the device command, its card on the rack after the grand`,
    card !== null && card.name === spec.name,
    card === null ? 'no card' : `"${card.name}"`,
  );
  if (card === null) return null;
  const made = { track: host.id, card: card.id };

  const from = ears.asked.length;
  const { page, opened, panel, face } = await openFace(win, ears, host.id, card.id, spec.uid);
  check(
    `@${spec.id}: its face opens on the rack in the Editor’s window, under its panel`,
    panel && face,
    `the Editor's rack ${page !== null ? 'shown' : 'never shown'}, the card ${opened ? 'opened' : 'not opened'}, device-panel-${spec.uid} ${panel}, ${spec.uid}-face-${card.id} ${face}`,
  );
  if (!panel || !face) {
    // ⚠ What the window showed when it failed, so the line above has a picture.
    const shot = page ?? win;
    await shot
      .screenshot({ path: shotPath('flows', 90, `failed-${spec.uid}`), style: NO_CURSOR })
      .catch(() => {});
    return made;
  }

  // ⛔ Its pictures and readouts drawn — and, for Sub, read live while shown.
  const pictures = [];
  for (const testId of spec.pictures) {
    pictures.push([testId, await shows(page.getByTestId(testId).first(), 'visible', 5000)]);
  }
  const missing = pictures.filter(([, drawn]) => !drawn).map(([testId]) => testId);
  let liveReads = null;
  if (spec.live !== null) {
    const reads = await poll(
      async () => auditionsSince(ears, from, spec.live).answered.filter((call) => call.ok),
      (answered) => answered.length >= LIVE_READS,
      5000,
    );
    liveReads = reads.length;
  }
  check(
    `@${spec.id}: ${spec.picturesSaid} drawn${spec.live === null ? '' : `, read live (\`${spec.live}\`) while shown`}`,
    missing.length === 0 && (liveReads === null || liveReads >= LIVE_READS),
    `${missing.length === 0 ? spec.pictures.join(', ') : `missing ${missing.join(', ')}`}${liveReads === null ? '' : `; ${liveReads} live reads answered`}`,
  );
  if (spec.optional !== undefined) {
    const own = await page.getByTestId(spec.optional.testId).count();
    console.log(
      `  ▶ ${spec.name}: ${spec.optional.said} (${spec.optional.testId}) ${own > 0 ? 'drawn' : 'not drawn — it draws only once sound has reached it'}`,
    );
  }

  // ⛔ Every control of its panel and its face named in words by the engine's own tree.
  const panelControls = (await controlsIn(page, `device-panel-${spec.uid}`)) ?? [];
  const faceControls = (await controlsIn(page, `${spec.uid}-face-${card.id}`)) ?? [];
  const names = namesVerdict([...panelControls, ...faceControls]);
  check(
    `@${spec.id}: every control of its panel and its face found by its name, in words`,
    names.ok && faceControls.length > 0,
    `${names.why} (${panelControls.length} on the panel, ${faceControls.length} on the face)`,
  );

  // ⛔ A factory preset chosen on its picker, and one Undo.
  const offered = await poll(
    () => kitOptions(page, spec.picker),
    (values) => values.filter((value) => value !== '').length >= 2,
    10_000,
  );
  const before = await paramsOf(win, host.id, card.id);
  // ⚠ The second preset, not the first: the prompt is the list's head, and never chosen.
  const picked = await kitPick(page, spec.picker, (value) => value !== '' && value !== '0');
  const after = await poll(
    () => paramsOf(win, host.id, card.id),
    (now) => now !== before,
    10_000,
  );
  const label = await undoLabel(win);
  check(
    `@${spec.id}: a factory preset chosen on its picker (${spec.picker}) sets its controls`,
    picked !== null && after !== before,
    `preset ${picked ?? 'none'} of ${offered.filter((value) => value !== '').length}; undo ${label}`,
  );
  // ⚠ A control's changes within a second merge into one step (`log.rs`): the Undo waits.
  await pause(1100);
  await undo(win);
  const back = await poll(
    () => paramsOf(win, host.id, card.id),
    (now) => now === before,
    5000,
  );
  check(
    `@${spec.id}: … and one Undo puts every control back`,
    back === before,
    back === before ? '' : 'still differs from before',
  );

  const said = await photograph(
    win,
    page,
    spec.at,
    `face-${spec.uid}`,
    `${spec.uid}-face-${card.id}`,
  );
  check(`@${spec.id}: its face photographed in both themes`, themesLanded(said), themesSaid(said));
  return made;
}

/** ⛔ (2) Wavelyne Sub on a track playing a bass line. */
const subFace = (win, ears) =>
  faceFlow(win, ears, {
    id: 'devices.sub.face',
    uid: 'sub',
    name: 'Wavelyne Sub',
    track: 'Low End',
    notes: BASS,
    // ⚠ `LowEndFaces.tsx`' `SubAnalyser`: the picture, the strip, and the pitch on it.
    pictures: ['sub-analyser', 'sub-readouts', 'sub-pitch'],
    picturesSaid: 'the low-end analyser and its readings',
    live: 'sub_view',
    picker: 'sub-presets',
    at: 10,
  });

/** ⛔ (3) Wavelyne Width on a second track. */
const widthFace = (win, ears) =>
  faceFlow(win, ears, {
    id: 'devices.width.face',
    uid: 'width',
    name: 'Wavelyne Width',
    track: 'Wide Keys',
    notes: [],
    pictures: ['width-bands', 'width-readouts', 'width-band-0'],
    picturesSaid: 'its three bands and their readouts',
    live: null,
    // ⚠ The goniometer is the panel's own picture (`DeviceFace.tsx`' `face-field`), drawn once
    // sound has reached the device: said, not required, on a silent track.
    optional: { testId: 'face-field', said: 'the goniometer and correlation' },
    picker: 'width-presets',
    at: 20,
  });

// ── (4) The pair (TASK-610, TASK-612) ─────────────────────────────────────

async function pair(win, ears, sub, width) {
  const { page, face } = await openFace(win, ears, width.track, width.card, 'width');
  if (page === null || !face) {
    check('@devices.pair: Wavelyne Width’s face open, to link it', false);
    return;
  }

  // ── Linked through the face's picker ──
  section = '(4) the pair: linked';
  const wanted = `${sub.track}/${sub.card}`;
  const offered = await kitOptions(page, 'width-link');
  const picked = await kitPick(page, 'width-link', wanted);
  const widthSide = await poll(
    () => pairOf(win, width.track, width.card),
    (view) => view?.linked === true,
    10_000,
  );
  const subSide = await pairOf(win, sub.track, sub.card);
  const shown = await poll(
    () => attribute(page, 'width-link', 'data-value'),
    (now) => now === wanted,
    5000,
  );
  const linkLabel = await undoLabel(win);
  const crossWas = (await valuesOf(win, sub.track, sub.card)).crossover;
  const widthWas = (await valuesOf(win, width.track, width.card)).crossover1;
  check(
    '@devices.pair: the Width linked to the Sub on another track through its face’s Linked Sub picker — pair_view says so from each side, the Width on the Sub’s crossover',
    picked === wanted &&
      shown === wanted &&
      widthSide?.linked === true &&
      widthSide.gone === false &&
      widthSide.partner?.device === sub.card &&
      subSide?.linked === true &&
      subSide.partner?.device === width.card &&
      near(widthWas, crossWas),
    `${offered.filter((value) => value !== '').length} Sub(s) offered; picked ${picked}; partner ${widthSide?.partner?.trackName ?? '?'}; Sub ${crossWas} Hz, Width ${widthWas} Hz; undo ${linkLabel}`,
  );
  if (widthSide?.linked !== true) return;

  // ── The shared crossover follows ──
  section = '(4) the pair: the shared crossover';
  const panel = await invoke(win, 'device_panel', { track: sub.track, device: sub.card });
  const index = (panel?.params ?? []).findIndex((param) => param.id === 'crossover');
  // ⚠ Inside Sub's range (40–300 Hz) and far from where it stands.
  const target = crossWas < 170 ? 180 : 90;
  if (index < 0) {
    check('@devices.pair: Wavelyne Sub’s panel has its Crossover', false);
    return;
  }
  await invoke(win, 'device_set_param', {
    track: sub.track,
    device: sub.card,
    index,
    value: target,
  });
  const followed = await poll(
    () => valuesOf(win, width.track, width.card),
    (now) => near(now.crossover1, target),
    10_000,
  );
  const viewed = await pairOf(win, width.track, width.card);
  const subNow = (await valuesOf(win, sub.track, sub.card)).crossover;
  check(
    '@devices.pair: the Sub’s Crossover moved — the linked Width’s Crossover 1 follows it, one crossover across two tracks',
    near(subNow, target) && near(followed.crossover1, target) && near(viewed?.crossoverHz, target),
    `Sub ${crossWas} → ${subNow} Hz (control ${index}); Width ${widthWas} → ${followed.crossover1} Hz; pair_view ${viewed?.crossoverHz}`,
  );
  await pause(1100);
  await undo(win);
  const undone = await poll(
    async () => ({
      sub: (await valuesOf(win, sub.track, sub.card)).crossover,
      width: (await valuesOf(win, width.track, width.card)).crossover1,
    }),
    (now) => near(now.sub, crossWas) && near(now.width, widthWas),
    5000,
  );
  const kept = await pairOf(win, width.track, width.card);
  check(
    '@devices.pair: … and one Undo puts both crossovers back, the link kept',
    near(undone.sub, crossWas) && near(undone.width, widthWas) && kept?.linked === true,
    `Sub ${undone.sub} Hz, Width ${undone.width} Hz, linked ${kept?.linked}`,
  );

  // ── A pair preset ──
  section = '(4) the pair: a pair preset';
  const ready = await poll(
    () => pressableNow(page, 'width-pair-presets'),
    (yes) => yes,
    10_000,
  );
  const both = async () => ({
    sub: await paramsOf(win, sub.track, sub.card),
    width: await paramsOf(win, width.track, width.card),
  });
  const was = await both();
  const preset = ready
    ? await kitPick(page, 'width-pair-presets', (value) => value !== '' && value !== '0')
    : null;
  const set = await poll(both, (now) => now.sub !== was.sub && now.width !== was.width, 10_000);
  const presetSide = await pairOf(win, width.track, width.card);
  const presetValues = {
    sub: (await valuesOf(win, sub.track, sub.card)).crossover,
    width: (await valuesOf(win, width.track, width.card)).crossover1,
  };
  check(
    '@devices.pair: a pair preset from the Width’s face sets both devices, still linked on one crossover',
    preset !== null &&
      set.sub !== was.sub &&
      set.width !== was.width &&
      presetSide?.linked === true &&
      near(presetValues.sub, presetValues.width),
    `${ready ? `preset ${preset ?? 'none'}` : 'its picker stayed disabled while linked'}; Sub ${presetValues.sub} Hz, Width ${presetValues.width} Hz; undo ${await undoLabel(win)}`,
  );
  await pause(1100);
  await undo(win);
  const unset = await poll(both, (now) => now.sub === was.sub && now.width === was.width, 5000);
  check(
    '@devices.pair: … and one Undo puts both devices back',
    unset.sub === was.sub && unset.width === was.width,
    `${unset.sub === was.sub ? '' : 'the Sub differs'}${unset.width === was.width ? '' : ' the Width differs'}`,
  );

  // ── Both faces photographed linked ──
  section = '(4) the pair: photographed linked';
  const subFaceNow = await openFace(win, ears, sub.track, sub.card, 'sub');
  const marks = subFaceNow.face
    ? await poll(
        () =>
          subFaceNow.page
            .locator('[data-testid="sub-width-crossovers"] line')
            .count()
            .catch(() => 0),
        (n) => n > 0,
        10_000,
      )
    : 0;
  const side =
    subFaceNow.face &&
    (await shows(subFaceNow.page.getByTestId('sub-width-side'), 'attached', 5000));
  const subShots = subFaceNow.face
    ? await photograph(win, subFaceNow.page, 30, 'pair-sub-linked', `sub-face-${sub.card}`)
    : [];
  const widthFaceNow = await openFace(win, ears, width.track, width.card, 'width');
  const band =
    widthFaceNow.face &&
    (await shows(widthFaceNow.page.getByTestId('width-sub-band'), 'attached', 10_000));
  const widthShots = widthFaceNow.face
    ? await photograph(win, widthFaceNow.page, 31, 'pair-width-linked', `width-face-${width.card}`)
    : [];
  check(
    '@devices.pair: linked, the Sub’s face marks the Width’s crossovers and shades its side, the Width’s shades the Sub’s band — both photographed in both themes',
    marks > 0 && side && band && themesLanded(subShots) && themesLanded(widthShots),
    `sub-width-crossovers ${marks} line(s), sub-width-side ${side}, width-sub-band ${band}; ${themesSaid(subShots)} / ${themesSaid(widthShots)}`,
  );
}

// ── (4) Insert the pair, from the File Explorer (TASK-610) ────────────────

/** The browser's place that lists `uid`, as the backend has it (`browser_place`), or `null`. */
async function placeHolding(win, uid) {
  const home = await invoke(win, 'browser_home', {}).catch(() => null);
  for (const row of home?.places ?? []) {
    const rows = await invoke(win, 'browser_place', { place: row.place, lane: null }).catch(
      () => [],
    );
    if (rows.some((each) => each.typeId === uid)) return row.place;
  }
  return null;
}

/**
 * ⛔ **Presses *Insert the pair* in the File Explorer, wherever its row draws it** — on Wavelyne
 * Sub's or Width's row of the place that lists them (`browser-device-<uid>`'s row), or on their
 * row of the Plugins place (`plugin-<uid>`'s), where `Browser.tsx` mounts `InsertPairButton`
 * (`plugin-insert-pair`). ⚠ Two rows can carry the key, so it is looked for inside the row.
 * Answers `{ page, where, why }` — `where` `null`, and `why` saying what was looked at, when no row
 * drew it.
 */
async function pressInsertPair(win, ears) {
  const explorer = await openWindow(win, 'explorer', ears);
  if (explorer === null) {
    return { page: null, where: null, why: 'the Explorer’s window never opened' };
  }
  const page = explorer.page;
  const home = async () => {
    for (
      let step = 0;
      step < 6 && (await page.getByTestId('browser-places').count()) === 0;
      step += 1
    ) {
      await page
        .getByTestId('explorer-back')
        .click({ timeout: 2000 })
        .catch(() => {});
      await pause(300);
    }
    return (await page.getByTestId('browser-places').count()) > 0;
  };
  const filter = page.getByTestId('plugins-filter');
  const place = (await placeHolding(win, 'sub')) ?? 'audioEffects';
  const tries = [
    { place, row: (uid) => page.getByTestId(`browser-device-${uid}`) },
    { place: 'plugins', row: (uid) => page.getByTestId(`plugin-${uid}`) },
  ];
  const looked = [];
  for (const each of tries) {
    // ⚠ The filter is the window's, over whichever list it shows: each place starts unfiltered.
    await filter.fill('').catch(() => {});
    if (!(await home())) {
      looked.push('the Explorer’s categories never showed');
      break;
    }
    const entry = page.getByTestId(`browser-place-${each.place}`);
    if (!(await shows(entry, 'visible', 5000))) {
      looked.push(`${each.place}: not listed`);
      continue;
    }
    await entry.click();
    for (const [uid, name] of [
      ['sub', 'Wavelyne Sub'],
      ['width', 'Wavelyne Width'],
    ]) {
      if (await shows(filter, 'visible', 3000)) await filter.fill(name);
      // ⚠ The innermost row holding the device's own cell: an outer `li` holds it too.
      const row = page
        .locator('li')
        .filter({ has: each.row(uid) })
        .last();
      const drawn = await shows(each.row(uid).first(), 'visible', 5000);
      const key = row.getByTestId('plugin-insert-pair');
      if (drawn && (await shows(key, 'visible', 2000))) {
        await key.click();
        await filter.fill('').catch(() => {});
        return { page, where: `${each.place}, ${name}’s row`, why: '' };
      }
      looked.push(
        `${each.place}: ${drawn ? `${name}’s row drawn with no plugin-insert-pair` : `no row for ${name}`}`,
      );
    }
  }
  await filter.fill('').catch(() => {});
  return { page, where: null, why: looked.join('; ') };
}

async function insertPair(win, ears) {
  const host = await addTrack(win, { name: 'Pair', devices: ['factory.grandpiano'] });
  await selectTrack(win, host.id);
  const before = (await invoke(win, 'device_rack', { track: host.id })).cards.map(
    (card) => card.id,
  );
  const pressed = await pressInsertPair(win, ears);
  let how = `pressed in ${pressed.where}`;
  if (pressed.where === null) {
    check(
      '@devices.pair: Insert the pair drawn on Wavelyne Sub’s or Width’s row of the File Explorer, and pressed',
      false,
      pressed.why,
    );
    // ⛔ The command behind the key, so the backend's half is still proven — and named apart: the
    // key's own FAIL stands.
    await invoke(win, 'pair_insert', { track: host.id, at: before.length });
    how = 'by its command (`pair_insert`), the key not drawn';
  }
  const rack = await poll(
    () => invoke(win, 'device_rack', { track: host.id }),
    (view) => view.cards.length >= before.length + 2,
    15_000,
  );
  const added = rack.cards.filter((card) => !before.includes(card.id));
  const [newSub, newWidth] = added;
  const adjacent =
    newSub !== undefined &&
    newWidth !== undefined &&
    rack.cards.indexOf(newWidth) === rack.cards.indexOf(newSub) + 1;
  const linked = newWidth === undefined ? null : await pairOf(win, host.id, newWidth.id);
  const refusal = pressed.page === null ? '' : await textOf(pressed.page, 'browser-add-refusal');
  const label = await undoLabel(win);
  check(
    `@devices.pair: Insert the pair on a third track — two new cards, Wavelyne Sub then Wavelyne Width, linked (${pressed.where === null ? 'the command behind the key' : 'the key'})`,
    added.length === 2 &&
      newSub?.name === 'Wavelyne Sub' &&
      newWidth?.name === 'Wavelyne Width' &&
      adjacent &&
      linked?.linked === true &&
      linked.partner?.device === newSub.id,
    `${how}; ${added.map((card) => card.name).join(', ') || 'no new card'}${refusal ? `; refused: "${refusal}"` : ''}; linked ${linked?.linked}; undo ${label}`,
  );
  if (pressed.page !== null) await closePanel(win, 'explorer');
  if (newSub !== undefined) {
    const page = await editorRack(win, host.id, newSub.id, ears);
    if (page !== null) {
      await parkIn(page);
      await page.screenshot({ path: shotPath('dark', 40, 'pair-inserted'), style: NO_CURSOR });
    }
  }
}

// ── (5) The phone's door (TASK-617) ───────────────────────────────────────

/** A GET from this machine, answered as `{ status, body }` (the whole text), or `null` if unreachable. */
async function fetchFrom(url, timeout = 15_000) {
  try {
    const answer = await fetch(url, { signal: AbortSignal.timeout(timeout) });
    return { status: answer.status, body: await answer.text() };
  } catch {
    return null;
  }
}

async function phoneDoor(win, ears, exe) {
  // ⛔ The sidecar the release build is shipped with, beside its exe (`phone.rs`'s lookup).
  const sidecar = [
    join(dirname(exe), 'wavelyne-mixsir.exe'),
    join(dirname(exe), '..', 'wavelyne-mixsir.exe'),
  ].find((path) => existsSync(path));
  check(
    'MixSir’s sidecar is beside the release exe, where the app looks for it',
    sidecar !== undefined,
    sidecar ?? `none beside ${exe} — the release build places it (tauri.conf.json externalBin)`,
  );
  const room = await openWindow(win, 'room', ears);
  if (room === null) {
    check('@mixsir.generate: the Room’s window, to pair the phone', false);
    return;
  }
  const page = room.page;
  const send = page.getByTestId('phone-send');
  if (!(await shows(send, 'visible', 10_000))) {
    check('@mixsir.generate: the Room’s Phone section and its Send to my phone', false);
    return;
  }
  await send.scrollIntoViewIfNeeded().catch(() => {});
  const from = ears.asked.length;
  await send.click();
  const call = await answerSince(ears, from, 'phone_pair', RENDER_MS);
  const pairing = answerOf(call);
  if (pairing === null) {
    // ⛔ A machine with no LAN address cannot pair at all: said, and the refusal excused by name.
    if (call !== null && call.ok === false && call.body.includes('phone.refused.noNetwork')) {
      excused.add(call);
      skip(
        '@mixsir.generate: the phone’s door asked over the LAN address',
        'this machine has no LAN address, so MixSir cannot pair here (`phone.refused.noNetwork`)',
      );
    } else {
      const said = await textOf(page, 'phone-problem');
      check(
        '@mixsir.generate: Send to my phone pairs, so the door can be asked',
        false,
        `${(call?.body ?? 'no answer').slice(0, 160)} — "${said}"`,
      );
    }
    await closePanel(win, 'room');
    return;
  }
  const lan = lanUrl(pairing.url);
  const token = new URL(pairing.url).searchParams.get('t') ?? '';
  const origin = `http://${lan.host}:${lan.port}`;
  check(
    'MixSir paired on the LAN address, its token in the QR’s URL',
    lan.ok && lan.port === MIXSIR_PORT && /^[0-9a-f]{64}$/.test(token),
    lan.why,
  );
  await page.screenshot({ path: shotPath('dark', 50, 'mixsir-paired'), style: NO_CURSOR });

  // ⛔ The door, asked as the phone's page asks it, from here over the LAN address. ⚠ Five
  // refusals end a pairing (`pair.rs`): this asks for one, the token left off.
  const door = await fetchFrom(`${origin}/door?t=${token}`);
  const refused = await fetchFrom(`${origin}/door`);
  const guarded = tokenGuarded({ withToken: door, without: refused, token });
  const said = orNull(() => JSON.parse(door?.body ?? ''));
  check(
    '@mixsir.generate: the door is shut with no MIDI Master with the command door hosted — `/door` answers {"generate":false} with the token, and refuses without it',
    guarded.ok && said !== null && said.generate === false,
    `${guarded.why}; ${door === null ? 'no answer' : door.body.slice(0, 80)}`,
  );
  const served = await fetchFrom(`${origin}/?t=${token}`);
  const row = /<div\s+id="generate-row"([^>]*)>/i.exec(served?.body ?? '');
  const asks = (served?.body ?? '').includes("ask('/door')");
  check(
    '@mixsir.generate: the page it serves has its Generate row hidden, and asks the door before it shows it',
    served?.status === 200 && row !== null && /\bhidden\b/.test(row[1]) && asks,
    `page ${served?.status ?? 'unreached'}; ${row === null ? 'no generate-row' : `<div id="generate-row"${row[1]}>`}; asks /door ${asks}`,
  );
  skip(
    '@mixsir.generate: the door open — Generate shown on the phone, a press passed to MIDI Master',
    'it needs a build of MIDI Master with the command door hosted on a track, and a phone to press it (a Live-To-Do row)',
  );

  // ⛔ Stop ends it: the state gone, the light off, the address answering nothing.
  const stop = page.getByTestId('phone-stop');
  if (await shows(stop, 'visible', 5000)) await stop.click();
  const gone = await poll(
    () => invoke(win, 'phone_state'),
    (state) => state === null,
    10_000,
  );
  const led = await poll(
    () => attribute(page, 'phone-led', 'data-state'),
    (state) => state === 'off',
    8000,
  );
  const after = await poll(
    () => fetchFrom(`${origin}/door?t=${token}`, 3000),
    (answer) => answer === null,
    10_000,
  );
  check(
    '@mixsir.generate: Stop ends the pairing — its state gone, the light off, the door answering nothing',
    gone === null && led === 'off' && after === null,
    `state ${JSON.stringify(gone)?.slice(0, 60)}, light ${led}, door ${after === null ? 'silent' : after.status}`,
  );
  await closePanel(win, 'room');
}

// ── The summary ───────────────────────────────────────────────────────────

/** The ids `coverage.json` lists. */
const listedIds = () =>
  orNull(() => {
    const coverage = JSON.parse(readFileSync(join(ROOT, 'e2e', 'app', 'coverage.json'), 'utf8'));
    return coverage.features.map((feature) => feature.id);
  }) ?? [];

try {
  await main();
} catch (error) {
  console.error(`\n⛔ in ${section}: ${message(error)}`);
  check('the probe ran to its end', false, message(error).split('\n')[0]);
}
const run = tally(results);
// ⚠ A skipped id is accounted for, never driven: its SKIP line says why.
const gaps = coverageGaps({
  named: [...results, ...skipped].flatMap((each) => idsIn(each.name)),
  listed: listedIds(),
  wanted: WANTED,
});
if (gaps.unlisted.length > 0) {
  console.log(`\n▶ named here and not yet in coverage.json: ${gaps.unlisted.join(', ')}`);
}
if (gaps.undriven.length > 0) {
  console.log(`⛔ wanted and never driven: ${gaps.undriven.join(', ')}`);
}
console.log(
  `\n${run.passed} of ${run.total} passed${skipped.length > 0 ? `, ${skipped.length} skipped` : ''}  ·  screenshots in ${SHOTS}`,
);
for (const name of run.failedNames.slice(0, 40)) console.log(`  FAIL ${name}`);
for (const each of skipped) console.log(`  SKIP ${each.name} — ${each.why}`);
process.exit(run.green && gaps.undriven.length === 0 ? 0 : 1);
