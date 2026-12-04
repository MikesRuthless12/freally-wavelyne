#!/usr/bin/env node
/**
 * ⛔⛔ **PHASES M5 AND M6, IN THE RELEASE WINDOW** — the lessons, the windows that reopen, the
 * Final check, the studio's own devices and strip, and a pitch move and a stretch, driven over CDP
 * in the binary a user runs.
 *
 * ▶ The owner's check of a phase is the shipped window (`CLAUDE.md`: Reticle cannot see it), and
 * TASK-425's closeout runs this as its step 425.5b, as `probe-m4.mjs` was M4's 398.5b. Each check
 * is a `PASS`/`FAIL` line, named by its `e2e/app/coverage.json` id where it has one.
 *
 * What it drives — the sections keep the closeout's numbers; ⚠ (3) runs last, because it quits:
 *
 * 1. **the start** (TASK-401, 417): a fresh scratch profile's first run answered, and neither the
 *    Lessons panel's chunk nor the Final check's in any window until each is first shown;
 * 2. **the lessons** (TASK-401–408): `Mod+8` and View ▸ Lessons show the panel, a column of the
 *    main window; the fifteen courses; a distinctive project made, then a course entered — the
 *    arrangement holds the lesson's scratch, the band says the project is set aside; Read Aloud's
 *    bar; the Listen dialog and its privacy light on the real input; History; *Back to my project*
 *    puts the project back exactly, an Undo still undoing its last edit; a lesson refused while a
 *    room is shared; File ▸ New leaving a lesson; a classic opened as a project, its melody's drag
 *    refused and its chords' allowed; nothing under `<data>/lessons/` is a sound;
 * 4. **the Final check** (TASK-417–420): `Mod+9` opens it as a window; the destinations; Settings ▸
 *    Export's folder set, so the masters ask no dialog; masters for Spotify and CD from a short
 *    song, each read back from disk by a second meter (`lib/probe-audio.mjs`); *hear it as* through
 *    every speaker and Flat; the Staircase on verse and chorus markers; the Spec Gate on the CD
 *    master; *Mix it for me*, and one Undo;
 * 5. **the studio** (TASK-411–416, 420, 423): the EQ's live face moving while the song plays; the
 *    Doubler and the Ducker added, the Ducker's key picked on its card; Suggest and Apply on the
 *    EQ, one undo; the strip's Granular and compressor, one undo each;
 * 6. **pitch and stretch** (TASK-412, 413): a MIDI clip converted to audio from its menu; a span
 *    moved an octave, heard an octave up in its rendition and undone; a stretch that keeps the
 *    pitch;
 * 7. **the guard**: no console error, no failed IPC call, no bridge refusal the probe did not ask
 *    for, no crash report;
 * 3. **the windows reopen** (TASK-408A): the Mixer and the Room open at the quit come back where
 *    they were; one closed by its ✕ stays closed; the main window's close leaves no Wavelyne
 *    process; then the owner's folders untouched.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row or the owner's eye:** the lesson read aloud
 * (the system's voices — its bar is swept, nothing spoken); a take heard and judged (an instrument
 * into a real input); the Monitor heard; a physical drag out of the window (the drag's own
 * planning is asked instead); the Spec Gate's file picker and its report's save dialog; the export
 * folder's picker; and macOS's and Linux's WebKit (THE WEBKIT LEG).
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile`, Handscore's stores looked for in an empty
 * folder there (`HANDSCORE_DATA_DIR`); the masters go to `<out>/exports`; the owner's own two
 * folders are compared before and after. It refuses to start while an Wavelyne is open. It opens
 * the real audio device, and the Listen dialog opens the real input for as long as it shows.
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m5.mjs <out>
 */

import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve, sep } from 'node:path';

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
  faceMoved,
  firstRun,
  footprint,
  freshProfile,
  fromMenu,
  guardLines,
  invoke,
  listen,
  mainWindow,
  newestAsked,
  openClipMenu,
  openPanel,
  openPanelCard,
  pause,
  placeOf,
  poll,
  pressable,
  processAlive,
  revealTrack,
  samePlace,
  selectTrack,
  shows,
  trackHeaders,
  windowOf,
} from './lib/probe-window.mjs';
import {
  audioFilesUnder,
  integratedLoudness,
  pitchAt,
  readWav,
  samplePeakDb,
  secondsOf,
} from './lib/probe-audio.mjs';
import { ROOT } from './lib/files.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';
import {
  driveShippedApp,
  wavelyneIsRunning,
  ownersProfile,
  scratchProfile,
  shippedExe,
} from './lib/shipped-app.mjs';

/** ⚠ Not one the other probes use (9223–9228, 9232–9235). */
const PORT = 9236;
/** The first run: the splash, the EULA, the audio device. */
const BOOT_MS = 120_000;
/** A master, a staircase, a suggestion or *Mix it for me*: offline renders. */
const RENDER_MS = 300_000;
const NO_CURSOR = readFileSync(join(ROOT, 'e2e', 'screenshot.css'), 'utf8');

const OUT_ARG = process.argv[2];
if (OUT_ARG === undefined) {
  console.error('usage: node scripts/probe-m5.mjs <out>');
  process.exit(2);
}
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const PROFILE = join(OUT, 'profile');
const EXPORTS = join(OUT, 'exports');
/** ⛔ Handscore's stores are looked for here, and there are none: the owner's are never read. */
const HANDSCORE = join(PROFILE, 'Handscore');
/** Wavelyne's own data folder on the scratch profile (`store::data_dir`). */
const DATA = join(scratchProfile(PROFILE).roaming, 'Freally Wavelyne');
const LESSONS_DATA = join(DATA, 'lessons');
const RENDERS = join(DATA, 'Renders');
const RENDITIONS = join(DATA, 'Renditions');
const CRASHES = join(DATA, 'crashes');

const { results, check } = checker();
let section = '(start)';
const shot = (name) => join(SHOTS, `${name}.png`);
const message = (error) => (error instanceof Error ? error.message : String(error));

// ── The song (sections 4 to 6) ────────────────────────────────────────────
const PPQ = 960;
const BAR = PPQ * 4;
const BPM = 120;
const VERSE_BARS = 4;
const CHORUS_BARS = 4;
const SONG = (VERSE_BARS + CHORUS_BARS) * BAR;
/** ⛔ The sections: the Staircase reads each marker's kind from its English name. */
const SECTIONS = [
  { tick: 0, name: 'Verse', color: 0x4caf50 },
  { tick: VERSE_BARS * BAR, name: 'Chorus', color: 0x2196f3 },
];
/** C, F, G, C, round again: a bar each. */
const CHORDS = [
  [48, 60, 64, 67],
  [53, 60, 65, 69],
  [55, 59, 62, 67],
  [48, 60, 64, 67],
];
/** ⛔ The chorus played harder than the verse, so its step stands above the verse's. */
const velocityIn = (bar, soft, hard) => (bar < VERSE_BARS ? soft : hard);
const everyBar = (write) => {
  const notes = [];
  for (let bar = 0; bar < VERSE_BARS + CHORUS_BARS; bar += 1) {
    write(bar, bar * BAR, CHORDS[bar % CHORDS.length], notes);
  }
  return notes;
};
const PARTS = {
  keys: () =>
    everyBar((bar, at, chord, notes) => {
      for (let beat = 0; beat < 4; beat += 1) {
        for (const pitch of chord) {
          notes.push([at + beat * PPQ, PPQ - 40, pitch, velocityIn(bar, 64, 118)]);
        }
      }
    }),
  bass: () =>
    everyBar((bar, at, [root], notes) => {
      for (let beat = 0; beat < 4; beat += 1) {
        notes.push([at + beat * PPQ, PPQ - 60, root - 12, velocityIn(bar, 76, 122)]);
      }
    }),
  kick: () =>
    everyBar((bar, at, _, notes) => {
      for (let beat = 0; beat < 4; beat += 1) {
        notes.push([at + beat * PPQ, PPQ / 4, beat % 2 === 0 ? 36 : 38, velocityIn(bar, 80, 120)]);
      }
      for (let eighth = 0; eighth < 8; eighth += 1) {
        notes.push([at + (eighth * PPQ) / 2, PPQ / 8, 42, velocityIn(bar, 60, 100)]);
      }
    }),
};
/** ⛔ The song's tracks, named for the roles Suggest and *Mix it for me* read from a name. */
const SONG_TRACKS = [
  { key: 'keys', name: 'Keys', devices: ['factory.grandpiano'], part: 'keys' },
  { key: 'bass', name: 'Bass', devices: ['factory.pluckbass'], part: 'bass' },
  { key: 'kick', name: 'Kick', devices: ['drum_machine'], part: 'kick', kit: true },
];

// ── The lessons (section 2) ───────────────────────────────────────────────
/** The fifteen courses, in the course map's order (`src/score/state/lessons.ts`' `COURSES`). */
const COURSES = [
  'piano',
  'reading',
  'rhythm',
  'ear',
  'theory',
  'songwriting',
  'lyrics',
  'rap',
  'arrangement',
  'mixing',
  'fingerdrumming',
  'drumkit',
  'guitar',
  'classicalguitar',
  'bass',
];
/** ⛔ The producer's project, distinctive: nothing a lesson's scratch could be taken for. */
const PRODUCER = {
  kalimba: 'Probe Kalimba M5',
  pad: 'Probe Pad M5',
  renamed: 'Probe Pad M5, renamed',
};
/** The steps that play: a lesson bar is drawn on these alone (`LessonDay.tsx`' `modeOf`). */
const PLAYED_KINDS = ['try', 'timed', 'review', 'perform'];

// ── The Final check (section 4) ───────────────────────────────────────────
/** The two destinations ticked: one master each. */
const TICKED = ['spotify', 'cd'];
/** Every speaker *hear it as* offers, besides Flat (`SpeakersTab.tsx`). */
const SPEAKERS = ['phone', 'car', 'laptop', 'smallSpeaker', 'earbuds'];
/** ⛔ Two meters of one file agree within this, LU: the application's and this probe's. */
const METERS_AGREE_LU = 0.1;

// ── Scripts on the wire, in every window ──────────────────────────────────

/**
 * ⚠ **The scripts each launch's windows asked for, as seen on the wire** — the resource-timing
 * buffer holds 250 entries and the run's IPC fills it (M4's run 3); and each launch watches its
 * own (M4's 398.5b).
 */
let askedScripts = new Set();
const isScript = (url) => /\.m?js(\?|$)/.test(url);
async function scriptsIn(pages) {
  const listed = new Set(askedScripts);
  for (const page of pages) {
    const names = await page
      .evaluate(() =>
        globalThis.performance.getEntriesByType('resource').map((entry) => entry.name),
      )
      .catch(() => []);
    for (const name of names) if (isScript(name)) listed.add(name);
  }
  return [...listed];
}
/** ⛔ The Lessons panel's chunk: Vite names it after its module (`LessonsPanel-<hash>.js`). */
const lessonsChunks = (scripts) => scripts.filter((url) => /\/LessonsPanel-[\w-]+\.js/.test(url));
/** ⛔ The Final check's chunk (`FinalCheckPanel-<hash>.js`). */
const finalCheckChunks = (scripts) =>
  scripts.filter((url) => /\/FinalCheckPanel-[\w-]+\.js/.test(url));

/** The pages already heard, and the launches whose new pages are, so none is heard twice. */
const heardPages = new WeakSet();
const watchedLaunches = new WeakSet();

/**
 * ⛔ **One set of ears and one watch on scripts over every window of a launch** — the main one
 * (`win`, heard from its first moment by [`hearMain`]), every page there is now, and every page
 * made after. ⚠ First called after the first run, so the splash's page — gone by then — is never
 * heard; called again where a window has just been found, it hears any page the event missed.
 */
function hearEverywhere(win, ears) {
  heardPages.add(win);
  const attach = (page) => {
    if (heardPages.has(page)) return;
    heardPages.add(page);
    listen(page, ears);
    traceErrors(page, null);
    page.on('request', (request) => {
      if (isScript(request.url())) askedScripts.add(request.url());
    });
  };
  const context = win.context();
  for (const page of context.pages()) attach(page);
  if (!watchedLaunches.has(context)) {
    watchedLaunches.add(context);
    context.on('page', attach);
  }
}

/**
 * ⚠ **Where a red line came from, said as it happens**: the section, the window (`main`, or its
 * panel's region) and the error's own stack — so a guard's FAIL names its moment. ▶ Run 2
 * (2026-11-04) had one uncaught `TypeError` and no way to tell which step raised it.
 */
function traceErrors(page, name) {
  const where = async () =>
    name ??
    (await page
      .evaluate(
        () =>
          globalThis.document
            .querySelector('[data-testid="panel-window"] [data-testid^="region-"]')
            ?.getAttribute('data-testid') ?? 'a window with no region',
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

/** The main window of a launch, heard from its first moment. */
function hearMain(win) {
  const ears = listen(win);
  traceErrors(win, 'the main window');
  win.on('request', (request) => {
    if (isScript(request.url())) askedScripts.add(request.url());
  });
  return ears;
}

// ── Small readings ────────────────────────────────────────────────────────

const boxOf = (page, testId) =>
  page
    .getByTestId(testId)
    .first()
    .boundingBox()
    .catch(() => null);
const textOf = async (page, testId) =>
  (
    (await page
      .getByTestId(testId)
      .first()
      .textContent()
      .catch(() => '')) ?? ''
  ).trim();
/** The page's focus let go, so a shortcut reaches the window's own keys. */
const unfocus = (page) =>
  page.evaluate(() => {
    const active = globalThis.document.activeElement;
    if (active instanceof globalThis.HTMLElement) active.blur();
  });
const undo = (win) => fromMenu(win, 'edit', 'menu-undo');

/** ⛔ The project as the window would read it: its tracks, its clips, its summary. */
async function projectNow(win) {
  const seam = await invoke(win, 'arrangement_state');
  const rows = seam.arrangement.tracks;
  const clips =
    rows.length === 0
      ? []
      : await invoke(win, 'arrangement_clips', {
          tracks: rows.map((row) => row.id),
          fromTick: 0,
          toTick: Math.max(1, seam.arrangement.lengthTicks),
        });
  const s = seam.summary;
  return {
    ids: rows.map((row) => row.id),
    tracks: rows.map((row) => `${row.id} ${row.kind} "${row.name}"`),
    clips: clips
      .map(
        (clip) =>
          `${clip.id}@${clip.trackId}:${clip.startTick}+${clip.lengthTicks}:${clip.sourceId}`,
      )
      .sort(),
    summary: {
      name: s.name,
      dirty: s.dirty,
      trackCount: s.trackCount,
      clipCount: s.clipCount,
      patternCount: s.patternCount,
      canUndo: s.canUndo,
      undoLabelKey: s.undoLabelKey,
      operations: s.operations,
    },
    lesson: s.lesson ?? null,
  };
}

/** Every clip in the project. */
async function allClips(win) {
  const { arrangement } = await invoke(win, 'arrangement_state');
  if (arrangement.tracks.length === 0) return [];
  return invoke(win, 'arrangement_clips', {
    tracks: arrangement.tracks.map((row) => row.id),
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks),
  });
}

/** A track's strip in the mixer's own answer. */
async function stripOf(win, track) {
  const seam = await invoke(win, 'mixer_state');
  return (seam.mixer?.strips ?? []).find((strip) => strip.trackId === track) ?? null;
}

/** The newest call to `command` asked since place `from`, once answered — or `null` by `timeout`. */
async function answerSince(ears, from, command, timeout) {
  return poll(
    () => newestAsked(auditionsSince(ears, from, command).answered, command),
    (call) => call !== null,
    timeout,
  );
}
/** A call's answer as JSON, or `null`. */
const answerOf = (call) => {
  if (call === null || call?.ok !== true) return null;
  try {
    return JSON.parse(call.body);
  } catch {
    return null;
  }
};
/** The newest `score` call that carried bridge command `command`, or `null`. */
const newestBridge = (ears, command) =>
  ears.calls
    .filter((call) => call.command === 'score' && bridgeCommandOf(call) === command)
    .sort((a, b) => (a.askedAt ?? -1) - (b.askedAt ?? -1))
    .at(-1) ?? null;

/** Every WAV in `dir`, with its time. */
function wavsIn(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => /\.wav$/i.test(name))
    .map((name) => {
      const path = join(dir, name);
      return { path, mtime: statSync(path).mtimeMs };
    });
}
/** The newest WAV in `dir` that is not one of `before`'s, or `null`. */
const newestWav = (dir, before) =>
  wavsIn(dir)
    .filter((file) => !before.has(file.path))
    .sort((a, b) => b.mtime - a.mtime)[0] ?? null;

/** Rounded for a sentence. */
const fixed = (value, places = 2) =>
  typeof value === 'number' && Number.isFinite(value) ? value.toFixed(places) : String(value);

// ── Building through the app's own commands ───────────────────────────────

/**
 * ⛔ A MIDI track with its rack and one pattern of `notes` (`[start, length, pitch, velocity]`),
 * as the browser's Add, the arrangement's Place and the roll's pencil do. Answers its id.
 */
async function addTrack(win, { name, devices, notes, length, kit = false }) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'midi' && each.name === name)
    .at(-1);
  if (made === undefined) throw new Error(`Track ▸ MIDI made no track called ${name}`);
  if (kit) {
    await invoke(win, 'editor_edit', { edit: { do: 'setDrumKit', track: made.id, on: true } });
  }
  for (const uid of devices) {
    const at = (await invoke(win, 'device_rack', { track: made.id })).cards.length;
    await invoke(win, 'device_add', { track: made.id, uid, at });
  }
  if (notes.length > 0) {
    await invoke(win, 'arrangement_edit', {
      edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: length, source: null },
    });
    const clips = await invoke(win, 'arrangement_clips', {
      tracks: [made.id],
      fromTick: 0,
      toTick: length,
    });
    const source = clips[0]?.sourceId;
    if (source === undefined) throw new Error(`no pattern landed on ${name}`);
    await invoke(win, 'editor_edit', {
      edit: {
        do: 'addNotes',
        source,
        notes: notes.map(([startTick, lengthTicks, pitch, velocity]) => ({
          startTick,
          lengthTicks,
          pitch,
          velocity,
        })),
      },
    });
  }
  return made.id;
}

/** ⛔ The short song: 120 BPM in 4/4, a verse and a chorus marked, three tracks. */
async function buildSong(win) {
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setTempoMap', map: [{ tick: 0, bpm: BPM, curve: 'instant' }] },
  });
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setTimeSigMap', map: [{ tick: 0, numerator: 4, denominator: 4 }] },
  });
  await invoke(win, 'arrangement_edit', { edit: { do: 'setMarkers', markers: SECTIONS } });
  const ids = {};
  for (const track of SONG_TRACKS) {
    ids[track.key] = await addTrack(win, {
      name: track.name,
      devices: track.devices,
      notes: PARTS[track.part](),
      length: SONG,
      kit: track.kit === true,
    });
  }
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setLoop', start: 0, end: SONG, enabled: true },
  });
  return ids;
}

/**
 * ⛔ A device added through the device command, as the browser's Add does; answers its card once
 * the rack lists it, or `null`.
 */
async function addDevice(win, track, uid, name) {
  const at = (await invoke(win, 'device_rack', { track })).cards.length;
  await invoke(win, 'device_add', { track, uid, at });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track }),
    (view) => view.cards.some((card) => card.name === name),
    30_000,
  );
  return rack.cards.filter((card) => card.name === name).at(-1) ?? null;
}

// ── The run ───────────────────────────────────────────────────────────────

/** The refusals this probe ASKS for, each excused by its own check, never by kind (M4's rule). */
const excused = new Set();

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
  mkdirSync(SHOTS, { recursive: true });
  freshProfile(PROFILE, join(PROFILE, '.probe-m5-profile'), 'scripts/probe-m5.mjs');
  freshProfile(EXPORTS, join(EXPORTS, '.probe-m5-exports'), 'scripts/probe-m5.mjs');
  mkdirSync(HANDSCORE, { recursive: true });
  // ⛔ The child inherits it (`launchPlan` copies the environment): Handscore's stores are looked
  // for in this empty folder, never the owner's.
  process.env.HANDSCORE_DATA_DIR = HANDSCORE;

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };

  // ── Launch A: sections 1, 2, 4, 5, 6, 7, then (3)'s first quit ────────────
  const first = await driveShippedApp(PORT, { exe, profile: PROFILE, readySelector: null });
  let places = null;
  try {
    const win = await mainWindow(first.page, BOOT_MS);
    const ears = hearMain(win);

    await runSection('(1) the start', async () => {
      const scrims = await firstRun(win, BOOT_MS);
      check(
        'the first run asks nothing more once the EULA and updates are answered',
        scrims.length === 0,
        scrims.join(', '),
      );
      const scripts = await scriptsIn(win.context().pages());
      check(
        'neither the Lessons panel’s chunk nor the Final check’s is in any window at the first run',
        lessonsChunks(scripts).length === 0 && finalCheckChunks(scripts).length === 0,
        [...lessonsChunks(scripts), ...finalCheckChunks(scripts)].join(', '),
      );
      const lit = [];
      for (const id of ['lessons', 'finalcheck']) {
        if ((await attribute(win, `panel-button-${id}`, 'aria-pressed')) === 'true') lit.push(id);
      }
      check(
        'the Lessons and Final check keys are unlit: both hidden by default',
        lit.length === 0 && (await win.getByTestId('region-lessons').count()) === 0,
        lit.join(', '),
      );
      await win.screenshot({ path: shot('01-first-run'), style: NO_CURSOR });
    });
    // ⚠ Once, after the first run (the splash gone): every window from here on is heard.
    hearEverywhere(win, ears);

    await runSection('(2) the lessons', () => lessons(win, ears));
    let prepared = null;
    await runSection('(4) the short song', async () => {
      prepared = await shortSong(win);
    });
    if (prepared !== null) {
      await runSection('(4) the Final check', () => finalCheck(win, ears, prepared));
    }
    await runSection('(5) the studio', () => studio(win, prepared?.song ?? null, ears));
    await runSection('(6) pitch and stretch', () => pitchAndStretch(win));
    await runSection('(3) the windows, at the quit', async () => {
      places = await openForTheQuit(win);
    });

    await runSection('(7) the guard', async () => {
      await pause(1000);
      guardLines(check, ears, (call) => excused.has(call));
      const refusals = bridgeRefusals(ears.calls, (call) => excused.has(call));
      const scoreCalls = ears.calls.filter((call) => call.command === 'score').length;
      check(
        `no bridge refusal the probe did not ask for (${scoreCalls} score calls)`,
        refusals.length === 0,
        refusals
          .slice(0, 4)
          .map((each) => `${bridgeCommandOf(each.call) ?? '?'}: ${JSON.stringify(each.refusal)}`)
          .join(' | '),
      );
      const crashes = await invoke(win, 'crash_list').catch((error) => message(error));
      check(
        'no crash report',
        Array.isArray(crashes) && crashes.length === 0,
        Array.isArray(crashes) ? `${crashes.length} report(s)` : crashes,
      );
    });

    await runSection('(3) the quit', () => quit(win, first.child, 'the first launch'));
  } finally {
    first.kill();
  }

  // ── Launches B and C: the windows reopen (TASK-408A) ───────────────────────
  if (places !== null) {
    await runSection('(3) the windows reopen', () => reopen(exe, places));
  }

  // ── (k) The profiles ──────────────────────────────────────────────────────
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

// ── (2) The lessons (TASK-401–408) ─────────────────────────────────────────

async function lessons(win, ears) {
  // ⛔ Mod+8 shows the panel: a column of the main window, never a window.
  await unfocus(win);
  await win.keyboard.press('Control+8');
  const shown = await shows(win.getByTestId('region-lessons'), 'visible', 15_000);
  const key = await poll(
    () => attribute(win, 'panel-button-lessons', 'aria-pressed'),
    (on) => on === 'true',
    5000,
  );
  check(
    '@lessons.panel: Mod+8 shows the Lessons panel, its titlebar key lit',
    shown && key === 'true',
  );
  const lessonsBox = await boxOf(win, 'region-lessons');
  const centre = await boxOf(win, 'region-arrangement');
  const asWindow = await windowOf(win, 'lessons');
  check(
    'it is a column of the main window beside the centre, never a window of its own',
    lessonsBox !== null &&
      centre !== null &&
      lessonsBox.height > lessonsBox.width &&
      lessonsBox.x + lessonsBox.width <= centre.x + 12 &&
      asWindow === null,
    JSON.stringify({ lessons: lessonsBox, arrangement: centre, window: asWindow !== null }),
  );
  const loaded = await poll(
    async () => lessonsChunks(await scriptsIn([win])),
    (found) => found.length > 0,
    15_000,
  );
  check(
    'its chunk loads when it is first shown, in a chunk of its own',
    loaded.length > 0,
    loaded.join(', '),
  );
  await win.screenshot({ path: shot('10-lessons-panel'), style: NO_CURSOR });
  await unfocus(win);
  await win.keyboard.press('Control+8');
  const hidden = await shows(win.getByTestId('region-lessons'), 'hidden', 10_000);
  await fromMenu(win, 'view', 'menu-view-lessons');
  const again = await shows(win.getByTestId('region-lessons'), 'visible', 10_000);
  check('Mod+8 hides it again, and View ▸ Lessons shows it', hidden && again);

  // ⛔ The fifteen courses, each a key.
  const missing = [];
  for (const id of COURSES) {
    if ((await win.getByTestId(`lesson-course-${id}`).count()) === 0) missing.push(id);
  }
  check(
    '@lessons.panel: the fifteen courses, each a key on the panel’s first face',
    missing.length === 0,
    missing.length === 0 ? COURSES.join(', ') : `missing ${missing.join(', ')}`,
  );

  // ⛔ The producer's project, distinctive, its last edit a rename.
  const kalimba = await addTrack(win, {
    name: PRODUCER.kalimba,
    devices: ['factory.grandpiano'],
    notes: [
      [0, 480, 72, 90],
      [480, 480, 76, 90],
      [960, 480, 79, 90],
      [1440, 960, 84, 100],
    ],
    length: 2 * BAR,
  });
  const pad = await addTrack(win, { name: PRODUCER.pad, devices: [], notes: [], length: BAR });
  await invoke(win, 'mixer_rename_track', { track: pad, name: PRODUCER.renamed });
  const producer = await projectNow(win);
  check(
    'a distinctive project made: two tracks of its own, the last edit a rename',
    producer.ids.includes(kalimba) &&
      producer.tracks.some((row) => row.includes(PRODUCER.renamed)) &&
      producer.summary.canUndo,
    `${producer.tracks.length} tracks, ${producer.clips.length} clips, undo ${producer.summary.undoLabelKey}`,
  );
  const theirs = new Set(producer.ids);

  // ⛔ A course entered: the producer's project parked, the lesson's scratch in its place.
  await win.getByTestId('lesson-course-piano').click();
  const band = await shows(win.getByTestId('lessons-band'), 'visible', 30_000);
  const inLesson = await poll(
    () => projectNow(win),
    (now) => now.lesson !== null && now.ids.every((id) => !theirs.has(id)),
    15_000,
  );
  const headers = await poll(
    () => trackHeaders(win),
    (rows) => rows.every((row) => !theirs.has(row.id)),
    10_000,
  );
  check(
    '@lessons.piano: a course entered — the arrangement holds the lesson’s scratch, none of the producer’s tracks',
    band &&
      inLesson.lesson !== null &&
      inLesson.ids.every((id) => !theirs.has(id)) &&
      headers.every((row) => !theirs.has(row.id)),
    `the scratch: ${inLesson.tracks.join(', ') || 'no tracks yet'}`,
  );
  const bandWords = await textOf(win, 'lessons-band');
  check(
    'the band says the producer’s project is set aside, and Rust names the project it parked',
    band &&
      bandWords.length > 0 &&
      inLesson.lesson?.producer === producer.summary.name &&
      inLesson.lesson?.producerDirty === producer.summary.dirty,
    `"${bandWords}"; parked ${JSON.stringify(inLesson.lesson)}`,
  );
  const today = await poll(
    () => attribute(win, 'lessons-tab-today', 'aria-selected'),
    (selected) => selected === 'true',
    15_000,
  );
  const dayText = await shows(win.getByTestId('lesson-text'), 'visible', 15_000);
  const steps = await win.locator('[data-testid^="lesson-step-"]').count();
  check(
    'a Day opened: Today shows Day 1 and its steps',
    today === 'true' && dayText && steps > 0,
    `${steps} steps`,
  );
  await win.screenshot({ path: shot('11-lesson-day'), style: NO_CURSOR });

  await readAloud(win);
  await listening(win, ears);

  // ⛔ History lists what this machine keeps.
  await win.getByTestId('lessons-tab-history').click();
  const history = await shows(win.getByTestId('lesson-history'), 'visible', 10_000);
  const clocks = await shows(win.getByTestId('lesson-clocks'), 'visible', 5000);
  const versions = await shows(win.getByTestId('song-versions-panel'), 'visible', 5000);
  const progress = await win.getByTestId('lesson-progress').count();
  check(
    '@lessons.history: History lists the clocks and the named versions',
    history && clocks && versions,
    progress > 0 ? 'with the courses’ progress' : 'no course passed yet on a fresh profile',
  );
  await win.screenshot({ path: shot('12-lesson-history'), style: NO_CURSOR });

  // ⛔ Back to my project: exactly as it was, and its undo still undoes its last edit.
  await win.getByTestId('lessons-back').click();
  const bandGone = await shows(win.getByTestId('lessons-band'), 'hidden', 15_000);
  const back = await poll(
    () => projectNow(win),
    (now) => now.lesson === null && now.ids.includes(kalimba),
    15_000,
  );
  const same = (what) => JSON.stringify(back[what]) === JSON.stringify(producer[what]);
  check(
    '⛔ Back to my project puts it back exactly: its tracks, their names, its clips, unsaved and undo as they were',
    bandGone && back.lesson === null && same('tracks') && same('clips') && same('summary'),
    ['tracks', 'clips', 'summary']
      .filter((what) => !same(what))
      .map((what) => `${what}: ${JSON.stringify(producer[what])} → ${JSON.stringify(back[what])}`)
      .join(' | '),
  );
  await undo(win);
  const undone = await poll(
    () => projectNow(win),
    (now) => now.tracks.some((row) => row.endsWith(`"${PRODUCER.pad}"`)),
    5000,
  );
  check(
    'an Undo then undoes the producer’s own last edit: the rename',
    undone.tracks.some((row) => row.endsWith(`"${PRODUCER.pad}"`)),
    undone.tracks.join(', '),
  );

  // ⛔ A lesson waits while a room is shared: the page's own `sync_sharing`, as a room's start.
  await invoke(win, 'sync_sharing', { sharing: true });
  try {
    await win.getByTestId('lessons-tab-courses').click();
    await win.getByTestId('lesson-course-guitar').click();
    const said = await shows(win.getByTestId('lessons-problem'), 'visible', 15_000);
    const refusal = await poll(
      async () => newestBridge(ears, 'lessons_enter'),
      (call) => call !== null && /lessonInRoom/.test(call.body),
      5000,
    );
    if (refusal !== null && /lessonInRoom/.test(refusal.body)) excused.add(refusal);
    const noBand = (await win.getByTestId('lessons-band').count()) === 0;
    const still = await projectNow(win);
    check(
      'a lesson is refused while a room is shared: said in the panel, no band, the project untouched',
      said && noBand && refusal !== null && still.ids.includes(kalimba),
      `"${await textOf(win, 'lessons-problem')}"`,
    );
  } finally {
    await invoke(win, 'sync_sharing', { sharing: false });
  }
  await win
    .getByTestId('lessons-problem-dismiss')
    .click()
    .catch(() => {});

  // ⛔ File ▸ New during a lesson leaves it (425.2, HR6): the band goes.
  await win.getByTestId('lesson-course-piano').click();
  const entered = await shows(win.getByTestId('lessons-band'), 'visible', 30_000);
  await fromMenu(win, 'file', 'menu-new');
  const left = await shows(win.getByTestId('lessons-band'), 'hidden', 15_000);
  const fresh = await poll(
    () => projectNow(win),
    (now) => now.lesson === null && !now.ids.includes(kalimba),
    10_000,
  );
  const todayAfter = await win
    .getByTestId('lessons-tab-today')
    .isDisabled()
    .catch(() => false);
  check(
    'File ▸ New during a lesson leaves it: the band goes, Today waits, a new project stands',
    entered && left && fresh.lesson === null && !fresh.ids.includes(kalimba) && todayAfter,
    `band shown ${entered}, gone ${left}`,
  );

  await classics(win, ears);

  // ⛔ Nothing the lessons keep is a sound.
  const kept = existsSync(LESSONS_DATA) ? readdirSync(LESSONS_DATA) : [];
  const sounds = audioFilesUnder(LESSONS_DATA);
  check(
    '⛔ nothing under <data>/lessons/ is a sound, after listening',
    sounds.length === 0,
    sounds.length > 0
      ? sounds.map((file) => `${file.path} (${file.kind})`).join(', ')
      : `${kept.length} file(s): ${kept.join(', ') || 'none yet'}`,
  );

  await closePanel(win, 'lessons');
  await closePanel(win, 'stage');
}

/** ⛔ Read Aloud's bar, swept — nothing spoken: the voice is a `Live-To-Do.md` row. */
async function readAloud(win) {
  const bar = await shows(win.getByTestId('read-aloud-bar'), 'visible', 10_000);
  const was = await attribute(win, 'read-aloud', 'aria-checked');
  if (was !== 'true') await win.getByTestId('read-aloud').click();
  const keys = [
    'read-rewind',
    'read-play',
    'read-stop',
    'read-forward',
    'read-pace-range',
    'read-clock',
  ];
  const absent = [];
  for (const id of keys) if (!(await shows(win.getByTestId(id), 'visible', 3000))) absent.push(id);
  const pace = win.getByTestId('read-pace-range');
  let fast = '';
  let slow = '';
  if (!absent.includes('read-pace-range')) {
    await pace.focus();
    await win.keyboard.press('End');
    fast = await poll(
      () => textOf(win, 'read-pace'),
      (said) => /2[.,]00/.test(said),
      3000,
    );
    await win.keyboard.press('Home');
    slow = await poll(
      () => textOf(win, 'read-pace'),
      (said) => /0[.,]50/.test(said),
      3000,
    );
    // Back to 1.00×: ten steps of 0.05.
    for (let step = 0; step < 10; step += 1) await win.keyboard.press('ArrowRight');
  }
  check(
    '@lessons.read-aloud: the reader bar — ⏪ ⏯ ⏹ ⏩, the pace 0.5×–2× on its slider, the clock (the voice itself is a Live-To-Do row)',
    bar && absent.length === 0 && /2[.,]00/.test(fast) && /0[.,]50/.test(slow),
    absent.length > 0 ? `missing ${absent.join(', ')}` : `"${fast}" … "${slow}"`,
  );
  if (was !== 'true') await win.getByTestId('read-aloud').click();
}

/**
 * ⛔ The Listen dialog on the real input, its privacy light with it — or, with no input on any
 * device, the refusal said and the light dark. ⚠ It never starts a take: a judged take needs an
 * instrument at the input (a `Live-To-Do.md` row).
 */
async function listening(win, ears) {
  const playable = await win.evaluate(
    (kinds) =>
      [...globalThis.document.querySelectorAll('[data-testid^="lesson-step-"]')]
        .find((step) => kinds.includes(step.getAttribute('data-kind')))
        ?.getAttribute('data-testid') ?? null,
    PLAYED_KINDS,
  );
  if (playable !== null) await win.getByTestId(playable).click();
  const barShown = await shows(win.getByTestId('lesson-listen'), 'visible', 10_000);
  if (!barShown) {
    check('@listen.input: the lesson bar, on a step that plays', false, `step ${playable}`);
    return;
  }
  const soundsBefore = new Set(audioFilesUnder(DATA).map((file) => file.path));
  const switchWas = await attribute(win, 'lesson-listen-switch', 'aria-checked');
  if (switchWas !== 'true') await win.getByTestId('lesson-listen-switch').click();
  const input = win.getByTestId('lesson-listen-input');
  const offered = await shows(input, 'visible', 5000);
  if (offered) await input.click();
  const dialog = await shows(win.getByTestId('listen-dialog'), 'visible', 10_000);
  const heard = await poll(
    async () => ({
      light: await attribute(win, 'listen-dialog-light', 'data-open'),
      problem: await textOf(win, 'listen-problem'),
    }),
    (now) => now.light === 'true' || now.problem !== '',
    10_000,
  );
  const bandLight = await attribute(win, 'lessons-band-light', 'data-open');
  const open = heard.light === 'true';
  if (!open) {
    // ⛔ No input on any device: the refusal asked for here, and said — excused by this check.
    const refused = newestBridge(ears, 'listen_open');
    if (refused !== null && heard.problem !== '') excused.add(refused);
  }
  check(
    '@listen.input: the Listen dialog opens the real input, its privacy light lit in the dialog and the band — or, with no input on any device, the refusal said',
    offered && dialog && (open ? bandLight === 'true' : heard.problem !== ''),
    open ? 'the input open, both lights lit' : `no input heard: "${heard.problem}"`,
  );
  await win.screenshot({ path: shot('13-listen-dialog'), style: NO_CURSOR });
  // ⛔ Drawn where a producer sees it: its ✕ within the pointer's reach, nothing over it. ▶ Run 1
  // (2026-11-04): the centre column's header lay over its ✕ — the dialog is mounted inside the
  // Lessons region, whose wipe's mask makes it a stacking context (an app finding, not the probe's).
  const close = win.getByTestId('listen-close');
  const reach = await pressable(close);
  check(
    '@listen.input: the Listen dialog is drawn over the whole window, its ✕ within the pointer’s reach',
    dialog && reach.ok,
    reach.why,
  );
  if (reach.ok) await close.click();
  else {
    // ⚠ So the section goes on: Esc, the dialog's own key, as a producer who cannot see it might.
    await win.keyboard.press('Escape');
  }
  const closed = await shows(win.getByTestId('listen-dialog'), 'hidden', 5000);
  const dark = await poll(
    async () => ({
      bar: await attribute(win, 'lesson-listen-light', 'data-open'),
      band: await attribute(win, 'lessons-band-light', 'data-open'),
    }),
    (now) => now.bar !== 'true' && now.band !== 'true',
    5000,
  );
  check(
    '@listen.lesson: closing it closes the input — the privacy light goes dark',
    closed && dark.bar !== 'true' && dark.band !== 'true',
    JSON.stringify(dark),
  );
  if (switchWas !== 'true') await win.getByTestId('lesson-listen-switch').click();
  const soundsAfter = audioFilesUnder(DATA).filter((file) => !soundsBefore.has(file.path));
  const listenJson = join(DATA, 'listen.json');
  let numbers = 'no listen.json yet';
  if (existsSync(listenJson)) {
    try {
      JSON.parse(readFileSync(listenJson, 'utf8'));
      numbers = 'listen.json is JSON';
    } catch {
      numbers = 'listen.json is not JSON';
    }
  }
  check(
    '⛔ listening wrote no sound anywhere in the data folder',
    soundsAfter.length === 0 && numbers !== 'listen.json is not JSON',
    soundsAfter.length > 0 ? soundsAfter.map((file) => file.path).join(', ') : numbers,
  );
}

/** ⛔ A classic opened as a project; its melody stays in Wavelyne, its chords may leave. */
async function classics(win, ears) {
  await win.getByTestId('lessons-tab-classics').click();
  await shows(win.getByTestId('picker-classics'), 'visible', 10_000);
  const list = await askBridge(win, 'classics_list');
  const classic = (list ?? []).find(
    (each) => each.parts?.includes('melody') && each.parts?.includes('chords'),
  );
  if (classic === undefined) {
    check(
      '@classics.play: a classic with a melody and chords to open',
      false,
      `${list?.length} listed`,
    );
    return;
  }
  const before = new Set((await projectNow(win)).ids);
  const errorsBefore = ears.errors.length;
  const open = win.getByTestId(`picker-project-${classic.id}`);
  await open.scrollIntoViewIfNeeded().catch(() => {});
  await open.click();
  const landed = await poll(
    async () => {
      const { arrangement } = await invoke(win, 'arrangement_state');
      return arrangement.tracks.filter((row) => !before.has(row.id));
    },
    (rows) => rows.length >= 2,
    20_000,
  );
  const named = (part) =>
    landed.find((row) => row.name.toLowerCase() === part) ??
    landed.find((row) => row.name.toLowerCase().includes(part)) ??
    null;
  const melody = named('melody');
  const chords = named('chords');
  const noLesson = (await win.getByTestId('lessons-band').count()) === 0;
  // ⛔ And the page took the answer: run 2 (2026-11-04) threw as it did — `classic_load` answers
  // `{ loaded, match, tracks, asLesson }`, handed whole to the song store as its `loaded`.
  await pause(500);
  const thrown = ears.errors.slice(errorsBefore);
  check(
    `@classics.play: “${classic.title}” opened as a project — its parts land as tracks, no lesson opened, nothing thrown`,
    melody !== null && chords !== null && noLesson && thrown.length === 0,
    thrown.length > 0
      ? `${landed.map((row) => row.name).join(', ')}; thrown: ${thrown[0].slice(0, 160)}`
      : landed.map((row) => row.name).join(', '),
  );
  await win.screenshot({ path: shot('14-classic-as-project'), style: NO_CURSOR });
  if (melody === null || chords === null) return;

  const melodyDrag = await dragPlan(win, ears, melody.id);
  check(
    '@classics.locked: the melody’s drag out of Wavelyne is refused, the refusal naming the classic',
    melodyDrag.state === 'failed' && /classic/i.test(melodyDrag.reason ?? ''),
    `${melodyDrag.state}: ${melodyDrag.reason ?? ''}`,
  );
  const chordsDrag = await dragPlan(win, ears, chords.id);
  check(
    '… and the chords’ drag is made ready to leave (the physical drag is the owner’s eye)',
    chordsDrag.state === 'ready',
    `${chordsDrag.state}${chordsDrag.reason ? `: ${chordsDrag.reason}` : ''}`,
  );
}

/**
 * ⛔ **What a press on a track's drag handle would carry out**, through the drag's own planning
 * (`drag_prepare` → `drag_status`, `state/dragout.ts`' order) — and let go of (`drag_cancel`)
 * before any drag starts. Answers `{ state, reason }`, the state `drag_status`'s own: `ready`,
 * `failed` (with its reason), or `idle`. ⚠ A prepare refused outright is `failed` with that
 * refusal, and its call excused: it was asked for.
 */
async function dragPlan(win, ears, track) {
  const from = ears.asked.length;
  const refused = await invoke(win, 'drag_prepare', {
    tracks: [track],
    whole: false,
    format: 'midi',
  }).then(
    () => null,
    (error) => message(error),
  );
  if (refused !== null) {
    const call = await answerSince(ears, from, 'drag_prepare', 5000);
    if (call !== null && !call.ok) excused.add(call);
    return { state: 'failed', reason: refused };
  }
  const status = await poll(
    () => invoke(win, 'drag_status'),
    (now) => now.state === 'ready' || now.state === 'failed' || now.state === 'idle',
    30_000,
  );
  await invoke(win, 'drag_cancel');
  return { state: status.state, reason: status.reason };
}

// ── (4) The Final check (TASK-417–420) ─────────────────────────────────────

/**
 * ⛔ Every field of `ExportSettings`, the page's own defaults (`state/preferences.ts`): Rust reads
 * the stored `export` object whole or not at all (`prefs::export_settings_in`, no field defaulted).
 */
const EXPORT_DEFAULTS = {
  format: 'wav',
  sampleRate: 48_000,
  depth: 24,
  dither: false,
  writes: { master: true, stems: true, midi: true },
  stemPattern: '{project} - {track}',
  folder: '',
  normalise: false,
  tailSeconds: 2,
};

/** The `export` object as the preferences file holds it, or `null`. */
async function storedExport(win) {
  const text = await invoke(win, 'preferences_read');
  try {
    return JSON.parse(text ?? '{}')?.export ?? null;
  } catch {
    return null;
  }
}

/**
 * ⛔ **The short song, and Settings ▸ Export's folder set** — answers `{ song, exportsReady }`:
 * the song's track ids, and whether *Export the masters* will find the folder with no dialog.
 */
async function shortSong(win) {
  // A short song, in a project of its own.
  await fromMenu(win, 'file', 'menu-new');
  await pause(1000);
  const song = await buildSong(win);
  const built = (await invoke(win, 'arrangement_state')).arrangement;
  check(
    'the short song is built: Keys, Bass and Kick over a verse and a chorus at 120 BPM',
    SONG_TRACKS.every((track) => built.tracks.some((row) => row.id === song[track.key])) &&
      built.markers.length === SECTIONS.length,
    `${built.tracks.length} tracks, ${built.markers.length} markers`,
  );

  // ⛔ Settings ▸ Export's folder: the masters then ask no dialog. ⚠ Since Gemini's review, S-8
  // (2026-12-04), only the operating system's own picker sets it (`export_folder_choose`), and no
  // page can: a dialog CDP cannot answer. So the probe writes it where that picker's writer does,
  // the scratch profile's preferences (`prefs::set_export_folder`'s shape); a page's later write
  // keeps it (`window::merge_preferences`).
  const prefsFile = join(DATA, 'preferences.json');
  const prefs = existsSync(prefsFile) ? JSON.parse(readFileSync(prefsFile, 'utf8')) : {};
  prefs.export = { ...(prefs.export ?? {}), folder: EXPORTS };
  writeFileSync(prefsFile, JSON.stringify(prefs, null, 2), 'utf8');
  const stored = await poll(
    () => storedExport(win),
    (value) => value?.folder === EXPORTS,
    5000,
  );
  const missing = Object.keys(EXPORT_DEFAULTS).filter((key) => !(key in (stored ?? {})));
  // ⛔ Run 1 (2026-11-04): only `folder` was stored on a fresh profile — the page writes the parts
  // that moved — and Rust read the defaults, so *Export the masters* opened the folder picker.
  // ⛔ Fixed in Rust (425.5b, `ExportSettings` reads a part not written as its default): the page
  // still stores what moved, and the masters below are made from this folder with NO rewrite of
  // the object here — so they prove Rust reads it.
  check(
    'Settings ▸ Export’s folder set to <out>/exports, as the picker’s writer stores it (the folder alone)',
    stored?.folder === EXPORTS,
    `${String(stored?.folder)}${missing.length > 0 ? ` — the rest (${missing.join(', ')}) read by Rust as its defaults` : ''}`,
  );
  const exportsReady = stored?.folder === EXPORTS;
  return { song, exportsReady };
}

/**
 * ⛔ Waits for the Final check to be free (*Export the masters* enabled again once a job ends):
 * every key of the window is disabled while one runs. Answers whether it is.
 */
const finalCheckFree = async (fc, timeout) =>
  poll(
    () =>
      fc
        .getByTestId('finalcheck-mix-it')
        .isEnabled()
        .catch(() => false),
    (free) => free,
    timeout,
  );

async function finalCheck(win, ears, { song, exportsReady }) {
  // ⛔ Mod+9 opens it as a window of its own.
  await unfocus(win);
  await win.keyboard.press('Control+9');
  const lit = await poll(
    () => attribute(win, 'panel-button-finalcheck', 'aria-pressed'),
    (on) => on === 'true',
    15_000,
  );
  const made = await poll(
    () => windowOf(win, 'finalcheck'),
    (each) => each !== null,
    15_000,
  );
  const docked = await win.getByTestId('region-finalcheck').count();
  check(
    '@master.destinations: Mod+9 opens the Final check as a window of its own, its key lit',
    lit === 'true' && made !== null && docked === 0,
    `key ${lit}, window ${made !== null}, docked copies ${docked}`,
  );
  if (made === null) return;
  const fc = made.page;
  hearEverywhere(win, ears);
  const scripts = await poll(
    async () => finalCheckChunks(await scriptsIn(win.context().pages())),
    (found) => found.length > 0,
    15_000,
  );
  check('its chunk loads when it is first shown', scripts.length > 0, scripts.join(', '));
  await shows(fc.getByTestId('finalcheck-destinations'), 'visible', 20_000);

  section = '(4) the Final check: the destinations';
  // ⛔ The destinations: every row of the platform table that makes a master.
  const table = JSON.parse(readFileSync(join(ROOT, 'data', 'loudness-targets.json'), 'utf8'));
  const rows = table.targets.filter((row) => row.master !== null && row.master !== undefined);
  const absent = [];
  for (const row of rows) {
    if ((await fc.getByTestId(`finalcheck-destination-${row.id}`).count()) === 0) {
      absent.push(row.id);
    }
  }
  check(
    `the destinations listed: all ${rows.length} rows of the platform table that make a master`,
    absent.length === 0,
    absent.length > 0 ? `missing ${absent.join(', ')}` : rows.map((row) => row.id).join(', '),
  );
  for (const row of rows) {
    const toggle = fc.getByTestId(`finalcheck-destination-${row.id}`);
    const on = (await toggle.getAttribute('aria-checked').catch(() => null)) === 'true';
    if (on !== TICKED.includes(row.id)) await toggle.click();
  }
  const remembered = await poll(
    async () => (await invoke(fc, 'finalcheck_open')).state.destinations,
    (ids) => JSON.stringify(ids) === JSON.stringify(TICKED),
    5000,
  );
  check(
    'Spotify and CD ticked, and remembered on this machine',
    JSON.stringify(remembered) === JSON.stringify(TICKED),
    JSON.stringify(remembered),
  );
  await fc.screenshot({ path: shot('20-final-check'), style: NO_CURSOR });

  section = '(4) the Final check: the masters';
  // ⛔ The masters, with no dialog: only once the folder is known to be set.
  let masters = null;
  if (exportsReady) {
    const from = ears.asked.length;
    await fc.getByTestId('finalcheck-export-masters').click();
    const call = await answerSince(ears, from, 'finalcheck_masters', RENDER_MS);
    masters = answerOf(call);
    if (!(await finalCheckFree(fc, 30_000))) {
      check('the Final check is free again once the masters are made', false, 'still busy');
      return;
    }
    check(
      '@master.destinations: Export the masters makes one per ticked destination, no dialog asked',
      masters !== null &&
        TICKED.every((id) => masters.masters.some((master) => master.id === id)) &&
        resolve(masters.folder).startsWith(EXPORTS + sep),
      masters === null ? (call?.body ?? 'no answer').slice(0, 160) : masters.folder,
    );
  } else {
    check(
      '@master.destinations: the masters (not pressed: the export folder is not one Rust reads, and its picker would block)',
      false,
    );
  }
  for (const master of masters?.masters ?? []) readBack(master);
  await fc.screenshot({ path: shot('21-masters'), style: NO_CURSOR });

  section = '(4) the Final check: the speakers';
  // ⛔ The Speakers tab: every master's phone and car checks, and *hear it as*.
  await fc.getByTestId('finalcheck-tab-speakers').click();
  await shows(fc.getByTestId('finalcheck-speakers'), 'visible', 10_000);
  const verdicts = [];
  for (const id of TICKED) {
    for (const speaker of ['phone', 'car']) {
      verdicts.push(
        `${id}/${speaker}=${await attribute(fc, `finalcheck-${speaker}-${id}`, 'data-verdict')}`,
      );
    }
  }
  check(
    '@master.checks: every master checked as a phone and a car would play it',
    masters !== null && verdicts.every((each) => /=(pass|fail)$/.test(each)),
    verdicts.join(' '),
  );
  const missed = [];
  for (const speaker of SPEAKERS) {
    await fc.getByTestId(`finalcheck-speaker-${speaker}`).click();
    const heard = await poll(
      async () => (await invoke(fc, 'finalcheck_open')).hearAs,
      (view) => view.speaker === speaker && view.flat === false,
      5000,
    );
    if (heard.speaker !== speaker || heard.flat !== false) {
      missed.push(`${speaker}→${JSON.stringify(heard)}`);
    }
  }
  const flat = fc.getByTestId('finalcheck-speaker-flat');
  await flat.click();
  const abOn = await poll(
    async () => (await invoke(fc, 'finalcheck_open')).hearAs,
    (view) => view.flat === true,
    5000,
  );
  await flat.click();
  const abOff = await poll(
    async () => (await invoke(fc, 'finalcheck_open')).hearAs,
    (view) => view.flat === false,
    5000,
  );
  check(
    '@master.hear-as: hear it as — every speaker taken by the monitor, and Flat the A/B both ways',
    missed.length === 0 &&
      abOn.flat === true &&
      abOff.flat === false &&
      abOff.speaker === 'earbuds',
    missed.length > 0
      ? missed.join(' | ')
      : `A ${JSON.stringify(abOn)}, B ${JSON.stringify(abOff)}`,
  );
  // Left flat, as each launch starts.
  await flat.click();
  await fc.screenshot({ path: shot('22-speakers'), style: NO_CURSOR });

  section = '(4) the Final check: the staircase';
  // ⛔ The Staircase over the verse and the chorus.
  await fc.getByTestId('finalcheck-tab-staircase').click();
  await shows(fc.getByTestId('finalcheck-measure'), 'visible', 10_000);
  await finalCheckFree(fc, RENDER_MS);
  const stairFrom = ears.asked.length;
  await fc.getByTestId('finalcheck-measure').click();
  const stairs = answerOf(await answerSince(ears, stairFrom, 'finalcheck_staircase', RENDER_MS));
  const kinds = (stairs?.sections ?? []).map((each) => each.kind);
  const verse = stairs?.sections.find((each) => each.kind === 'verse');
  const chorus = stairs?.sections.find((each) => each.kind === 'chorus');
  const drawnRows = await fc.locator('[data-testid^="finalcheck-section-"]').count();
  check(
    '@master.staircase: the Staircase measures each marked section — the verse, then the chorus standing above it',
    verse?.measuredLufs != null &&
      chorus?.measuredLufs != null &&
      chorus.measuredLufs > verse.measuredLufs &&
      chorus.lift !== null &&
      drawnRows >= 2,
    `${kinds.join(', ')}: ${fixed(verse?.measuredLufs)} → ${fixed(chorus?.measuredLufs)} LUFS, lift ${JSON.stringify(chorus?.lift ?? null)}`,
  );
  // ⛔ TASK-679I: the chart is painted in the fleet's pen: the song's line lit over a fill of light,
  // read off the canvas itself (lit pixels in its lower half, the light's).
  const painted = await fc
    .getByTestId('finalcheck-staircase-chart')
    .evaluate((canvas) => {
      const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
      let lit = 0;
      for (let at = (data.length >> 1) + 3; at < data.length; at += 16) if (data[at] > 0) lit += 1;
      return lit;
    })
    .catch(() => -1);
  check(
    "@master.staircase: its chart is painted in the fleet's pen (the line lit over a fill of light)",
    painted > 200,
    `${painted} lit samples in the chart's lower half`,
  );
  await fc.screenshot({ path: shot('23-staircase'), style: NO_CURSOR });

  section = '(4) the Final check: the Spec Gate';
  // ⛔ The Spec Gate on the last master, read from disk with no dialog.
  if (masters !== null) {
    const last = masters.masters.at(-1);
    await fc.getByTestId('finalcheck-tab-specgate').click();
    await shows(fc.getByTestId('finalcheck-specgate'), 'visible', 10_000);
    await fc
      .getByTestId('finalcheck-target')
      .selectOption(last.id)
      .catch(() => {});
    await finalCheckFree(fc, RENDER_MS);
    const specFrom = ears.asked.length;
    await fc.getByTestId(`finalcheck-check-master-${last.id}`).click();
    const specCall = await answerSince(ears, specFrom, 'finalcheck_spec_check', RENDER_MS);
    const report = answerOf(specCall);
    let asked = null;
    try {
      asked = JSON.parse(specCall?.sent ?? '{}').source ?? null;
    } catch {
      asked = null;
    }
    const ours = existsSync(last.file)
      ? integratedLoudness(readWav(readFileSync(last.file)))
      : null;
    const shown = await shows(fc.getByTestId('finalcheck-verdict'), 'visible', 10_000);
    check(
      `@master.spec-gate: the Spec Gate reads the ${last.name} master from disk (SpecSource::Master, no dialog) and agrees with this probe's meter`,
      report !== null &&
        asked?.from === 'master' &&
        asked?.id === last.id &&
        ours !== null &&
        Math.abs(report.measurement.integratedLufs - ours) <= METERS_AGREE_LU &&
        report.measurement.truePeakDbtp <= last.ceilingDbtp + 0.01 &&
        shown,
      report === null
        ? (specCall?.body ?? 'no answer').slice(0, 160)
        : `${fixed(report.measurement.integratedLufs)} LUFS (ours ${fixed(ours)}), ${fixed(report.measurement.truePeakDbtp)} dBTP, against ${report.target.id}: ${report.passed ? 'passed' : 'failed'}`,
    );
    await fc.screenshot({ path: shot('24-spec-gate'), style: NO_CURSOR });
  } else {
    check('@master.spec-gate: the Spec Gate on a master (none was made to check)', false);
  }

  section = '(4) the Final check: Mix it for me';
  // ⛔ Mix it for me, and one Undo puts it all back.
  const trackIds = Object.values(song);
  await finalCheckFree(fc, RENDER_MS);
  const mixBefore = await mixNow(win, trackIds);
  const mixFrom = ears.asked.length;
  await fc.getByTestId('finalcheck-mix-it').click();
  const mixCall = await answerSince(ears, mixFrom, 'finalcheck_mix_it', RENDER_MS);
  const mix = answerOf(mixCall);
  const mixed = await poll(
    () => mixNow(win, trackIds),
    (now) => JSON.stringify(now.state) !== JSON.stringify(mixBefore.state),
    10_000,
  );
  check(
    '@mixer.mix-it: Mix it for me lands the mix on the first ticked destination, and moves it',
    mix !== null &&
      mix.lands === true &&
      mix.destination === TICKED[0] &&
      JSON.stringify(mixed.state) !== JSON.stringify(mixBefore.state),
    mix === null
      ? (mixCall?.body ?? 'no answer').slice(0, 160)
      : `${fixed(mix.integratedLufs)} LUFS against ${fixed(mix.targetLufs)}, ${fixed(mix.truePeakDbtp)} dBTP, ${mix.cards} cards; undo ${mixed.undo}`,
  );
  await fc.screenshot({ path: shot('25-mix-it'), style: NO_CURSOR });
  await undo(win);
  const putBack = await poll(
    () => mixNow(win, trackIds),
    (now) => JSON.stringify(now.state) === JSON.stringify(mixBefore.state),
    10_000,
  );
  check(
    '… and one Undo puts every fader and card back',
    JSON.stringify(putBack.state) === JSON.stringify(mixBefore.state),
    JSON.stringify(putBack.state) === JSON.stringify(mixBefore.state)
      ? `undo now ${putBack.undo}`
      : 'the mix differs from before it',
  );

  section = '(4) the Final check: its window closed';
  // Its window hidden by its ✕, as a producer leaves it.
  await fc
    .getByTestId('panel-close')
    .click()
    .catch(() => {});
  await poll(
    () => attribute(win, 'panel-button-finalcheck', 'aria-pressed'),
    (on) => on !== 'true',
    5000,
  );
}

/**
 * ⛔ **A master read back from disk by a second meter**: the WAV's own header against its
 * destination's format, its integrated loudness within the row's tolerance and agreeing with the
 * application's own reading, its sample peak and the application's true peak under the ceiling.
 */
function readBack(master) {
  let wav = null;
  let why = '';
  const inside = resolve(master.file).startsWith(EXPORTS + sep);
  try {
    wav = readWav(readFileSync(master.file));
  } catch (error) {
    why = message(error);
  }
  const lufs = wav === null ? null : integratedLoudness(wav);
  const peak = wav === null ? null : samplePeakDb(wav);
  const formatOk =
    wav !== null &&
    wav.sampleRate === master.format.sampleRate &&
    wav.bits === master.format.depth &&
    wav.format === 'pcm';
  const onTarget = lufs !== null && Math.abs(lufs - master.targetLufs) <= master.toleranceLu;
  const agrees = lufs !== null && Math.abs(lufs - master.integratedLufs) <= METERS_AGREE_LU;
  const under =
    peak !== null &&
    peak <= master.ceilingDbtp + 0.01 &&
    master.truePeakDbtp <= master.ceilingDbtp + 0.01;
  check(
    `@master.destinations: the ${master.name} master on disk — its format, its loudness within ${master.toleranceLu} LU of ${master.targetLufs} LUFS, under ${master.ceilingDbtp} dBTP`,
    inside && formatOk && onTarget && agrees && under && master.meets === true,
    wav === null
      ? `${master.file}: ${why}`
      : `${wav.sampleRate} Hz ${wav.bits}-bit, ${fixed(secondsOf(wav), 1)} s; read ${fixed(lufs)} LUFS (the app ${fixed(master.integratedLufs)}), sample peak ${fixed(peak)} dBFS, true peak ${fixed(master.truePeakDbtp)} dBTP`,
  );
}

/** ⛔ The mix as one Undo must put it back: every strip, every card's every control. */
async function mixNow(win, tracks) {
  const seam = await invoke(win, 'mixer_state');
  const strips = (seam.mixer?.strips ?? []).map((strip) => ({
    id: strip.id,
    gainDb: strip.gainDb,
    pan: strip.pan,
    fx: strip.fx ?? null,
    mute: strip.mute,
  }));
  const racks = {};
  for (const track of tracks) {
    const rack = await invoke(win, 'device_rack', { track });
    racks[track] = [];
    for (const card of rack.cards) {
      const panel = await invoke(win, 'device_panel', { track, device: card.id }).catch(() => null);
      racks[track].push({
        id: card.id,
        enabled: card.enabled,
        params: (panel?.params ?? []).map((param) => [param.id, param.value]),
      });
    }
  }
  return { state: { strips, racks }, undo: seam.summary?.undoLabelKey ?? null };
}

// ── (5) The studio (TASK-411–416, 420, 423) ────────────────────────────────

/**
 * ⛔ **The Editor's window on `track`'s rack**: the track selected in the arrangement, the
 * window opened by its key, its Rack tab. Answers the window's page once `card` is on it — the
 * rack following the selection across windows — or `null`.
 */
async function editorRack(win, track, card, ears) {
  await selectTrack(win, track);
  await openPanel(win, 'editor');
  const editor = await poll(
    () => windowOf(win, 'editor'),
    (each) => each !== null,
    15_000,
  );
  if (editor === null) return null;
  hearEverywhere(win, ears);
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

/** What a shown face drew: every path and point in its panel, as one string — or `null`. */
const faceOf = (page, testId) =>
  page.evaluate((id) => {
    const panel = globalThis.document.querySelector(`[data-testid="${id}"]`);
    if (panel === null) return null;
    return [...panel.querySelectorAll('path, polyline, polygon, circle, line')]
      .map((element) =>
        ['d', 'points', 'cx', 'cy', 'x1', 'y1', 'x2', 'y2']
          .map((name) => element.getAttribute(name) ?? '')
          .join(','),
      )
      .join('|');
  }, testId);

/** A device's every control's value, from its own panel's answer. */
async function paramsOf(win, track, device) {
  const panel = await invoke(win, 'device_panel', { track, device });
  return (panel?.params ?? []).map((param) => `${param.id}=${param.value}`).join(' ');
}

async function studio(win, song, ears) {
  if (song === null) {
    check('(5) the studio: the short song to work on', false, 'section (4) built none');
    return;
  }
  // ⛔ The devices, through the device command, as the browser's Add does.
  const eq = await addDevice(win, song.keys, 'eq', 'Wavelyne EQ');
  const doubler = await addDevice(win, song.keys, 'doubler', 'Wavelyne Doubler');
  const ducker = await addDevice(win, song.bass, 'ducker', 'Wavelyne Ducker');
  check(
    '@devices.doubler: the Wavelyne Doubler goes on the Keys through the device command, its card on the rack',
    doubler !== null,
  );
  check(
    '@devices.ducker: the Wavelyne Ducker goes on the Bass, its card taking a side-chain key',
    ducker !== null && ducker.sidechain === true,
    JSON.stringify(ducker && { name: ducker.name, sidechain: ducker.sidechain }),
  );
  if (eq === null) {
    check('the Wavelyne EQ on the Keys', false);
    return;
  }

  section = '(5) the studio: the EQ’s face';
  // ⛔ The EQ's live face, polled while the song plays.
  const rack = await editorRack(win, song.keys, eq.id, ears);
  check(
    'the Editor’s window shows the Keys’ rack, following the track selected in the arrangement',
    rack !== null,
  );
  if (rack === null) return;
  const opened = await openCard(rack, eq.id);
  let polled = 0;
  const count = (request) => {
    if (/\/faces\?/.test(request.url())) polled += 1;
  };
  rack.on('request', count);
  const play = win.getByTestId('transport-play');
  if ((await play.getAttribute('aria-pressed')) !== 'true') await play.click();
  await pause(1500);
  const snapshots = [];
  for (let reading = 0; reading < 10; reading += 1) {
    snapshots.push(await faceOf(rack, 'device-panel-eq'));
    await pause(300);
  }
  rack.off('request', count);
  const moved = faceMoved(snapshots);
  check(
    '@devices.live-faces: the EQ’s face draws the sound moving through it while the song plays, polled from the engine',
    opened && moved.ok && polled > 0,
    `${moved.why}; ${polled} face polls`,
  );
  await rack.screenshot({ path: shot('30-eq-face'), style: NO_CURSOR });
  await win
    .getByTestId('transport-stop')
    .click()
    .catch(() => {});

  section = '(5) the studio: Suggest';
  // ⛔ Suggest on the EQ, Apply, and one Undo.
  const ask = rack.getByTestId('device-suggest-eq-ask');
  const offered = await shows(ask, 'visible', 10_000);
  if (offered) await ask.click();
  const body = rack.getByTestId('device-suggest-eq-body');
  const refusal = rack.getByTestId('device-suggest-eq-refusal');
  await poll(
    async () => (await body.count()) + (await refusal.count()),
    (n) => n > 0,
    RENDER_MS,
  );
  const changes = await rack.locator('[data-testid^="device-suggest-eq-change-"]').count();
  check(
    '@mixer.suggest: Suggest on the EQ hears the Keys and suggests, each move in the device’s words',
    offered && (await body.count()) > 0 && changes > 0,
    (await refusal.count()) > 0
      ? `refused: ${await textOf(rack, 'device-suggest-eq-refusal')}`
      : `${changes} move(s); role ${await textOf(rack, 'device-suggest-eq-role')}`,
  );
  if (changes > 0) {
    const beforeApply = await paramsOf(win, song.keys, eq.id);
    await rack.getByTestId('device-suggest-eq-apply').click();
    const applied = await poll(
      () => paramsOf(win, song.keys, eq.id),
      (now) => now !== beforeApply,
      10_000,
    );
    const label = (await invoke(win, 'arrangement_state')).summary.undoLabelKey;
    await undo(win);
    const takenBack = await poll(
      () => paramsOf(win, song.keys, eq.id),
      (now) => now === beforeApply,
      5000,
    );
    check(
      '… Apply sets the EQ, and one Undo takes the whole suggestion back',
      applied !== beforeApply && takenBack === beforeApply,
      `undo was ${label}`,
    );
  }

  section = '(5) the studio: the Ducker’s key';
  // ⛔ The Ducker's key, picked on its card as a producer picks it.
  const bassRack = await editorRack(win, song.bass, ducker?.id ?? 'none', ears);
  const picker = bassRack?.getByTestId(`device-sidechain-${ducker?.id}`);
  const pickable = picker !== undefined && (await shows(picker, 'visible', 10_000));
  if (pickable) await picker.selectOption(song.kick);
  const keyed = await poll(
    () => invoke(win, 'device_rack', { track: song.bass }),
    (view) => view.keyFrom === song.kick,
    5000,
  );
  check(
    '@devices.ducker: its key picked on the card’s Sidechain from — the Kick ducks the Bass',
    pickable && keyed.keyFrom === song.kick,
    `keyFrom ${keyed.keyFrom ?? 'none'}`,
  );
  await bassRack
    ?.getByTestId('panel-close')
    .click()
    .catch(() => {});

  section = '(5) the studio: the strip';
  await stripKnobs(win, song, ears);
}

/** ⛔ The strip's Granular and compressor in the Mixer's window, one undo each (TASK-423). */
async function stripKnobs(win, song, ears) {
  await openPanel(win, 'mixer');
  const mixer = await poll(
    () => windowOf(win, 'mixer'),
    (each) => each !== null,
    15_000,
  );
  const strip = await stripOf(win, song.keys);
  if (mixer === null || strip === null) {
    check('@mixer.strip-knobs: the Mixer’s window and the Keys’ strip', false);
    return;
  }
  hearEverywhere(win, ears);
  const page = mixer.page;
  const grid = page.getByTestId(`strip-fx-${strip.id}`);
  let unfolded = false;
  if (!(await shows(grid, 'visible', 3000))) {
    await page.getByTestId('mixer-knobs').click();
    unfolded = true;
  }
  await shows(grid, 'visible', 5000);
  const fxOf = async () => (await stripOf(win, song.keys))?.fx ?? null;
  const at = (await fxOf())?.granular ?? 0;
  await page.getByTestId(`strip-granular-${strip.id}`).focus();
  await page.keyboard.press('PageUp');
  const turned = await poll(fxOf, (fx) => (fx?.granular ?? 0) > at, 5000);
  await pause(800);
  await page.getByTestId(`strip-compressorOn-${strip.id}`).click();
  const on = await poll(fxOf, (fx) => (fx?.compressorOn ?? 0) >= 0.5, 5000);
  check(
    '@mixer.strip-knobs: the strip’s Granular turns and its compressor switches on, from the Mixer’s window',
    (turned?.granular ?? 0) > at && (on?.compressorOn ?? 0) >= 0.5,
    `granular ${at} → ${turned?.granular}, compressor ${on?.compressorOn}`,
  );
  await page.screenshot({ path: shot('31-strip-knobs'), style: NO_CURSOR });
  await undo(win);
  const first = await poll(fxOf, (fx) => (fx?.compressorOn ?? 0) < 0.5, 5000);
  await undo(win);
  const second = await poll(fxOf, (fx) => (fx?.granular ?? 0) === at, 5000);
  check(
    '… one Undo each: the first takes back the compressor alone, the second the Granular',
    (first?.compressorOn ?? 1) < 0.5 &&
      first?.granular === turned?.granular &&
      (second?.granular ?? -1) === at,
    `after one: compressor ${first?.compressorOn}, granular ${first?.granular}; after two: granular ${second?.granular}`,
  );
  if (unfolded) await page.getByTestId('mixer-knobs').click();
}

// ── (6) Pitch and stretch (TASK-412, 413) ──────────────────────────────────

/** The pitch of a file at each moment, `null` where it reads none. */
const pitchesOf = (wav, moments) => moments.map((at) => pitchAt(wav, at)?.hz ?? null);
/** The median of the ratios two readings make, where both read a pitch. */
function medianRatio(over, under) {
  const ratios = over
    .map((hz, at) => (hz !== null && under[at] !== null ? hz / under[at] : null))
    .filter((ratio) => ratio !== null)
    .sort((a, b) => a - b);
  return ratios.length === 0 ? null : ratios[Math.floor(ratios.length / 2)];
}

async function pitchAndStretch(win) {
  // ⛔ One A4 on the grand, its own track: a pitch a meter can follow.
  const tone = await addTrack(win, {
    name: 'Tone',
    devices: ['factory.grandpiano'],
    notes: [[0, Math.round(1.5 * BAR), 69, 100]],
    length: 2 * BAR,
  });
  const before = new Set((await allClips(win)).map((clip) => clip.id));
  const rendersBefore = new Set(wavsIn(RENDERS).map((file) => file.path));
  await revealTrack(win, tone);
  const menu = await openClipMenu(win, tone, 'clip-menu-convert');
  check('the Tone clip’s own menu offers Convert to audio', menu);
  if (menu) await win.getByTestId('clip-menu-convert').click();
  else {
    // ⚠ The page's own command, so pitch and stretch can still be driven; the line above failed.
    const clip = (await allClips(win)).find((each) => each.trackId === tone);
    if (clip !== undefined) await invoke(win, 'clip_to_audio', { clip: clip.id, onto: null });
  }
  const made = await poll(
    async () =>
      (await allClips(win)).filter((clip) => clip.content === 'audio' && !before.has(clip.id)),
    (found) => found.length > 0,
    120_000,
  );
  const audio = made[0] ?? null;
  check(
    'an audio clip placed with no dialog: the Tone converted to audio beside itself',
    audio !== null,
    audio === null ? 'none landed' : `${audio.name} on ${audio.trackId}`,
  );
  if (audio === null) {
    check('@audioedit.pitch-move and @audioedit.stretch: SKIPPED — no audio clip to move', false);
    return;
  }
  const view = await invoke(win, 'audio_editor_view', { clip: audio.id });
  const sourceFile = newestWav(RENDERS, rendersBefore);
  let source = null;
  try {
    source = sourceFile === null ? null : readWav(readFileSync(sourceFile.path));
  } catch (error) {
    console.log(`  ⚠ the converted file did not read: ${message(error)}`);
  }
  const moments = [0.3, 0.6, 0.9, 1.2];
  const heardSource = source === null ? [] : pitchesOf(source, moments);

  // ⛔ A tone moved up an octave, as *Move pitch* sends it: the whole clip, +12 semitones.
  const renditionsBefore = new Set(wavsIn(RENDITIONS).map((file) => file.path));
  const moved = await invoke(win, 'audio_pitch_move', {
    clip: audio.id,
    fromTick: 0,
    toTick: view.lengthTicks,
    semitones: 12,
    cents: 0,
  }).then(
    () => null,
    (error) => message(error),
  );
  const movedView = await invoke(win, 'audio_editor_view', { clip: audio.id });
  const movedFile = newestWav(RENDITIONS, renditionsBefore);
  let rendition = null;
  try {
    rendition = movedFile === null ? null : readWav(readFileSync(movedFile.path));
  } catch (error) {
    console.log(`  ⚠ the rendition did not read: ${message(error)}`);
  }
  const heardMoved = rendition === null ? [] : pitchesOf(rendition, moments);
  const octave = medianRatio(heardMoved, heardSource);
  check(
    '@audioedit.pitch-move: a span moved +12 semitones is one move on the clip, and its rendition sounds an octave up',
    moved === null &&
      movedView.pitchMoves.length === 1 &&
      movedView.pitchMoves[0].semitones === 12 &&
      octave !== null &&
      Math.abs(octave - 2) <= 0.06,
    moved ??
      `the source ${heardSource.map((hz) => fixed(hz, 1)).join('/')} Hz → ${heardMoved.map((hz) => fixed(hz, 1)).join('/')} Hz (×${fixed(octave, 3)})`,
  );
  await undo(win);
  const undone = await poll(
    () => invoke(win, 'audio_editor_view', { clip: audio.id }),
    (now) => now.pitchMoves.length === 0,
    5000,
  );
  check('… and one Undo takes the move back', undone.pitchMoves.length === 0);

  // ⛔ A stretch that keeps the pitch: the material called more bars than it lasts, then *Stretch*
  // — twice its marks' bars, or (no marks yet, `warpBars` 0) about 1.6 times its own length.
  const secondsPerBar = (60 / BPM) * 4;
  const bars =
    view.warpBars > 0
      ? view.warpBars * 2
      : Math.max(1, Math.round(((source === null ? 4 : secondsOf(source)) * 1.6) / secondsPerBar));
  await invoke(win, 'audio_editor_edit', { edit: { do: 'warpBars', clip: audio.id, bars } });
  await invoke(win, 'audio_editor_edit', {
    edit: { do: 'stretch', clip: audio.id, mode: 'stretch' },
  });
  const stretchBefore = new Set(wavsIn(RENDITIONS).map((file) => file.path));
  const rendered = await invoke(win, 'audio_clip_render', { clip: audio.id }).catch((error) =>
    message(error),
  );
  const stretchedView = await invoke(win, 'audio_editor_view', { clip: audio.id });
  const stretchedFile = newestWav(RENDITIONS, stretchBefore);
  let stretched = null;
  try {
    stretched = stretchedFile === null ? null : readWav(readFileSync(stretchedFile.path));
  } catch (error) {
    console.log(`  ⚠ the stretched rendition did not read: ${message(error)}`);
  }
  const factor =
    stretched === null || source === null ? null : secondsOf(stretched) / secondsOf(source);
  const heardStretched =
    stretched === null || factor === null
      ? []
      : pitchesOf(
          stretched,
          moments.map((at) => at * factor),
        );
  const kept = medianRatio(heardStretched, heardSource);
  check(
    '@audioedit.stretch: Stretch makes the clip longer by its warp marks and keeps its pitch',
    rendered === true &&
      stretchedView.stretch === 'stretch' &&
      factor !== null &&
      Math.abs(factor - 1) > 0.1 &&
      kept !== null &&
      Math.abs(kept - 1) <= 0.03,
    typeof rendered === 'string'
      ? rendered
      : `${bars} bars: ×${fixed(factor, 3)} long, the pitch ×${fixed(kept, 3)} (${heardStretched.map((hz) => fixed(hz, 1)).join('/')} Hz)`,
  );
}

// ── (3) The windows reopen (TASK-408A) ─────────────────────────────────────

const WINDOWS = ['mixer', 'room'];

/**
 * ⛔ The Mixer and the Room open in their windows, every other window hidden, the record
 * written — and each one's place read for the next launch. Answers `{ mixer, room }`.
 */
async function openForTheQuit(win) {
  // The docked panels a section may have left open, closed: the next launches open as left.
  for (const id of ['lessons', 'stage', 'sheets']) await closePanel(win, id);
  for (const id of ['editor', 'finalcheck', 'explorer', 'patterns']) {
    const each = await windowOf(win, id);
    if (each !== null && (await attribute(win, `panel-button-${id}`, 'aria-pressed')) === 'true') {
      await each.page
        .getByTestId('panel-close')
        .click()
        .catch(() => {});
    }
  }
  const at = {};
  for (const id of WINDOWS) {
    await openPanel(win, id);
    await poll(
      () => attribute(win, `panel-button-${id}`, 'aria-pressed'),
      (on) => on === 'true',
      10_000,
    );
    const each = await poll(
      () => windowOf(win, id),
      (found) => found !== null,
      15_000,
    );
    at[id] = each === null ? null : await placeOf(each.page);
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
  return at;
}

/** `Preferences.openWindows`, as the scratch profile's file holds it. */
async function openWindowsRecord(win) {
  const text = await invoke(win, 'preferences_read');
  try {
    return JSON.parse(text ?? '{}').openWindows ?? null;
  } catch {
    return null;
  }
}

/** ⛔ The main window's ✕, and no Wavelyne process left after it. */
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
  check(
    `@layout.windows-reopen: ${which} — the main window’s ✕ ends it, no Wavelyne process left (PID ${child.pid} gone)`,
    gone && !running,
    running ? 'an Wavelyne is still in the task list' : '',
  );
  return gone && !running;
}

/** One relaunch on the scratch profile: its main window heard, the first run answered. */
async function relaunch(exe) {
  askedScripts = new Set();
  const launched = await driveShippedApp(PORT, { exe, profile: PROFILE, readySelector: null });
  try {
    const win = await mainWindow(launched.page, BOOT_MS);
    const ears = hearMain(win);
    await firstRun(win, BOOT_MS);
    hearEverywhere(win, ears);
    const recovered = await answerRecovery(win);
    if (recovered) console.log('  ▶ the last session was offered back, and discarded');
    return { ...launched, win, ears };
  } catch (error) {
    launched.kill();
    throw error;
  }
}

/** ⛔ A relaunch's guard: nothing in red, nothing refused on the wire or by the bridge. */
function guardOf(launch, which) {
  guardLines((name, ok, detail) => check(`${which}: ${name}`, ok, detail), launch.ears);
  const refusals = bridgeRefusals(launch.ears.calls);
  check(
    `${which}: no bridge refusal`,
    refusals.length === 0,
    refusals
      .slice(0, 4)
      .map((each) => `${bridgeCommandOf(each.call) ?? '?'}: ${JSON.stringify(each.refusal)}`)
      .join(' | '),
  );
}

async function reopen(exe, places) {
  // ── B: both back where they were; then the Room closed by its ✕. ──
  const b = await relaunch(exe);
  try {
    const lit = await poll(
      async () => ({
        mixer: await attribute(b.win, 'panel-button-mixer', 'aria-pressed'),
        room: await attribute(b.win, 'panel-button-room', 'aria-pressed'),
      }),
      (now) => now.mixer === 'true' && now.room === 'true',
      30_000,
    );
    await pause(1000);
    for (const id of WINDOWS) {
      const each = await windowOf(b.win, id);
      const now = each === null ? null : await placeOf(each.page);
      const verdict = samePlace(places[id], now);
      check(
        `@layout.windows-reopen: the ${id === 'mixer' ? 'Mixer' : 'Room'}, open at the quit, is back at the relaunch where it was`,
        lit[id] === 'true' && verdict.ok,
        `key ${lit[id]}; ${verdict.why}`,
      );
    }
    await b.win.screenshot({ path: shot('40-relaunch'), style: NO_CURSOR });
    const room = await windowOf(b.win, 'room');
    await room?.page
      .getByTestId('panel-close')
      .click()
      .catch(() => {});
    await poll(
      () => attribute(b.win, 'panel-button-room', 'aria-pressed'),
      (on) => on !== 'true',
      10_000,
    );
    await pause(1500);
    const record = await openWindowsRecord(b.win);
    check(
      'the Room closed by its ✕: the record says so, the Mixer still open',
      record?.room === false && record?.mixer === true,
      JSON.stringify(record),
    );
    section = '(3) the guard, second launch';
    guardOf(b, 'the second launch');
    await quit(b.win, b.child, 'the second launch');
  } finally {
    b.kill();
  }
  await pause(2000);

  // ── C: the Mixer back; the Room, closed at the quit, stays closed. ──
  section = '(3) the windows reopen, third launch';
  const c = await relaunch(exe);
  try {
    const mixerBack = await poll(
      () => attribute(c.win, 'panel-button-mixer', 'aria-pressed'),
      (on) => on === 'true',
      30_000,
    );
    // ⚠ Every window the record asks for is asked at once (`panels_reopen`): given time to come.
    await pause(3000);
    const room = await attribute(c.win, 'panel-button-room', 'aria-pressed');
    const mixer = await windowOf(c.win, 'mixer');
    const verdict = samePlace(places.mixer, mixer === null ? null : await placeOf(mixer.page));
    check(
      '@layout.windows-reopen: the Room, closed by its ✕ before the quit, stays closed; the Mixer is back where it was',
      mixerBack === 'true' && room !== 'true' && verdict.ok,
      `mixer key ${mixerBack}, room key ${room}; the Mixer ${verdict.why}`,
    );
    const scripts = await scriptsIn(c.win.context().pages());
    check(
      'a relaunch with the Lessons and the Final check closed loads neither chunk',
      lessonsChunks(scripts).length === 0 && finalCheckChunks(scripts).length === 0,
      [...lessonsChunks(scripts), ...finalCheckChunks(scripts)].join(', '),
    );
    section = '(3) the guard, third launch';
    guardOf(c, 'the third launch');
    await quit(c.win, c.child, 'the third launch');
  } finally {
    c.kill();
  }
}

try {
  await main();
} catch (error) {
  console.error(`\n⛔ in ${section}: ${message(error)}`);
  check('the probe ran to its end', false, message(error).split('\n')[0]);
}
const failed = results.filter((result) => !result.ok);
console.log(
  `\n${results.length - failed.length} of ${results.length} passed  ·  screenshots in ${SHOTS}`,
);
process.exit(failed.length === 0 ? 0 : 1);
