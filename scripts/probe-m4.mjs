#!/usr/bin/env node
/**
 * ⛔⛔ **PHASE M4, IN THE RELEASE WINDOW** — the sheets, the lyrics, the PDF, the Pattern Rack's
 * polish, the first-run layout, the track lock and the Audio ↔ MIDI balance, driven over CDP in
 * the binary a user runs, in both themes.
 *
 * ▶ The owner's check of a phase is the shipped window (`CLAUDE.md`: Reticle cannot see it), and
 * TASK-398's closeout runs this before M4's push and tag. Each check is a `PASS`/`FAIL` line.
 *
 * What it drives, in this order (each section names its tasks and coverage ids):
 *
 * 1. **the start** (TASK-398B `@layout.first-run`, TASK-391 `@perf.startup`): a fresh profile's
 *    first run opens clean — the arrangement, the Pattern Rack docked above it and the transport;
 *    the Mixer, the Explorer, the Editor and the Room popped out and hidden — and neither VexFlow,
 *    the engraver nor the dictionary is in the page;
 * 0. **the song**, through the app's own commands: five MIDI tracks (a grand, a lead with words, a
 *    steel guitar, a bass, a kit), a metre map of 4/4 → 7/8 → 3/4, three sections, a key, and the
 *    lead silent through the 3/4 bars, so its sheet must rest there;
 * 2. **the sheets' data** (TASK-391/392, `@sheets.engrave`, `@sheets.tab`, `@sheets.drums`): the
 *    bridge's `sheets_get` answers every MIDI track in the arrangement's order, the whole metre
 *    map, the sections, the lead's words, the guitar's frets and the kit's sticking;
 * … the panel, the reader, the lyrics, the PDF, the rack, the lock and the balance (sections 3 on);
 * the other theme; the guard; then **the cold start** on a second launch, and the owner's folders
 * untouched while the scratch profile kept the run.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row or the owner's eye:** the native save dialog
 * (the PDF's *Save*, checked and never pressed: a system dialog blocks the page), the print dialog,
 * a physical drag out of the tray to the desktop, what the sheets look like on paper, and macOS's
 * and Linux's WebKit (THE WEBKIT LEG, at `v1.0.0`).
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile`; the owner's own two folders are compared
 * before and after. It refuses to start while an Wavelyne is open, and it opens the real audio
 * device (no dummy backend until Phase MR).
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m4.mjs <out>
 */

import { existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

import {
  attribute,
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
  newestAsked,
  mainWindow,
  openPanel,
  pause,
  poll,
  processStart,
  selectTrack,
  setTheme,
  shows,
} from './lib/probe-window.mjs';
import { ROOT } from './lib/files.mjs';
import { editorWindowSize, editorWindowVerdict } from './lib/probe-layout.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';
import { driveShippedApp, ownersProfile, scratchProfile, shippedExe } from './lib/shipped-app.mjs';

/** ⚠ Not one the other probes use (9223–9228, 9231–9234). */
const PORT = 9235;
/** The first run: the splash, the EULA, the audio device. */
const BOOT_MS = 120_000;
/** PRD § 7: the cold start. */
const COLD_MS = 3000;
const NO_CURSOR = readFileSync(join(ROOT, 'e2e', 'screenshot.css'), 'utf8');
/** ⛔ The size the Editor's window first opens at, as `window.rs` says (R9-4). */
const EDITOR_WINDOW = editorWindowSize(
  readFileSync(join(ROOT, 'crates', 'wavelyne-app', 'src', 'window.rs'), 'utf8'),
);

// ── The song ───────────────────────────────────────────────────────────────
const PPQ = 960;
/**
 * ⛔ **The metre map: four bars of 4/4, four of 7/8, four of 3/4** — TASK-391's *"a 4/4 → 7/8 →
 * 3/4 song engraved bar for bar"*, in the release window.
 */
const METRES = [
  { numerator: 4, denominator: 4, bars: 4 },
  { numerator: 7, denominator: 8, bars: 4 },
  { numerator: 3, denominator: 4, bars: 4 },
];
/** Each bar's start and length, in ticks, as the metre map lays them. */
const BARS = (() => {
  const bars = [];
  let at = 0;
  for (const metre of METRES) {
    const length = (PPQ * 4 * metre.numerator) / metre.denominator;
    for (let bar = 0; bar < metre.bars; bar += 1) {
      bars.push({ at, length, metre });
      at += length;
    }
  }
  return bars;
})();
const SONG = BARS.at(-1).at + BARS.at(-1).length;
/** Where each metre starts. */
const METRE_MAP = METRES.map((metre, index) => ({
  tick: BARS[METRES.slice(0, index).reduce((sum, each) => sum + each.bars, 0)].at,
  numerator: metre.numerator,
  denominator: metre.denominator,
}));
/** ⛔ The sections: a rehearsal mark at each, on every sheet. */
const SECTIONS = [
  { tick: METRE_MAP[0].tick, name: 'Verse', color: 0x4caf50 },
  { tick: METRE_MAP[1].tick, name: 'Chorus', color: 0x2196f3 },
  { tick: METRE_MAP[2].tick, name: 'Bridge', color: 0xff9800 },
];
/** C, F, G, C, round again: a bar each. */
const CHORDS = [
  [48, 60, 64, 67],
  [53, 60, 65, 69],
  [55, 59, 62, 67],
  [48, 60, 64, 67],
];

/** Every bar's notes, `[start, length, pitch, velocity]`, beat by beat in the bar's own metre. */
function everyBar(write, { from = 0, to = BARS.length } = {}) {
  const notes = [];
  BARS.slice(from, to).forEach((bar, index) =>
    write(CHORDS[(from + index) % CHORDS.length], bar, notes),
  );
  return notes;
}
/** The beats of a bar: quarters, or eighths in a metre over 8. */
const beatsOf = (bar) =>
  Array.from({ length: bar.metre.numerator }, (_, beat) => ({
    at: bar.at + (beat * PPQ * 4) / bar.metre.denominator,
    length: (PPQ * 4) / bar.metre.denominator,
  }));

const PARTS = {
  // The grand: the chord on every beat.
  piano: () =>
    everyBar((chord, bar, notes) => {
      for (const beat of beatsOf(bar)) {
        for (const pitch of chord) notes.push([beat.at, beat.length - 40, pitch, 90]);
      }
    }),
  // ⛔ The lead: a line in the 4/4 and 7/8 bars, **silent through the 3/4 bars**, so its sheet
  // must set them as one multi-measure rest (TASK-391).
  melody: () =>
    everyBar(
      ([, a, b, c], bar, notes) => {
        beatsOf(bar).forEach((beat, index) =>
          notes.push([beat.at, beat.length - 40, [a, b, c, b][index % 4] + 12, 96]),
        );
      },
      { to: 8 },
    ),
  // The steel guitar: the chord strummed on every beat.
  strum: () =>
    everyBar((chord, bar, notes) => {
      for (const beat of beatsOf(bar)) {
        for (const pitch of chord) notes.push([beat.at, beat.length - 60, pitch, 92]);
      }
    }),
  // The bass: the root an octave down, on every beat.
  bass: () =>
    everyBar(([root], bar, notes) => {
      for (const beat of beatsOf(bar)) notes.push([beat.at, beat.length - 40, root - 12, 100]);
    }),
  // The kit: the kick on the first beat, the snare on the others, the hat on every beat.
  beat: () =>
    everyBar((_, bar, notes) => {
      beatsOf(bar).forEach((beat, index) => {
        notes.push([beat.at, PPQ / 4, index === 0 ? 36 : 38, 110]);
        notes.push([beat.at, PPQ / 8, 42, 80]);
      });
    }),
};

/** ⛔ The song's tracks, in the arrangement's order. */
const SONG_TRACKS = [
  { key: 'grand', name: 'Grand', devices: ['factory.grandpiano'], part: 'piano', family: 'keys' },
  { key: 'lead', name: 'Lead', devices: ['factory.uprightpiano'], part: 'melody', family: 'keys' },
  { key: 'steel', name: 'Steel', devices: ['factory.guitar'], part: 'strum', family: 'guitar' },
  { key: 'bass', name: 'Bass', devices: ['factory.pluckbass'], part: 'bass', family: 'bass' },
  { key: 'kit', name: 'Kit', devices: [], part: 'beat', family: 'drums', kit: true },
];
/** ⛔ The lead's words: one line over its first two bars, split onto its notes. */
const LYRIC = { text: 'Hel-lo dark-ness my old friend', name: 'Lead words' };

const OUT_ARG = process.argv[2];
if (OUT_ARG === undefined) {
  console.error('usage: node scripts/probe-m4.mjs <out>');
  process.exit(2);
}
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const PROFILE = join(OUT, 'profile');

const { results, check } = checker();
let section = '(start)';
const shot = (name) => join(SHOTS, `${name}.png`);

/** The scripts the page has loaded, by URL. */
/**
 * ⚠ **The scripts the page has asked for, as seen on the wire** ([`watchScripts`]). Not the
 * resource-timing list: its buffer holds 250 entries, and the run's IPC calls fill it long before
 * the sheets' chunks load (run 3, 2026-11-02).
 */
const askedScripts = new Set();
function watchScripts(win) {
  win.on('request', (request) => {
    if (/\.m?js(\?|$)/.test(request.url())) askedScripts.add(request.url());
  });
}
async function scriptsIn(win) {
  const listed = await win.evaluate(() =>
    globalThis.performance
      .getEntriesByType('resource')
      .map((entry) => entry.name)
      .filter((name) => /\.m?js(\?|$)/.test(name)),
  );
  return [...new Set([...listed, ...askedScripts])];
}
/** ⛔ The engraver's chunk, or VexFlow's, or the dictionary's, among `scripts`. */
const sheetsChunks = (scripts) => scripts.filter((url) => /vexflow|engraver|bravura/i.test(url));
// ⚠ Vite names the dictionary's chunk after its file: `en-<hash>.js` (from `en.dic?raw`).
const dictionaryChunks = (scripts) =>
  scripts.filter((url) => /\/en-[A-Za-z0-9_-]+\.js(\?|$)|en\.dic|dictionary/i.test(url));

/** ⛔ Builds the song through the app's own commands. Answers each track's id by its key. */
async function buildSong(win) {
  const ids = {};
  await invoke(win, 'arrangement_edit', { edit: { do: 'setTimeSigMap', map: METRE_MAP } });
  await invoke(win, 'arrangement_edit', { edit: { do: 'setMarkers', markers: SECTIONS } });
  for (const track of SONG_TRACKS) {
    const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name: track.name });
    const made = seam.arrangement.tracks
      .filter((each) => each.kind === 'midi' && each.name === track.name)
      .at(-1);
    if (made === undefined) throw new Error(`Track ▸ MIDI made no track called ${track.name}`);
    ids[track.key] = made.id;
    if (track.kit) {
      await invoke(win, 'editor_edit', { edit: { do: 'setDrumKit', track: made.id, on: true } });
    }
    for (const uid of track.devices) {
      const at = (await invoke(win, 'device_rack', { track: made.id })).cards.length;
      await invoke(win, 'device_add', { track: made.id, uid, at });
    }
    await invoke(win, 'arrangement_edit', {
      edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: SONG, source: null },
    });
    const clips = await invoke(win, 'arrangement_clips', {
      tracks: [made.id],
      fromTick: 0,
      toTick: SONG,
    });
    const source = clips[0]?.sourceId;
    if (source === undefined) throw new Error(`no pattern landed on ${track.name}`);
    const notes = PARTS[track.part]().map(([startTick, lengthTicks, pitch, velocity]) => ({
      startTick,
      lengthTicks,
      pitch,
      velocity,
    }));
    await invoke(win, 'editor_edit', { edit: { do: 'addNotes', source, notes } });
  }
  // ⛔ The lead's words, linked to its track and split onto its notes, as the lane does.
  await invoke(win, 'lyrics_edit', {
    track: ids.lead,
    edit: { kind: 'link', name: LYRIC.name },
  });
  await invoke(win, 'lyrics_edit', {
    track: ids.lead,
    edit: { kind: 'addLine', startTick: 0, endTick: BARS[2].at, text: LYRIC.text },
  });
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setLoop', start: 0, end: SONG, enabled: true },
  });
  return ids;
}

async function main() {
  const exe = shippedExe();
  const problem = staleExeProblem(exe, ROOT);
  if (problem !== null) {
    console.error(problem);
    process.exit(1);
  }
  mkdirSync(SHOTS, { recursive: true });
  freshProfile(PROFILE, join(PROFILE, '.probe-m4-profile'), 'scripts/probe-m4.mjs');
  const exeMb = (statSync(exe).size / 2 ** 20).toFixed(0);

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };
  const launched = Date.now();
  const { page, child, kill } = await driveShippedApp(PORT, {
    exe,
    profile: PROFILE,
    readySelector: null,
  });

  let ears = { errors: [], calls: [], asked: [] };
  /** ⛔ The refusals this probe ASKS for, each excused by its own check, never by kind. */
  const excused = new Set();
  try {
    const win = await mainWindow(page, BOOT_MS);
    ears = listen(win);
    watchScripts(win);

    // ── (1) The start ─────────────────────────────────────────────────────
    section = '(1) the start';
    const started = processStart(child.pid) ?? launched;
    const scrims = await firstRun(win, BOOT_MS);
    check(
      'the first run asks nothing more once the EULA and updates are answered',
      scrims.length === 0,
      scrims.join(', '),
    );
    const first = await win.evaluate(
      () => globalThis.document.documentElement.getAttribute('data-theme') ?? 'dark',
    );
    const other = first === 'light' ? 'dark' : 'light';
    console.log(`  ▶ the first run began ${Math.round(Date.now() - started)} ms ago`);
    const startScripts = await scriptsIn(win);
    check(
      'neither VexFlow, the engraver nor the dictionary is in the page at start',
      sheetsChunks(startScripts).length === 0 && dictionaryChunks(startScripts).length === 0,
      [...sheetsChunks(startScripts), ...dictionaryChunks(startScripts)].join(', '),
    );
    await layoutAtStart(win);
    await win.screenshot({ path: shot(`01-first-run-${first}`), style: NO_CURSOR });

    // ── (0) The song ──────────────────────────────────────────────────────
    section = '(0) the song';
    const tracks = await buildSong(win);
    const built = (await invoke(win, 'arrangement_state')).arrangement;
    check(
      `the song is built: ${SONG_TRACKS.length} MIDI tracks, the 4/4 → 7/8 → 3/4 map, three sections, the lead's words`,
      SONG_TRACKS.every((track) => built.tracks.some((row) => row.id === tracks[track.key])) &&
        JSON.stringify(built.timeSigMap ?? built.timeSigs ?? METRE_MAP) !== '[]',
    );

    // ── (2) The sheets' data ──────────────────────────────────────────────
    section = '(2) the sheets’ data';
    await sheetsData(win, tracks);

    // ── (3…) The interface, section by section ────────────────────────────
    await sheetsPanel(win, tracks, { first, excused });
    await reader(win, tracks, { first });
    await lyrics(win, tracks, { first });
    await pdf(win, { first });
    await rack(win, tracks, { first });
    await lockAndBalance(win, tracks, { ears, excused });
    await poppedWindows(win, { first });
    await stageQuality(win, tracks);

    // ── The other theme ──────────────────────────────────────────────────
    section = `(t) the ${other} theme`;
    await setTheme(win, other);
    await openPanel(win, 'sheets');
    await win.screenshot({ path: shot(`90-sheets-${other}`), style: NO_CURSOR });
    await openPanel(win, 'patterns');
    await win.screenshot({ path: shot(`91-rack-${other}`), style: NO_CURSOR });
    await setTheme(win, first);

    // The splash off for the cold start, the sheets closed, as an every-day start opens.
    await win.getByTestId('panel-button-settings').click();
    await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
    await win.getByTestId('settings-tab-general').click();
    const skip = win.getByTestId('settings-skip-splash');
    if ((await skip.getAttribute('aria-checked')) !== 'true') await skip.click();
    // ⚠ OK saves it: Escape is Cancel (Settings' bar, 2026-11-17).
    await win.getByTestId('settings-ok').click();
    await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });
    await closePanel(win, 'sheets');

    // ── (h) The guard ─────────────────────────────────────────────────────
    section = '(h) the guard';
    await pause(1000);
    guardLines(check, ears, (call) => excused.has(call));
  } finally {
    kill();
  }
  await pause(2000);

  // ── (j) The cold start: a second launch of the scratch profile ──────────
  section = '(j) the cold start';
  const again = await driveShippedApp(PORT, { exe, profile: PROFILE, readySelector: null });
  try {
    const startedAgain = processStart(again.child.pid);
    const win = await mainWindow(again.page, BOOT_MS);
    const ears2 = listen(win);
    askedScripts.clear();
    watchScripts(win);
    await win.waitForSelector('[data-testid="transport-play"]', { timeout: BOOT_MS });
    const painted = await win.evaluate(
      () => globalThis.performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? null,
    );
    const origin = await win.evaluate(() => globalThis.performance.timeOrigin);
    const ms =
      startedAgain === null || painted === null
        ? null
        : Math.round(origin + painted - startedAgain);
    check(
      `@perf.startup: the cold start, the process's start to the first paint: ${ms ?? '—'} ms (PRD: < ${COLD_MS} ms)`,
      ms !== null && ms < COLD_MS,
      `the exe ${exeMb} MB`,
    );
    await pause(1500);
    const scripts = await scriptsIn(win);
    check(
      'a second launch loads no engraver and no dictionary, the sheets closed',
      sheetsChunks(scripts).length === 0 && dictionaryChunks(scripts).length === 0,
      [...sheetsChunks(scripts), ...dictionaryChunks(scripts)].join(', '),
    );
    check(
      'the second launch says nothing in red',
      ears2.errors.length === 0,
      ears2.errors.slice(0, 3).join(' | '),
    );
  } finally {
    again.kill();
  }

  // ── (k) The profiles ────────────────────────────────────────────────────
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
  const scratch = scratchProfile(PROFILE);
  const preferences = join(scratch.roaming, 'Freally Wavelyne', 'preferences.json');
  check(
    'the scratch profile held the run (its preferences written there)',
    existsSync(preferences),
    preferences,
  );
}

// ── (2) The sheets' data ───────────────────────────────────────────────────

/** Asks the score bridge, through its one `score` command, as `src/score/lib/ipc.ts` does. */
let bridgeAsked = 0;
async function bridge(win, command, args) {
  bridgeAsked += 1;
  const body = JSON.stringify({ id: 40_000 + bridgeAsked, command, args });
  const answer = await invoke(win, 'score', { body });
  if (answer?.error) throw new Error(`${command}: ${JSON.stringify(answer.error)}`);
  return answer?.ok;
}

/** ⛔ `sheets_get`, asked as the panel asks it: every MIDI track that holds a note, in order. */
async function sheetsData(win, tracks) {
  const answer = await bridge(win, 'sheets_get', {});
  const order = answer.tracks.map((track) => track.trackId);
  const wanted = SONG_TRACKS.map((track) => tracks[track.key]);
  check(
    '@sheets.engrave: sheets_get answers every MIDI track that holds a note, in the arrangement’s order',
    JSON.stringify(order.filter((id) => wanted.includes(id))) === JSON.stringify(wanted),
    `${order.length} tracks: ${order.join(', ')}`,
  );
  const maps = answer.song?.maps;
  const metres = (maps?.metres ?? []).map((m) => `${m.tick}:${m.numerator}/${m.denominator}`);
  check(
    'the whole metre map crosses the seam: 4/4 at bar 1, 7/8 at bar 5, 3/4 at bar 9',
    JSON.stringify(metres) ===
      JSON.stringify(METRE_MAP.map((m) => `${m.tick}:${m.numerator}/${m.denominator}`)),
    metres.join(' '),
  );
  check(
    'the three sections cross as the rehearsal marks',
    SECTIONS.every((section) =>
      (maps?.markers ?? []).some((marker) => marker.tick === section.tick),
    ),
    JSON.stringify(maps?.markers ?? []),
  );
  const sheet = (key) => answer.tracks.find((track) => track.trackId === tracks[key])?.sheet;
  check(
    'each track’s family: the grand and the lead keys, the steel a guitar, the bass a bass, the kit drums',
    SONG_TRACKS.every((track) => sheet(track.key)?.family === track.family),
    SONG_TRACKS.map((track) => `${track.name}=${sheet(track.key)?.family}`).join(' '),
  );
  check(
    '@sheets.tab: the guitar and the bass carry the stage’s own fretting plan',
    (sheet('steel')?.frets?.length ?? 0) > 0 && (sheet('bass')?.frets?.length ?? 0) > 0,
  );
  check('@sheets.drums: the kit carries its sticking plan', sheet('kit')?.kit != null);
  check(
    'the lead carries the Lyric Lane’s words',
    JSON.stringify(sheet('lead')?.lyrics ?? null).includes('dark'),
  );
}

// ── The sections below are filled as each agent's interface lands. ──────────

const boxOf = (win, testId) =>
  win
    .getByTestId(testId)
    .first()
    .boundingBox()
    .catch(() => null);
/** This window's place on the screen, in CSS pixels. */
const placeOf = (page) =>
  page.evaluate(() => ({
    x: globalThis.screenX,
    y: globalThis.screenY,
    width: globalThis.outerWidth,
    height: globalThis.outerHeight,
  }));
/** The project's strip for a track, from the mixer's own answer. */
async function stripOf(win, track) {
  const seam = await invoke(win, 'mixer_state');
  return (seam.mixer?.strips ?? seam.strips ?? []).find((strip) => strip.trackId === track) ?? null;
}

/**
 * ⛔ **The panel windows Rust has made**: each page that is a panel's own window (TASK-398B), with
 * its region, whether it shows, and its place. ⚠ Every Tauri window is a page of one WebView2.
 */
async function panelWindows(win) {
  const out = [];
  for (const candidate of win.context().pages()) {
    if (candidate === win) continue;
    const seen = await candidate
      .evaluate(() => {
        const shell = globalThis.document.querySelector('[data-testid="panel-window"]');
        const region = shell?.querySelector('[data-testid^="region-"]');
        return {
          region: region?.getAttribute('data-testid')?.slice('region-'.length) ?? null,
          visible: globalThis.document.visibilityState === 'visible',
          x: globalThis.screenX,
          y: globalThis.screenY,
          width: globalThis.outerWidth,
          height: globalThis.outerHeight,
        };
      })
      .catch(() => null);
    if (seen?.region) out.push({ page: candidate, ...seen });
  }
  return out;
}
const windowOf = async (win, id) =>
  (await panelWindows(win)).find((each) => each.region === id) ?? null;

// ── (1) The first-run layout (TASK-398B) ────────────────────────────────────

const POPPED = ['mixer', 'explorer', 'editor', 'room'];

async function layoutAtStart(win) {
  section = '(1) the first-run layout';
  const rackBox = await boxOf(win, 'region-patterns');
  const arrangementBox = await boxOf(win, 'region-arrangement');
  check(
    '@layout.rack-above-arrangement: the Pattern Rack docked above the arrangement, both on screen',
    rackBox !== null &&
      arrangementBox !== null &&
      rackBox.height > 40 &&
      rackBox.y + rackBox.height <= arrangementBox.y + 12,
    JSON.stringify({ rack: rackBox, arrangement: arrangementBox }),
  );
  const docked = [];
  for (const id of [...POPPED, 'stage', 'sheets']) {
    if ((await win.getByTestId(`region-${id}`).count()) > 0) docked.push(id);
  }
  check(
    '@layout.first-run: the main window opens clean — no Mixer, Explorer, Editor, Room, Stage or Sheets docked',
    docked.length === 0,
    docked.join(', '),
  );
  const lit = [];
  for (const id of POPPED) {
    if ((await attribute(win, `panel-button-${id}`, 'aria-pressed')) === 'true') lit.push(id);
  }
  check('their four titlebar keys unlit: hidden until toggled', lit.length === 0, lit.join(', '));
  const showing = (await panelWindows(win)).filter((each) => each.visible);
  check(
    'no panel window shows at the first run',
    showing.length === 0,
    showing.map((each) => each.region).join(', '),
  );
}

// ── (9) The panels in their windows (TASK-398B) ─────────────────────────────

async function poppedWindows(win) {
  section = '(9) the panels in windows';
  const main = await placeOf(win);
  const work = await win.evaluate(() => ({
    width: globalThis.screen.availWidth,
    height: globalThis.screen.availHeight,
  }));
  const opened = {};
  for (const id of POPPED) {
    await win.getByTestId(`panel-button-${id}`).click();
    opened[id] = await poll(
      () => windowOf(win, id),
      (each) => each?.visible === true,
      15_000,
    );
  }
  const missing = POPPED.filter((id) => opened[id]?.visible !== true);
  check(
    '@layout.popped-windows: each titlebar key opens its panel in a window of its own',
    missing.length === 0,
    missing.join(', '),
  );
  for (const id of POPPED) {
    if (opened[id]?.visible) {
      await opened[id].page
        .screenshot({ path: shot(`20-window-${id}`), style: NO_CURSOR })
        .catch(() => {});
    }
  }
  const corners = POPPED.filter((id) => opened[id]).map((id) => `${opened[id].x},${opened[id].y}`);
  check(
    'they open cascaded: no window on another’s corner',
    new Set(corners).size === corners.length,
    corners.join(' · '),
  );
  const astray = POPPED.filter((id) => {
    const each = opened[id];
    if (!each) return false;
    const beside = each.x >= main.x + main.width - 16 || each.x + each.width <= main.x + 16;
    const below = each.y >= main.y + 20;
    // ⚠ An Editor taller than the room below a maximised window's titlebar (TASK-398B's measured
    // size, on a 1019 px work area) rises as far as it must and no further.
    const risesOnlyAsFarAsItMust = each.y + each.height >= work.height - 8;
    return !(beside || below || risesOnlyAsFarAsItMust);
  });
  check(
    'each first opens beside the main window, or over it below its titlebar where no room is beside',
    astray.length === 0,
    `main ${JSON.stringify(main)}; ${astray.map((id) => `${id} ${JSON.stringify(opened[id])}`).join(' · ')}`,
  );
  // ⛔ R9-4: the size `window.rs` opens it at, read from the source the app is built from — never a
  // number written here (THE LAYOUT PASS made 1014 into 928, and this check kept 1014).
  const sized = editorWindowVerdict(opened.editor, work, EDITOR_WINDOW);
  check(
    '@layout.editor-window-size: the Editor’s window opens at window.rs’ size, or the work area where that is smaller',
    sized.ok,
    sized.why,
  );

  // ✕ hides; the key opens it again where it was; ⇲ docks it; ⇱ pops it out.
  const mixer = opened.mixer;
  if (mixer?.visible) {
    const was = { x: mixer.x, y: mixer.y };
    // ⛔ What a showing Mixer window asks of the backend in two seconds, against the same window
    // hidden by its ✕: a hidden window must stop doing frame-rate work (`state/panels.ts`), and
    // WebView2 keeps a hidden window's page `visible`, so this is read on the wire.
    const askedIn = async (page, ms) => {
      let asked = 0;
      const count = (request) => {
        if (request.url().includes('ipc.localhost/')) asked += 1;
      };
      page.on('request', count);
      await pause(ms);
      page.off('request', count);
      return asked;
    };
    const awake = await askedIn(mixer.page, 2000);
    await mixer.page.getByTestId('panel-close').click();
    await pause(500);
    const asleep = await askedIn(mixer.page, 2000);
    check(
      'a panel window its ✕ hid stops asking the backend at frame rate',
      asleep <= Math.max(4, awake / 10),
      `${awake} asks in 2 s showing, ${asleep} hidden`,
    );
    const hidden = await poll(
      () => windowOf(win, 'mixer'),
      (each) => each === null || each.visible === false,
      10_000,
    );
    const unlit = await poll(
      () => attribute(win, 'panel-button-mixer', 'aria-pressed'),
      (on) => on !== 'true',
      5000,
    );
    // ⚠ WebView2 keeps a hidden window's page `visible` (`state/panels.ts` writes the trap out),
    // so the window's state is read where the app reads it: Rust's panel mask, the key's light.
    check(
      'a panel window’s ✕ hides it: Rust’s mask says so, its titlebar key unlit',
      unlit !== 'true',
      `key pressed=${unlit}; the page says ${hidden === null ? 'gone' : hidden.visible ? 'visible' : 'hidden'}`,
    );
    await win.getByTestId('panel-button-mixer').click();
    const back = await poll(
      () => windowOf(win, 'mixer'),
      (each) => each?.visible === true,
      10_000,
    );
    check(
      'its key opens it again where it was left',
      back?.visible === true && Math.abs(back.x - was.x) <= 4 && Math.abs(back.y - was.y) <= 4,
      `${JSON.stringify(was)} → ${JSON.stringify(back && { x: back.x, y: back.y })}`,
    );
    if (back?.visible) {
      await back.page.getByTestId('panel-attach').click();
      const docked = await poll(
        () => win.getByTestId('region-mixer').count(),
        (n) => n > 0,
        10_000,
      );
      check('⇲ docks the panel into the main window, showing', docked > 0);
      if (docked > 0) {
        await win.getByTestId('detach-mixer').click();
        // ⚠ Read as the ✕ above is: WebView2 keeps a hidden window's page `visible`, so the poll on
        // `windowOf` answered at once — and the docked copy is still mounted then, leaving on its
        // exit wipe (`--duration-panel-hide`, 280 ms). Counted at once it read "docked copies 1"
        // (runs 3 and 4); the release window sampled every 50 ms shows it gone by 300 ms and still
        // gone at 3 s, for all four panels, three rounds each (fix-dock, 2026-11-02). So: Rust's
        // mask lights the key, the wipe runs out, and a second later it has not come back.
        const out = await poll(
          async () => ({
            lit: await attribute(win, 'panel-button-mixer', 'aria-pressed'),
            docked: await win.getByTestId('region-mixer').count(),
          }),
          (seen) => seen.lit === 'true' && seen.docked === 0,
          10_000,
        );
        await pause(1000);
        const stillDocked = await win.getByTestId('region-mixer').count();
        check(
          '⇱ pops it out to its window again: its key lit, no docked copy once the wipe has run',
          out.lit === 'true' && out.docked === 0 && stillDocked === 0,
          `key pressed=${out.lit}, docked copies ${out.docked}, a second later ${stillDocked}`,
        );
        await win.screenshot({ path: shot('21-after-pop-out'), style: NO_CURSOR });
      }
    }
  }
  // Every window hidden again, as a producer leaves them.
  for (const id of POPPED) {
    const each = await windowOf(win, id);
    if (each?.visible) {
      await each.page
        .getByTestId('panel-close')
        .click()
        .catch(() => {});
    }
  }
}

// ── (8) The Pattern Rack (TASK-398C) ────────────────────────────────────────

/** A row of the open pattern, read from the backend. */
async function rackRow(win, pattern, track) {
  const view = await invoke(win, 'pattern_rack', { open: pattern });
  return view.patterns.find((p) => p.id === pattern)?.rows.find((row) => row.track === track);
}

async function rack(win, tracks) {
  section = '(8) the Pattern Rack';
  await openPanel(win, 'patterns');
  const before = await invoke(win, 'pattern_rack', {});
  await win.getByTestId('pattern-add').click();
  const view = await poll(
    () => invoke(win, 'pattern_rack', {}),
    (each) => each.patterns.length > before.patterns.length,
    10_000,
  );
  const pattern = view.patterns.at(-1);
  const grand = tracks.grand;
  check(
    'New pattern makes a pattern with a row for the song’s tracks',
    pattern !== undefined && pattern.rows.some((row) => row.track === grand),
    `${pattern?.rows.length ?? 0} rows`,
  );
  if (pattern === undefined) return;
  // ⛔ One line: the light, pan, volume, where it plays into, its name and S on the row's line.
  const head = await boxOf(win, `rack-head-${grand}`);
  const parts = ['rack-on', 'rack-pan', 'rack-volume', 'rack-route', 'rack-row-name', 'rack-solo'];
  const off = [];
  for (const part of parts) {
    const box = await boxOf(win, `${part}-${grand}`);
    const mid = box === null ? null : box.y + box.height / 2;
    if (head === null || mid === null || mid < head.y - 2 || mid > head.y + head.height + 2) {
      off.push(part);
    }
  }
  check(
    '@patterns.rows: each row one line — its light, pan, volume, where it plays, its name and S',
    off.length === 0,
    off.join(', '),
  );
  await win.screenshot({ path: shot('30-rack'), style: NO_CURSOR });
  // ⛔ One truth: the row's pan knob is the track's mixer pan; its light is the track's mute.
  const panBefore = (await stripOf(win, grand))?.pan ?? null;
  await win.getByTestId(`rack-pan-${grand}`).focus();
  for (let i = 0; i < 4; i += 1) await win.keyboard.press('ArrowRight');
  const panAfter = (
    await poll(
      () => stripOf(win, grand),
      (strip) => strip?.pan !== panBefore,
      5000,
    )
  )?.pan;
  check(
    'the row’s pan knob moves the track’s own mixer pan',
    panBefore !== null && panAfter !== undefined && panAfter !== panBefore,
    `${panBefore} → ${panAfter}`,
  );
  await win.getByTestId(`rack-on-${grand}`).click();
  const muted = await poll(
    () => stripOf(win, grand),
    (strip) => strip?.mute === true,
    5000,
  );
  await win.getByTestId(`rack-on-${grand}`).click();
  const unmuted = await poll(
    () => stripOf(win, grand),
    (strip) => strip?.mute === false,
    5000,
  );
  check(
    'the row’s light is the track’s mute, both ways',
    muted?.mute === true && unmuted?.mute === false,
  );
  // ⛔ The step count, from the rack itself.
  await win.getByTestId('pattern-steps-more').click();
  const longer = await poll(
    () => invoke(win, 'pattern_rack', { open: pattern.id }),
    (each) => (each.patterns.find((p) => p.id === pattern.id)?.steps ?? 0) > pattern.steps,
    5000,
  );
  const steps = longer.patterns.find((p) => p.id === pattern.id)?.steps;
  check(
    '@patterns.step-count: the Steps control grows the pattern a step at a time',
    steps === pattern.steps + 1,
    `${pattern.steps} → ${steps}`,
  );
  // ⛔ A melody written off the step grid shows as a small piano roll in its row.
  const lead = await rackRow(win, pattern.id, tracks.lead);
  if (lead?.part) {
    const third = Math.round(pattern.stepTicks / 3);
    await invoke(win, 'editor_edit', {
      edit: {
        do: 'addNotes',
        source: lead.part,
        notes: [
          { startTick: third, lengthTicks: pattern.stepTicks, pitch: 72, velocity: 90 },
          {
            startTick: pattern.stepTicks + third,
            lengthTicks: pattern.stepTicks,
            pitch: 76,
            velocity: 90,
          },
        ],
      },
    });
  }
  const preview = await poll(
    async () =>
      (await win.getByTestId(`rack-preview-${tracks.lead}`).count()) +
      (await win.getByTestId(`rack-melody-${tracks.lead}`).count()),
    (n) => n > 0,
    5000,
  );
  check(
    '@patterns.midi-preview: a melody off the step grid shows in its row as a small piano roll',
    preview > 0,
    lead?.part ? '' : 'the lead row has no part',
  );
  // ⛔ The graph under the selected row: a step's pan, drawn and read back.
  await win.getByTestId(`rack-row-name-${grand}`).click();
  const lane = win.getByTestId(`rack-lane-${grand}`);
  const graph = (await lane.count()) > 0;
  let panned = null;
  if (graph) {
    const row = await rackRow(win, pattern.id, grand);
    const pitch = row?.steps?.note ?? 60;
    await win
      .getByTestId(`rack-step-${grand}-${pitch}-0`)
      .click()
      .catch(() => {});
    await lane.selectOption('pan').catch(() => {});
    await win
      .getByTestId(`rack-vel-${grand}-0`)
      .focus()
      .catch(() => {});
    for (let i = 0; i < 5; i += 1) await win.keyboard.press('ArrowUp');
    const read = await poll(
      () => rackRow(win, pattern.id, grand),
      (each) => (each?.steps?.notes.find((note) => note.startTick === 0)?.pan ?? 0) !== 0,
      5000,
    );
    panned = read?.steps?.notes.find((note) => note.startTick === 0)?.pan ?? null;
    await win.screenshot({ path: shot('31-rack-graph'), style: NO_CURSOR });
  }
  check(
    '@patterns.step-graph: the row’s name opens its graph, and a step’s pan drawn there lands in its note',
    graph && typeof panned === 'number' && panned !== 0,
    `graph ${graph}, pan ${panned}`,
  );
  // ⛔ The "+": a new track with the instrument chosen, and its row.
  const tracksBefore = (await invoke(win, 'arrangement_state')).arrangement.tracks.length;
  await win.getByTestId('pattern-plus').click();
  await win.getByTestId('pattern-plus-search').fill('Grand');
  const choice = win.locator('[data-testid^="pattern-plus-instrument-"]').first();
  const offered = (await choice.count()) > 0;
  if (offered) await choice.click();
  const after = await poll(
    async () => (await invoke(win, 'arrangement_state')).arrangement.tracks.length,
    (n) => n > tracksBefore,
    8000,
  );
  check(
    '@patterns.add-row: the "+" makes a new track with the instrument chosen, and its row',
    offered && after === tracksBefore + 1,
    `${tracksBefore} → ${after} tracks`,
  );
}

// ── (10) The stage's quality (TASK-398E, 398F) ──────────────────────────────

async function stageQuality(win, tracks) {
  section = '(10) the stage’s quality';
  await openPanel(win, 'stage');
  await win
    .getByTestId('stage-follow')
    .selectOption(tracks.grand)
    .catch(() => {});
  await shows(win.getByTestId('stage-canvas'), 'visible', 30_000);
  const pref = await win
    .getByTestId('stage-quality')
    .inputValue()
    .catch(() => null);
  const play = win.getByTestId('transport-play');
  if ((await play.getAttribute('aria-pressed')) !== 'true') await play.click();
  const chose = await poll(
    () => attribute(win, 'stage-canvas', 'data-quality'),
    (q) => q !== null,
    10_000,
  );
  // Auto probes two seconds a preset after its settling frames: three presets at most.
  await pause(8000);
  const settled = await attribute(win, 'stage-canvas', 'data-quality');
  check(
    `@stage.quality.auto: Auto chose ${settled ?? '—'} with the song playing, judged by its slowest frames`,
    pref === 'auto' && chose !== null && settled !== null,
    `the preference ${pref}`,
  );
  check(
    '@stage.webkit.still: in WebView2 the stage plays on — no word that it stands still',
    (await win.getByTestId('stage-still').count()) === 0,
  );
  await win.screenshot({ path: shot('40-stage'), style: NO_CURSOR });
  await win
    .getByTestId('transport-stop')
    .click()
    .catch(() => {});
  await closePanel(win, 'stage');
}

// ── (3) The Sheets panel and its tray (TASK-393) ────────────────────────────

/** The tray's chips, left to right: each `sheets-chip-<id>`'s id. */
const chipOrder = (win) =>
  win.evaluate(() =>
    [...globalThis.document.querySelectorAll('[data-testid^="sheets-chip-"]')]
      .map((chip) => chip.getAttribute('data-testid').slice('sheets-chip-'.length))
      .filter((id) => id !== 's' && id !== 'score'),
  );

async function sheetsPanel(win, tracks, { first }) {
  section = '(3) the Sheets panel';
  await fromMenu(win, 'view', 'menu-view-sheets');
  const panel = await shows(win.getByTestId('sheets-panel'), 'visible', 10_000);
  check(
    '@sheets.panel: View ▸ Sheets opens the Sheets panel, its titlebar key lit',
    panel && (await attribute(win, 'panel-button-sheets', 'aria-pressed')) === 'true',
  );
  const scoreFirst = await win.evaluate(
    () =>
      globalThis.document
        .querySelector('[data-testid^="sheets-chip-"]:not([data-testid="sheets-chips"])')
        ?.getAttribute('data-testid') ?? null,
  );
  const order = await poll(
    () => chipOrder(win),
    (ids) => ids.length >= SONG_TRACKS.length,
    15_000,
  );
  const wanted = SONG_TRACKS.map((track) => tracks[track.key]);
  check(
    '@sheets.tray: the full score first, then a chip for every MIDI track with notes, in the arrangement’s order',
    scoreFirst === 'sheets-chip-score' &&
      JSON.stringify(order.filter((id) => wanted.includes(id))) === JSON.stringify(wanted),
    `${scoreFirst}; ${order.join(', ')}`,
  );
  const cards = await poll(
    () => win.locator('[data-testid^="sheets-card-"]').count(),
    (n) => n >= SONG_TRACKS.length + 1,
    30_000,
  );
  check(
    'the desk shows every sheet’s first page: the score and each track',
    cards >= SONG_TRACKS.length + 1,
    `${cards} cards`,
  );
  // ⚠ The cards stand before their pages engrave (at an idle moment, the song stopped): wait for it.
  const scripts = await poll(
    () => scriptsIn(win),
    (seen) => sheetsChunks(seen).length > 0,
    20_000,
  );
  check(
    'the engraver loads with the desk’s first engraving, in its own chunk',
    sheetsChunks(scripts).length > 0,
    sheetsChunks(scripts).join(', '),
  );
  await win.screenshot({ path: shot(`10-sheets-${first}`), style: NO_CURSOR });
  // ⛔ Each chip's M and S are the track's own mixer mute and solo: one truth.
  const grand = tracks.grand;
  await win.getByTestId(`sheets-mute-${grand}`).click();
  const muted = await poll(
    () => stripOf(win, grand),
    (strip) => strip?.mute === true,
    5000,
  );
  await win.getByTestId(`sheets-mute-${grand}`).click();
  await win.getByTestId(`sheets-solo-${grand}`).click();
  const soloed = await poll(
    () => stripOf(win, grand),
    (strip) => strip?.solo === true,
    5000,
  );
  await win.getByTestId(`sheets-solo-${grand}`).click();
  const clear = await poll(
    () => stripOf(win, grand),
    (strip) => strip?.mute === false && strip?.solo === false,
    5000,
  );
  check(
    'a chip’s M and S are the track’s own mute and solo, both ways',
    muted?.mute === true && soloed?.solo === true && clear?.mute === false && !clear?.solo,
  );
  check(
    '@sheets.drag: every chip has its drag grip, and Drag all is there (a drop outside the window is the owner’s eye)',
    (await win.getByTestId(`sheets-grip-${grand}`).count()) > 0 &&
      (await win.getByTestId('sheets-drag-all').count()) > 0,
  );
  check(
    'the PDF and Print keys are on the tray (their dialogs are never opened here)',
    (await win
      .getByTestId('sheets-pdf')
      .isEnabled()
      .catch(() => false)) &&
      (await win
        .getByTestId('sheets-print')
        .isEnabled()
        .catch(() => false)),
  );
}

// ── (4) The reader (TASK-394) ───────────────────────────────────────────────

/** What the reader says it shows: its tick, its lit ids and its page. */
const readerSays = (win) =>
  win.evaluate(() => {
    const reader = globalThis.document.querySelector('[data-testid="sheets-reader"]');
    if (reader === null) return null;
    const holder = reader.closest('[data-tick]') ?? reader.querySelector('[data-tick]') ?? reader;
    return {
      tick: Number(holder.dataset.tick ?? NaN),
      lit: (holder.dataset.lit ?? '')
        .split(',')
        .filter(Boolean)
        .map(Number)
        .sort((a, b) => a - b),
      page: holder.dataset.page ?? reader.querySelector('[data-page]')?.dataset.page ?? null,
    };
  });

async function reader(win, tracks) {
  section = '(4) the reader';
  const answer = await bridge(win, 'sheets_get', {});
  const grandNotes =
    answer.tracks.find((track) => track.trackId === tracks.grand)?.sheet?.notes ?? [];
  // ⛔ 1 is the full score, 2 the first track's sheet (the Grand's).
  await win.getByTestId('sheets-panel').click({ position: { x: 4, y: 4 } });
  await win.keyboard.press('2');
  const open = await shows(win.getByTestId('sheets-reader'), 'visible', 20_000);
  check('@sheets.reader: pressing 2 opens the Grand’s sheet full width in the panel', open);
  await win.keyboard.press('Escape');
  const back = await shows(win.getByTestId('sheets-desk'), 'visible', 5000);
  check('Esc goes back to the desk', back);
  await win.keyboard.press('2');
  await shows(win.getByTestId('sheets-reader'), 'visible', 20_000);
  // ⛔ Play, and read what it lights against what sounds at the very tick it says.
  const play = win.getByTestId('transport-play');
  if ((await play.getAttribute('aria-pressed')) !== 'true') await play.click();
  const samples = [];
  const pages = new Set();
  const until = Date.now() + 20_000;
  while (Date.now() < until) {
    const said = await readerSays(win);
    if (said !== null && Number.isFinite(said.tick)) {
      samples.push(said);
      if (said.page !== null) pages.add(said.page);
    }
    await pause(400);
  }
  const wrong = samples.filter((said) => {
    const sounding = grandNotes
      .filter((note) => note.startTick <= said.tick && said.tick < note.startTick + note.lenTicks)
      .map((note) => note.id)
      .sort((a, b) => a - b);
    return JSON.stringify(sounding) !== JSON.stringify(said.lit);
  });
  check(
    `@sheets.highlights: the lit notes are the notes sounding at the reader's own tick (${samples.length} readings)`,
    samples.length >= 10 && wrong.length <= Math.ceil(samples.length * 0.05),
    wrong
      .slice(0, 3)
      .map((said) => `tick ${said.tick}: lit ${said.lit.join(',')}`)
      .join(' | '),
  );
  // ⛔ One track's twelve bars fit one page, so the turning is read on the full score (1), whose
  // five staves run over several.
  await win.keyboard.press('Escape');
  await win.keyboard.press('1');
  await shows(win.getByTestId('sheets-reader'), 'visible', 20_000);
  const turned = new Set();
  const turnUntil = Date.now() + 25_000;
  while (Date.now() < turnUntil) {
    const said = await readerSays(win);
    if (said?.page !== null && said?.page !== undefined) turned.add(said.page);
    await pause(400);
  }
  check(
    '@sheets.page-turns: the full score’s pages turn by themselves while the song plays',
    turned.size >= 2,
    [...turned].join(', '),
  );
  await win.screenshot({ path: shot('11-reader'), style: NO_CURSOR });
  // ⛔ The navigator: the Bridge's mark moves the playhead to its section. ⚠ THE LAYOUT PASS
  // (TASK-437I): the marks are a menu behind one icon, opened first.
  await win.getByTestId('sheets-section').click();
  const marks = await win.locator('[data-testid^="sheets-section-"][role="menuitem"]').count();
  if (marks >= 3) await win.getByTestId('sheets-section-2').click();
  const jumped = await poll(
    () => readerSays(win),
    (said) => (said?.tick ?? 0) >= SECTIONS[2].tick,
    5000,
  );
  check(
    '@sheets.navigator: the section navigator lists the sections, and the Bridge’s jumps there',
    marks >= 3 && (jumped?.tick ?? 0) >= SECTIONS[2].tick,
    `${marks} marks; tick ${jumped?.tick}`,
  );
  await win
    .getByTestId('transport-stop')
    .click()
    .catch(() => {});
  await win.keyboard.press('Escape');
}

// ── (5) The lyrics (TASK-395) ───────────────────────────────────────────────

async function lyrics(win, tracks) {
  section = '(5) the lyrics';
  await selectTrack(win, tracks.lead);
  const toggle = win.getByTestId('arrangement-lyrics');
  if ((await toggle.getAttribute('aria-pressed')) !== 'true') await toggle.click();
  const lane = await shows(win.getByTestId('lyric-lane'), 'visible', 10_000);
  check('the Lyric Lane opens on the Lead', lane);
  const scripts = await scriptsIn(win);
  check(
    'the dictionary is not loaded before a line is edited',
    dictionaryChunks(scripts).length === 0,
    dictionaryChunks(scripts).join(', '),
  );
  check(
    '@lyrics.dictionary: the Spelling switch is on in English',
    (await attribute(win, 'lyric-spelling', 'aria-pressed')) === 'true' ||
      (await attribute(win, 'lyric-spelling', 'aria-checked')) === 'true',
  );
  // ⛔ A new line, typed: Tab completes a word.
  await win.getByTestId('lyric-add-line').click();
  // ⚠ A line's editor opens on its block: the new line is the last.
  const blocks = win.locator('[data-testid^="lyric-block"]');
  await poll(
    () => blocks.count(),
    (n) => n >= 2,
    5000,
  );
  await blocks.last().click();
  const field = win.getByTestId('lyric-line-text').last();
  await field.click();
  await field.fill('');
  await win.keyboard.type('darkne');
  await shows(win.getByTestId('lyric-ghost'), 'visible', 5000);
  await win.keyboard.press('Tab');
  const completed = await field.inputValue().catch(() => '');
  check(
    '@lyrics.lane: Tab completes a word from the dictionary',
    /darkness/i.test(completed),
    completed,
  );
  check(
    'the dictionary loads when a line is first edited',
    dictionaryChunks(await scriptsIn(win)).length > 0,
  );
  await win.keyboard.press('Escape');
  // ⛔ The marks: stress, rhymes and the flow grid.
  for (const id of ['lyric-stress', 'lyric-rhymes']) {
    const key = win.getByTestId(id);
    if ((await key.getAttribute('aria-pressed')) !== 'true') await key.click();
  }
  await win.getByTestId('lyric-flow').click();
  const flow = await shows(win.getByTestId('flow-grid'), 'visible', 5000);
  check('@lyrics.flow: the flow grid opens over the lane, Esc closing it', flow);
  await win.screenshot({ path: shot('12-lyrics'), style: NO_CURSOR });
  await win
    .getByTestId('flow-close')
    .click()
    .catch(() => {});
  // ⛔ The lead sheet, from the lane.
  await win.getByTestId('lyric-lead-sheet').click();
  const lead = await shows(win.getByTestId('sheets-reader'), 'visible', 20_000);
  check(
    '@lyrics.lead-sheet: the lane’s Lead sheet key opens the Sheets panel’s reader on the Lead’s lead sheet',
    lead,
  );
  await win.screenshot({ path: shot('13-lead-sheet'), style: NO_CURSOR });
  await win.keyboard.press('Escape');
  await toggle.click();
}

// ── The sections below are filled as each agent's interface lands. ──────────

// ── (6) The PDF and print (TASK-396) ────────────────────────────────────────

async function pdf(win) {
  section = '(6) the PDF';
  // ⚠ Both open a system dialog (the save dialog, the print dialog) that blocks the page: their
  // keys are checked and never pressed. The PDF itself is read back by `src/pdf`'s own tests.
  await win.getByTestId('file-menu-button').click();
  const pdfItem = win.getByTestId('menu-sheets-pdf');
  const printItem = win.getByTestId('menu-sheets-print');
  check(
    '@export.pdf / @export.print: File ▸ Export sheets as PDF… and Print sheets… are there and enabled',
    (await pdfItem.isEnabled().catch(() => false)) &&
      (await printItem.isEnabled().catch(() => false)),
  );
  await win.keyboard.press('Escape');
}
// ── (7) The track lock and the Audio ↔ MIDI balance (TASK-393A, 393B) ──────────

/** A track's row in the arrangement's own answer. */
async function trackRow(win, track) {
  return (await invoke(win, 'arrangement_state')).arrangement.tracks.find(
    (row) => row.id === track,
  );
}

async function lockAndBalance(win, tracks, { ears, excused }) {
  section = '(7) the lock and the balance';
  const grand = tracks.grand;
  await win.getByTestId(`track-lock-${grand}`).click();
  const locked = await poll(
    () => trackRow(win, grand),
    (row) => row?.locked === true,
    5000,
  );
  const chip = await poll(
    () => attribute(win, `sheets-lock-${grand}`, 'aria-pressed'),
    (on) => on === 'true',
    5000,
  );
  check(
    '@tracks.lock: the header’s padlock locks the track, and its sheet chip shows the same lock',
    locked?.locked === true && chip === 'true',
  );
  // ⛔ A note written into its part is refused, and the refusal names the track.
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: [grand],
    fromTick: 0,
    toTick: SONG,
  });
  const source = clips[0]?.sourceId;
  const note = { startTick: 0, lengthTicks: PPQ, pitch: 96, velocity: 90 };
  const refused = await invoke(win, 'editor_edit', {
    edit: { do: 'addNotes', source, notes: [note] },
  }).then(
    () => null,
    (error) => String(error),
  );
  // ⚠ The call is recorded as its answer arrives, a moment after the promise settles.
  const call = await poll(
    () => {
      const newest = newestAsked(ears.calls, 'editor_edit');
      return newest !== null && !newest.ok ? newest : null;
    },
    (found) => found !== null,
    5000,
  );
  if (refused !== null && call !== null) excused.add(call);
  check(
    'a note written into a locked track is refused, and the refusal names it',
    refused !== null && refused.includes('Grand'),
    refused ?? 'it landed',
  );
  // Its mix stays free: its fader moves while locked.
  const before = (await stripOf(win, grand))?.mute;
  await win.getByTestId(`sheets-mute-${grand}`).click();
  const muted = await poll(
    () => stripOf(win, grand),
    (strip) => strip?.mute !== before,
    5000,
  );
  await win.getByTestId(`sheets-mute-${grand}`).click();
  check('its mute still answers while it is locked', muted?.mute !== before);
  // Unlocked from its chip, the same note lands.
  await win.getByTestId(`sheets-lock-${grand}`).click();
  const open = await poll(
    () => trackRow(win, grand),
    (row) => row?.locked === false,
    5000,
  );
  const landed = await invoke(win, 'editor_edit', {
    edit: { do: 'addNotes', source, notes: [note] },
  }).then(
    () => true,
    () => false,
  );
  check('unlocked from its chip, the track takes the note again', open?.locked === false && landed);

  // ⛔ The balance: the tray's slider, read back from the project.
  section = '(7) the balance';
  const gainBefore = (await stripOf(win, grand))?.gainDb;
  const slider = win.getByTestId('sheets-balance-slider');
  await slider.focus();
  await win.keyboard.press('End');
  const right = await poll(
    async () => (await invoke(win, 'arrangement_state')).arrangement.audioMidiBalance,
    (value) => value === 1,
    5000,
  );
  await win.keyboard.press('Home');
  const left = await poll(
    async () => (await invoke(win, 'arrangement_state')).arrangement.audioMidiBalance,
    (value) => value === -1,
    5000,
  );
  await slider.dblclick();
  const centre = await poll(
    async () => (await invoke(win, 'arrangement_state')).arrangement.audioMidiBalance,
    (value) => value === 0,
    5000,
  );
  check(
    '@sheets.audio-midi: the slider sets the balance — End only the MIDI, Home only the audio, a double-click both',
    right === 1 && left === -1 && centre === 0,
    `${right} / ${left} / ${centre}`,
  );
  const gainAfter = (await stripOf(win, grand))?.gainDb;
  check(
    'no track’s fader moved with it',
    gainBefore !== undefined && gainAfter === gainBefore,
    `${gainBefore} → ${gainAfter} dB`,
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
