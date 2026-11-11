#!/usr/bin/env node
/**
 * ⛔⛔ **PHASES M7 TO M10, IN THE RELEASE WINDOW** — MixSir paired, THE LAYOUT PASS, the
 * arrangement and the piano roll at FL Studio's bar, the clip launcher, the three device waves,
 * Retro Record and Find Similar, driven over CDP in the binary a user runs.
 *
 * ▶ The owner's check of a phase is the shipped window (`CLAUDE.md`: Reticle cannot see it), and
 * TASK-488's closeout runs this as `probe-m5.mjs` was M5 and M6's 425.5b. Each check is a
 * `PASS`/`FAIL` line, named by its `e2e/app/coverage.json` id where it has one; a check that
 * cannot run on this machine is a `SKIP` line that says why, never a pass.
 *
 * What it drives — the sections keep the brief's numbers; ⚠ (1) runs last, because it quits:
 *
 * 4. **the four phases, one short flow each**: the stage's *Follow* checklist with *All* and a
 *    piano playing four parts, each in its hand, then each part alone (`@stage.parts`); MixSir
 *    paired — the QR, the LAN address, the page fetched from here with its token and refused
 *    without it, a stem read back, *Stop* ending it (`@mixsir.pair`); a pattern picked and
 *    painted, the zoom bar's ends, thumb, keys and fit, its mini preview, FL Studio's tool
 *    letters (`@arrange.*`); a second arrangement, merged and undone, switched back
 *    (`@arrange.arrangements*`); the launcher's clip queued for the bar, its scene, its stops
 *    (`@launch.*`); the piano roll's Paint, Slice, the chord stamp and the note properties
 *    (`@editors.*`); each wave-1 and wave-2 device added, its face opened, a preset (or its
 *    recipe line) applied and one Undo (`@devices.*`); Retro Record held, saved as a clip, by
 *    its key, wiped (`@record.*`); Find Similar and Kick and Bass Match on a folder of this
 *    probe's own synthesized sounds (`@explorer.*`);
 * 3. **every panel laid out** (TASK-437I): every panel, window, dialog, menu, Settings tab and
 *    device face — at most its one main key rendered (`.wavelyne-hard-button`), every control
 *    named in words by the engine's own accessibility tree, its tooltips shown by the kit's layer
 *    on hover, and a screenshot of each in both themes into `<out>/shots/<theme>/` (TASK-437L's);
 * 2. **disabled means disabled** (TASK-430A), in the same walk: every disabled control shown
 *    (`:disabled`, `aria-disabled="true"`) hovered, pressed, and given Enter and Space — no IPC
 *    call, no change to the window or the project, no hover look — and its tooltip saying why;
 * 5. **the guard** over the whole run: no console error, no failed IPC call, no bridge refusal
 *    the probe did not ask for, no crash report; and the owner's folders untouched;
 * 1. **the windows reopen, ten times** (TASK-430A's intermittent window): the Mixer and the Room
 *    moved and sized by the platform as a producer drags them, quit, and launched ten times —
 *    each launch both back to the pixel and each quit storing the same place; then the Room
 *    closed by its ✕ stays closed; no Wavelyne process left after any quit.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row or the owner's eye:** a real phone on the
 * network (the page is fetched from this machine over the LAN address instead); the Report
 * dialog (only a caught render error opens it); MIDI Master's *Generate* from the phone
 * (TASK-437N); Retro Record's global hotkey, tray and MIDI foot-switch (opt-in, and a virtual
 * MIDI port); a take judged by ear; the physical drag out of the window; the folder pickers; and
 * macOS's and Linux's WebKit (THE WEBKIT LEG).
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile` (Handscore's stores looked for in an empty
 * folder there, `HANDSCORE_DATA_DIR`); the probe's own sounds are written to `<out>/probe-sounds`
 * and that folder is the scratch profile's one library folder; the owner's own two folders are
 * compared before and after. It refuses to start while an Wavelyne is open. ⚠ It opens the real
 * audio device, and **only with `--real-input` does Retro Record hold the default recording
 * device for a few seconds and save what it heard as two clips in the scratch profile** — there
 * is no dummy input in the release build; unasked, that flow is skipped. MixSir's sidecar binds port 7434 for as long as the pairing lasts (Windows may
 * ask whether to allow it the first time). It moves and sizes two of the app's own windows
 * through the platform (`lib/probe-os-window.mjs`).
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m7.mjs <out> [--all-tips] [--all-disabled] [--real-input]
 *   --all-tips      hover every tooltip of every panel (by default a spread of `TIPS_PER_PANEL`)
 *   --all-disabled  press every disabled control (by default `DISABLED_PER_PANEL` a panel)
 *   --real-input    ⛔ let Retro Record hold THIS machine's default recording device for its flow —
 *                   the room's microphone (the release build has no dummy input). Off by default:
 *                   unasked, the section is SKIPPED with the reason, and nothing is recorded.
 */

import {
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  realpathSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import { readWav, secondsOf } from './lib/probe-audio.mjs';
import { ROOT } from './lib/files.mjs';
import {
  HOVER_LOOK,
  aloneVerdict,
  axWithin,
  coverageGaps,
  disabledVerdict,
  domSubtree,
  handsVerdict,
  idsIn,
  keysVerdict,
  lanUrl,
  lookChanged,
  namesVerdict,
  newCalls,
  onTheBar,
  paintedRun,
  physicalOf,
  pickWindow,
  placesToLeave,
  pointLands,
  readingOf,
  recordsSteady,
  reopenRuns,
  sceneTook,
  similarCorpus,
  similarRanked,
  spanOf,
  spread,
  steadyPart,
  tally,
  tipVerdict,
  tipWords,
  tokenGuarded,
  wav16,
  whyVerdict,
  zoomVerdict,
} from './lib/probe-layout.mjs';
import { frameFor, osWindows, placeOsWindow } from './lib/probe-os-window.mjs';
import {
  answerRecovery,
  askBridge,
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
  placeOf,
  poll,
  processAlive,
  revealTrack,
  samePlace,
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

/** ⚠ Not one the other probes use (9223–9228, 9232–9236). */
const PORT = 9237;
/** The first run: the splash, the EULA, the audio device. */
const BOOT_MS = 120_000;
/** A render: the phone's stems, a scan of the library. */
const RENDER_MS = 300_000;
/** ⚠ The kit's tooltip shows 400 ms after the pointer arrives (`kit/Tooltip.tsx`). */
const TIP_SHOWS_MS = 400;
/** A spread of each panel's tooltips, unless `--all-tips`. */
const TIPS_PER_PANEL = 8;
/** Each panel's disabled controls pressed, unless `--all-disabled`. */
const DISABLED_PER_PANEL = 10;
/** ⛔ The relaunches that must each bring the windows back (TASK-430A: "ten times in a row"). */
const RELAUNCHES = 10;
/** The windows left open at the quit. */
const WINDOWS = ['mixer', 'room'];
/** MixSir's sidecar listens here (`crates/wavelyne-link`'s `serve.rs`). */
const MIXSIR_PORT = 7434;
const NO_CURSOR = readFileSync(join(ROOT, 'e2e', 'screenshot.css'), 'utf8');

const OUT_ARG = process.argv[2];
if (OUT_ARG === undefined || OUT_ARG.startsWith('--')) {
  console.error(
    'usage: node scripts/probe-m7.mjs <out> [--all-tips] [--all-disabled] [--real-input]',
  );
  process.exit(2);
}
const ALL_TIPS = process.argv.includes('--all-tips');
const ALL_DISABLED = process.argv.includes('--all-disabled');
/** ⛔ Retro Record may hold the real default input only when asked (`--real-input`). */
const REAL_INPUT = process.argv.includes('--real-input');
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const PROFILE = join(OUT, 'profile');
/** ⛔ The probe's own sounds, and the scratch profile's one library folder. */
const SOUNDS = join(OUT, 'probe-sounds');
/** ⛔ Handscore's stores are looked for here, and there are none: the owner's are never read. */
const HANDSCORE = join(PROFILE, 'Handscore');
/** Wavelyne's own data folder on the scratch profile (`store::data_dir`). */
const DATA = join(scratchProfile(PROFILE).roaming, 'Freally Wavelyne');
const CRASHES = join(DATA, 'crashes');
const TAKES = join(DATA, 'Takes');

const { results, check } = checker();
/** The checks that could not run here, each with why: never a pass. */
const skipped = [];
const skip = (name, why) => {
  skipped.push({ name, why });
  console.log(`SKIP  ${name}  — ${why}`);
};
let section = '(start)';
const message = (error) => (error instanceof Error ? error.message : String(error));
/** What `read` answers, or `null` where it throws (a body that is not JSON, a WAV that is not one). */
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
const BPM = 120;
/** ⛔ The four parts, named as the stage's bridge reads a part from a name (`stage.rs`). */
const SONG_TRACKS = [
  {
    key: 'melody',
    name: 'Melody',
    part: 'melody',
    // A line over G5–C6, a beat a note.
    notes: [79, 81, 83, 84, 83, 81, 79, 76].map((pitch, beat) => [
      beat * PPQ,
      PPQ - 60,
      pitch,
      100,
    ]),
  },
  {
    key: 'counter',
    name: 'Counter',
    part: 'counter',
    notes: [72, 74, 76, 74].map((pitch, half) => [half * 2 * PPQ, 2 * PPQ - 120, pitch, 80]),
  },
  {
    key: 'chords',
    name: 'Chords',
    part: 'chords',
    // ⚠ On the off-beats, so the left hand strides from the bass to them as a pianist does.
    notes: [1, 3, 5, 7].flatMap((beat) =>
      (beat < 4 ? [52, 55, 60] : [53, 57, 60]).map((pitch) => [beat * PPQ, PPQ - 60, pitch, 80]),
    ),
  },
  {
    key: 'bass',
    name: 'Bass',
    part: 'bass',
    notes: [0, 2, 4, 6].map((beat) => [beat * PPQ, PPQ - 60, beat < 4 ? 36 : 41, 96]),
  },
];
const SONG_BARS = 2;

/** ⛔ The ten devices of waves 1 and 2, as the registry names them (`wavelyne-dsp`). */
const WAVES = [
  // ⚠ Effects go after the instrument, on a MIDI track with one.
  {
    uid: 'kick_carve',
    name: 'Wavelyne Kick Carve',
    id: 'devices.kick-carve',
    host: 'fx',
    // ⚠ No preset picker: its presets are recipe lines (`kick_carve.rs` — *Tight 808*).
    recipe: 'wavelyne:1:kick_carve:MTQsMjUsNTAsMiwwLDQsMjAsMTUwLDIsMA',
  },
  {
    uid: 'bass_unison',
    name: 'Wavelyne Bass Unison',
    id: 'devices.bass-unison',
    host: 'fx',
    recipe: 'wavelyne:1:bass_unison:OCwzMCwwLjcsMCwxMiw4MCwxNTAsMTEwLDEwMCw5LDAsMQ', // Neuro Grind
  },
  {
    uid: 'dispersion_delay',
    name: 'Wavelyne Dispersion Delay',
    id: 'devices.dispersion-delay',
    host: 'fx',
    face: 'dispersion-face',
    // ⚠ No presets exist: a control turned on its face instead.
    knob: true,
  },
  // ⚠ Note devices go before the instrument (`at: 0`).
  {
    uid: 'groove',
    name: 'Wavelyne Groove',
    id: 'devices.groove',
    host: 'notes',
    face: 'groove-face',
    picker: 'groove-library',
  },
  {
    uid: 'chord_trigger',
    name: 'Wavelyne Chord Trigger',
    id: 'devices.chord-trigger',
    host: 'notes',
    // ⚠ Its own face (`chord-trigger-face-<id>`, `devices/chordtrigger/`) was being written as
    // this probe was: looked for, and said, but not required. Its presets are recipe lines.
    optionalFace: 'chord-trigger-face',
    recipe: 'wavelyne:1:chord_trigger:Miw5LDEwLDAsNTcsMSwyLDAsMTIsMCw0OCw5Ng', // Minor Ballad
  },
  {
    uid: 'glide',
    name: 'Wavelyne Glide',
    id: 'devices.glide',
    host: 'notes',
    // ⚠ Its lane editor was not built as this probe was written; the generic panel is its face.
    recipe: 'wavelyne:1:glide:MSwyLDI1MCwzLDIyMCwwLDMsMTIsMCwxLDAsMSwwLDYw', // UK Drill Long
  },
  // ⚠ Each instrument replaces the one before it: a track each.
  {
    uid: 'groove_kit',
    name: 'Wavelyne Groove Kit',
    id: 'devices.groove-kit',
    host: 'own',
    face: 'groove-face',
    picker: 'groove-library',
  },
  {
    uid: 'siren',
    name: 'Wavelyne Siren',
    id: 'devices.siren',
    host: 'own',
    face: 'siren-face',
    picker: 'siren-presets',
  },
  {
    uid: 'grain_layers',
    name: 'Wavelyne Grain Layers',
    id: 'devices.grain-layers',
    host: 'own',
    face: 'grain-layers-face',
    picker: 'grain-layers-preset',
  },
  {
    uid: 'storm',
    name: 'Wavelyne Storm',
    id: 'devices.storm',
    host: 'own',
    face: 'storm-face',
    picker: 'storm-presets',
  },
];
/** ⛔ One of each older family beside the waves, for the rack's faces (TASK-437I). */
const FAMILIES = [
  { uid: 'factory.grandpiano', name: 'factory instrument' },
  { uid: 'whetstone', name: 'stock effect' },
  { uid: 'doubler', name: 'studio device' },
];

/** ⛔ The ids this probe exists to drive (TASK-488's brief); any never named is a hole. */
const WANTED = [
  'stage.parts',
  'mixsir.pair',
  'arrange.pattern-paint',
  'arrange.zoom-bar',
  'arrange.zoom-bar-preview',
  'arrange.tool-keys',
  'arrange.arrangements',
  'arrange.arrangements-merge',
  'launch.clips',
  'launch.scenes',
  'launch.stop',
  'editors.paint-tool',
  'editors.slice-tool',
  'editors.chord-stamp',
  'editors.note-properties',
  ...WAVES.map((device) => device.id),
  'record.backroll',
  'record.backroll-indicator',
  'record.backroll-wipe',
  'record.backroll-triggers',
  'explorer.find-similar',
  'explorer.kick-bass-match',
  'layout.windows-reopen',
  'kit.disabled',
];

// ── The guard's ears, over every window ───────────────────────────────────

/** The pages already heard, and the launches whose new pages are, so none is heard twice. */
const heardPages = new WeakSet();
const watchedLaunches = new WeakSet();

/**
 * ⛔ **Where a red line came from, said as it happens**: the section, the window and the error's
 * own stack — so a guard's FAIL names its moment (probe-m5's run 2).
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
/** The newest `score` call that carried bridge command `command`, or `null`. */
const newestBridge = (ears, command) =>
  ears.calls
    .filter((call) => call.command === 'score' && bridgeCommandOf(call) === command)
    .sort((a, b) => (a.askedAt ?? -1) - (b.askedAt ?? -1))
    .at(-1) ?? null;
/** What a `score` call asked of the bridge: its `args`, or `null`. */
const bridgeArgsOf = (call) =>
  orNull(() => JSON.parse(JSON.parse(call?.sent ?? '').body).args ?? null);
/** What the bridge answered a `score` call: its `ok`, or `null`. */
const bridgeAnswerOf = (call) => answerOf(call)?.ok ?? null;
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
const boxOf = (page, testId) =>
  page
    .getByTestId(testId)
    .first()
    .boundingBox()
    .catch(() => null);
/** The page's focus let go, so a shortcut reaches the window's own keys. */
const unfocus = (page) =>
  page.evaluate(() => {
    const active = globalThis.document.activeElement;
    if (active instanceof globalThis.HTMLElement) active.blur();
  });
const undo = (win) => fromMenu(win, 'edit', 'menu-undo');
/** What Undo would take back now: the project's undo label key. */
const undoLabel = async (win) => (await invoke(win, 'arrangement_state')).summary.undoLabelKey;
/** Rounded for a sentence. */
const fixed = (value, places = 2) =>
  typeof value === 'number' && Number.isFinite(value) ? value.toFixed(places) : String(value);
/** A short hash of a text (FNV-1a), so a reading carries it rather than the text. */
function hashOf(text) {
  let hash = 0x811c9dc5;
  for (let at = 0; at < text.length; at += 1) {
    hash ^= text.charCodeAt(at);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16);
}

/** Presses a kit key named by its test id if its `aria-pressed` is not `on`. */
async function pressedTo(page, testId, on) {
  const key = page.getByTestId(testId).first();
  if ((await key.count()) === 0) return false;
  if (((await key.getAttribute('aria-pressed')) === 'true') !== on) await key.click();
  return poll(
    async () => (await key.getAttribute('aria-pressed').catch(() => null)) === String(on),
    (yes) => yes,
    5000,
  );
}

/**
 * ⛔ **Chooses on a kit control as a producer does** (`src/test/kit.ts`' `kitPick`, over CDP):
 * a segment of a `Segmented` (`role="radiogroup"`), or an option of a `Dropdown`'s list
 * (`<testId>-list`, portalled to the window's body) — the first whose `data-value` `wanted`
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

/**
 * ⚠ What `read` makes of a kit list's options (`<testId>-list`), the list opened and closed
 * again where it was closed — or `null` when it never showed.
 */
async function readList(page, testId, read) {
  const list = page.getByTestId(`${testId}-list`);
  const wasOpen = (await list.count()) > 0;
  if (!wasOpen) await page.getByTestId(testId).first().click();
  if (!(await shows(list, 'visible', 5000))) return null;
  const found = await list.locator('[role="option"][data-value]').evaluateAll(read);
  if (!wasOpen) await page.keyboard.press('Escape');
  return found;
}

/** ⚠ Every value a kit `Dropdown` offers. */
async function kitOptions(page, testId) {
  if ((await page.getByTestId(testId).first().count()) === 0) return [];
  const values = await readList(page, testId, (all) =>
    all.map((option) => option.getAttribute('data-value')),
  );
  return values ?? [];
}

/** ⚠ What a kit multi-select has ticked (`aria-selected`). */
const kitTicked = (page, testId) =>
  readList(page, testId, (all) =>
    all
      .filter((option) => option.getAttribute('aria-selected') === 'true')
      .map((option) => option.getAttribute('data-value')),
  );

/** Drags with the pointer from one point to another, in `steps`. */
async function drag(page, from, to, steps = 12) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps });
  await page.mouse.up();
}

/** The middle of a box. */
const middle = (box) => ({ x: box.x + box.width / 2, y: box.y + box.height / 2 });

// ── Building through the app's own commands ───────────────────────────────

/** Every clip on `tracks` (all the project's when none are given). */
async function clipsOf(win, tracks) {
  const { arrangement } = await invoke(win, 'arrangement_state');
  const ids = tracks ?? arrangement.tracks.map((row) => row.id);
  if (ids.length === 0) return [];
  return invoke(win, 'arrangement_clips', {
    tracks: ids,
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks, 64 * BAR),
  });
}

/**
 * ⛔ A device added through the device command, as the browser's Add does — at the end of the
 * rack, or at its head (`atHead`: a note device, before the instrument). Answers its card once
 * the rack lists a card it did not, or `null`.
 */
async function addDevice(win, track, uid, { atHead = false } = {}) {
  const before = new Set(
    (await invoke(win, 'device_rack', { track })).cards.map((card) => card.id),
  );
  const at = atHead ? 0 : before.size;
  await invoke(win, 'device_add', { track, uid, at });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track }),
    (view) => view.cards.some((card) => !before.has(card.id)),
    30_000,
  );
  return rack.cards.find((card) => !before.has(card.id)) ?? null;
}

/**
 * ⛔ A MIDI track with its rack and one pattern of `notes` (`[start, length, pitch, velocity]`)
 * at `startTick`, as the browser's Add, the arrangement's Place and the roll's pencil do.
 * Answers `{ id, clip }` — the track and its pattern clip (`null` with no notes).
 */
async function addTrack(win, { name, devices = [], notes = [], length = BAR, startTick = 0 }) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'midi' && each.name === name)
    .at(-1);
  if (made === undefined) throw new Error(`Track ▸ MIDI made no track called ${name}`);
  for (const uid of devices) await addDevice(win, made.id, uid);
  if (notes.length === 0) return { id: made.id, clip: null };
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track: made.id, startTick, lengthTicks: length, source: null },
  });
  const clip = (await clipsOf(win, [made.id])).find((each) => each.startTick === startTick);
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

/** ⛔ The song: 120 BPM in 4/4, the four parts on the grand, two bars. Answers each `{ id, clip }`. */
async function buildSong(win) {
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setTempoMap', map: [{ tick: 0, bpm: BPM, curve: 'instant' }] },
  });
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setTimeSigMap', map: [{ tick: 0, numerator: 4, denominator: 4 }] },
  });
  const song = {};
  for (const track of SONG_TRACKS) {
    song[track.key] = await addTrack(win, {
      name: track.name,
      devices: ['factory.grandpiano'],
      notes: track.notes,
      length: SONG_BARS * BAR,
    });
  }
  return song;
}

/** A device's every control's value, from its own panel's answer. */
async function paramsOf(win, track, device) {
  const panel = await invoke(win, 'device_panel', { track, device }).catch(() => null);
  return (panel?.params ?? []).map((param) => `${param.id}=${param.value}`).join(' ');
}

/**
 * ⛔ `id`'s panel window once it is made (by 15 s) — or `null` — and, given `ears`, every page of
 * the launch heard into them.
 */
async function windowMade(win, id, ears) {
  const made = await poll(
    () => windowOf(win, id),
    (each) => each !== null,
    15_000,
  );
  if (made !== null && ears !== undefined) hearEverywhere(win, ears);
  return made;
}

/** ⛔ `id`'s panel opened by its key, in its own window: as [`windowMade`]. */
async function openWindow(win, id, ears) {
  await openPanel(win, id);
  return windowMade(win, id, ears);
}

/**
 * ⛔ **The Editor's window on `track`'s rack**: the track selected in the arrangement, the
 * window opened by its key, its Rack tab. Answers the window's page once `card` is on it, or
 * `null` (probe-m5's `editorRack`).
 */
async function editorRack(win, track, card, ears) {
  await selectTrack(win, track);
  const editor = await openWindow(win, 'editor', ears);
  if (editor === null) return null;
  const page = editor.page;
  const tab = page.getByTestId('editor-tab-rack');
  if (await shows(tab, 'visible', 10_000)) await tab.click();
  if (!(await shows(page.getByTestId(`device-card-${card}`), 'visible', 15_000))) return null;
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

/** ⛔ The probe's own sounds, written to `<out>/probe-sounds`, and that folder made the library. */
function writeSounds() {
  freshProfile(SOUNDS, join(OUT, '.probe-m7-sounds'), 'scripts/probe-m7.mjs');
  const corpus = similarCorpus();
  for (const each of corpus)
    writeFileSync(join(SOUNDS, each.name), wav16(each.channels, each.rate));
  // ⛔ The scratch profile's library: Rust stores a folder canonicalised (`Roots::remember`,
  // a verbatim `\\?\` path on Windows) and compares against that form (`Roots::knows`).
  mkdirSync(DATA, { recursive: true });
  const canonical = realpathSync.native(SOUNDS);
  const stored = process.platform === 'win32' ? `\\\\?\\${canonical}` : canonical;
  writeFileSync(join(DATA, 'library-roots.json'), JSON.stringify([stored], null, 2));
  return corpus;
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
  // ⚠ The marks live beside each folder, so a run never lists its own mark as a sound.
  freshProfile(PROFILE, join(OUT, '.probe-m7-profile'), 'scripts/probe-m7.mjs');
  freshProfile(SHOTS, join(OUT, '.probe-m7-shots'), 'scripts/probe-m7.mjs');
  const corpus = writeSounds();
  mkdirSync(HANDSCORE, { recursive: true });
  // ⛔ The child inherits it (`launchPlan` copies the environment).
  process.env.HANDSCORE_DATA_DIR = HANDSCORE;

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };

  // ── Launch A: sections 4, 3 and 2, 5, then (1)'s first quit ────────────
  const first = await driveShippedApp(PORT, { exe, profile: PROFILE, readySelector: null });
  let left = null;
  const records = [];
  try {
    const win = await mainWindow(first.page, BOOT_MS);
    const ears = hearMain(win);

    await runSection('(start) the first run', async () => {
      const scrims = await firstRun(win, BOOT_MS);
      check(
        'the first run asks nothing more once the EULA and updates are answered',
        scrims.length === 0,
        scrims.join(', '),
      );
    });
    hearEverywhere(win, ears);

    let song = null;
    await runSection('(4) the song', async () => {
      await fromMenu(win, 'file', 'menu-new');
      await pause(800);
      song = await buildSong(win);
      check(
        'the song is built: Melody, Counter, Chords and Bass on the grand, two bars at 120 BPM',
        SONG_TRACKS.every((track) => song[track.key]?.clip !== null),
        SONG_TRACKS.map((track) => `${track.name} ${song[track.key]?.id}`).join(', '),
      );
    });
    const made = { song, devices: [] };
    if (song !== null) {
      await runSection('(4) the stage’s parts', () => stageParts(win, ears, song));
      await runSection('(4) MixSir', () => mixsir(win, ears, exe));
      await runSection('(4) the arrangement', () => arrangement(win, ears, made));
      await runSection('(4) arrangements and the launcher', () => launcher(win, ears, song));
      await runSection('(4) the piano roll', () => pianoRoll(win, ears, made));
    }
    await runSection('(4) the devices', () => devices(win, ears, made));
    await runSection('(4) Retro Record', () => retroRecord(win, ears));
    await runSection('(4) Find Similar', () => findSimilar(win, ears, corpus));

    await runSection('(3) every panel, and (2) disabled means disabled', () =>
      panelWalk(win, ears, made),
    );

    await runSection('(5) the guard', async () => {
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

    await runSection('(1) the windows, at the first quit', async () => {
      left = await leaveWindows(win, first.child);
      const quitOk = await quit(win, first.child, 'the first launch');
      if (quitOk) records.push(storedPlaces());
    });
  } finally {
    first.kill();
  }

  // ── Launches 2 to 12: the windows reopen (TASK-430A) ───────────────────
  if (left !== null) {
    await runSection('(1) the windows reopen', () => reopen(exe, left, records));
  }

  // ── (k) The profiles ──────────────────────────────────────────────────
  section = '(k) the profiles';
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
    'no crash report in the scratch profile after every launch',
    crashFiles.length === 0,
    crashFiles.slice(0, 3).join(', '),
  );
}

// ── (4) The stage's parts (TASK-437J) ─────────────────────────────────────

async function stageParts(win, ears, song) {
  await openPanel(win, 'stage');
  if (!(await shows(win.getByTestId('stage-panel'), 'visible', 20_000))) {
    check('@stage.parts: the stage shows', false);
    return;
  }
  // ⛔ The Melody chosen: the lead, on the grand, so the stage stands a piano.
  await selectTrack(win, song.melody.id);
  const ids = SONG_TRACKS.map((track) => song[track.key].id);
  const ticked = await poll(
    () => kitTicked(win, 'stage-follow'),
    (now) => Array.isArray(now) && ids.every((id) => now.includes(id)),
    15_000,
  );
  const allOn = await attribute(win, 'stage-follow-all', 'aria-selected');
  check(
    '@stage.follow: Follow is a checklist of the project’s MIDI tracks, All ticked by default',
    Array.isArray(ticked) && ids.every((id) => ticked.includes(id)),
    `ticked ${JSON.stringify(ticked)}; All ${allOn ?? '(read with the list closed)'}`,
  );
  // ⛔ The page's own ask carries the other ticked tracks.
  const asked = await poll(
    async () => newestBridge(ears, 'stage_get'),
    (call) => {
      const args = bridgeArgsOf(call);
      return Array.isArray(args?.tracks) && ids.every((id) => args.tracks.includes(id));
    },
    15_000,
  );
  const pageArgs = bridgeArgsOf(asked);
  check(
    'the stage asks the bridge for every ticked track with the lead (`stage_get` `tracks`)',
    Array.isArray(pageArgs?.tracks) && ids.every((id) => pageArgs.tracks.includes(id)),
    JSON.stringify(pageArgs),
  );
  const band = await askBridge(win, 'stage_get', { trackId: song.melody.id, tracks: ids });
  const events = band?.song?.handPlan?.events ?? [];
  const hands = handsVerdict(
    events,
    SONG_TRACKS.map((track) => track.part),
  );
  check(
    `@stage.parts: All on a ${band?.song?.stand?.kind ?? '?'} — the four parts at once, the bass and chords in the left hand, the melody and counter in the right`,
    band?.song?.stand?.kind === 'piano' && hands.ok,
    `${hands.why}; ${band?.song?.handPlan?.unreachable?.length ?? 0} unreachable`,
  );
  await win.screenshot({ path: shotPath('flows', 10, 'stage-four-parts'), style: NO_CURSOR });

  // ⛔ Each part alone: every tick taken off by *All*, then the one ticked; the page asks for it.
  const field = win.getByTestId('stage-follow').first();
  const list = win.getByTestId('stage-follow-list');
  const tickedTracks = list.locator(
    '[role="option"][data-value][aria-selected="true"]:not([data-all])',
  );
  const tickedNow = () => tickedTracks.count();
  for (const track of SONG_TRACKS) {
    const id = song[track.key].id;
    if ((await list.count()) === 0) await field.click();
    await shows(list, 'visible', 5000);
    // ⚠ *All* on a mixed list ticks every track first, so it may take two presses to clear.
    for (let tries = 0; tries < 3 && (await tickedNow()) > 0; tries += 1) {
      await win.getByTestId('stage-follow-all').click();
      await pause(200);
    }
    await list.locator(`[role="option"][data-value="${id}"]`).click();
    await pause(200);
    const only = await tickedTracks.evaluateAll((options) =>
      options.map((option) => option.getAttribute('data-value')),
    );
    await win.keyboard.press('Escape');
    if (JSON.stringify(only) !== JSON.stringify([id])) {
      check(
        `@stage.parts: ${track.name} ticked alone on Follow`,
        false,
        `ticked ${JSON.stringify(only)}`,
      );
      continue;
    }
    const alone = await poll(
      async () => newestBridge(ears, 'stage_get'),
      (call) => {
        const args = bridgeArgsOf(call);
        return args?.trackId === id && !(args.tracks?.length > 1);
      },
      15_000,
    );
    const answer =
      bridgeAnswerOf(alone)?.song ?? (await askBridge(win, 'stage_get', { trackId: id }))?.song;
    const verdict = aloneVerdict(answer?.arrangement?.parts, track.part);
    check(
      `@stage.parts: ${track.name} ticked alone — the stage asks for it and plays it alone`,
      bridgeArgsOf(alone)?.trackId === id && verdict.ok,
      verdict.why,
    );
  }
  // All again, as the stage starts.
  if ((await list.count()) === 0) await field.click();
  for (
    let tries = 0;
    tries < 3 && (await attribute(win, 'stage-follow-all', 'aria-selected')) !== 'true';
    tries += 1
  ) {
    await win.getByTestId('stage-follow-all').click();
    await pause(200);
  }
  await win.keyboard.press('Escape');
  await closePanel(win, 'stage');
}

// ── (4) MixSir paired (TASK-437) ──────────────────────────────────────────

/** A GET from this machine, answered as `{ status, body, bytes }`, or `null` if unreachable. */
async function fetchFrom(url, timeout = 15_000) {
  try {
    const answer = await fetch(url, { signal: AbortSignal.timeout(timeout) });
    const bytes = new Uint8Array(await answer.arrayBuffer());
    return { status: answer.status, body: new TextDecoder().decode(bytes.slice(0, 4096)), bytes };
  } catch {
    return null;
  }
}

async function mixsir(win, ears, exe) {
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
    check('@mixsir.pair: the Room’s window', false);
    return;
  }
  const page = room.page;
  const send = page.getByTestId('phone-send');
  if (!(await shows(send, 'visible', 10_000))) {
    check('@mixsir.pair: the Room’s Phone section and its Send to my phone', false);
    return;
  }
  await send.scrollIntoViewIfNeeded().catch(() => {});
  const from = ears.asked.length;
  await send.click();
  const call = await answerSince(ears, from, 'phone_pair', RENDER_MS);
  const pairing = answerOf(call);
  if (pairing === null) {
    const said = await textOf(page, 'phone-problem');
    check(
      '@mixsir.pair: Send to my phone renders the mix and its parts and pairs',
      false,
      `${(call?.body ?? 'no answer').slice(0, 160)} — "${said}"`,
    );
    return;
  }
  const qr = await page
    .getByTestId('phone-qr')
    .evaluate((svg) => ({
      viewBox: svg.getAttribute('viewBox'),
      path: svg.querySelector('path')?.getAttribute('d')?.length ?? 0,
    }))
    .catch(() => null);
  const shownUrl = await textOf(page, 'phone-url');
  const lan = lanUrl(pairing.url);
  const token = new URL(pairing.url).searchParams.get('t') ?? '';
  const size = (pairing.qr?.width ?? 0) + 8;
  check(
    '@mixsir.pair: Send to my phone shows a QR and the LAN address it holds',
    qr !== null &&
      qr.path > 0 &&
      qr.viewBox === `0 0 ${size} ${size}` &&
      shownUrl === pairing.url &&
      lan.ok &&
      lan.port === MIXSIR_PORT &&
      /^[0-9a-f]{64}$/.test(token),
    `${lan.why}; QR ${pairing.qr?.width}×${pairing.qr?.width} modules (viewBox ${qr?.viewBox}); ${pairing.parts?.length} parts`,
  );
  await page.screenshot({ path: shotPath('flows', 20, 'mixsir-paired'), style: NO_CURSOR });

  // ⛔ The phone's own asks, made from here over the LAN address. ⚠ Five refusals end a pairing
  // (`pair.rs`): this asks for one, the token left off.
  const origin = `http://${lan.host}:${lan.port}`;
  const manifest = await fetchFrom(`${origin}/manifest?t=${token}`);
  const refused = await fetchFrom(`${origin}/manifest`);
  const guarded = tokenGuarded({ withToken: manifest, without: refused, token });
  const parts = orNull(() => JSON.parse(manifest?.body ?? '').parts ?? null);
  check(
    '@mixsir.pair: the pairing answers the manifest with its token, and refuses it without',
    guarded.ok && Array.isArray(parts) && parts[0]?.mix === true,
    `${guarded.why}; ${parts?.length ?? 0} parts, the first ${parts?.[0]?.name ?? '?'}`,
  );
  const pageAnswer = await fetchFrom(`${origin}/?t=${token}`);
  const stem = await fetchFrom(`${origin}/stem/0.wav?t=${token}`, 60_000);
  const wav = stem?.status === 200 ? orNull(() => readWav(stem.bytes)) : null;
  check(
    '@mixsir.pair: the phone’s page is served, and the mix downloads as a WAV that plays',
    pageAnswer?.status === 200 &&
      /<html/i.test(pageAnswer.body) &&
      wav !== null &&
      secondsOf(wav) > 1,
    wav === null
      ? `page ${pageAnswer?.status}, stem ${stem?.status}`
      : `${wav.sampleRate} Hz, ${wav.bits}-bit, ${wav.channels} ch, ${fixed(secondsOf(wav), 1)} s`,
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
    () => fetchFrom(`${origin}/`, 3000),
    (answer) => answer === null,
    10_000,
  );
  check(
    '@mixsir.pair: Stop ends the pairing — its state gone, the light off, the address answering nothing',
    gone === null && led === 'off' && after === null,
    `state ${JSON.stringify(gone)?.slice(0, 60)}, light ${led}, address ${after === null ? 'silent' : after.status}`,
  );
  await closePanel(win, 'room');
}

// ── (4) The arrangement (TASK-437O, 437P, 437S) ───────────────────────────

/** The zoom bar's span, as it says it. */
const spanNow = async (win) =>
  spanOf(await attribute(win, 'arrangement-scrollbar', 'aria-valuetext'));

async function arrangement(win, ears, made) {
  // ⛔ A lane to paint on, and a one-bar pattern far out to paint with (it makes the song long
  // enough for the zoom bar to have somewhere to go).
  const paint = await addTrack(win, {
    name: 'Paint',
    notes: [
      [0, 480, 67, 90],
      [960, 480, 71, 90],
    ],
    length: BAR,
    startTick: 23 * BAR,
  });
  made.paint = paint;
  // Snap to the bar, then everything fitted on screen.
  const snap = await kitPick(win, 'arrangement-snap', 'bar');
  const snapped = await poll(
    async () => (await invoke(win, 'arrangement_state')).arrangement.settings?.snap,
    (mode) => mode === 'bar',
    5000,
  );
  check(
    'the arrangement’s Snap set to the bar on its dropdown',
    snap === 'bar' && snapped === 'bar',
    String(snapped),
  );
  await win.getByTestId('arrangement-fit').click();
  await pause(400);

  // ── The pattern picked, then painted (TASK-437O) ──
  section = '(4) the arrangement: paint';
  if ((await win.getByTestId('arrangement-picker').count()) === 0) {
    await pressedTo(win, 'arrangement-picker-toggle', true);
  }
  const entry = win.getByTestId(`arrangement-picker-pattern:${paint.clip.sourceId}`);
  const offered = await shows(entry, 'visible', 10_000);
  if (offered) await entry.click();
  const tool = await poll(
    () => attribute(win, 'arrangement-canvas', 'data-tool'),
    (now) => now === 'paint',
    5000,
  );
  check(
    '@arrange.pattern-paint: a pattern picked in the picker beside the arrangement makes the tool Paint',
    offered && tool === 'paint',
    `tool ${tool}`,
  );
  await revealTrack(win, paint.id);
  const header = await boxOf(win, `track-header-${paint.id}`);
  const canvas = await boxOf(win, 'arrangement-canvas');
  if (header === null || canvas === null) {
    check('@arrange.pattern-paint: the Paint lane on screen', false);
    return;
  }
  const lane = header.y + header.height / 2;
  const at = (share) => ({ x: canvas.x + canvas.width * share, y: lane });
  const before = await clipsOf(win, [paint.id]);
  await win.mouse.click(at(0.2).x, lane);
  const clicked = await poll(
    () => clipsOf(win, [paint.id]),
    (now) => now.length > before.length,
    5000,
  );
  const one = paintedRun({
    before,
    after: clicked,
    track: paint.id,
    source: paint.clip.sourceId,
    lengthTicks: BAR,
    bar: BAR,
  });
  check(
    '@arrange.pattern-paint: a left-click on the empty lane drops the pattern there at the snap, linked to it',
    one.ok && one.clips.length === 1,
    one.why,
  );
  const stroke = await (async () => {
    await drag(win, at(0.35), at(0.6), 24);
    return poll(
      () => clipsOf(win, [paint.id]),
      (now) => now.length > clicked.length + 1,
      5000,
    );
  })();
  const run = paintedRun({
    before: clicked,
    after: stroke,
    track: paint.id,
    source: paint.clip.sourceId,
    lengthTicks: BAR,
    bar: BAR,
    atLeast: 2,
  });
  const label = await undoLabel(win);
  check(
    '@arrange.pattern-paint: a left-drag paints copies along the lane, one after another',
    run.ok,
    `${run.why}; undo ${label}`,
  );
  await undo(win);
  const strokeUndone = await poll(
    () => clipsOf(win, [paint.id]),
    (now) => now.length === clicked.length,
    5000,
  );
  check(
    '… and one Undo takes the whole stroke back',
    strokeUndone.length === clicked.length,
    `${stroke.length} → ${strokeUndone.length} clips`,
  );
  await win.mouse.click(at(0.2).x, lane, { button: 'right' });
  const removed = await poll(
    () => clipsOf(win, [paint.id]),
    (now) => now.length === before.length,
    5000,
  );
  const menuOpened = (await win.getByTestId('clip-menu').count()) > 0;
  check(
    '@arrange.pattern-paint: a right-click on a painted clip removes it, no menu opened',
    removed.length === before.length && !menuOpened,
    `${clicked.length} → ${removed.length} clips`,
  );
  await undo(win);
  await poll(
    () => clipsOf(win, [paint.id]),
    (now) => now.length === clicked.length,
    5000,
  );
  await win.screenshot({ path: shotPath('flows', 30, 'arrangement-painted'), style: NO_CURSOR });

  // ── The zoom bar (TASK-437P) ──
  section = '(4) the arrangement: the zoom bar';
  const bar = win.getByTestId('arrangement-scrollbar');
  const role = await bar.getAttribute('role').catch(() => null);
  await win.getByTestId('arrangement-fit').click();
  await pause(300);
  const fitted = await spanNow(win);
  for (let press = 0; press < 3; press += 1) await win.getByTestId('arrangement-zoom-in').click();
  await pause(300);
  const zoomed = await spanNow(win);
  const handle = async (testId, dx) => {
    const box = await boxOf(win, testId);
    if (box === null) return null;
    const from = middle(box);
    const spanBefore = await spanNow(win);
    await drag(win, from, { x: from.x + dx, y: from.y });
    await pause(300);
    return { before: spanBefore, after: await spanNow(win) };
  };
  const end = await handle('arrangement-scrollbar-end', 90);
  const start = await handle('arrangement-scrollbar-start', 70);
  const thumb = await handle('arrangement-scrollbar-thumb', 50);
  const verdicts = [
    [
      'its right end dragged out zooms out about its start',
      zoomVerdict('end', end?.before, end?.after),
    ],
    [
      'its left end dragged in zooms in about its end',
      zoomVerdict('start', start?.before, start?.after),
    ],
    [
      'its thumb dragged scrolls, the span kept',
      zoomVerdict('scroll', thumb?.before, thumb?.after),
    ],
  ];
  for (const [name, verdict] of verdicts) {
    check(`@arrange.zoom-bar: the bar above the arrangement — ${name}`, verdict.ok, verdict.why);
  }
  await bar.focus();
  const keyBefore = await spanNow(win);
  // ⚠ A step is a tenth of the span, and the span may be said in whole bars: three steps.
  for (let press = 0; press < 3; press += 1) await win.keyboard.press('ArrowRight');
  await pause(200);
  const keyScrolled = await spanNow(win);
  for (let press = 0; press < 2; press += 1) await win.keyboard.press('Control+ArrowRight');
  await pause(200);
  const keyZoomed = await spanNow(win);
  const scrolled = zoomVerdict('scroll', keyBefore, keyScrolled);
  const zoomedIn = zoomVerdict('zoomIn', keyScrolled, keyZoomed);
  check(
    '@arrange.zoom-bar: a scrollbar by its role, its span said; ArrowRight scrolls, Ctrl+ArrowRight zooms in',
    role === 'scrollbar' && keyBefore !== null && scrolled.ok && zoomedIn.ok,
    `${scrolled.why}; ${zoomedIn.why}`,
  );
  const barBox = await boxOf(win, 'arrangement-scrollbar');
  if (barBox !== null) {
    const point = { x: barBox.x + 6, y: barBox.y + barBox.height / 2 };
    await win.mouse.dblclick(point.x, point.y);
  }
  await pause(300);
  const refit = await spanNow(win);
  const fit = zoomVerdict('fit', zoomed, refit, { songBars: 24 });
  check(
    '@arrange.zoom-bar: a double-click on the bar fits the song',
    fit.ok,
    `${fit.why} (fitted at first: bars ${fitted?.from}–${fitted?.to})`,
  );
  const overview = await invoke(win, 'arrangement_overview', {}).catch(() => null);
  const spans = (overview?.lanes ?? []).reduce((sum, laneNow) => sum + laneNow.spans.length, 0);
  const rects = await win
    .getByTestId('arrangement-minimap')
    .evaluate((svg) => svg.querySelectorAll('rect').length)
    .catch(() => 0);
  check(
    '@arrange.zoom-bar-preview: the bar draws the song’s clips under its thumb, as the backend’s overview has them',
    spans > 0 && rects >= spans,
    `${rects} drawn, ${spans} in ${overview?.lanes?.length ?? 0} lanes`,
  );

  // ── FL Studio's tool letters (TASK-437S) ──
  section = '(4) the arrangement: the tool keys';
  const letters = [
    ['v', 'pointer'],
    ['p', 'draw'],
    ['b', 'paint'],
    ['d', 'erase'],
    ['t', 'mute'],
    ['s', 'slip'],
    ['c', 'blade'],
    ['y', 'audition'],
    ['v', 'pointer'],
  ];
  await win.getByTestId('arrangement-canvas').focus();
  const wrong = [];
  for (const [letter, wanted] of letters) {
    await win.keyboard.press(letter);
    const now = await poll(
      () => attribute(win, 'arrangement-canvas', 'data-tool'),
      (value) => value === wanted,
      2000,
    );
    const segment = await attribute(win, `arrangement-tool-${wanted}`, 'aria-checked');
    if (now !== wanted || segment !== 'true') wrong.push(`${letter} → ${now} (segment ${segment})`);
  }
  check(
    '@arrange.tool-keys: P B D T S C V Y choose draw, paint, erase, mute, slip, slice, select and audition in the arrangement',
    wrong.length === 0,
    wrong.join(', '),
  );
}

// ── (4) Arrangements and the launcher (TASK-437S (b)) ─────────────────────

/** The arrangements the project holds. */
const arrangementsOf = async (win) =>
  (await invoke(win, 'arrangement_state')).arrangement.arrangements ?? [];
/** A track's row of `launch_view` (`{ track, playing, queued }`), or `undefined`. */
const laneOf = (view, track) => view.tracks.find((each) => each.track === track);

async function launcher(win, ears, song) {
  section = '(4) arrangements';
  const clipsBefore = (await clipsOf(win)).length;
  await win.getByTestId('arrangements-menu').click();
  await win.getByTestId('arrangements-menu-new').click();
  const two = await poll(
    () => arrangementsOf(win),
    (list) => list.length === 2,
    10_000,
  );
  const firstId = two.find((each) => !each.current)?.id ?? null;
  const emptyNow = (await clipsOf(win)).length;
  check(
    '@arrange.arrangements: New makes a second arrangement, its timeline empty, the first kept',
    two.length === 2 && firstId !== null && emptyNow === 0,
    `${two.map((each) => `${each.name}${each.current ? ' (current)' : ''}`).join(', ')}; ${emptyNow} clips on it`,
  );
  if (firstId === null) return;
  await win.getByTestId('arrangements-menu').click();
  const merge = win.getByTestId(`arrangements-menu-merge-${firstId}`);
  const offered = await shows(merge, 'visible', 5000);
  if (offered) await merge.click();
  const merged = await poll(
    () => clipsOf(win),
    (now) => now.length === clipsBefore,
    10_000,
  );
  const mergeLabel = await undoLabel(win);
  check(
    '@arrange.arrangements-merge: the first merged into the second — every clip copied in, one operation',
    offered && merged.length === clipsBefore && mergeLabel === 'op.mergeArrangements',
    `${merged.length} of ${clipsBefore} clips; undo ${mergeLabel}`,
  );
  await undo(win);
  const unmerged = await poll(
    () => clipsOf(win),
    (now) => now.length === 0,
    5000,
  );
  check('… and one Undo takes the merge out', unmerged.length === 0, `${unmerged.length} clips`);
  const back = await kitPick(win, 'arrangements-picker', firstId);
  const restored = await poll(
    () => clipsOf(win),
    (now) => now.length === clipsBefore,
    10_000,
  );
  check(
    '@arrange.arrangements: the picker switches back to the first, its clips as they were',
    back === firstId && restored.length === clipsBefore,
    `${restored.length} of ${clipsBefore} clips`,
  );

  // ── The launcher ──
  section = '(4) the launcher';
  if ((await attribute(win, 'transport-listen-song', 'aria-pressed')) !== 'true') {
    await win
      .getByTestId('transport-listen-song')
      .click()
      .catch(() => {});
  }
  await invoke(win, 'transport_stop');
  await invoke(win, 'transport_stop');
  await pressedTo(win, 'arrangement-launcher-toggle', true);
  if (!(await shows(win.getByTestId('launcher'), 'visible', 10_000))) {
    check('@launch.clips: the launcher shows from its toolbar key', false);
    return;
  }
  await kitPick(win, 'launch-quantize', 'bar');
  await win.getByTestId('launch-add-scene').click();
  const melody = song.melody.id;
  /** `launch_view` once `until` holds of it, or its last reading by `ms`. */
  const launchView = (until, ms) => poll(() => invoke(win, 'launch_view'), until, ms);
  const scened = await launchView(
    (view) =>
      view.scenes.length > 0 &&
      view.scenes[0].slots.some((slot) => slot.track === melody && slot.clip),
    10_000,
  );
  const took = sceneTook(scened, melody);
  check(
    '@launch.scenes: Add a scene takes the clips under the playhead into a row',
    took.ok,
    took.why,
  );
  const play = win.getByTestId('transport-play');
  if (await play.isDisabled().catch(() => true)) {
    skip(
      '@launch.clips, @launch.scenes, @launch.stop: a launch on the bar',
      'no audio device is running, so the transport cannot roll',
    );
    await pressedTo(win, 'arrangement-launcher-toggle', false);
    return;
  }
  const operations = (await invoke(win, 'arrangement_state')).summary.operations;
  await play.click();
  await poll(
    () => invoke(win, 'audio_status'),
    (status) => status.transport === 'playing',
    10_000,
  );
  // ⚠ Pressed mid-bar, so the bar it waits for is the next one.
  await launchView(
    (view) => view.playhead % BAR > BAR * 0.15 && view.playhead % BAR < BAR * 0.5,
    6000,
  );
  const playhead = (await invoke(win, 'launch_view')).playhead;
  await win.getByTestId(`launch-slot-0-${melody}`).click();
  const queued = await launchView((view) => laneOf(view, melody)?.queued !== null, 1500);
  const wait = onTheBar(laneOf(queued, melody)?.queued, playhead, BAR, PPQ);
  const playing = await launchView((view) => laneOf(view, melody)?.playing === 'clip', 8000);
  const slotState = await attribute(win, `launch-slot-0-${melody}`, 'data-state');
  const slotName = await attribute(win, `launch-slot-0-${melody}`, 'aria-label');
  const stillOps = (await invoke(win, 'arrangement_state')).summary.operations;
  check(
    '@launch.clips: a slot pressed while the song rolls is queued for the next bar, then plays, lit and named Playing — never an undo step',
    wait.ok &&
      laneOf(playing, melody)?.playing === 'clip' &&
      slotState === 'playing' &&
      /Playing$/.test(slotName ?? '') &&
      JSON.stringify(stillOps) === JSON.stringify(operations),
    `${wait.why}; slot ${slotState}, "${slotName}"`,
  );
  await win.getByTestId('launch-scene-0').click();
  const everyPlays = (view) =>
    SONG_TRACKS.every((track) => laneOf(view, song[track.key].id)?.playing === 'clip');
  const sceneLaunched = await launchView(everyPlays, 8000);
  check(
    '@launch.scenes: a scene’s arrow launches its whole row',
    everyPlays(sceneLaunched),
    sceneLaunched.tracks.map((each) => `${each.name} ${each.playing}`).join(', '),
  );
  await win.getByTestId(`launch-stop-${melody}`).click();
  const oneStopped = await launchView((view) => laneOf(view, melody)?.playing === 'silence', 8000);
  await win.getByTestId('launch-stop-all').click();
  const allStopped = await launchView(
    (view) => view.tracks.every((each) => each.playing !== 'clip'),
    8000,
  );
  await win.getByTestId('launch-back').click();
  const backToSong = await launchView((view) => view.active === false, 8000);
  check(
    '@launch.stop: a column’s stop silences its track, Stop every track the rest, Back to the arrangement hands back the song',
    laneOf(oneStopped, melody)?.playing === 'silence' &&
      allStopped.tracks.every((each) => each.playing !== 'clip') &&
      backToSong.active === false,
    `one ${laneOf(oneStopped, melody)?.playing}; active ${backToSong.active}`,
  );
  await win.screenshot({ path: shotPath('flows', 40, 'launcher'), style: NO_CURSOR });
  await invoke(win, 'transport_stop');
  await invoke(win, 'transport_stop');
  await pressedTo(win, 'arrangement-launcher-toggle', false);
}

// ── (4) The piano roll (TASK-437R, 437T) ──────────────────────────────────

/** The roll's geometry when a clip opens (`state/editor.ts`, `layout.ts`). */
const ROLL = { gutter: 44, pixelsPerTick: 0.05, rowHeight: 18 };
/**
 * ⚠ Where tick `tick` of pitch `pitch` is drawn in the roll whose canvas is `box`, a clip whose
 * notes' middle pitch is `mid` just opened (nothing scrolled or zoomed since).
 */
function rollPoint(box, tick, pitch, mid) {
  const scrollY = Math.max(0, (127 - mid) * ROLL.rowHeight - 200);
  return {
    x: box.x + ROLL.gutter + tick * ROLL.pixelsPerTick,
    y: box.y + (127 - pitch) * ROLL.rowHeight - scrollY + ROLL.rowHeight / 2,
  };
}
const notesOf = async (win, clip) => (await invoke(win, 'editor_view', { clip })).notes;

async function pianoRoll(win, ears, made) {
  const roll = await addTrack(win, {
    name: 'Roll',
    devices: ['factory.grandpiano'],
    notes: [
      [0, 960, 60, 100],
      [1920, 960, 64, 100],
    ],
    length: 2 * BAR,
  });
  made.roll = roll;
  await win.getByTestId('arrangement-fit').click();
  await pause(300);
  // ⛔ Opened as a producer opens it: a double-click on the clip.
  await revealTrack(win, roll.id);
  const header = await boxOf(win, `track-header-${roll.id}`);
  const canvas = await boxOf(win, 'arrangement-canvas');
  if (header === null || canvas === null) {
    check('@editors.paint-tool: the Roll clip on screen to open', false);
    return;
  }
  await win.mouse.dblclick(canvas.x + 12, header.y + header.height / 2);
  const editor = await windowMade(win, 'editor', ears);
  if (editor === null) {
    check('@editors.paint-tool: the Editor’s window opens on the clip', false);
    return;
  }
  const page = editor.page;
  const clipTab = page.getByTestId('editor-tab-clip');
  if (await shows(clipTab, 'visible', 5000)) await clipTab.click();
  const opened = await shows(page.getByTestId('pianoroll-canvas'), 'visible', 15_000);
  const clip = roll.clip.id;
  if (!opened) {
    check('@editors.paint-tool: the piano roll opens on the clip', false);
    return;
  }
  const box = await boxOf(page, 'pianoroll-canvas');
  const mid = 62;
  // ⚠ The probe's own reading of where a note is drawn, proved before it is used: the pointer
  // just inside the C4's start edge says `data-edge="start"` (`PianoRoll.tsx`).
  await page.getByTestId('roll-tool-select').click();
  const edge = rollPoint(box, 30, 60, mid);
  await page.mouse.move(edge.x, edge.y);
  const edgeSaid = await poll(
    () => attribute(page, 'pianoroll-canvas', 'data-edge'),
    (value) => value === 'start',
    2000,
  );
  check(
    'the roll is drawn where the probe reads it: the pointer at the C4’s start finds its edge',
    edgeSaid === 'start',
    `data-edge ${edgeSaid}`,
  );
  if (edgeSaid !== 'start') return;

  // ── Paint ──
  await page.getByTestId('roll-tool-paint').click();
  const painting =
    (await attribute(page, 'roll-tool-paint', 'aria-checked')) === 'true' &&
    (await attribute(page, 'pianoroll-canvas', 'data-tool')) === 'paint';
  const beforePaint = await notesOf(win, clip);
  await drag(page, rollPoint(box, BAR + 20, 67, mid), rollPoint(box, BAR + 1300, 67, mid), 20);
  const painted = await poll(
    () => notesOf(win, clip),
    (now) => now.filter((note) => note.pitch === 67).length >= 2,
    5000,
  );
  const fresh = painted.filter((note) => note.pitch === 67);
  check(
    '@editors.paint-tool: Paint, chosen on the roll’s tools, paints notes along a drag',
    painting && fresh.length >= 2 && fresh.every((note) => note.startTick >= BAR),
    `${fresh.length} notes at G4 from tick ${fresh[0]?.startTick}`,
  );
  await undo(win);
  const paintUndone = await poll(
    () => notesOf(win, clip),
    (now) => now.length === beforePaint.length,
    5000,
  );
  check(
    '… and one Undo takes the stroke back',
    paintUndone.length === beforePaint.length,
    `${painted.length} → ${paintUndone.length} notes`,
  );

  // ── Slice ──
  await page.getByTestId('roll-tool-slice').click();
  const slicePoint = rollPoint(box, 480, 60, mid);
  await page.mouse.click(slicePoint.x, slicePoint.y);
  const sliced = await poll(
    () => notesOf(win, clip),
    (now) => now.filter((note) => note.pitch === 60).length === 2,
    5000,
  );
  const halves = sliced
    .filter((note) => note.pitch === 60)
    .sort((a, b) => a.startTick - b.startTick);
  check(
    '@editors.slice-tool: Slice cuts the C4 where it is pressed, into two notes end to end',
    halves.length === 2 &&
      halves[0].startTick === 0 &&
      halves[0].startTick + halves[0].lengthTicks === halves[1].startTick &&
      halves[1].startTick + halves[1].lengthTicks === 960,
    halves.map((note) => `${note.startTick}+${note.lengthTicks}`).join(', '),
  );

  // ── The chord stamp ──
  await page.getByTestId('roll-tool-draw').click();
  await page.keyboard.press('Escape');
  await page.getByTestId('roll-stamp').click();
  const minor = page.getByTestId('roll-stamp-minor');
  const stampOffered = await shows(minor, 'visible', 5000);
  if (stampOffered) await minor.click();
  const stampName = await attribute(page, 'roll-stamp', 'aria-label');
  const beforeStamp = await notesOf(win, clip);
  const stampAt = rollPoint(box, 1.5 * BAR + 20, 57, mid);
  await page.mouse.click(stampAt.x, stampAt.y);
  const stamped = await poll(
    () => notesOf(win, clip),
    (now) => now.length >= beforeStamp.length + 3,
    5000,
  );
  const chord = stamped
    .filter((note) => !beforeStamp.some((was) => was.id === note.id))
    .map((note) => note.pitch)
    .sort((a, b) => a - b);
  check(
    '@editors.chord-stamp: the Minor stamp, chosen from its menu, lays A minor where the grid is pressed',
    stampOffered && JSON.stringify(chord) === JSON.stringify([57, 60, 64]),
    `"${stampName}": ${chord.join(', ')}`,
  );
  // The stamp is kept across clips: one note again.
  await page.getByTestId('roll-stamp').click();
  await page
    .getByTestId('roll-stamp-off')
    .click()
    .catch(() => {});

  // ── The note properties ──
  await page.getByTestId('roll-tool-select').click();
  await page.keyboard.press('Escape');
  const target = (await notesOf(win, clip)).find(
    (note) => note.pitch === 64 && note.startTick === 1920,
  );
  const notePoint = rollPoint(box, 1920 + 400, 64, mid);
  await page.mouse.dblclick(notePoint.x, notePoint.y);
  const dialog = await shows(page.getByTestId('note-props'), 'visible', 5000);
  const commit = async (field, value) => {
    const input = page.getByTestId(`note-props-${field}`);
    await input.fill(String(value));
    await input.press('Enter');
    await pause(300);
  };
  if (dialog) {
    await commit('velocity', 77);
    await commit('pan', -30);
    await commit('release', 90);
  }
  const edited = await poll(
    async () => (await notesOf(win, clip)).find((note) => note.id === target?.id),
    (note) => note?.velocity === 77,
    5000,
  );
  check(
    '@editors.note-properties: a double-click on a note opens its properties; velocity, pan and release each set',
    dialog &&
      edited?.velocity === 77 &&
      edited?.pan !== target?.pan &&
      edited?.releaseVelocity !== target?.releaseVelocity,
    `velocity ${target?.velocity} → ${edited?.velocity}, pan ${target?.pan} → ${edited?.pan}, release ${target?.releaseVelocity} → ${edited?.releaseVelocity}`,
  );
  await page.screenshot({ path: shotPath('flows', 50, 'note-properties'), style: NO_CURSOR });
  await page
    .getByTestId('note-props-close')
    .click()
    .catch(() => {});
  await undo(win);
  const releaseBack = await poll(
    async () => (await notesOf(win, clip)).find((note) => note.id === target?.id),
    (note) => note?.releaseVelocity !== edited?.releaseVelocity,
    5000,
  );
  check(
    '… and one Undo takes back the last field committed alone',
    releaseBack?.releaseVelocity === target?.releaseVelocity && releaseBack?.velocity === 77,
    `release ${releaseBack?.releaseVelocity}, velocity ${releaseBack?.velocity}`,
  );
}

// ── (4) The devices, waves 1 and 2 (TASK-442–450, 461–470) ─────────────────

async function devices(win, ears, made) {
  const tracks = {};
  const hostOf = async (device) => {
    const key = device.host === 'own' ? device.uid : device.host;
    if (tracks[key] === undefined) {
      const name =
        device.host === 'fx' ? 'Wave FX' : device.host === 'notes' ? 'Wave Notes' : device.name;
      const devicesFirst = device.host === 'own' ? [] : ['factory.grandpiano'];
      tracks[key] = (await addTrack(win, { name, devices: devicesFirst })).id;
    }
    return tracks[key];
  };
  // ⛔ One of each older family too, for the rack's faces in section (3).
  const families = (await addTrack(win, { name: 'Families', devices: [] })).id;
  for (const family of FAMILIES) {
    const card = await addDevice(win, families, family.uid);
    if (card !== null)
      made.devices.push({ track: families, card: card.id, uid: family.uid, name: card.name });
  }

  for (const device of WAVES) {
    section = `(4) the devices: ${device.name}`;
    const track = await hostOf(device);
    const card = await addDevice(win, track, device.uid, { atHead: device.host === 'notes' });
    check(
      `@${device.id}: ${device.name} added through the device command, its card on the rack`,
      card !== null && card.name === device.name,
      card === null ? 'no card' : `"${card.name}"`,
    );
    if (card === null) continue;
    made.devices.push({ track, card: card.id, uid: device.uid, name: card.name });
    const page = await editorRack(win, track, card.id, ears);
    const opened = page !== null && (await openCard(page, card.id));
    const panel = page?.getByTestId(`device-panel-${device.uid}`);
    const panelShown = opened && (await shows(panel, 'visible', 10_000));
    const faceShown =
      device.face === undefined ||
      (panelShown &&
        (await shows(page.getByTestId(`${device.face}-${card.id}`), 'visible', 10_000)));
    check(
      `@${device.id}: its face opens on the rack in the Editor’s window`,
      panelShown && faceShown,
      `device-panel-${device.uid} ${panelShown}${device.face ? `, ${device.face}-${card.id} ${faceShown}` : ''}`,
    );
    if (device.optionalFace !== undefined && panelShown) {
      const own = await page.getByTestId(`${device.optionalFace}-${card.id}`).count();
      console.log(
        `  ▶ ${device.name}: its own face (${device.optionalFace}) ${own > 0 ? 'drawn' : 'not drawn yet — the generic panel stands in'}`,
      );
    }
    if (!panelShown) continue;
    await page.screenshot({ path: shotPath('flows', 60, `face-${device.uid}`), style: NO_CURSOR });

    // ⛔ A preset applied as its face offers one, and one Undo.
    const before = await paramsOf(win, track, card.id);
    let how = '';
    if (device.picker !== undefined) {
      const options = await kitOptions(page, device.picker);
      const current = await attribute(page, device.picker, 'data-value');
      const choice =
        options.find((value) => value !== '' && value !== current && value !== options[0]) ??
        options.find((value) => value !== current);
      const picked = choice === undefined ? null : await kitPick(page, device.picker, choice);
      how = `preset ${picked ?? 'none offered'} of ${options.length}`;
    } else if (device.recipe !== undefined) {
      await panel.getByTestId('device-recipe-open').click();
      await panel.getByTestId('device-recipe-input').fill(device.recipe);
      await panel.getByTestId('device-recipe-preview').click();
      const apply = panel.getByTestId('device-recipe-apply');
      const ready = await shows(apply, 'visible', 5000);
      if (ready) await apply.click();
      how = `its recipe line ${ready ? 'applied' : 'not offered'}`;
    } else if (device.knob === true) {
      const knob = panel.locator('[role="slider"][data-testid^="param-"]').first();
      await knob.focus();
      await page.keyboard.press('PageUp');
      how = `a control turned (${await knob.getAttribute('data-testid')})`;
    }
    const after = await poll(
      () => paramsOf(win, track, card.id),
      (now) => now !== before,
      10_000,
    );
    const label = await undoLabel(win);
    check(`@${device.id}: ${how} on its face sets its controls`, after !== before, `undo ${label}`);
    // ⚠ A control's changes within a second merge into one step (`log.rs`): the Undo waits.
    await pause(1100);
    await undo(win);
    const back = await poll(
      () => paramsOf(win, track, card.id),
      (now) => now === before,
      5000,
    );
    check(
      `@${device.id}: … and one Undo puts every control back`,
      back === before,
      back === before ? '' : 'still differs from before',
    );
  }
}

// ── (4) Retro Record (TASK-481–483) ───────────────────────────────────────

async function retroRecord(win, ears) {
  // ⛔ Never record the room unasked: the release build's only input is the machine's own.
  if (!REAL_INPUT) {
    for (const id of [
      'record.backroll',
      'record.backroll-indicator',
      'record.backroll-wipe',
      'record.backroll-triggers',
    ]) {
      skip(
        `@${id}: Retro Record's capture`,
        "it would hold this machine's default recording device (the room's microphone) — run with --real-input to drive it",
      );
    }
    return;
  }
  await fromMenu(win, 'transport', 'menu-retro');
  if (!(await shows(win.getByTestId('retro-record'), 'visible', 10_000))) {
    check('@record.backroll: Transport ▸ Wavelyne Retro Record… opens its panel', false);
    return;
  }
  // ⛔ The scratch profile's consent, asked as the panel asks it.
  const allow = win.getByTestId('retro-allow');
  if (await shows(allow, 'visible', 3000)) await allow.click();
  await pressedTo(win, 'retro-capture', true);
  const held = await poll(
    () => invoke(win, 'retro_status'),
    (status) => status.heldSeconds >= 4,
    20_000,
  );
  const indicator = await attribute(win, 'retro-indicator', 'data-state');
  const pill = (await attribute(win, 'retro-indicator-open', 'aria-label')) ?? '';
  check(
    '@record.backroll-indicator: while it holds, an LED word that cannot be hidden says the time held and the memory',
    ['capturing', 'waiting', 'holding'].includes(indicator ?? '') &&
      /\d+:\d\d/.test(pill) &&
      /MB/.test(pill),
    `${indicator}: "${pill}"`,
  );
  if (held.noInput === true || held.channels === 0) {
    skip(
      '@record.backroll: the input held and saved as a clip on a track',
      `no input device on this machine (${held.device ?? 'none'}): Retro Record holds the default recording device and there is no dummy one in the release build`,
    );
  } else {
    await win
      .getByTestId('retro-destination-clip')
      .click()
      .catch(() => {});
    const clipsBefore = await clipsOf(win);
    const from = ears.asked.length;
    await win.getByTestId('retro-save').click();
    const saved = answerOf(await answerSince(ears, from, 'retro_save', 60_000))?.saved ?? null;
    const landed = await poll(
      () => clipsOf(win),
      (now) => now.length > clipsBefore.length,
      10_000,
    );
    const clip = landed.find((each) => !clipsBefore.some((was) => was.id === each.id)) ?? null;
    const file = saved?.file ? join(TAKES, saved.file) : null;
    const wav =
      file !== null && existsSync(file) ? orNull(() => readWav(readFileSync(file))) : null;
    check(
      '@record.backroll: Save keeps what it held as a clip on a track, its WAV in the profile’s Takes',
      saved !== null &&
        saved.destination === 'clip' &&
        clip !== null &&
        clip.content === 'audio' &&
        wav !== null &&
        Math.abs(secondsOf(wav) - saved.seconds) < 0.25,
      saved === null
        ? 'no save answered'
        : `${fixed(saved.seconds, 1)} s "${saved.name}" on ${clip?.trackId ?? 'no track'}; read back ${wav === null ? 'nothing' : `${fixed(secondsOf(wav), 1)} s, ${wav.sampleRate} Hz`}`,
    );
    // ⛔ The in-app key: Mod+Shift+R saves again.
    await win.getByTestId('retro-close').click();
    await unfocus(win);
    const keyFrom = ears.asked.length;
    await win.keyboard.press('Control+Shift+R');
    const keyed = answerOf(await answerSince(ears, keyFrom, 'retro_save', 30_000))?.saved ?? null;
    check(
      '@record.backroll-triggers: the in-app key, Mod+Shift+R, saves what is held',
      keyed !== null && keyed.seconds > 0,
      keyed === null ? 'no save asked' : `${fixed(keyed.seconds, 1)} s`,
    );
    await fromMenu(win, 'transport', 'menu-retro');
    await shows(win.getByTestId('retro-record'), 'visible', 10_000);
  }
  await win.screenshot({ path: shotPath('flows', 70, 'retro-record'), style: NO_CURSOR });
  await win.getByTestId('retro-wipe').click();
  const wiped = await poll(
    () => invoke(win, 'retro_status'),
    (status) => status.heldSeconds < 1,
    5000,
  );
  check(
    '@record.backroll-wipe: the panic wipe lets go of everything held',
    wiped.heldSeconds < 1,
    `${fixed(held.heldSeconds, 1)} s → ${fixed(wiped.heldSeconds, 1)} s held`,
  );
  await pressedTo(win, 'retro-capture', false);
  const off = await poll(
    () => invoke(win, 'retro_status'),
    (status) => status.state === 'off',
    5000,
  );
  const indicatorGone = await shows(win.getByTestId('retro-indicator'), 'hidden', 8000);
  check(
    'Retro Record switched off: its state off, its indicator gone',
    off.state === 'off' && indicatorGone,
    `state ${off.state}`,
  );
  await win
    .getByTestId('retro-close')
    .click()
    .catch(() => {});
}

// ── (4) Find Similar, and Kick and Bass Match (TASK-444, 484) ─────────────

async function findSimilar(win, ears, corpus) {
  const explorer = await openWindow(win, 'explorer', ears);
  if (explorer === null) {
    check('@explorer.find-similar: the Explorer’s window', false);
    return;
  }
  const page = explorer.page;
  // ⛔ Home, then the probe's own folder: the scratch profile's one library folder.
  for (
    let step = 0;
    step < 6 && (await page.getByTestId('browser-roots').count()) === 0;
    step += 1
  ) {
    await page
      .getByTestId('explorer-back')
      .click({ timeout: 2000 })
      .catch(() => {});
    await pause(300);
  }
  const root = page.getByTestId('browser-root').filter({ hasText: 'probe-sounds' });
  const listed = await shows(root.first(), 'visible', 10_000);
  if (listed) await root.first().click();
  const files = await poll(
    () => page.getByTestId('browser-file').count(),
    (n) => n >= corpus.length,
    10_000,
  );
  check(
    'the probe’s own sounds listed: the scratch profile’s library folder, opened in the explorer',
    listed && files >= corpus.length,
    `${files} of ${corpus.length} files`,
  );

  // ── Kick and Bass Match: drawn for a folder of two sounds or more ──
  section = '(4) Kick and Bass Match';
  const rank = page.getByTestId('kick-bass-rank');
  if (await shows(rank, 'visible', 5000)) {
    const from = ears.asked.length;
    await rank.click();
    const match = answerOf(await answerSince(ears, from, 'kick_bass_match', 120_000));
    const rows = await page.locator('[data-testid^="kick-bass-row-"]').count();
    check(
      '@explorer.kick-bass-match: Rank the basses ranks the folder’s other sounds against the kick',
      match !== null && match.rows.length === corpus.length - 1 && rows === match.rows.length,
      match === null
        ? 'no answer'
        : `${match.rows.length} rows (${match.rows.filter((row) => row.score !== null).length} scored), ${rows} drawn, ${match.tookMs} ms`,
    );
  } else {
    check('@explorer.kick-bass-match: Kick and Bass Match is drawn for a folder of sounds', false);
  }

  // ── Find Similar ──
  section = '(4) Find Similar';
  await pressedTo(page, 'find-similar-open', true);
  const indexed = await poll(
    () => invoke(win, 'find_similar_state'),
    (state) => state.scanning === null && state.sounds >= corpus.length,
    RENDER_MS,
  );
  const reference = corpus.find((each) => each.kind === 'reference');
  const picked = await kitPick(page, 'find-similar-reference', (value) =>
    value.toLowerCase().endsWith(reference.name),
  );
  const from = ears.asked.length;
  await page.getByTestId('find-similar-find').click();
  const results = answerOf(await answerSince(ears, from, 'find_similar_search', 120_000));
  const rows = (results?.rows ?? []).map((row) => ({
    name: row.path,
    score: row.score,
    reason: (row.reasons ?? []).length > 0 ? JSON.stringify(row.reasons[0]) : '',
  }));
  const drawn = await page.locator('[data-testid^="find-similar-row-"]').count();
  const verdict = similarRanked(rows, corpus);
  check(
    '@explorer.find-similar: a sound as the reference finds its own variants first, each scored out of 100 with a reason',
    picked !== null && results?.refused === null && verdict.ok && drawn === rows.length,
    `${verdict.why}; ${drawn} drawn; ${indexed.sounds} sounds indexed`,
  );
  await page.screenshot({ path: shotPath('flows', 80, 'find-similar'), style: NO_CURSOR });
  // ⛔ A, B and A+B: the first row heard each way.
  const first = rows[0];
  if (first !== undefined) {
    const name = first.name.split(/[\\/]/).at(-1);
    const heard = [];
    for (const side of ['a', 'b', 'both']) {
      await page.getByTestId(`find-similar-side-${side}`).click();
      const sideFrom = ears.asked.length;
      await page.getByTestId(`find-similar-hear-${name}`).first().click();
      const call = await answerSince(ears, sideFrom, 'find_similar_audition', 10_000);
      const sent = orNull(() => JSON.parse(call?.sent ?? '{}').side ?? null);
      heard.push(`${side}:${sent}:${call?.ok === true ? 'heard' : 'refused'}`);
    }
    check(
      '@explorer.find-similar: A, B and A+B each heard from the row',
      heard.every((each) => /^(\w+):\1:heard$/.test(each)),
      heard.join(' '),
    );
  }
  await closePanel(win, 'explorer');
}

// ── (3) Every panel laid out, and (2) disabled means disabled ─────────────

/** What can be pressed and is disabled. */
const DISABLED = ':disabled, [aria-disabled="true"]';
/** Totals across the walk, for the run-level lines. */
const sweep = { panels: 0, pressed: 0, notReached: 0 };

/** The rendered keys drawn under `root`. */
const keysIn = (page, root) =>
  page.evaluate((id) => {
    const host = globalThis.document.querySelector(`[data-testid="${id}"]`);
    if (host === null) return null;
    return [...host.querySelectorAll('.wavelyne-hard-button')]
      .filter((key) => key.getClientRects().length > 0)
      .map((key) => ({
        testId: key.getAttribute('data-testid'),
        primary: key.getAttribute('data-primary') === 'true',
        label: key.textContent?.trim().slice(0, 40) ?? '',
      }));
  }, root);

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

/** What the kit's tooltip layer is drawing, its key's words taken off — or `null`. */
const tipShown = (page) =>
  page.evaluate(() => {
    const tip = globalThis.document.querySelector('[data-testid="kit-tooltip"]');
    if (tip === null || tip.getClientRects().length === 0) return null;
    if (globalThis.getComputedStyle(tip).visibility === 'hidden') return null;
    const copy = tip.cloneNode(true);
    const key = copy.querySelector('.wavelyne-kit-tip-key')?.textContent ?? '';
    copy.querySelectorAll('.wavelyne-kit-tip-key').forEach((each) => {
      each.remove();
    });
    return { text: copy.textContent ?? '', key };
  });

/** Moves the pointer to a corner of the window where nothing is hovered. */
const parkIn = (page) => page.mouse.move(2, 2);

/** ⛔ Hovers each of a spread of `root`'s tooltips and reads what the layer drew. */
async function tipsOf(page, root) {
  const tips = await page.evaluate(
    ({ id, disabled }) => {
      const host = globalThis.document.querySelector(`[data-testid="${id}"]`);
      if (host === null) return null;
      return [...host.querySelectorAll('[data-tip]')].map((element, index) => ({
        index,
        tip: element.getAttribute('data-tip') ?? '',
        testId: element.getAttribute('data-testid'),
        shown: element.getClientRects().length > 0,
        disabled: element.matches(disabled),
      }));
    },
    { id: root, disabled: DISABLED },
  );
  if (tips === null) return { ok: false, why: 'the panel was not found' };
  const live = tips.filter((tip) => tip.shown && tip.tip.trim() !== '' && !tip.disabled);
  const chosen = ALL_TIPS ? live : spread(live.length, TIPS_PER_PANEL).map((at) => live[at]);
  if (chosen.length === 0) return null;
  const missed = [];
  let unreached = 0;
  for (const tip of chosen) {
    const target = page.getByTestId(root).locator('[data-tip]').nth(tip.index);
    const reached = await target
      .hover({ timeout: 1500 })
      .then(() => true)
      .catch(() => false);
    if (!reached) {
      unreached += 1;
      continue;
    }
    const shown = await poll(
      () => tipShown(page),
      (now) => tipVerdict(tip.tip, now?.text ?? null).ok,
      TIP_SHOWS_MS + 900,
    );
    const verdict = tipVerdict(tip.tip, shown?.text ?? null);
    if (!verdict.ok) missed.push(`${tip.testId ?? '?'}: ${verdict.why}`);
    await parkIn(page);
  }
  const looked = chosen.length - unreached;
  return {
    ok: missed.length === 0 && looked > 0,
    why: `${looked} of ${live.length} tips hovered${unreached > 0 ? ` (${unreached} out of the pointer’s reach)` : ''}${missed.length > 0 ? `; ${missed.slice(0, 3).join(' | ')}` : ''}`,
  };
}

/** ⛔ What the window holds, flat, for a disabled press to be held against. */
async function windowReading(page, root, win) {
  const reading = await page.evaluate((id) => {
    const out = {};
    const host = globalThis.document.querySelector(`[data-testid="${id}"]`);
    const elements = host
      ? [
          ...host.querySelectorAll(
            '[aria-pressed],[aria-checked],[aria-selected],[aria-expanded],[data-value],input,select,textarea',
          ),
        ]
      : [];
    elements.forEach((element, at) => {
      const key = `el:${element.getAttribute('data-testid') ?? `${element.tagName.toLowerCase()}#${at}`}`;
      out[key] = [
        element.getAttribute('aria-pressed'),
        element.getAttribute('aria-checked'),
        element.getAttribute('aria-selected'),
        element.getAttribute('aria-expanded'),
        element.getAttribute('data-value'),
        'value' in element ? String(element.value) : null,
      ].join('|');
    });
    out.open = [
      ...globalThis.document.querySelectorAll(
        '[role="menu"],[role="dialog"],[role="alertdialog"],[role="listbox"]',
      ),
    ].filter((element) => element.getClientRects().length > 0).length;
    return out;
  }, root);
  const { summary } = await invoke(win, 'arrangement_state');
  reading.project = JSON.stringify({
    dirty: summary.dirty,
    operations: summary.operations,
    undo: summary.undoLabelKey,
    tracks: summary.trackCount,
    clips: summary.clipCount,
  });
  reading.preferences = hashOf(String((await invoke(win, 'preferences_read')) ?? ''));
  return reading;
}

/** A control's look, as a hover could change it. */
const lookOf = (locator) =>
  locator
    .evaluate((element, names) => {
      const style = globalThis.getComputedStyle(element);
      return Object.fromEntries(names.map((name) => [name, style.getPropertyValue(name)]));
    }, HOVER_LOOK)
    .catch(() => null);

/**
 * ⛔⛔ **EVERY DISABLED CONTROL OF A PANEL PRESSED** (TASK-430A): hovered, pressed at its own
 * point, and given Enter and Space where it takes the focus — nothing asked, nothing changed, no
 * hover look; and its tooltip saying why. Two lines a panel: its presses, its tips.
 */
async function disabledSweep(page, root, win, ears, name) {
  const found = await page.evaluate(
    ({ id, selector }) => {
      const host = globalThis.document.querySelector(`[data-testid="${id}"]`);
      if (host === null) return null;
      return [...host.querySelectorAll(selector)]
        .map((element, index) => {
          const tag = element.tagName.toLowerCase();
          const outer = element.parentElement?.closest(selector);
          return {
            index,
            tag,
            testId: element.getAttribute('data-testid'),
            name: (element.getAttribute('aria-label') ?? element.textContent ?? '')
              .trim()
              .slice(0, 60),
            tip: element.getAttribute('data-tip') ?? '',
            skip:
              ['option', 'optgroup', 'fieldset'].includes(tag) ||
              element.getClientRects().length === 0 ||
              globalThis.getComputedStyle(element).visibility === 'hidden' ||
              (outer !== null &&
                outer !== undefined &&
                host.contains(outer) &&
                outer.tagName !== 'FIELDSET'),
          };
        })
        .filter((each) => !each.skip);
    },
    { id: root, selector: DISABLED },
  );
  if (found === null || found.length === 0) {
    console.log(`  · ${name}: no disabled control shows`);
    return;
  }
  sweep.panels += 1;
  const chosen = ALL_DISABLED ? found : found.slice(0, DISABLED_PER_PANEL);
  // ⚠ What the window asks on its own, with nothing pressed (the meters, the clock).
  await parkIn(page);
  const quietFrom = ears.asked.length;
  await pause(1200);
  const background = ears.asked.slice(quietFrom);
  const problems = [];
  const tips = [];
  let pressed = 0;
  for (const control of chosen) {
    const target = page.getByTestId(root).locator(DISABLED).nth(control.index);
    await parkIn(page);
    const first = await windowReading(page, root, win);
    const between = ears.asked.length;
    await pause(300);
    const moving = ears.asked.slice(between);
    const second = await windowReading(page, root, win);
    const { keys, reading: before } = steadyPart(first, second);
    await target.scrollIntoViewIfNeeded({ timeout: 1500 }).catch(() => {});
    const hit = await target
      .evaluate((element) => {
        const box = element.getBoundingClientRect();
        const at = globalThis.document.elementFromPoint(
          box.x + box.width / 2,
          box.y + box.height / 2,
        );
        return {
          inside: at !== null && (at === element || element.contains(at)),
          testId: at?.getAttribute?.('data-testid') ?? null,
          tag: at?.tagName?.toLowerCase() ?? null,
        };
      })
      .catch(() => null);
    const lands = pointLands(hit);
    if (lands !== true) {
      sweep.notReached += 1;
      continue;
    }
    const rest = await lookOf(target);
    await pause(150);
    const from = ears.asked.length;
    await target.hover({ force: true, timeout: 2000 }).catch(() => {});
    await pause(TIP_SHOWS_MS + 150);
    const hover = await lookOf(target);
    if (control.tip.trim() !== '') {
      const shown = await poll(
        () => tipShown(page),
        (now) => (now?.text ?? '').trim() !== '',
        600,
      );
      tips.push({
        testId: control.testId,
        name: control.name,
        shown: tipWords(shown?.text, shown?.key),
      });
    }
    await target.click({ force: true, timeout: 2000 }).catch(() => {});
    // ⚠ Space only where the control owns it (`useShortcuts.ts`' `ownsSpace`: a button not a
    // row); on a row or a knob it is the window's play key, never the control's.
    const focus = await target
      .evaluate((element) => {
        element.focus();
        const control = element.closest('button, [role="button"], a[href], summary');
        const role = control?.getAttribute('role');
        return {
          focused: globalThis.document.activeElement === element,
          ownsSpace:
            control !== null &&
            control !== undefined &&
            role !== 'option' &&
            role !== 'treeitem' &&
            control.closest('[role="listbox"], [role="tree"], [data-composite-rows]') === null,
        };
      })
      .catch(() => ({ focused: false, ownsSpace: false }));
    if (focus.focused) {
      await page.keyboard.press('Enter');
      if (focus.ownsSpace) await page.keyboard.press(' ');
      await target.evaluate((element) => element.blur()).catch(() => {});
    }
    await pause(450);
    const calls = newCalls(ears.asked.slice(from), [...background, ...moving]);
    const after = readingOf(await windowReading(page, root, win), keys);
    pressed += 1;
    sweep.pressed += 1;
    const verdict = disabledVerdict({
      pressed: true,
      calls,
      before,
      after,
      look: lookChanged(rest, hover),
    });
    if (!verdict.ok) {
      problems.push(`${control.testId ?? `${control.tag} "${control.name}"`}: ${verdict.why}`);
      await page.keyboard.press('Escape').catch(() => {});
    }
  }
  check(
    `@kit.disabled: ${name} — each disabled control hovered, pressed and keyed answers nothing`,
    pressed > 0 && problems.length === 0,
    `${pressed} of ${found.length} pressed${chosen.length - pressed > 0 ? ` (${chosen.length - pressed} covered where they are drawn)` : ''}${problems.length > 0 ? `; ${problems.slice(0, 3).join(' | ')}` : ''}`,
  );
  const why = whyVerdict(tips);
  if (why !== null) {
    check(`@kit.disabled: ${name} — each disabled control’s tooltip says why`, why.ok, why.why);
  }
}

/**
 * ⛔ **The panels and windows of TASK-437I, each with how it opens and closes** — `page`
 * answers where it is drawn once open (`null` when it did not open).
 */
function panelSpecs(win, ears, made) {
  const shown = async (page, root) =>
    (await shows(page.getByTestId(root).first(), 'visible', 15_000)) ? page : null;
  const always = (slug, name, root) => ({
    slug,
    name,
    root,
    open: () => shown(win, root),
    close: async () => {},
  });
  const docked = (slug, name, id, root) => ({
    slug,
    name,
    root,
    open: async () => {
      await openPanel(win, id);
      return shown(win, root);
    },
    close: () => closePanel(win, id),
  });
  const windowed = (slug, name, id, root, prepare) => ({
    slug,
    name,
    root,
    open: async () => {
      const each = await openWindow(win, id, ears);
      if (each === null) return null;
      await prepare?.(each.page);
      return shown(each.page, root);
    },
    close: () => closePanel(win, id),
  });
  const toggled = (slug, name, toggle, root) => ({
    slug,
    name,
    root,
    open: async () => {
      await pressedTo(win, toggle, true);
      return shown(win, root);
    },
    close: () => pressedTo(win, toggle, false),
  });
  const dialog = (slug, name, menu, item, root, close) => ({
    slug,
    name,
    root,
    open: async () => {
      await fromMenu(win, menu, item);
      return shown(win, root);
    },
    close: async () => {
      await win
        .getByTestId(close)
        .click({ timeout: 3000 })
        .catch(() => win.keyboard.press('Escape'));
      await shows(win.getByTestId(root), 'hidden', 5000);
    },
  });
  const menu = (id) => ({
    slug: `menu-${id}`,
    name: `the ${id[0].toUpperCase()}${id.slice(1)} menu`,
    root: `${id}-menu`,
    open: async () => {
      await win.getByTestId(`${id}-menu-button`).click();
      return shown(win, `${id}-menu`);
    },
    close: async () => {
      await win.keyboard.press('Escape');
      await shows(win.getByTestId(`${id}-menu`), 'hidden', 3000);
    },
  });
  const settingsTab = (tab) => ({
    slug: `settings-${tab}`,
    name: `Settings ▸ ${tab}`,
    root: 'settings',
    open: async () => {
      if ((await win.getByTestId('settings').count()) === 0) {
        await win.getByTestId('panel-button-settings').click();
      }
      if (!(await shows(win.getByTestId('settings'), 'visible', 10_000))) return null;
      await win.getByTestId(`settings-tab-${tab}`).click();
      return (await shows(win.getByTestId(`settings-panel-${tab}`), 'visible', 10_000))
        ? win
        : null;
    },
    close: async () => {
      await win.keyboard.press('Escape');
      await shows(win.getByTestId('settings'), 'detached', 5000);
    },
  });
  const tab = (id) => async (page) => {
    const key = page.getByTestId(id);
    if (await shows(key, 'visible', 5000)) await key.click();
  };
  const face = (device) => ({
    slug: `face-${device.uid}`,
    name: `the ${device.name} face`,
    root: `device-panel-${device.uid}`,
    open: async () => {
      const page = await editorRack(win, device.track, device.card, ears);
      if (page === null || !(await openCard(page, device.card))) return null;
      return shown(page, `device-panel-${device.uid}`);
    },
    close: async () => {},
  });
  return [
    always('titlebar', 'the title bar', 'titlebar'),
    always('transport', 'the transport bar', 'transport'),
    always('status-bar', 'the status bar', 'status-bar'),
    always(
      'arrangement',
      'the arrangement, its toolbar, headers and zoom bar',
      'region-arrangement',
    ),
    docked('pattern-rack', 'the Pattern Rack', 'patterns', 'pattern-rack'),
    toggled('launcher', 'the launcher', 'arrangement-launcher-toggle', 'launcher'),
    toggled('lyrics', 'Lyrics', 'arrangement-lyrics', 'lyric-lane'),
    toggled('rewind', 'History and Session Rewind', 'rewind-toggle', 'session-rewind'),
    docked('stage', 'the stage', 'stage', 'stage-panel'),
    docked('sheets', 'Sheets', 'sheets', 'sheets-panel'),
    docked('lessons', 'Lessons', 'lessons', 'lessons-panel'),
    windowed('mixer', 'the Mixer', 'mixer', 'mixer-rack'),
    windowed(
      'editor',
      'the editor and piano roll',
      'editor',
      'region-editor',
      tab('editor-tab-clip'),
    ),
    windowed('device-rack', 'the device rack', 'editor', 'device-rack', tab('editor-tab-rack')),
    ...made.devices.map(face),
    windowed('room', 'the Room, Share and Phone', 'room', 'room-panel'),
    windowed(
      'explorer',
      'the Explorer, Find Similar and Kick and Bass Match',
      'explorer',
      'region-explorer',
      (page) => pressedTo(page, 'find-similar-open', true),
    ),
    windowed('finalcheck', 'the Final check', 'finalcheck', 'finalcheck-panel'),
    ...[
      'general',
      'audio',
      'midi',
      'plugins',
      'recording',
      'export',
      'appearance',
      'language',
      'collaboration',
      'shortcuts',
      'updates',
      'credits',
      'about',
    ].map(settingsTab),
    dialog('tutorial', 'the Tutorial', 'help', 'menu-help-tutorial', 'tutorial', 'tutorial-close'),
    dialog(
      'session-card',
      'Share ▸ the session card',
      'file',
      'menu-session-card',
      'session-card',
      'session-card-close',
    ),
    dialog(
      'timelapse',
      'Share ▸ the timelapse',
      'file',
      'menu-timelapse',
      'timelapse',
      'timelapse-close',
    ),
    dialog(
      'retro-record',
      'Retro Record',
      'transport',
      'menu-retro',
      'retro-record',
      'retro-close',
    ),
    ...['file', 'edit', 'view', 'track', 'transport', 'help'].map(menu),
  ];
}

async function panelWalk(win, ears, made) {
  skip(
    '(3) the Report dialog laid out',
    'only a render error caught by an error boundary opens it, and the release build has no door to raise one (a Live-To-Do row)',
  );
  const specs = panelSpecs(win, ears, made);
  for (const [pass, theme] of [
    [0, 'dark'],
    [1, 'light'],
  ]) {
    section = `(3) the panels, ${theme}`;
    await setTheme(win, theme);
    for (const [at, spec] of specs.entries()) {
      section = `(3) ${spec.name}, ${theme}`;
      let page = null;
      try {
        page = await spec.open();
        if (page === null) {
          if (pass === 0) check(`(3) ${spec.name} opens`, false);
          continue;
        }
        await pause(400);
        if (pass === 0) {
          const keys = keysVerdict(await keysIn(page, spec.root));
          check(`(3) ${spec.name}: at most its one main key rendered`, keys.ok, keys.why);
          const names = namesVerdict(await controlsIn(page, spec.root));
          check(`(3) ${spec.name}: every control found by its name, in words`, names.ok, names.why);
          const tips = await tipsOf(page, spec.root);
          if (tips !== null)
            check(`(3) ${spec.name}: its tooltips show on hover`, tips.ok, tips.why);
          await disabledSweep(page, spec.root, win, ears, spec.name);
        }
        await parkIn(page);
        await page.screenshot({ path: shotPath(theme, at, spec.slug), style: NO_CURSOR });
        if (page === win) {
          await page
            .getByTestId(spec.root)
            .first()
            .screenshot({ path: shotPath(theme, at, `${spec.slug}-alone`), style: NO_CURSOR })
            .catch(() => {});
        }
      } catch (error) {
        check(`(3) ${spec.name} walked in ${theme}`, false, message(error).split('\n')[0]);
      } finally {
        await spec.close().catch(() => {});
      }
    }
  }
  await setTheme(win, 'dark').catch(() => {});
  check(
    `@kit.disabled: the sweep pressed disabled controls on ${sweep.panels} panels`,
    sweep.pressed >= 5,
    `${sweep.pressed} pressed, ${sweep.notReached} covered where drawn`,
  );
}

// ── (1) The windows reopen, ten times (TASK-430A) ─────────────────────────

/** `Preferences.openWindows`, as the scratch profile's file holds it. */
async function openWindowsRecord(win) {
  const text = await invoke(win, 'preferences_read');
  return orNull(() => JSON.parse(text ?? '{}').openWindows ?? null);
}

/** Rust's stored places (`panelWindows`), read from the scratch profile's file on disk. */
const storedPlaces = () =>
  orNull(
    () => JSON.parse(readFileSync(join(DATA, 'preferences.json'), 'utf8')).panelWindows ?? null,
  );

/**
 * ⛔ **Moves and sizes a panel window through the platform**, as a producer drags it: its
 * platform window found by where the page says it is, then placed so its page reads `target`
 * (CSS px). Answers where the page then says it is.
 */
async function placeByPlatform(pid, page, target) {
  const dpr = await page.evaluate(() => globalThis.devicePixelRatio);
  const now = await placeOf(page);
  const want = physicalOf(now, dpr);
  const listed = osWindows(pid);
  const byClient = pickWindow(
    listed.map((each) => ({ ...each.client, each })),
    want,
    12,
  );
  const found =
    byClient ??
    pickWindow(
      listed.map((each) => ({ ...each.frame, each })),
      want,
      12,
    );
  if (found === null) {
    return {
      ok: false,
      why: `none of the app’s ${listed.length} windows is at ${JSON.stringify(want)}`,
    };
  }
  const goal = physicalOf(target, dpr);
  const frame = byClient !== null ? frameFor(found.each, goal) : goal;
  const took = placeOsWindow(found.each.handle, frame);
  await pause(1200);
  const after = await placeOf(page);
  const verdict = samePlace(target, after, 2);
  return {
    ok: took && verdict.ok,
    after,
    why: `${took ? '' : 'the platform refused; '}${verdict.why}`,
  };
}

/**
 * ⛔ The Mixer and the Room open in their windows, every other window hidden, each placed by the
 * platform away from its default — and each one's place read for the relaunches. Answers `{
 * mixer, room }`.
 */
async function leaveWindows(win, child) {
  for (const id of ['lessons', 'stage', 'sheets']) await closePanel(win, id);
  for (const id of ['editor', 'finalcheck', 'explorer', 'patterns']) {
    if ((await attribute(win, `panel-button-${id}`, 'aria-pressed')) === 'true') {
      await closePanel(win, id);
    }
  }
  const screen = await win.evaluate(() => ({
    x: globalThis.screen.availLeft ?? 0,
    y: globalThis.screen.availTop ?? 0,
    width: globalThis.screen.availWidth,
    height: globalThis.screen.availHeight,
  }));
  const targets = placesToLeave(screen);
  const left = {};
  for (const id of WINDOWS) {
    const each = await openWindow(win, id);
    if (each === null) {
      check(`@layout.windows-reopen: the ${id} window at the quit`, false);
      left[id] = null;
      continue;
    }
    const placed = await placeByPlatform(child.pid, each.page, targets[id]);
    check(
      `@layout.windows-reopen: the ${id === 'mixer' ? 'Mixer' : 'Room'} moved and sized by the platform, as a producer drags it`,
      placed.ok,
      placed.why,
    );
    left[id] = placed.after ?? (await placeOf(each.page));
  }
  // ⚠ The record is the ordinary 250 ms preferences write: given time to land.
  await pause(1500);
  const record = await openWindowsRecord(win);
  check(
    '@layout.windows-reopen: the Mixer and the Room open at the quit, the record says so (and no other window)',
    record?.mixer === true &&
      record?.room === true &&
      Object.entries(record ?? {}).every(([id, open]) => WINDOWS.includes(id) || open === false),
    JSON.stringify(record),
  );
  return left;
}

/** Every quit, and whether it left no Wavelyne process. */
const quitLog = [];

/** ⛔ The main window's ✕, and no Wavelyne process left after it. Answers whether it is gone. */
async function quit(win, child, which) {
  await win
    .getByTestId('window-close')
    .click({ timeout: 5000 })
    .catch(() => {});
  const gone = await poll(
    () => child.exitCode !== null || !processAlive(child.pid),
    (yes) => yes,
    30_000,
  );
  const running = wavelyneIsRunning();
  quitLog.push({ which, ok: gone && !running });
  if (!gone || running) {
    check(
      `@layout.windows-reopen: ${which} — the main window’s ✕ ends it, no Wavelyne process left`,
      false,
      running ? 'an Wavelyne is still in the task list' : `PID ${child.pid} still there`,
    );
  }
  return gone && !running;
}

/** One relaunch on the scratch profile: its main window heard into `ears`, the first run answered. */
async function relaunch(exe, ears) {
  const launched = await driveShippedApp(PORT, { exe, profile: PROFILE, readySelector: null });
  try {
    const win = await mainWindow(launched.page, BOOT_MS);
    hearMain(win, ears);
    await firstRun(win, BOOT_MS);
    hearEverywhere(win, ears);
    const recovered = await answerRecovery(win);
    if (recovered) console.log('  ▶ the last session was offered back, and discarded');
    return { ...launched, win };
  } catch (error) {
    launched.kill();
    throw error;
  }
}

async function reopen(exe, left, records) {
  // ⛔ One set of ears over every relaunch: one guard for them all.
  const ears = { errors: [], calls: [], asked: [] };
  const launches = [];
  let quits = records.length;
  for (let at = 1; at <= RELAUNCHES + 1; at += 1) {
    section = `(1) the windows reopen, launch ${at + 1}`;
    const launch = await relaunch(exe, ears);
    try {
      const last = at === RELAUNCHES + 1;
      if (!last) {
        const lit = await poll(
          async () => ({
            mixer: await attribute(launch.win, 'panel-button-mixer', 'aria-pressed'),
            room: await attribute(launch.win, 'panel-button-room', 'aria-pressed'),
          }),
          (now) => now.mixer === 'true' && now.room === 'true',
          30_000,
        );
        // ⚠ A window's size is checked again 150 and 750 ms after it shows (`settle_panel_window`).
        await pause(1500);
        const places = {};
        for (const id of WINDOWS) {
          const each = await windowOf(launch.win, id);
          places[id] = each === null ? null : await placeOf(each.page);
        }
        const reading = { lit, places };
        launches.push(reading);
        const verdict = reopenRuns(left, [reading], WINDOWS).each[0];
        check(
          `@layout.windows-reopen: relaunch ${at} of ${RELAUNCHES} — the Mixer and the Room back where they were left, to the pixel`,
          verdict.ok,
          verdict.why,
        );
        if (at === RELAUNCHES) {
          await launch.win.screenshot({
            path: shotPath('flows', 90, 'relaunched'),
            style: NO_CURSOR,
          });
          // ⛔ The Room closed by its own ✕, before this quit.
          const room = await windowOf(launch.win, 'room');
          await room?.page
            .getByTestId('panel-close')
            .click()
            .catch(() => {});
          await poll(
            () => attribute(launch.win, 'panel-button-room', 'aria-pressed'),
            (on) => on !== 'true',
            10_000,
          );
          await pause(1500);
          const record = await openWindowsRecord(launch.win);
          check(
            'the Room closed by its ✕: the record says so, the Mixer still open',
            record?.room === false && record?.mixer === true,
            JSON.stringify(record),
          );
        }
      } else {
        const mixerBack = await poll(
          () => attribute(launch.win, 'panel-button-mixer', 'aria-pressed'),
          (on) => on === 'true',
          30_000,
        );
        // ⚠ Every window the record asks for is asked at once (`panels_reopen`).
        await pause(3000);
        const room = await attribute(launch.win, 'panel-button-room', 'aria-pressed');
        const roomWindow = await windowOf(launch.win, 'room');
        const mixer = await windowOf(launch.win, 'mixer');
        const verdict = samePlace(left.mixer, mixer === null ? null : await placeOf(mixer.page), 1);
        check(
          '@layout.windows-reopen: the Room, closed by its ✕ before the quit, stays closed; the Mixer is back where it was',
          mixerBack === 'true' && room !== 'true' && verdict.ok,
          `mixer key ${mixerBack}, room key ${room}${roomWindow === null ? '' : ' (its window made, hidden)'}; the Mixer ${verdict.why}`,
        );
      }
      const gone = await quit(launch.win, launch.child, `launch ${at + 1}`);
      if (gone && !last) {
        records.push(storedPlaces());
        quits += 1;
      }
    } finally {
      launch.kill();
    }
    await pause(1500);
  }
  const run = reopenRuns(left, launches, WINDOWS);
  check(
    `@layout.windows-reopen: ${RELAUNCHES} relaunches in a row, each window back to the pixel every time`,
    run.ok && launches.length === RELAUNCHES,
    run.why,
  );
  const steady = recordsSteady(records, WINDOWS);
  check(
    `@layout.windows-reopen: each of the ${quits} quits stored the same place for each window (Rust’s own record)`,
    steady.ok,
    steady.why,
  );
  const lingered = quitLog.filter((each) => !each.ok);
  check(
    `@layout.windows-reopen: the main window’s ✕ ended every launch, no Wavelyne process left after any of the ${quitLog.length} quits`,
    quitLog.length === RELAUNCHES + 2 && lingered.length === 0,
    lingered.map((each) => each.which).join(', '),
  );
  section = '(5) the guard, the relaunches';
  guardLines((name, ok, detail) => check(`the relaunches: ${name}`, ok, detail), ears);
  const refusals = bridgeRefusals(ears.calls);
  check('the relaunches: no bridge refusal', refusals.length === 0, refusalsSaid(refusals));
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
const gaps = coverageGaps({
  named: results.flatMap((result) => idsIn(result.name)),
  listed: listedIds(),
  wanted: WANTED,
});
if (gaps.unlisted.length > 0) {
  console.log(
    `\n▶ named here and not yet in coverage.json (488.5a adds them): ${gaps.unlisted.join(', ')}`,
  );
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
