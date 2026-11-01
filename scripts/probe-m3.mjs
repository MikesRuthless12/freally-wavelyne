#!/usr/bin/env node
/**
 * ⛔⛔ **PHASE M3, IN THE RELEASE WINDOW** — the stage, its instruments and
 * cameras, the instrument browser, the new devices, the drum grid,
 * Settings ▸ MIDI, the Pattern Rack, pattern mode and the new knob, driven
 * over CDP in the binary a user runs, in both themes, and the stage held to
 * the PRD's budgets (§ 7) while a busy song plays.
 *
 * ▶ The owner's check of a phase is the shipped window (`CLAUDE.md`: Reticle
 * cannot see it), and TASK-387's closeout runs this before M3's push and tag.
 *
 * What it drives, each a `PASS`/`FAIL` line, in this order:
 *
 * 1. **the start** (TASK-371, `@perf.startup`): the first run answered, and
 *    three.js not in the page (`window.__THREE__`, which three sets as it
 *    loads); the cold start itself is timed at the end, on a second launch;
 * 2. **the stage** (TASK-371, TASK-372): View ▸ Stage, `Mod+6` and the
 *    titlebar key; its empty state with an audio track selected (three still
 *    not loaded); its picker listing the MIDI tracks only; a MIDI track
 *    followed, three loaded then and only then, in a chunk of its own, the
 *    models served from inside the app; the picture moving while the song
 *    plays; the ruler's 280 px preview; a wheel over the timeline scrolling
 *    its tracks with the ruler held on screen; the arm hint;
 * 3. **the instruments** (TASK-373 to TASK-376, TASK-374A): the grand and the
 *    upright by their factory pianos, the steel guitar, the Electric Guitar
 *    into the Guitar Amp as the overdriven guitar, the pluck bass, the drum
 *    machine's pads and the studio kit — each the bridge's own `stage_get`
 *    answer, named on the stage, with its header's controls — and each control
 *    worked: the four pianos, key labels, finger numbers, Plays, Backing (the
 *    mixer's own solo), left-handed, strings, fret wire and the kit's hand;
 * 4. **the cameras** (TASK-377): `V` round every shot with the focus in the
 *    stage, `Shift+V` back, `V` still the arrangement's pointer outside it,
 *    Quality and Skin tone held;
 * 5. **the browser** (TASK-382, TASK-374A): the 1,648 instruments on their
 *    shelves in virtualised rows, an audition through the track's own notes, a
 *    star and Starred, PACK (its Export and ✕ within the pointer's reach,
 *    Export never pressed), My Sounds, and the Chains shelf's Load and its
 *    undo;
 * 6. **the devices** (TASK-378 to TASK-380): the Guitar Amp's tone curve and
 *    Granular Wash's stereo field, Crucible's envelope editor with an envelope switched on,
 *    the Drum Machine's face, and *Add samples…* on the drum machine and on
 *    Flint (checked, never pressed);
 * 7. **the drum grid** (TASK-380A, TASK-380B): drawn inside its room in the
 *    editor; its pad-named rows, velocity lane, Swing written to the pattern,
 *    a row's solo, the Drum Map;
 * 8. **Settings ▸ MIDI** (TASK-381, TASK-380C): How it plays (Chords reaching
 *    the backend) and the pad controller's Learn, cancelled by Esc, and Esc
 *    again closing Settings;
 * 9. **the budgets** (TASK-384, `@perf.frames`, `@perf.audio`): stage open →
 *    first frame, the frame rate's median and 5th percentile, the stage's
 *    share of the main thread, its draw calls and triangles, and the audio
 *    thread's own time per block (`audio_status`'s `load`: mean and peak as a
 *    share of the block, and late blocks) and its xruns, all while the song
 *    plays, against PRD § 7;
 * 10. **the Pattern Rack** (TASK-387B, `@patterns.new-row-edits`,
 *    `@patterns.steps`, `@patterns.place-all`): `Mod+2` puts it in the centre;
 *    *New pattern*, its glyph beside its words on one line, makes a pattern of
 *    every MIDI track, each row a part of its own, and opens it; a row added —
 *    the Steel track's, taken out with its ✕ and put back with Add row — owns a
 *    fresh part, its *Edit* opens it in the piano roll and its *Place* puts it
 *    at the playhead, one Ctrl+Z taking it back; steps clicked in that row land
 *    in the part (the backend's own `pattern_rack`); the drum machine's row
 *    opens out into a step row per pad, folds and opens, and a step on one of
 *    them lands; Bars, Grid and Swing reshape it, Swing reaching every part; and
 *    *Place pattern* puts every row on its own track at the playhead, each a
 *    reference to its part, one Ctrl+Z taking them all back;
 * 11. **pattern mode** (TASK-387C, `@patterns.play`): the Pattern / Song switch
 *    beside the transport — *Pattern* read back from `transport_listening`, the
 *    playhead to the pattern's start; Play loops it, the playhead inside its
 *    length in every snapshot and round at least once; the rack's playhead ring
 *    (`data-playing`, `--rack-step`) walking its steps; a step switched on while
 *    it plays in the part on the next read; Record refused while the switch says
 *    *Pattern*, before any take opens (pressed only with nothing armed); and
 *    *Song* putting the playhead back where the song had it;
 * 12. **the knob** (TASK-387D): the mixer's pan knobs and the drum machine's
 *    face photographed, the knob's atlas and pointer the theme's own files,
 *    decoded, and no request for one refused;
 * 13. **the other theme**: every stand, the Chains shelf, Settings ▸ MIDI and
 *    the drum grid shot again, and the rack, the switch and the knobs with
 *    them, the knob's art that theme's own; the guard (no console error, no
 *    refused IPC but the one Record refusal (11) asks for); then **the cold
 *    start** on a second launch, and the owner's folders untouched while the
 *    scratch profile kept the stage's settings.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row or the owner's ear:** the
 * native file dialogs (PACK's Export, *Add samples…*: a system dialog blocks
 * the page, so their buttons are checked and never pressed); a MIDI keyboard,
 * its wheels and a pad controller answering Learn; what the song sounds like;
 * the WebGL fallback (this window has WebGL2); and macOS's and Linux's WebKit,
 * which is TASK-385's and the WebKit leg's. ⚠ **The audio thread's threshold
 * with the stage open is the probe's own** (`AUDIO_MEAN_SHARE`): § 7 asks only
 * that it "holds its budget", and says so beside the number.
 *
 * ⚠ **And of TASK-387B and 387C, not drivable here:** what a step sounds like
 * — the audition a switched-on step plays, and a step heard on the next pass
 * (the probe reads the part, never the ear); a drag or a right-drag painting a
 * run (a pointer sweep the rack's own tests hold); and **the switch refused
 * mid-take**, because a take records the real input device into the song — so
 * its mirror is driven instead, Record refused while the switch says
 * *Pattern*, and only with nothing armed, where a refusal that failed still
 * opens no input. The knobs are judged by their files; how they look is the
 * owner's eye.
 *
 * # ⛔ HOW THE SONG IS MADE: THROUGH THE APP'S OWN COMMANDS
 *
 * No fixture file and no cargo. On the scratch profile's fresh session the
 * probe adds eight MIDI tracks (`mixer_add_track`, Track ▸ MIDI's command),
 * puts each one's instrument on it (`device_add`, the browser's *Add*), places
 * a four-bar pattern (`placePattern`) and writes its notes (`addNotes`, the
 * piano roll's door), flags the two drum tracks (`setDrumKit`) and loops the
 * four bars — a C–F–G–C progression played by a grand, an upright, a steel
 * guitar, a rock guitar, a bass, the drum machine and a kit at once.
 *
 * # ⛔ THE COLD START IS TIMED ON A SECOND LAUNCH, THE SPLASH SWITCHED OFF
 *
 * The splash holds the main window hidden for 3.9 s on purpose (PRD § 7), and a
 * hidden window paints nothing to time. So the run ends by switching the
 * splash off in Settings ▸ General (the producer's own switch, honoured once
 * the splash has played through, which the first run did) and launching again:
 * from the process's start, as Windows records it, to the main window's first
 * frame.
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile`, and the run checks the
 * owner's own two folders changed by not one file. It refuses to start while
 * an Wavelyne is open, and it opens the real audio device (no dummy backend
 * until Phase MR).
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m3.mjs <out>
 */

import { existsSync, mkdirSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

import {
  auditionHeard,
  auditionsSince,
  audioKept,
  backWhereItWas,
  changedFraction,
  checker,
  closePanel,
  differences,
  drawn,
  drawnWithin,
  firstRun,
  footprint,
  frameStats,
  freshProfile,
  fromMenu,
  glyphInline,
  guardLines,
  invoke,
  knobArtLoaded,
  listen,
  loadStats,
  loopedInside,
  MIN_LOAD_WINDOWS,
  mainWindow,
  newestAsked,
  openClip,
  openedPart,
  openPanel,
  openPanelCard,
  parkPointer,
  percentile,
  placedAt,
  pressable,
  processStart,
  refusedFor,
  ringWalked,
  selectTrack,
  setTheme,
  shapeIs,
  shows,
  standSaid,
  stepsLanded,
  undone,
  wheelKeptRuler,
} from './lib/probe-window.mjs';
import { ROOT } from './lib/files.mjs';
import { staleExeProblem } from './lib/release-inputs.mjs';
import { driveShippedApp, ownersProfile, scratchProfile, shippedExe } from './lib/shipped-app.mjs';

/** ⚠ Not one the other probes use (9223–9228, 9231–9233). */
const PORT = 9234;
/** ⚠ A first run on an empty profile: the splash, the EULA, a plugin scan with no cache. */
const BOOT_MS = 120_000;
/** How long the stage may take to stand: its code, three and a model, the first time. */
const STAND_MS = 30_000;
/** How long a device's face may take: the drum machine renders its kits once (≈ 0.8 s). */
const DEVICE_MS = 30_000;
/** How long PACK may take to render one one-shot. */
const PACK_MS = 60_000;

// ⛔ PRD § 7's numbers, each read from `docs/prd.md` (2026-10-31).
/** *Startup*: cold start to a usable arrangement. */
const COLD_MS = 3000;
/** *The stage*: stage open → first stage frame, the models cached. */
const OPEN_MS = 1500;
/** *The stage*: ≥ 60 fps at the median while a song plays (or the display's own rate, if lower). */
const FPS_MEDIAN = 60;
/** *The stage*: ≥ 50 fps at the 5th percentile. */
const FPS_P5 = 50;
/** *The stage*: UI-thread work ≤ 4 ms a frame. */
const UI_MS = 4;
/** *The stage*: ≤ 250 draw calls. */
const DRAW_CALLS = 250;
/** *The stage*: ≤ 1.5 M triangles. */
const TRIANGLES = 1_500_000;
/**
 * ⛔ *The stage*: "the audio thread holds its budget with the stage open
 * (TASK-384)" — and § 7 gives that budget no number for M3 (its 25 % p95 is
 * M6's busiest studio project, TASK-424). So, said here rather than made up
 * there: **no late block, and the mean under half the block** — the share
 * TASK-384A holds the busiest project's 95th percentile under. A late block is
 * one the device was handed after its own length (`audio_status`'s `late`).
 */
const AUDIO_MEAN_SHARE = 0.5;
/** How long the frame rate is measured for, the song playing. */
const MEASURE_MS = 5000;
/**
 * ⚠ How far apart `audio_status`'s `load` is read: each reading is the last
 * whole window, about a second of audio, so a little over one apart reads each
 * window once (`loadStats` drops one read twice).
 */
const LOAD_EVERY_MS = 1100;

/** The fleet's cursor kept out of every picture (`e2e/screenshot.css`, TASK-339). */
const NO_CURSOR = readFileSync(join(ROOT, 'e2e', 'screenshot.css'), 'utf8');

// ── The song ───────────────────────────────────────────────────────────────
const PPQ = 960;
const BAR = PPQ * 4;
const SONG = BAR * 4;
/** C, F, G, C — a bar each: the root and three tones above it. */
const CHORDS = [
  [48, 60, 64, 67],
  [53, 60, 65, 69],
  [55, 59, 62, 67],
  [48, 60, 64, 67],
];

/** Every bar's notes, `[start, length, pitch, velocity]`, as `write(chord, barStart, notes)` puts them. */
function everyBar(write) {
  const notes = [];
  CHORDS.forEach((chord, bar) => write(chord, bar * BAR, notes));
  return notes;
}

/** ⛔ Each part's notes. Busy on purpose: TASK-384's budgets are held on the busiest song. */
const PARTS = {
  // The grand: the left hand's root on every beat, the right hand's three tones on every eighth.
  piano: () =>
    everyBar(([root, ...tones], at, notes) => {
      for (let beat = 0; beat < 4; beat += 1) notes.push([at + beat * PPQ, PPQ - 60, root, 90]);
      for (let eighth = 0; eighth < 8; eighth += 1) {
        for (const tone of tones) {
          notes.push([at + (eighth * PPQ) / 2, PPQ / 2 - 40, tone, eighth % 2 === 0 ? 100 : 80]);
        }
      }
    }),
  // The upright: a line over the chords, a quarter at a time.
  melody: () =>
    everyBar(([, a, b, c], at, notes) => {
      [a, b, c, b].forEach((pitch, beat) =>
        notes.push([at + beat * PPQ, PPQ - 60, pitch + 12, 96]),
      );
    }),
  // The steel guitar: the chord strummed on every beat.
  strum: () =>
    everyBar((chord, at, notes) => {
      for (let beat = 0; beat < 4; beat += 1) {
        for (const pitch of chord) notes.push([at + beat * PPQ, PPQ - 80, pitch, 92]);
      }
    }),
  // The rock guitar: a power chord on every eighth.
  power: () =>
    everyBar(([root], at, notes) => {
      for (let eighth = 0; eighth < 8; eighth += 1) {
        for (const pitch of [root, root + 7, root + 12]) {
          notes.push([at + (eighth * PPQ) / 2, PPQ / 2 - 60, pitch, 100]);
        }
      }
    }),
  // The bass: the root an octave down, on every eighth.
  bass: () =>
    everyBar(([root], at, notes) => {
      for (let eighth = 0; eighth < 8; eighth += 1) {
        notes.push([at + (eighth * PPQ) / 2, PPQ / 2 - 40, root - 12, 100]);
      }
    }),
  // The drums: the kick on one and three, the snare on two and four, the closed hat on every eighth.
  beat: () =>
    everyBar((_, at, notes) => {
      for (let beat = 0; beat < 4; beat += 1) {
        notes.push([at + beat * PPQ, PPQ / 4, beat % 2 === 0 ? 36 : 38, 110]);
      }
      for (let eighth = 0; eighth < 8; eighth += 1) {
        notes.push([at + (eighth * PPQ) / 2, PPQ / 8, 42, eighth % 2 === 0 ? 90 : 70]);
      }
    }),
};

/**
 * ⛔ **The song's tracks**: each one's name, what is put on its rack in order
 * (`device_add`'s uids: the factory's instruments, then the stock effects),
 * its part, and whether it is a drum kit.
 */
const SONG_TRACKS = [
  { key: 'grand', name: 'Grand', devices: ['factory.grandpiano'], part: 'piano' },
  {
    key: 'upright',
    name: 'Upright',
    devices: ['factory.uprightpiano', 'granular'],
    part: 'melody',
  },
  { key: 'steel', name: 'Steel', devices: ['factory.guitar'], part: 'strum' },
  { key: 'lead', name: 'Lead', devices: ['factory.electricguitar', 'amp'], part: 'power' },
  { key: 'bass', name: 'Bass', devices: ['factory.pluckbass'], part: 'bass' },
  { key: 'machine', name: 'Machine', devices: ['bench'], part: 'beat', kit: true },
  { key: 'kit', name: 'Kit', devices: [], part: 'beat', kit: true },
  // ⚠ No part: Flint has no file until one is given, and this track is where
  // the Chains shelf's Load is tried (and undone).
  { key: 'sampler', name: 'Sampler', devices: ['flint'], part: null },
];

// ── What each track stands (`src/stage/StagePanel.tsx`, `GuitarControls.tsx`) ──
const SHARED = ['stage-instrument', 'stage-view-shot', 'stage-quality', 'stage-skin-tone'];
const PIANO = [...SHARED, 'stage-labels', 'stage-finger-numbers'];
const GUITAR = [...SHARED, 'stage-plays', 'stage-backing', 'stage-left-handed'];
const WIRE = ['stage-fret-wire', 'stage-fret-metal'];

/**
 * ⛔ **Every stand the probe asks for**: the track, the name the stage gives it
 * (an instrument's own, never translated — `PIANO_NAMES`, `FRETTED_NAMES`; the
 * drums' are translated, so they are told by their controls), the bridge's
 * answer (`stage_get`'s `stand`), the header's controls that must be there and
 * those that must not, and whether its picker offers the drums.
 */
const STANDS = [
  {
    key: 'grand',
    name: 'Grand Piano',
    stand: { kind: 'piano', piano: 'grand' },
    header: PIANO,
    absent: ['stage-plays'],
  },
  {
    key: 'upright',
    name: 'Upright Piano',
    stand: { kind: 'piano', piano: 'upright' },
    header: PIANO,
    absent: ['stage-plays'],
  },
  {
    key: 'steel',
    name: 'Guitar',
    stand: { kind: 'guitar', asset: 'guitar' },
    header: GUITAR,
    absent: ['stage-labels'],
  },
  {
    key: 'lead',
    name: 'Overdriven Guitar',
    stand: { kind: 'guitar', asset: 'overdriven' },
    header: [...GUITAR, ...WIRE],
    absent: ['stage-labels'],
  },
  {
    key: 'bass',
    name: 'Pluck Bass',
    stand: { kind: 'guitar', asset: 'pluckBass' },
    header: [...SHARED, 'stage-strings', 'stage-backing', 'stage-left-handed', ...WIRE],
    absent: ['stage-plays'],
  },
  {
    key: 'machine',
    name: null,
    stand: { kind: 'pads' },
    header: SHARED,
    absent: ['stage-labels', 'stage-finger-numbers', 'stage-kit-left-handed'],
    drums: true,
  },
  {
    key: 'kit',
    name: null,
    stand: { kind: 'kit' },
    header: [...SHARED, 'stage-kit-left-handed'],
    absent: ['stage-labels', 'stage-finger-numbers'],
    drums: true,
  },
];
const STAND = Object.fromEntries(STANDS.map((stand) => [stand.key, stand]));
/** The four pianos the Instrument picker offers, by id, as the stage names them. */
const PIANOS = {
  grand: 'Grand Piano',
  acoustic: 'Acoustic Piano',
  upright: 'Upright Piano',
  honkytonk: 'Honky-Tonk Piano',
};

/** The kick's note in the song's beat (`PARTS.beat`), whose row (7) shows in the velocity lane. */
const KICK = 36;

// ── The Pattern Rack and pattern mode (TASK-387B, TASK-387C) ──────────────
/** ⛔ The transport's subticks a tick — `src/state/arrangement.ts`'s `SUBTICKS_PER_TICK`. */
const SUBTICKS = 2 ** 16;
/**
 * ⛔ **Where (10) puts the song's playhead: bar 4.** Inside the song's loop,
 * and past the two bars the pattern is made, so pattern mode can never leave
 * the playhead where *Song* must give it back (`backWhereItWas`).
 */
const PLACE_AT = BAR * 3;
/** Far enough past every clip the song and the rack place. */
const FAR = SONG * 4;
/** The steps (10) clicks in a melodic row, from 0: the first bar's four beats. */
const BEATS = [0, 4, 8, 12];
/** The step (11) switches on while the pattern plays, from 0. */
const LIVE_STEP = 2;
/** The words Record's refusal carries while the switch says *Pattern* (`main.rs`). */
const PATTERN_RECORD_REFUSAL = 'Pattern mode is for listening';
/** How long (11) watches the pattern play for it to come round. */
const LOOP_MS = 12_000;

const OUT_ARG = process.argv[2];
if (OUT_ARG === undefined || OUT_ARG.startsWith('--')) {
  console.error('usage: node scripts/probe-m3.mjs <out folder>');
  process.exit(2);
}
const OUT = resolve(OUT_ARG);
const SHOTS = join(OUT, 'shots');
const PROFILE = join(OUT, 'profile');
const { results, check } = checker();
/** Where the run is, so a timeout says which section it stopped in. */
let section = 'the start';

const shot = (name) => join(SHOTS, `${name}.png`);
const pause = (ms) => new Promise((settle) => setTimeout(settle, ms));
const pct = (fraction) => `${(fraction * 100).toFixed(2)} %`;
const one = (value) => (value === null || value === undefined ? '—' : value.toFixed(1));
const base = (url) => decodeURIComponent(url.split('?')[0].split('/').pop() ?? url);
const same = (a, b) => a.length === b.length && a.every((value, at) => value === b[at]);

/** Reads `read()` until `done` says yes or `timeout` passes; answers the last value read. */
async function poll(read, done, timeout = 10_000) {
  const deadline = Date.now() + timeout;
  for (;;) {
    const value = await read();
    if (done(value) || Date.now() > deadline) return value;
    await pause(200);
  }
}

/** An attribute of a test id, or `null` where nothing carries it — never the locator's 30 s wait. */
async function attribute(win, testId, name) {
  const target = win.getByTestId(testId).first();
  return (await target.count()) === 0 ? null : target.getAttribute(name);
}

/** A test id's text, trimmed, or `''` where nothing carries it. */
async function textOf(win, testId) {
  const target = win.getByTestId(testId).first();
  return (await target.count()) === 0 ? '' : ((await target.textContent()) ?? '').trim();
}

/** The value a native `<select>` holds, or `null` where it is not drawn. */
async function selected(win, testId) {
  const target = win.getByTestId(testId).first();
  return (await target.count()) === 0 ? null : target.inputValue();
}

/** Every option a native `<select>` offers, by value. */
async function options(win, testId) {
  const target = win.getByTestId(testId).first();
  if ((await target.count()) === 0) return [];
  return target.evaluate((select) => [...select.options].map((option) => option.value));
}

/**
 * ⛔ Whether a key is offered — shown and enabled — waiting for it as long as
 * a device's face may take. ⚠ *Add samples…* is disabled until the device's
 * slots have been read (`SampleSlots.tsx`: `disabled={slots.length === 0}`),
 * so a look the moment the face appears caught it mid-read (run 7).
 */
async function offering(key) {
  return poll(
    async () => (await key.isVisible()) && (await key.isEnabled()),
    (yes) => yes,
    DEVICE_MS,
  );
}

/** Presses a switch (`role="switch"` or `aria-pressed`) and waits for it to say `on`. */
async function flip(win, testId, on, state = 'aria-checked') {
  await win.getByTestId(testId).click();
  const said = await poll(
    () => attribute(win, testId, state),
    (now) => now === String(on),
    5000,
  );
  return said === String(on);
}

/** The revision three announced as it loaded (`window.__THREE__`), or `null`: not loaded. */
function threeRevision(win) {
  return win.evaluate(() => globalThis.__THREE__ ?? null);
}

/** What the stage calls itself: what stands, and the track it follows (TASK-386). */
function stageName(win) {
  return attribute(win, 'stage', 'aria-label');
}

/**
 * ⛔ **The arrangement as a wheel meets it**: its own track scroll (the
 * headers' offset, which `Arrangement.tsx` writes as `translateY`), the
 * ruler's box, the part of its region on screen, and a point on the timeline
 * inside that part — or `null` where any is missing. What `wheelKeptRuler`
 * judges.
 */
function arrangementView(win) {
  return win.evaluate(() => {
    const doc = globalThis.document;
    const ruler = doc.querySelector('[data-testid="arrangement-ruler"]');
    const region = ruler?.closest('.wavelyne-region-body') ?? null;
    const inner = doc.querySelector('.wavelyne-arr-headers-inner');
    const canvas = doc.querySelector('[data-testid="arrangement-canvas"]');
    if (ruler === null || region === null || inner === null || canvas === null) return null;
    const offset = /translateY\((-?[\d.]+)px\)/.exec(inner.style.transform);
    const r = ruler.getBoundingClientRect();
    const c = region.getBoundingClientRect();
    const t = canvas.getBoundingClientRect();
    const top = Math.max(t.top, c.top);
    const bottom = Math.min(t.bottom, c.bottom);
    if (bottom - top < 8) return null;
    return {
      tracks: offset === null ? 0 : -Number(offset[1]),
      ruler: { top: r.top, bottom: r.bottom },
      clip: { top: c.top, bottom: c.bottom },
      timeline: { x: t.left + t.width * 0.6, y: (top + bottom) / 2 },
    };
  });
}

/**
 * ⛔ **The drum grid's room in the editor**: the grid's box and its direct
 * children's (`drawnWithin`'s input), and the heights of the editor and of the
 * automation and take lanes beside it.
 */
function gridRoom(win) {
  return win.evaluate(() => {
    const doc = globalThis.document;
    const box = (element) => {
      const { x, y, width, height } = element.getBoundingClientRect();
      return { x, y, width, height };
    };
    const tall = (selector) => {
      const element = doc.querySelector(selector);
      return element === null ? null : Math.round(element.getBoundingClientRect().height);
    };
    const grid = doc.querySelector('[data-testid="drum-grid"]');
    return {
      grid: grid === null ? null : box(grid),
      parts: [...(grid?.children ?? [])].map((part) => ({
        name: String(part.className).split(' ')[0] || part.tagName.toLowerCase(),
        box: box(part),
      })),
      editor: tall('[data-testid="region-editor"]'),
      automation: tall('[data-testid="editor-drums"] > .wavelyne-auto'),
      takes: tall('[data-testid="editor-drums"] > .wavelyne-comp'),
    };
  });
}

/** A picture of the stage panel, the fleet's cursor kept out. */
function shootStage(win, name) {
  return win.getByTestId('stage-panel').screenshot({ path: shot(name), style: NO_CURSOR });
}

/**
 * ⛔ **Waits for the stage's picture to hold still** — a crossfade between
 * stands, a model landing, a camera's glide. Still is two looks a quarter of a
 * second apart with under 0.1 % of the canvas changed. ⚠ Only with the song
 * stopped: a stage that plays never holds still.
 */
async function settledCanvas(win) {
  const canvas = win.getByTestId('stage-canvas');
  if ((await canvas.count()) === 0) return;
  let was = await canvas.screenshot({ style: NO_CURSOR });
  for (let tries = 0; tries < 24; tries += 1) {
    await pause(250);
    const now = await canvas.screenshot({ style: NO_CURSOR });
    if (changedFraction(was, now) < 0.001) return;
    was = now;
  }
}

/** How much of the stage's canvas changes over `ms`. */
async function stageMotion(win, ms) {
  const canvas = win.getByTestId('stage-canvas');
  const before = await canvas.screenshot({ style: NO_CURSOR });
  await pause(ms);
  return changedFraction(before, await canvas.screenshot({ style: NO_CURSOR }));
}

/**
 * ⛔ **Waits for `expect` to stand**: the stage on the page, its loading bar
 * gone, its name saying the instrument, every header control `expect` names
 * drawn and none it rules out, and its picker offering the drums or not. Then,
 * the song stopped, for the picture to hold still.
 */
async function standing(win, expect, { settle = true } = {}) {
  const want = {
    name: expect.name ?? null,
    header: expect.header ?? [],
    absent: expect.absent ?? [],
    drums: expect.drums === true,
  };
  const stood = await win
    .waitForFunction(
      ({ name, header, absent, drums }) => {
        const doc = globalThis.document;
        const stage = doc.querySelector('[data-testid="stage"]');
        if (stage === null || doc.querySelector('[data-testid="stage-loading"]') !== null) {
          return false;
        }
        if (name !== null && !(stage.getAttribute('aria-label') ?? '').includes(name)) return false;
        const has = (id) => doc.querySelector(`[data-testid="${id}"]`) !== null;
        if (!header.every(has) || absent.some(has)) return false;
        const picker = doc.querySelector('[data-testid="stage-instrument"]');
        const offersDrums = [...(picker?.options ?? [])].some((option) => option.value === 'pads');
        return offersDrums === drums;
      },
      want,
      { timeout: STAND_MS, polling: 100 },
    )
    .then(() => true)
    .catch(() => false);
  if (settle) await settledCanvas(win);
  return stood;
}

/** Follows `track` in the stage's picker and waits for `expect` to stand. */
async function follow(win, track, expect, how) {
  await win.getByTestId('stage-follow').selectOption(track);
  return standing(win, expect, how);
}

/** The header controls `expect` names that are not drawn, and those it rules out that are. */
async function headerOf(win, expect) {
  const missing = [];
  for (const id of expect.header) if ((await win.getByTestId(id).count()) === 0) missing.push(id);
  const extra = [];
  for (const id of expect.absent) if ((await win.getByTestId(id).count()) > 0) extra.push(id);
  return { missing, extra };
}

let asked = 0;
/** ⛔ **What the bridge stands for `track`** — `stage_get`, the one decision (`stand_of`). */
async function stageGet(win, track, more = {}) {
  asked += 1;
  const body = JSON.stringify({
    id: 30_000 + asked,
    command: 'stage_get',
    args: { trackId: track, ...more },
  });
  const answer = await invoke(win, 'score', { body });
  return answer?.ok?.song?.stand ?? null;
}

/** Is the bridge's `stand` the one `want` describes? */
function standIs(stand, want) {
  if (stand === null || stand.kind !== want.kind) return false;
  if (want.piano !== undefined) return stand.piano === want.piano;
  if (want.asset !== undefined) return stand.card?.asset === want.asset;
  return true;
}

/** Presses Play if it is not lit. ⚠ Answers false where no device is open: Play is disabled then. */
async function play(win) {
  const key = win.getByTestId('transport-play');
  if (!(await key.isEnabled())) return false;
  if ((await key.getAttribute('aria-pressed')) !== 'true') await key.click();
  return true;
}

/** Presses Stop, and waits for the transport to say it stopped. */
async function stop(win) {
  const key = win.getByTestId('transport-stop');
  if (await key.isEnabled()) await key.click();
  await poll(
    () => attribute(win, 'transport-play', 'aria-pressed'),
    (lit) => lit !== 'true',
    5000,
  );
}

/**
 * ⛔ **Puts `view` — `patterns` or `arrangement` — in the centre with `Mod+2`**,
 * the producer's chord, unless it is there already. Answers whether it is.
 *
 * ⚠ Out of any field first: `isTyping` gives a chord typed in an input or a
 * `<select>` to the field, and the rack's Bars, Grid and Add row are selects.
 */
async function centre(win, view) {
  const lit = (await attribute(win, 'panel-button-patterns', 'aria-pressed')) === 'true';
  if (lit !== (view === 'patterns')) {
    await win.evaluate(() => globalThis.document.activeElement?.blur?.());
    await win.keyboard.press('Control+2');
  }
  return shows(
    win.getByTestId(view === 'patterns' ? 'pattern-rack' : 'arrangement-canvas'),
    'visible',
    10_000,
  );
}

/**
 * ⛔ **A key's glyph and its words, as drawn**: the svg's box, and the box of
 * the label's own text — a range over its text nodes, never the label, which
 * holds the glyph too. What `glyphInline` judges.
 */
function keyGlyph(win, testId) {
  return win.getByTestId(testId).evaluate((key) => {
    const box = (rect) => ({ x: rect.x, y: rect.y, width: rect.width, height: rect.height });
    const label = key.querySelector('.wavelyne-hard-button-label');
    const glyph = label?.querySelector('svg') ?? null;
    const texts = [...(label?.childNodes ?? [])].filter(
      (node) => node.nodeType === 3 && (node.textContent ?? '').trim() !== '',
    );
    let words = null;
    if (texts.length > 0) {
      const range = globalThis.document.createRange();
      range.setStartBefore(texts[0]);
      range.setEndAfter(texts[texts.length - 1]);
      words = box(range.getBoundingClientRect());
    }
    return { glyph: glyph === null ? null : box(glyph.getBoundingClientRect()), words };
  });
}

/** What the editor region shows: its face (`roll`, `drums`, `audio`, `rack` or `none`) and its name. */
function editorShows(win) {
  return win.evaluate(() => {
    const doc = globalThis.document;
    const faces = [
      ['editor', 'roll'],
      ['editor-drums', 'drums'],
      ['editor-audio', 'audio'],
      ['editor-rack', 'rack'],
    ];
    const face = faces.find(([id]) => doc.querySelector(`[data-testid="${id}"]`) !== null);
    return {
      kind: face?.[1] ?? 'none',
      name: (doc.querySelector('[data-testid="editor-name"]')?.textContent ?? '').trim(),
    };
  });
}

/** The rack's playhead ring as the page wrote it: its `data-playing` and its `--rack-step`. */
function rackRing(win) {
  return win.evaluate(() => {
    const rack = globalThis.document.querySelector('[data-testid="pattern-rack"]');
    return rack === null
      ? { playing: null, step: null }
      : {
          playing: rack.getAttribute('data-playing'),
          step: rack.style.getPropertyValue('--rack-step').trim(),
        };
  });
}

/**
 * ⛔ **The knob's art as the page resolved it**, on the first knob under
 * `selector`: how many knobs it draws, and its atlas's and pointer's computed
 * backgrounds, each decoded for its natural width (0 for none). What
 * `knobArtLoaded` judges — ⚠ decoded here because a file the page already holds
 * is served from its cache, with no request on the wire to see answered.
 */
function knobArtIn(win, selector, name) {
  return win.evaluate(
    async ({ selector, name }) => {
      const root = globalThis.document.querySelector(selector);
      const knobs = root === null ? [] : [...root.querySelectorAll('.wavelyne-knob')];
      const layers = [];
      for (const [layer, part] of [
        ['knob_atlas', '.wavelyne-knob-cap'],
        ['knob_pointer', '.wavelyne-knob-pointer'],
      ]) {
        const element = knobs[0]?.querySelector(part) ?? null;
        const image =
          element === null ? 'none' : globalThis.getComputedStyle(element).backgroundImage;
        const url = /url\(["']?([^"')]+)["']?\)/.exec(image)?.[1] ?? null;
        let width = 0;
        if (url !== null) {
          const picture = new globalThis.Image();
          picture.src = url;
          width = await picture.decode().then(
            () => picture.naturalWidth,
            () => 0,
          );
        }
        layers.push({ layer, url, width });
      }
      return { name, knobs: knobs.length, layers };
    },
    { selector, name },
  );
}

/** ⛔ When a performance mark `name` was set after `since`, as ms after it — or `null`. */
function markAfter(win, name, since, timeout = STAND_MS) {
  return win
    .waitForFunction(
      ({ name, since }) => {
        const mark = globalThis.performance
          .getEntriesByName(name)
          .find((entry) => entry.startTime >= since);
        return mark === undefined ? false : { ms: mark.startTime - since };
      },
      { name, since },
      { timeout, polling: 50 },
    )
    .then((handle) => handle.jsonValue())
    .then((said) => Math.round(said.ms))
    .catch(() => null);
}

/** Opens the browser's list of places, stepping Back out of wherever it is. */
async function showPlaces(win) {
  await openPanel(win, 'explorer');
  for (let tries = 0; tries < 8; tries += 1) {
    if (await drawn(win, 'browser-categories')) return true;
    const back = win.getByTestId('explorer-back');
    if ((await back.count()) === 0 || (await back.isDisabled())) return false;
    await back.click();
    await pause(250);
  }
  return drawn(win, 'browser-categories');
}

/** How many a place says it holds, on the list of places. */
async function placeCount(win, place) {
  const count = win.getByTestId(`browser-place-${place}`).getByTestId('browser-place-count');
  if ((await count.count()) === 0) return Number.NaN;
  return Number(((await count.textContent()) ?? '').replace(/\D/g, ''));
}

/** Opens a place of the browser and waits for `ready` in it. */
async function openPlace(win, place, ready) {
  await showPlaces(win);
  await win.getByTestId(`browser-place-${place}`).click();
  return shows(win.getByTestId(ready), 'visible', 15_000);
}

/** The names on `track`'s rack, in order, as the backend has them. */
async function rackNames(win, track) {
  return (await invoke(win, 'device_rack', { track })).cards.map((card) => card.name);
}

/** Does a rack, by name, read as `devices` does (a chain's row: its devices in playing order)? */
function sameChain(names, devices) {
  return (
    names.length === devices.length &&
    devices.every((device, at) => names[at] === device || names[at]?.includes(device))
  );
}

/**
 * ⛔ **Opens a device's panel on `track`'s rack**: the track selected, the
 * editor on its rack, and the card `pick` chooses pressed *Open*. Answers the
 * card, or `null`.
 */
async function openDevice(win, track, pick) {
  if (!(await selectTrack(win, track))) return null;
  await openPanel(win, 'editor');
  await win.getByTestId('editor-tab-rack').click();
  if (!(await shows(win.getByTestId('device-rack')))) return null;
  const card = (await invoke(win, 'device_rack', { track })).cards.find(pick);
  if (card === undefined) return null;
  const open = win.getByTestId(`device-open-${card.id}`);
  if (!(await shows(open, 'visible', DEVICE_MS))) return null;
  // ⚠ Read once the rack has settled: mounting it draws the panel that was
  // open and closes it in the same breath (`DeviceRack.tsx`'s effect on its
  // track runs on mount too), so a read in between saw a panel about to go
  // (run 12). Two frames: the effect has run by the second.
  const settle = () =>
    win.evaluate(
      () =>
        new Promise((done) => {
          globalThis.requestAnimationFrame(() => globalThis.requestAnimationFrame(done));
        }),
    );
  const openNow = async () => {
    await settle();
    const order = await win.evaluate(() =>
      [
        ...globalThis.document.querySelectorAll(
          '[data-testid="device-rack"] [data-testid^="device-card-"], [data-testid="device-rack"] [data-testid^="device-panel-"]',
        ),
      ].map((element) => element.getAttribute('data-testid')),
    );
    return openPanelCard(order) === card.id;
  };
  // ⚠ Pressed only where its panel is not open already: Open closes an open
  // one (`openPanelCard`). Then waited for, open and still open.
  if (!(await openNow())) await open.click();
  await poll(openNow, (yes) => yes, DEVICE_MS);
  return card;
}

/**
 * ⛔ **The knob where a producer meets it** (TASK-387D): the mixer's pan knobs
 * and the drum machine's face on `machine`, each photographed in `theme` and
 * its art read (`knobArtIn`). ⚠ The mixer is put back as it was; the
 * arrangement must be in the centre, where `openDevice` selects the track.
 * Answers whether both were on screen, and the two surfaces.
 */
async function knobSurfaces(win, machine, theme) {
  const mixerWas = (await attribute(win, 'panel-button-mixer', 'aria-pressed')) === 'true';
  await openPanel(win, 'mixer');
  const pans = await shows(win.locator('[data-testid^="strip-pan-"]').first(), 'visible', 10_000);
  await parkPointer(win);
  if (pans) {
    await win
      .getByTestId('region-mixer')
      .screenshot({ path: shot(`12-mixer-knobs-${theme}`), style: NO_CURSOR });
  }
  const mixer = await knobArtIn(win, '[data-testid="region-mixer"]', "the mixer's pan knobs");
  if (!mixerWas) await closePanel(win, 'mixer');
  await openDevice(win, machine, (card) => card.domain === 'instrument');
  const face = await shows(win.getByTestId('drum-machine-face'), 'visible', DEVICE_MS);
  if (face) {
    await win
      .getByTestId('drum-machine-face')
      .screenshot({ path: shot(`12-drum-machine-knobs-${theme}`), style: NO_CURSOR });
  }
  const pads = await knobArtIn(win, '[data-testid="drum-machine-face"]', "the drum machine's face");
  return { shown: pans && face, surfaces: [mixer, pads] };
}

/** ⛔ The page's main-thread accounting, through the DevTools protocol — or `null`. */
async function mainThread(win) {
  try {
    const session = await win.context().newCDPSession(win);
    await session.send('Performance.enable');
    return {
      read: async () =>
        Object.fromEntries(
          (await session.send('Performance.getMetrics')).metrics.map((metric) => [
            metric.name,
            metric.value,
          ]),
        ),
      close: () => session.detach().catch(() => {}),
    };
  } catch {
    return null;
  }
}

/**
 * ⛔⛔ **THE FRAMES OVER `ms`**: every `requestAnimationFrame` the page gets,
 * read in the page, and the main thread's task time across them (CDP's
 * `TaskDuration`, seconds) per frame. ⚠ The rate is the page's: the stage draws
 * in its frames, so a stage that takes too long makes them late.
 */
async function measureFrames(win, cdp, ms) {
  const before = cdp === null ? null : await cdp.read();
  const times = await win.evaluate(
    (ms) =>
      new Promise((done) => {
        const seen = [];
        const end = globalThis.performance.now() + ms;
        const step = (at) => {
          seen.push(at);
          if (at < end) globalThis.requestAnimationFrame(step);
          else done(seen);
        };
        globalThis.requestAnimationFrame(step);
        // ⚠ A window that stops getting frames (minimised) answers what it had.
        globalThis.setTimeout(() => done(seen), ms + 3000);
      }),
    ms,
  );
  const after = cdp === null ? null : await cdp.read();
  const stats = frameStats(times);
  const taskMs =
    before === null || after === null || stats === null
      ? null
      : ((after.TaskDuration - before.TaskDuration) * 1000) / stats.frames;
  return { stats, taskMs };
}

/**
 * ⛔⛔ **THE AUDIO THREAD'S OWN TIME PER BLOCK WHILE `ms` PASSES** (G-1,
 * `@perf.audio`): `audio_status`'s `load` — the engine's own clock round
 * every block, one window a second, absent while no stream runs — read every
 * {@link LOAD_EVERY_MS} and summed by `loadStats`. `null` when no window was
 * read. ⚠ Read beside {@link measureFrames}, over the same seconds, and with
 * the stage closed too, so the two frame runs carry the same few calls.
 */
async function audioLoad(win, ms) {
  const readings = [];
  const end = Date.now() + ms;
  while (Date.now() + LOAD_EVERY_MS <= end) {
    await pause(LOAD_EVERY_MS);
    readings.push((await invoke(win, 'audio_status')).load);
  }
  return loadStats(readings);
}

/** A load as a share of its block, `—` for none. */
const ofBlock = (us, load) =>
  load === null || us === undefined ? '—' : `${((us / load.budgetUs) * 100).toFixed(1)} %`;

/**
 * ⛔⛔ **THE STAGE'S DRAW CALLS AND TRIANGLES, A FRAME AT A TIME, OVER `ms`.**
 *
 * ▶ The stage exposes no renderer counters to the page, so its own WebGL2
 * context — `getContext('webgl2')` on its canvas hands back the one three
 * made — has its draw calls counted where they happen: each `draw*` is wrapped
 * on the context object, counted, and passed through, and the wrappers are
 * taken off again at the end. ⚠ After the frame-rate window, so the counting
 * costs it nothing. Triangles are counted as drawn (every pass), so they are an
 * upper bound on the visible ones. `null` where there is no context to ask.
 *
 * ⛔ **A frame is one render, ended by its draw to the screen** (2026-10-31): the
 * stage's pipeline draws its shadows and the scene into render targets and ends
 * every render with one full-screen pass onto the canvas (`pipeline.ts`). Counted
 * between the probe's own animation frames instead, a tick where the stage's
 * callback and the probe's swapped places held two renders, and read 450 calls
 * for a frame of 225. The first frame, counted from mid-render, is dropped.
 */
function drawCalls(win, ms) {
  return win.evaluate(
    (ms) =>
      new Promise((done) => {
        const canvas = globalThis.document.querySelector('[data-testid="stage-canvas"]');
        const gl = canvas?.getContext('webgl2') ?? null;
        if (gl === null) {
          done(null);
          return;
        }
        let calls = 0;
        let triangles = 0;
        const frames = [];
        // Whether the draws go to the canvas: three binds its targets through the context.
        let toScreen = false;
        let first = true;
        const tally = (mode, count, instances = 1) => {
          calls += 1;
          if (mode === gl.TRIANGLES) triangles += Math.floor(count / 3) * instances;
          else if (mode === gl.TRIANGLE_STRIP || mode === gl.TRIANGLE_FAN) {
            triangles += Math.max(0, count - 2) * instances;
          }
          if (!toScreen) return;
          if (!first) frames.push([calls, triangles]);
          first = false;
          calls = 0;
          triangles = 0;
        };
        const bind = gl.bindFramebuffer;
        gl.bindFramebuffer = (target, framebuffer) => {
          if (target === gl.FRAMEBUFFER || target === gl.DRAW_FRAMEBUFFER) {
            toScreen = framebuffer === null;
          }
          return bind.call(gl, target, framebuffer);
        };
        const counted = {
          drawArrays: (args) => tally(args[0], args[2]),
          drawElements: (args) => tally(args[0], args[1]),
          drawArraysInstanced: (args) => tally(args[0], args[2], args[3]),
          drawElementsInstanced: (args) => tally(args[0], args[1], args[4]),
          drawRangeElements: (args) => tally(args[0], args[3]),
        };
        for (const [name, count] of Object.entries(counted)) {
          const original = gl[name];
          gl[name] = (...args) => {
            count(args);
            return original.apply(gl, args);
          };
        }
        let over = false;
        // ⚠ The context's own methods back, once, however the count ends.
        const finish = () => {
          if (over) return;
          over = true;
          for (const name of [...Object.keys(counted), 'bindFramebuffer']) delete gl[name];
          done(frames);
        };
        globalThis.setTimeout(finish, ms);
      }),
    ms,
  );
}

/**
 * ⛔ **The main window's first frame**, on the page's own clock: its first
 * contentful paint where the transport was already drawn when the probe
 * attached, or the frame it was first seen on. Answers `{ origin, at, how }`
 * (`origin` is `performance.timeOrigin`, epoch ms), or `null`.
 */
async function firstFrame(win) {
  await win.waitForSelector('#root', { state: 'attached', timeout: BOOT_MS });
  const now = await win.evaluate(() => ({
    origin: globalThis.performance.timeOrigin,
    painted:
      globalThis.performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? null,
    at: globalThis.performance.now(),
    ready: globalThis.document.querySelector('[data-testid="transport-play"]') !== null,
  }));
  if (now.ready && now.painted !== null) {
    return {
      origin: now.origin,
      at: now.painted,
      how: 'its first contentful paint (the transport drawn before the probe attached)',
    };
  }
  if (now.ready) {
    return {
      origin: now.origin,
      at: now.at,
      how: 'an upper bound: drawn before the probe attached',
    };
  }
  const seen = await win
    .waitForFunction(
      () =>
        globalThis.document.querySelector('[data-testid="transport-play"]') !== null && {
          at: globalThis.performance.now(),
        },
      null,
      { timeout: BOOT_MS, polling: 'raf' },
    )
    .then((handle) => handle.jsonValue())
    .catch(() => null);
  return seen === null
    ? null
    : { origin: now.origin, at: seen.at, how: 'the frame the transport was first seen on' };
}

/**
 * ⛔ **Builds the song through the app's own commands** (see the header) and
 * answers each track's id by its key, `audio` an audio track to select for the
 * stage's empty state.
 */
async function buildSong(win) {
  const ids = {};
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
    if (track.part === null) continue;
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
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setLoop', start: 0, end: SONG, enabled: true },
  });
  const { arrangement } = await invoke(win, 'arrangement_state');
  ids.audio = arrangement.tracks.find((each) => each.kind === 'audio')?.id;
  if (ids.audio === undefined) {
    const seam = await invoke(win, 'mixer_add_track', { kind: 'audio', name: 'Take' });
    ids.audio = seam.arrangement.tracks.find((each) => each.kind === 'audio')?.id;
  }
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
  freshProfile(PROFILE, join(PROFILE, '.probe-m3-profile'), 'scripts/probe-m3.mjs');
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
  /**
   * ⛔ The refusals this probe ASKS for, each excused from the guard by itself
   * once its own check has judged it the one asked — never by command or kind:
   * (11)'s Record while the switch says *Pattern*.
   */
  const excused = new Set();
  try {
    const win = await mainWindow(page, BOOT_MS);
    ears = listen(win);
    // ⛔ Every script and every model the page asks for from here on: what the
    // stage loads, and from where.
    const scripts = [];
    const models = [];
    win.on('request', (request) => {
      if (/\.m?js(\?|$)/.test(request.url())) scripts.push(request.url());
    });
    win.on('response', (response) => {
      if (/\.(glb|hdr)(\?|$)/.test(response.url())) {
        models.push({ url: response.url(), status: response.status() });
      }
    });
    // ⛔ And every knob render it asks for, with its answer (TASK-387D).
    const knobFiles = [];
    win.on('response', (response) => {
      if (/\/knob_[a-z]+\.webp(\?|$)/.test(response.url())) {
        knobFiles.push({ url: response.url(), status: response.status() });
      }
    });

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
    const origin = await win.evaluate(() => ({
      page: globalThis.performance.timeOrigin,
      painted:
        globalThis.performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? null,
      href: globalThis.location.origin,
    }));
    console.log(
      `  ▶ the first run: the main window's page began ${Math.round(origin.page - started)} ms ` +
        `after the process started, and first painted at ${one(origin.painted)} ms of it ` +
        '(shown only when the splash hands over)',
    );
    const startScripts = await win.evaluate(() => [
      ...new Set([
        ...[...globalThis.document.scripts].map((script) => script.src).filter(Boolean),
        ...globalThis.performance
          .getEntriesByType('resource')
          .map((entry) => entry.name)
          .filter((name) => /\.m?js(\?|$)/.test(name)),
      ]),
    ]);
    check(
      'three.js is not in the page at start',
      (await threeRevision(win)) === null,
      `${startScripts.length} scripts: ${startScripts.map(base).join(', ')}`,
    );
    await win.screenshot({ path: shot(`01-start-${first}`), style: NO_CURSOR });

    // ── (0) The song, through the app's own commands ──────────────────────
    section = '(0) the song';
    const tracks = await buildSong(win);
    const built = (await invoke(win, 'arrangement_state')).arrangement.tracks;
    const short = [];
    for (const track of SONG_TRACKS) {
      const row = built.find((each) => each.id === tracks[track.key]);
      const names = await rackNames(win, tracks[track.key]);
      const clips = row?.clipCount ?? 0;
      const ok =
        names.length === track.devices.length &&
        clips === (track.part === null ? 0 : 1) &&
        row?.drumKit === (track.kit === true);
      if (!ok) short.push(`${track.name}: [${names.join(', ')}], ${clips} clip(s)`);
    }
    check(
      `the song is built: ${SONG_TRACKS.length} MIDI tracks, each with its instrument, its notes and its kit flag`,
      short.length === 0,
      short.join(' | '),
    );

    // ── (2) The stage ─────────────────────────────────────────────────────
    section = '(2) the stage';
    const selectedAudio = await selectTrack(win, tracks.audio);
    await fromMenu(win, 'view', 'menu-view-stage');
    const panel = win.getByTestId('stage-panel');
    check(
      'View ▸ Stage opens the stage panel',
      (await shows(panel)) &&
        (await attribute(win, 'panel-button-stage', 'aria-pressed')) === 'true',
    );
    const empty = await shows(win.getByTestId('stage-empty'), 'visible', 5000);
    check(
      'with an audio track selected it asks for a MIDI track, mounts no stage and loads no three',
      selectedAudio &&
        empty &&
        (await win.getByTestId('stage-canvas').count()) === 0 &&
        (await threeRevision(win)) === null,
      selectedAudio ? '' : 'the audio track could not be selected',
    );
    await win.screenshot({ path: shot(`02-stage-empty-${first}`), style: NO_CURSOR });
    await win.getByTestId('arrangement-canvas').focus();
    await win.keyboard.press('Control+6');
    check('Mod+6 closes it', await shows(panel, 'detached', 5000));
    await win.keyboard.press('Control+6');
    check('Mod+6 opens it again', await shows(panel, 'visible', 5000));
    await win.getByTestId('panel-button-stage').click();
    const keyClosed = await shows(panel, 'detached', 5000);
    await win.getByTestId('panel-button-stage').click();
    check(
      "the titlebar's Stage key closes it and opens it",
      keyClosed && (await shows(panel, 'visible', 5000)),
    );
    const midiIds = built.filter((each) => each.kind === 'midi').map((each) => each.id);
    const listed = await options(win, 'stage-follow');
    check(
      'its picker lists the MIDI tracks only, after the selected track',
      listed[0] === '' && same(listed.slice(1).toSorted(), midiIds.toSorted()),
      `${listed.length - 1} listed, ${midiIds.length} MIDI tracks of ${built.length}`,
    );
    const beforeStage = new Set([...startScripts, ...scripts]);
    const asking = await win.evaluate(() => globalThis.performance.now());
    const stood = await follow(win, tracks.grand, STAND.grand);
    const firstStageFrame = await markAfter(win, 'handscore:first-stage-frame', asking);
    const revision = await threeRevision(win);
    const lazy = [...new Set(scripts.filter((url) => !beforeStage.has(url)))];
    check(
      `following a MIDI track stands the stage: the Grand Piano, three r${revision ?? '?'} loaded then and only then`,
      stood && revision !== null && lazy.length > 0,
      `${await stageName(win)}; scripts loaded for it: ${lazy.map(base).join(', ') || 'none'}`,
    );
    console.log(
      `  ▶ follow → first stage frame, three and the models loading for the first time: ${firstStageFrame ?? '—'} ms`,
    );
    const foreign = models.filter((model) => !model.url.startsWith(origin.href));
    const refused = models.filter((model) => model.status >= 400);
    check(
      `the models are served from inside the app (${models.length} so far, from ${origin.href})`,
      models.length > 0 && foreign.length === 0 && refused.length === 0,
      [...foreign, ...refused].map((model) => `${base(model.url)} ${model.status}`).join(', '),
    );
    await shootStage(win, `02-stage-grand-${first}`);
    // ⚠ Live only on the armed track (TASK-381's stage half): the probe arms
    // nothing, so the hint shows unless the session armed the grand itself.
    const grandArmed = built.find((each) => each.id === tracks.grand)?.armed === true;
    check(
      'the stage is live only on the armed track, and otherwise says to arm it',
      (await drawn(win, 'stage-arm-hint')) === !grandArmed,
      grandArmed ? 'the grand is armed: no hint wanted' : '',
    );

    await parkPointer(win);
    const still = await stageMotion(win, 400);
    await invoke(win, 'transport_locate', { subticks: 0 });
    const rolling = await play(win);
    const from = (await invoke(win, 'audio_status')).position;
    await pause(1200);
    const moving = rolling ? await stageMotion(win, 400) : 0;
    const to = (await invoke(win, 'audio_status')).position;
    await shootStage(win, `02-stage-playing-${first}`);
    await stop(win);
    check(
      "play: the transport runs and the stage's picture moves with the song",
      rolling && to > from && moving > Math.max(0.003, still * 3),
      rolling
        ? `${pct(moving)} of the canvas changed in 400 ms playing, ${pct(still)} stopped; the playhead ${from} → ${to}`
        : 'Play is disabled: no audio device is open',
    );
    console.log(
      '  ⚠ the stage exposes no tick or sounding notes to the page, so "the hands move" is read off its picture',
    );

    const rulerKey = win.getByTestId('arrangement-ruler');
    const ruler = await rulerKey.boundingBox();
    if (ruler !== null) {
      // ⛔ Hovered where the ruler is drawn, as a pointer meets it: brought on
      // screen as any pointer gesture is, and the point the ruler's own
      // (`hover`'s hit-target check). ⚠ Never the box measured beforehand: the
      // arrangement's region scrolls (the focus above scrolled it 70 px in the
      // 0.9.0 release window, 2026-10-31), and the hover landed on its header.
      const hovered = await rulerKey
        .hover({ position: { x: ruler.width * 0.3, y: ruler.height / 2 }, timeout: 5000 })
        .then(
          () => true,
          () => false,
        );
      const preview = win.getByTestId('stage-preview');
      const shown = hovered && (await shows(preview, 'visible', 5000));
      const tick = shown ? Number(await preview.getAttribute('data-tick')) : Number.NaN;
      // ⛔ 280 px is the preview's own width, its frame and its padding
      // included (`Preview.tsx`'s `PREVIEW_W`, Handscore's `Transport.tsx`
      // alike), and its canvas 280 pixels across; the picture inside the
      // padding is drawn a little narrower.
      const canvas = shown
        ? await preview.evaluate((element) => ({
            width: element.querySelector('canvas')?.getAttribute('width') ?? null,
            drawn: Math.round(element.getBoundingClientRect().width),
          }))
        : null;
      check(
        "hovering the ruler shows the stage's 280 px preview at the tick under the pointer",
        shown && tick > 0 && canvas?.width === '280' && Math.abs(canvas.drawn - 280) <= 2,
        shown
          ? `tick ${tick}, the preview ${canvas?.drawn} px wide, its canvas ${canvas?.width} pixels`
          : hovered
            ? 'no preview'
            : "the ruler could not be hovered: out of the pointer's reach",
      );
      await win.screenshot({ path: shot(`02-ruler-preview-${first}`), style: NO_CURSOR });
      await parkPointer(win);
      check('leaving the ruler takes it away', await shows(preview, 'detached', 3000));
    } else {
      check("hovering the ruler shows the stage's 280 px preview", false, 'no ruler on screen');
    }

    // ⛔⛔ A wheel over the timeline, the stage open and the arrangement short:
    // the tracks scroll, and the ruler and the toolbar above it stay where they
    // are (`wheelKeptRuler`). ▶ Found by the ruler's hover in the 0.9.0 release
    // window (2026-10-31): the region scrolled with the tracks.
    const wheelAt = await arrangementView(win);
    let wheeled = null;
    if (wheelAt !== null) {
      await win.mouse.move(wheelAt.timeline.x, wheelAt.timeline.y);
      await win.mouse.wheel(0, 120);
      wheeled = await poll(
        () => arrangementView(win),
        (now) => now !== null && now.tracks !== wheelAt.tracks,
        2000,
      );
      await win.screenshot({ path: shot(`02-timeline-wheel-${first}`), style: NO_CURSOR });
      // ⚠ Back as it was, by the same gesture.
      await win.mouse.wheel(0, -120);
      await poll(
        () => arrangementView(win),
        (now) => now !== null && now.tracks === wheelAt.tracks,
        2000,
      );
      await parkPointer(win);
    }
    const wheelKept = wheelKeptRuler({ before: wheelAt, after: wheeled });
    check(
      'a wheel over the timeline scrolls its tracks, the ruler and the toolbar held on screen',
      wheelKept.ok,
      wheelKept.why,
    );

    // ── (3) The instruments ───────────────────────────────────────────────
    section = '(3) the instruments';
    for (const expect of STANDS) {
      const stands = await follow(win, tracks[expect.key], expect);
      const answer = await stageGet(win, tracks[expect.key]);
      const { missing, extra } = await headerOf(win, expect);
      check(
        `${SONG_TRACKS.find((track) => track.key === expect.key).name}: the bridge stands ${standSaid(expect.stand)}, named on the stage, its header's controls drawn`,
        stands && standIs(answer, expect.stand) && missing.length === 0 && extra.length === 0,
        `stage_get ${standSaid(answer)}; "${await stageName(win)}"` +
          (missing.length > 0 ? `; missing ${missing.join(', ')}` : '') +
          (extra.length > 0 ? `; not wanted ${extra.join(', ')}` : ''),
      );
      await shootStage(win, `03-stand-${expect.key}-${first}`);
    }

    // The grand: the four pianos, the key labels, the finger numbers.
    await follow(win, tracks.grand, STAND.grand);
    const pianos = [];
    for (const [id, name] of Object.entries(PIANOS)) {
      await win.getByTestId('stage-instrument').selectOption(id);
      if (await standing(win, { ...STAND.grand, name })) pianos.push(id);
    }
    await win.getByTestId('stage-instrument').selectOption('');
    check(
      "the Instrument picker stands each of the four pianos, and back to the track's own",
      pianos.length === 4 && (await standing(win, STAND.grand)),
      `stood: ${pianos.join(', ')}`,
    );
    await win.getByTestId('stage-labels').selectOption('white');
    const labels = await selected(win, 'stage-labels');
    const numbers = await flip(win, 'stage-finger-numbers', true);
    await settledCanvas(win);
    await shootStage(win, `03-labels-white-numbers-${first}`);
    check(
      'key labels on the white keys and finger numbers on, each kept on this machine',
      labels === 'white' && numbers,
      `labels ${labels}`,
    );

    // The steel guitar: Plays, Backing, left-handed.
    await follow(win, tracks.steel, STAND.steel);
    const plays = [];
    for (const part of ['melody', 'counter', 'chords']) {
      await win.getByTestId('stage-plays').selectOption(part);
      plays.push(
        await poll(
          () => selected(win, 'stage-plays'),
          (now) => now === part,
          10_000,
        ),
      );
    }
    check(
      'Plays: Melody, Counter and Chords, each answered by the bridge',
      same(plays, ['melody', 'counter', 'chords']),
      plays.join(' → '),
    );
    const soloOf = async (track) =>
      (await invoke(win, 'arrangement_state')).arrangement.tracks.find((each) => each.id === track)
        ?.soloed ?? null;
    const backingOff = await flip(win, 'stage-backing', false);
    const soloed = await poll(
      () => soloOf(tracks.steel),
      (now) => now === true,
      5000,
    );
    const backingOn = await flip(win, 'stage-backing', true);
    const unsoloed = await poll(
      () => soloOf(tracks.steel),
      (now) => now === false,
      5000,
    );
    check(
      "Backing off solos the followed track (the mixer's own solo), and on again lets it go",
      backingOff && soloed === true && backingOn && unsoloed === false,
      `soloed ${soloed} → ${unsoloed}`,
    );
    const lefty = await flip(win, 'stage-left-handed', true);
    await settledCanvas(win);
    await shootStage(win, `03-left-handed-${first}`);
    const righty = await flip(win, 'stage-left-handed', false);
    check('Left-handed mirrors the player and back', lefty && righty);

    // The rock guitar: its fret wire.
    await follow(win, tracks.lead, STAND.lead);
    const profiles = await options(win, 'stage-fret-wire');
    const metals = await options(win, 'stage-fret-metal');
    const wireWas = [
      await selected(win, 'stage-fret-wire'),
      await selected(win, 'stage-fret-metal'),
    ];
    await win.getByTestId('stage-fret-wire').selectOption('vintage');
    await win.getByTestId('stage-fret-metal').selectOption('stainlessSteel');
    const wire = [await selected(win, 'stage-fret-wire'), await selected(win, 'stage-fret-metal')];
    await win.getByTestId('stage-fret-wire').selectOption(wireWas[0]);
    await win.getByTestId('stage-fret-metal').selectOption(wireWas[1]);
    check(
      "the fret wire's profile and metal, chosen and held",
      profiles.length === 4 && metals.length === 2 && same(wire, ['vintage', 'stainlessSteel']),
      `built ${wireWas.join(' / ')}; chosen ${wire.join(' / ')}`,
    );

    // The bass: four strings or five.
    await follow(win, tracks.bass, STAND.bass);
    await win.getByTestId('stage-strings').selectOption('5');
    const five = await poll(
      () => selected(win, 'stage-strings'),
      (now) => now === '5',
      10_000,
    );
    const fiveStand = await stageGet(win, tracks.bass, { strings: 5 });
    await win.getByTestId('stage-strings').selectOption('4');
    const four = await poll(
      () => selected(win, 'stage-strings'),
      (now) => now === '4',
      10_000,
    );
    check(
      'Strings: five stands the five-string bass, four the four',
      five === '5' && four === '4' && fiveStand?.card?.model === 'pluckBass5',
      `five → ${standSaid(fiveStand)}`,
    );

    // The drums: what the picker offers, and the kit's hand.
    await follow(win, tracks.machine, STAND.machine);
    const drumChoices = await options(win, 'stage-instrument');
    check(
      'for a drum track the Instrument picker offers the pad controller and the kit, never a piano',
      same(drumChoices, ['', 'pads', 'kit']),
      drumChoices.join(', '),
    );
    await follow(win, tracks.kit, STAND.kit);
    const kitLefty = await flip(win, 'stage-kit-left-handed', true);
    await settledCanvas(win);
    await shootStage(win, `03-kit-left-handed-${first}`);
    const kitRighty = await flip(win, 'stage-kit-left-handed', false);
    check("the kit's Left-handed switch mirrors the drummer and back", kitLefty && kitRighty);
    // ⛔ The sticks in the drummer's hands, seen close (the owner, 2026-10-31: *"the drumsticks
    // aren't in the drummers hands"*, on the kit's Hands shot after the switch went on and off).
    const kitShots = await options(win, 'stage-view-shot');
    const handsShot = kitShots.find((shot) => /hand/i.test(shot));
    if (handsShot) {
      await win.getByTestId('stage-view-shot').selectOption(handsShot);
      await settledCanvas(win);
      await shootStage(win, `03-kit-hands-${first}`);
      await win.getByTestId('stage-view-shot').selectOption(kitShots[0]);
      await settledCanvas(win);
    }

    // ── (4) The cameras ───────────────────────────────────────────────────
    section = '(4) the cameras';
    await follow(win, tracks.grand, STAND.grand);
    const shots = await options(win, 'stage-view-shot');
    await win.getByTestId('stage-view-shot').selectOption(shots[0]);
    await settledCanvas(win);
    await win.getByTestId('stage').focus();
    const walked = [await selected(win, 'stage-view-shot')];
    for (let step = 1; step < shots.length; step += 1) {
      await win.keyboard.press('v');
      walked.push(
        await poll(
          () => selected(win, 'stage-view-shot'),
          (now) => now === shots[step],
          3000,
        ),
      );
      // ⚠ The 1.4 s glide, then the picture.
      await pause(1600);
      await shootStage(win, `04-view-${walked.at(-1)}-${first}`);
    }
    check(
      'with the focus in the stage, V walks every shot of what stands',
      shots.length >= 3 && same(walked, shots),
      `${walked.join(' → ')} (offered: ${shots.join(', ')})`,
    );
    await win.keyboard.press('Shift+V');
    const back = await poll(
      () => selected(win, 'stage-view-shot'),
      (now) => now === shots[shots.length - 2],
      3000,
    );
    check('Shift+V steps back one', back === shots[shots.length - 2], `${walked.at(-1)} → ${back}`);
    const held = await selected(win, 'stage-view-shot');
    await win.getByTestId('arrangement-canvas').focus();
    await win.keyboard.press('b');
    const blade = await attribute(win, 'arrangement-canvas', 'data-tool');
    await win.keyboard.press('v');
    const pointer = await attribute(win, 'arrangement-canvas', 'data-tool');
    const unmoved = await selected(win, 'stage-view-shot');
    check(
      "outside the stage V is still the arrangement's pointer, and the stage's view stays",
      blade === 'blade' && pointer === 'pointer' && unmoved === held,
      `B → ${blade}, V → ${pointer}; the view ${held} → ${unmoved}`,
    );
    await win.getByTestId('stage-view-shot').selectOption(shots[0]);
    await win.getByTestId('stage-quality').selectOption('high');
    await win.getByTestId('stage-skin-tone').selectOption('4');
    const quality = await selected(win, 'stage-quality');
    const tone = await selected(win, 'stage-skin-tone');
    await settledCanvas(win);
    await shootStage(win, `04-high-tone-4-${first}`);
    check(
      'Quality High and Skin tone 4, each held',
      quality === 'high' && tone === '4',
      `quality ${quality}, tone ${tone}`,
    );

    // ── (5) The browser ───────────────────────────────────────────────────
    section = '(5) the browser';
    await selectTrack(win, tracks.grand);
    await showPlaces(win);
    const shelves = {};
    for (const place of ['instruments', 'expansion', 'expansion2', 'expansion3', 'expansion4']) {
      shelves[place] = await placeCount(win, place);
    }
    const library = Object.values(shelves).reduce((sum, count) => sum + count, 0);
    check(
      `the five instrument shelves hold all ${library.toLocaleString('en')} instruments`,
      library === 1648,
      Object.entries(shelves)
        .map(([place, count]) => `${place} ${count}`)
        .join(', '),
    );
    const starredBefore = await placeCount(win, 'starred');
    await openPlace(win, 'instruments', 'browser-devices');
    const rows = await win.evaluate(() => {
      const list = globalThis.document.querySelector('[data-testid="browser-devices"]');
      return {
        drawn: list?.querySelectorAll('[data-virtual-row]').length ?? 0,
        size: Number(list?.querySelector('[role="option"]')?.getAttribute('aria-setsize') ?? 0),
      };
    });
    check(
      `the Instruments shelf is virtualised: ${rows.drawn} rows drawn of ${rows.size}`,
      rows.size === shelves.instruments && rows.drawn > 0 && rows.drawn < rows.size,
    );
    await win.screenshot({ path: shot(`05-browser-instruments-${first}`), style: NO_CURSOR });

    const firstRow = win.locator('[data-testid="browser-devices"] [role="option"]').first();
    const heardId = await firstRow.getAttribute('data-type-id');
    const askedFrom = ears.asked.length;
    await firstRow.click();
    // ⛔⛔ F3P-2, round three: **the NEWEST audition's answer, once every one
    // asked has answered and nothing new for a second** — never the first call
    // on the wire. ▶ The pointer resting on the row before the click starts a
    // render the click overtakes, which answers `{ stale: true }` with a 200;
    // and the check passed on any call not refused, so that — or a `null`,
    // nothing to play — passed as the track heard. ⚠ The newest by when it was
    // asked (`newestAsked`), since an overtaken render can answer last; judged
    // on its answer (`heardTheTrack`): the music's length and the track's notes.
    // ⛔ R5C-11, round five: the answers to what was asked SINCE the click, so
    // the hover's late answer cannot settle the wait; and a wait that ran out of
    // time fails (`auditionHeard`).
    const auditions = () => auditionsSince(ears, askedFrom, 'preview_on_track');
    let answeredSoFar = -1;
    let quietSince = Date.now();
    const settled = await poll(
      () => {
        const { asked, answered } = auditions();
        if (answered.length !== answeredSoFar) {
          answeredSoFar = answered.length;
          quietSince = Date.now();
        }
        return asked > 0 && answered.length >= asked && Date.now() - quietSince >= 1000;
      },
      (done) => done,
      20_000,
    );
    const heard = auditionHeard(settled, auditions().answered, 'preview_on_track');
    check(
      `a click on ${heardId} with the Grand selected auditions the track's own notes through it`,
      heard.ok,
      heard.why,
    );
    await invoke(win, 'preview_stop');

    const star = win.locator('[data-testid^="browser-star-factory."]').first();
    const starId = ((await star.getAttribute('data-testid')) ?? '').slice('browser-star-'.length);
    const lit = await flip(win, `browser-star-${starId}`, true, 'aria-pressed');
    await showPlaces(win);
    const starredNow = await poll(
      () => placeCount(win, 'starred'),
      (count) => count === starredBefore + 1,
      5000,
    );
    await win.getByTestId('browser-place-starred').click();
    const inStarred = await shows(win.getByTestId(`browser-device-${starId}`));
    await win.screenshot({ path: shot(`05-browser-starred-${first}`), style: NO_CURSOR });
    check(
      `a star lights on ${starId} and lists it in Starred`,
      lit && starredNow === starredBefore + 1 && inStarred,
      `Starred ${starredBefore} → ${starredNow}`,
    );
    // ⚠ Unstarred on its shelf, where its row stays drawn: in Starred the row
    // leaves the list the moment its star goes out.
    await openPlace(win, 'instruments', 'browser-devices');
    const unlit = await flip(win, `browser-star-${starId}`, false, 'aria-pressed');
    await showPlaces(win);
    const starredAfter = await poll(
      () => placeCount(win, 'starred'),
      (count) => count === starredBefore,
      5000,
    );
    check(
      'unstarring takes it off Starred',
      unlit && starredAfter === starredBefore,
      `Starred ${starredNow} → ${starredAfter}`,
    );

    await openPlace(win, 'instruments', 'browser-devices');
    const slots = () => win.locator('[data-testid="pack-slots"] > li').count();
    const packed = await slots();
    await win.getByTestId(`browser-pack-${starId}`).click();
    const landed = await shows(win.getByTestId(`pack-slot-${packed}`), 'visible', PACK_MS);
    // ⛔ Ready is a key the pointer can press — judged by a trial press
    // (`pressable`), never pressed: a system dialog.
    const exportKey = win.getByTestId('pack-export');
    const exportReach = landed ? await pressable(exportKey) : { ok: false, why: '' };
    const exportReady = landed && (await exportKey.isEnabled()) && exportReach.ok;
    /** The pack's section as drawn: the height it shows and the height it holds. */
    const packSize = async () => {
      const pack = win.getByTestId('pack');
      if ((await pack.count()) === 0) return '';
      const { shown, holds } = await pack.evaluate((section) => ({
        shown: Math.round(section.clientHeight),
        holds: section.scrollHeight,
      }));
      return `the pack ${shown} px tall, holding ${holds} px`;
    };
    await win.screenshot({ path: shot(`05-browser-pack-${first}`), style: NO_CURSOR });
    check(
      `PACK: ${starId}'s one-shot lands in the pack, and Export is ready to press (not pressed: a system dialog)`,
      landed && exportReady,
      [
        await textOf(win, 'pack-count'),
        await textOf(win, 'pack-problem'),
        await textOf(win, 'pack-silent'),
        exportReach.ok ? '' : `Export ${exportReach.why}; ${await packSize()}`,
      ]
        .filter(Boolean)
        .join('; '),
    );
    if (landed) {
      // ⛔ Pressed only where the pointer reaches it: a ✕ under the pack's own
      // heading is a finding, never a forced press (the 0.9.0 release window,
      // 2026-10-31).
      const remove = win.getByTestId(`pack-remove-${packed}`);
      const removeReach = await pressable(remove);
      if (removeReach.ok) await remove.click();
      check(
        "PACK's ✕ takes it out again",
        removeReach.ok && (await shows(win.getByTestId(`pack-slot-${packed}`), 'detached', 10_000)),
        removeReach.ok ? '' : `the ✕ ${removeReach.why}; ${await packSize()}`,
      );
    }

    await openPlace(win, 'sounds', 'sounds-save-form');
    await win.getByTestId('sound-name').fill('Probe Grand');
    await win.getByTestId('sound-category').fill('Probe');
    // ⛔ Pressed only when it can be: a Save key left off (no MIDI track selected) is a FAIL
    // with its reason, never a 30 s abort that leaves the budgets in (9) unmeasured.
    const saveKey = win.getByTestId('sound-save');
    const canSave = await saveKey.isEnabled();
    if (canSave) await saveKey.click();
    const saved = canSave && (await shows(win.getByTestId('sounds-saved')));
    const sound = win.locator('[data-testid="sounds-list"] [data-sound]').first();
    const soundId =
      saved && (await sound.count()) > 0 ? await sound.getAttribute('data-sound') : null;
    await win.screenshot({ path: shot(`05-browser-sounds-${first}`), style: NO_CURSOR });
    check(
      "My Sounds: the Grand's instrument saved under a name and a folder, and listed",
      saved && soundId !== null,
      !canSave
        ? `Save is off: ${(await saveKey.getAttribute('title')) ?? ''}`
        : soundId === null
          ? 'nothing listed'
          : `${await sound.textContent()}`,
    );
    if (soundId !== null) {
      await win.getByTestId(`sound-remove-${soundId}`).click();
      check(
        "My Sounds' ✕ removes it",
        await shows(win.getByTestId(`sound-${soundId}`), 'detached', 5000),
      );
    }

    // ⛔ Load puts the chain on the SELECTED track: pressed only once the
    // Sampler is (a Load that went to another track proves nothing here, and
    // its Undo would take back another edit).
    const sampling = await selectTrack(win, tracks.sampler);
    await openPlace(win, 'chains', 'chains-list');
    // ⚠ Each row's title is its devices in order (`ChainsPlace.tsx`); its Load
    // key carries a title too, and is not a row.
    const chains = await win.evaluate(() =>
      [
        ...globalThis.document.querySelectorAll(
          '[data-testid="chains-list"] [data-testid^="chain-"]:not([data-testid^="chain-load-"])',
        ),
      ].map((row) => ({
        id: (row.getAttribute('data-testid') ?? '').slice('chain-'.length),
        name: row.querySelector('.wavelyne-browser-name')?.textContent ?? '',
        devices: (row.getAttribute('title') ?? '').split(' › '),
      })),
    );
    const overdriven = chains.find((chain) => chain.id === 'overdriven-guitar');
    const distortion = chains.find((chain) => chain.id === 'distortion-guitar');
    await win.screenshot({ path: shot(`05-browser-chains-${first}`), style: NO_CURSOR });
    check(
      'the Chains shelf lists Overdriven Guitar and Distortion Guitar, each with its devices in order',
      overdriven?.name === 'Overdriven Guitar' &&
        distortion?.name === 'Distortion Guitar' &&
        [overdriven, distortion].every((chain) => chain.devices.includes('Guitar Amp')),
      chains.map((chain) => `${chain.name}: ${chain.devices.join(' › ')}`).join(' | '),
    );
    if (overdriven !== undefined && !sampling) {
      check(
        'Load puts the Overdriven Guitar chain on the selected MIDI track in place of its rack',
        false,
        'the Sampler track could not be selected: Load not pressed',
      );
    } else if (overdriven !== undefined) {
      const was = await rackNames(win, tracks.sampler);
      await win.getByTestId('chain-load-overdriven-guitar').click();
      const loaded = await poll(
        () => rackNames(win, tracks.sampler),
        (names) => sameChain(names, overdriven.devices),
        30_000,
      );
      check(
        'Load puts the Overdriven Guitar chain on the selected MIDI track in place of its rack',
        sameChain(loaded, overdriven.devices),
        `${was.join(' › ')} → ${loaded.join(' › ')}`,
      );
      const rock = await stageGet(win, tracks.sampler);
      check(
        '…and the stage stands it as the rock guitar',
        standIs(rock, { kind: 'guitar', asset: 'overdriven' }),
        standSaid(rock),
      );
      if (sameChain(loaded, overdriven.devices)) {
        await fromMenu(win, 'edit', 'menu-undo');
        const undone = await poll(
          () => rackNames(win, tracks.sampler),
          (names) => same(names, was),
          30_000,
        );
        check('Edit ▸ Undo takes the chain back', same(undone, was), undone.join(' › '));
      } else {
        // ⚠ Never pressed with nothing loaded: it would take back another edit.
        check('Edit ▸ Undo takes the chain back', false, 'nothing was loaded to take back');
      }
    }

    // ── (6) The devices ───────────────────────────────────────────────────
    section = '(6) the devices';
    await openDevice(win, tracks.lead, (card) => card.domain === 'audio');
    const ampPanel = await shows(win.getByTestId('device-panel-amp'), 'visible', DEVICE_MS);
    // ⛔ The amp's face is its TONE since TASK-387 (`Visual::EqCurve` in
    // `registry.rs`: as a transfer curve it drew a line a twentieth of its
    // input's height), drawn by `DeviceCurve` on its panel.
    const toneLine = win
      .getByTestId('device-panel-amp')
      .locator('.wavelyne-device-curve-line')
      .first();
    const curve =
      ampPanel && (await toneLine.count()) > 0 ? await toneLine.getAttribute('d') : null;
    const modelPicker = win.getByTestId('device-panel-amp').getByTestId('param-model');
    const ampModels =
      ampPanel && (await modelPicker.count()) > 0
        ? await modelPicker.evaluate((select) =>
            [...select.options].map((option) => option.textContent),
          )
        : [];
    await win.screenshot({ path: shot(`06-guitar-amp-${first}`), style: NO_CURSOR });
    check(
      "the Guitar Amp's panel draws its tone curve, its Model Crunch or High Gain",
      ampPanel && (curve?.length ?? 0) > 20 && same(ampModels, ['Crunch', 'High Gain']),
      `${curve === null ? 'no tone curve' : `${curve.length} chars of curve`}; Model: ${ampModels.join(', ') || 'none'}`,
    );

    await openDevice(win, tracks.upright, (card) => card.domain === 'audio');
    const washPanel = win.getByTestId('device-panel-granular');
    const wash = await shows(washPanel, 'visible', DEVICE_MS);
    const field =
      wash && (await shows(washPanel.getByTestId('face-stereo-field'), 'visible', 5000));
    await win.screenshot({ path: shot(`06-granular-wash-${first}`), style: NO_CURSOR });
    check("Granular Wash's panel draws its stereo field", wash && field);

    await openDevice(win, tracks.grand, (card) => card.domain === 'instrument');
    const envelopes = await shows(win.getByTestId('envelope-editor'), 'visible', DEVICE_MS);
    const kinds = await win.evaluate(() =>
      [...globalThis.document.querySelectorAll('[data-testid^="envelope-tab-"]')].map((tab) =>
        tab.getAttribute('data-testid').slice('envelope-tab-'.length),
      ),
    );
    check(
      `Crucible's envelope editor is on the Grand Piano's panel: ${kinds.join(', ')}`,
      envelopes && ['amp', 'filter', 'pitch', 'pan'].every((kind) => kinds.includes(kind)),
    );
    if (envelopes) {
      await win.getByTestId('envelope-tab-amp').click();
      const wasOn = (await attribute(win, 'envelope-on-amp', 'aria-pressed')) === 'true';
      const on = wasOn || (await flip(win, 'envelope-on-amp', true, 'aria-pressed'));
      const traced = await shows(win.getByTestId('face-envelope-path-amp'), 'visible', 10_000);
      const trace = traced ? await attribute(win, 'face-envelope-path-amp', 'd') : null;
      const drawing = await drawn(win, 'envelope-curve-amp');
      await win.screenshot({ path: shot(`06-envelope-${first}`), style: NO_CURSOR });
      check(
        'the Volume envelope switched on is drawn on the face, as the voice runs it, and in the editor',
        on && traced && (trace?.length ?? 0) > 10 && drawing,
        `face: "${await textOf(win, 'face-envelope-readout-amp')}", ${trace?.length ?? 0} chars of path; ` +
          `the editor's curve ${drawing ? 'drawn' : 'not drawn'}`,
      );
      if (!wasOn) {
        const off = await flip(win, 'envelope-on-amp', false, 'aria-pressed');
        check(
          '…and switched off, it leaves the face',
          off && (await shows(win.getByTestId('face-envelope-path-amp'), 'detached', 10_000)),
        );
      }
    }

    await openDevice(win, tracks.machine, (card) => card.domain === 'instrument');
    const machineFace = await shows(win.getByTestId('drum-machine-face'), 'visible', DEVICE_MS);
    const kits = await options(win, 'drum-kit');
    const pads = await win.evaluate(
      () =>
        [...globalThis.document.querySelectorAll('[data-testid^="drum-pad-"]')].filter((pad) =>
          /^drum-pad-\d+$/.test(pad.getAttribute('data-testid')),
        ).length,
    );
    const oneShots = await poll(
      () => win.locator('[data-testid="drum-oneshots"] .wavelyne-drums-shot-name').count(),
      (count) => count > 0,
      DEVICE_MS,
    );
    check(
      `the Drum Machine's face: the kit picker (${kits.join(', ')}), ${pads} pads and ${oneShots} one-shots`,
      machineFace &&
        ['sub', 'floor', 'neon', 'wire'].every((kit) => kits.includes(kit)) &&
        pads === 16 &&
        oneShots > 0,
    );
    if (machineFace) {
      const padPressed = await flip(win, 'drum-pad-5', true, 'aria-pressed');
      await win.screenshot({ path: shot(`06-drum-machine-${first}`), style: NO_CURSOR });
      check('a press on pad 6 opens it in the pad editor', padPressed);
      check(
        "the one-shots offer Add samples… (not pressed: the system's file dialog)",
        await offering(win.getByTestId('drum-oneshots-add')),
      );
    }

    await openDevice(win, tracks.sampler, (card) => card.domain === 'instrument');
    const sampleSlots = await shows(win.getByTestId('sample-slots'), 'visible', DEVICE_MS);
    const addSamples = win.getByTestId('sample-slots-add');
    const offered = sampleSlots && (await offering(addSamples));
    await win.screenshot({ path: shot(`06-sampler-${first}`), style: NO_CURSOR });
    check("Flint's face offers Add samples… (not pressed: the system's file dialog)", offered);

    // ── (7) The drum grid ─────────────────────────────────────────────────
    section = '(7) the drum grid';
    await openPanel(win, 'editor');
    await win.getByTestId('editor-tab-clip').click();
    // ⚠ The arrangement scrolled back to the start, where the clip begins.
    await win.getByTestId('arrangement-canvas').focus();
    await win.keyboard.press('Home');
    // ⚠ Opened is judged by the grid's own name drawn, and its room by the
    // check after: a grid squeezed to no height is open, and still not drawn.
    const grid = await openClip(win, tracks.machine, '[data-testid="drum-grid-name"]');
    check("double-clicking the drum machine's clip opens the drum grid", grid);
    /** The editor raised by its splitter's keys to give the grid room, in presses. */
    let raised = 0;
    let stageShut = false;
    /** Whether the grid is drawn within its room, as it stood or once given it. */
    let roomy = { ok: false, why: 'not opened' };
    if (grid) {
      // ⛔ The grid drawn inside its own room in the editor, nothing of it
      // over the lanes below it (`drawnWithin`).
      const room = await gridRoom(win);
      const within = drawnWithin(room.grid, room.parts);
      await win
        .getByTestId('region-editor')
        .screenshot({ path: shot(`07-drum-grid-squeezed-${first}`), style: NO_CURSOR });
      check(
        'the drum grid is drawn inside its room in the editor, nothing of it over the lanes below',
        within.ok,
        `the grid ${within.why}; the editor ${room.editor} px, its automation lane ${room.automation ?? '—'} px, its take lanes ${room.takes ?? '—'} px`,
      );
      roomy = within;
      if (!within.ok) {
        // ⚠ Room given as a producer gives it, so the rest of (7) is driven on
        // a grid the pointer can reach: the stage closed, and the editor
        // raised by its splitter's own keys (8 px a press) until the grid is
        // drawn within — both put back at the end of (7).
        stageShut = (await attribute(win, 'panel-button-stage', 'aria-pressed')) === 'true';
        if (stageShut) {
          await closePanel(win, 'stage');
          await shows(win.getByTestId('stage-panel'), 'detached', 5000);
        }
        await win.getByTestId('splitter-editor').focus();
        for (; raised < 80; raised += 1) {
          const now = await gridRoom(win);
          if (drawnWithin(now.grid, now.parts).ok) break;
          await win.keyboard.press('ArrowUp');
        }
        const given = await gridRoom(win);
        roomy = drawnWithin(given.grid, given.parts);
        console.log(
          `  ⚠ (7) driven on the grid given room: the stage ${stageShut ? 'closed' : 'already closed'}, the editor raised ${raised * 8} px to ${given.editor} px — the grid ${roomy.why}`,
        );
      }
    }
    if (grid && !roomy.ok) {
      check(
        "the drum grid's rows, velocity lane, Swing, a row's solo and the Drum Map",
        false,
        `not driven: the grid could not be given room — ${roomy.why}`,
      );
    }
    if (grid && roomy.ok) {
      const names = await win.evaluate(() =>
        [...globalThis.document.querySelectorAll('[data-testid^="drum-name-"]')].map((row) =>
          (row.textContent ?? '').trim(),
        ),
      );
      check(
        `its rows are named by the drum machine's pads: ${names.join(', ')}`,
        names.length >= 3 && names.every((name) => name !== ''),
      );
      // ⚠ The lane shows the first row until a row's name is pressed
      // (`DrumGrid.tsx`'s `laneRow`), and the first row here — the machine's
      // top pad — has no hit in the song: the kick's row is chosen, as a
      // producer chooses it.
      const kickName = win.getByTestId(`drum-name-${KICK}`);
      const kickReach = await pressable(kickName);
      if (kickReach.ok) await kickName.click();
      const kickChosen =
        kickReach.ok &&
        (await poll(
          () => attribute(win, `drum-name-${KICK}`, 'aria-pressed'),
          (pressed) => pressed === 'true',
          5000,
        )) === 'true';
      const bars = await poll(
        () => win.locator('[data-testid="drum-velocity-lane"] .wavelyne-drums-vel-bar').count(),
        (count) => count > 0,
        5000,
      );
      check(
        `the selected row's velocity lane draws its hits: the kick's, ${bars} bars`,
        kickChosen && bars > 0,
        kickChosen
          ? ''
          : `the kick's row could not be chosen: ${kickReach.why || 'its name never lit'}`,
      );
      const clip = (
        await invoke(win, 'arrangement_clips', {
          tracks: [tracks.machine],
          fromTick: 0,
          toTick: SONG,
        })
      )[0].id;
      const swingOf = async () => (await invoke(win, 'editor_view', { clip })).swing;
      const swingWas = await swingOf();
      const knob = win.getByTestId('drum-swing');
      await knob.focus();
      for (let step = 0; step < 4; step += 1) await win.keyboard.press('ArrowUp');
      const swung = await poll(swingOf, (now) => now === swingWas + 4, 5000);
      await knob.focus();
      for (let step = 0; step < 4; step += 1) await win.keyboard.press('ArrowDown');
      const straight = await poll(swingOf, (now) => now === swingWas, 5000);
      check(
        'Swing turned four steps is written to the pattern, and turned back',
        swung === swingWas + 4 && straight === swingWas,
        `${50 + swingWas} % → ${50 + swung} % → ${50 + straight} %`,
      );
      const soloKey = await win.evaluate(
        () =>
          [...globalThis.document.querySelectorAll('[data-testid^="drum-solo-"]')][1]?.getAttribute(
            'data-testid',
          ) ?? null,
      );
      if (soloKey !== null) {
        const soloOn = await flip(win, soloKey, true, 'aria-pressed');
        const soloOff = await flip(win, soloKey, false, 'aria-pressed');
        check(`a row's S solos it and lets it go (${soloKey})`, soloOn && soloOff);
      } else {
        check("a row's S solos it and lets it go", false, 'no solo key');
      }
      await win.screenshot({ path: shot(`07-drum-grid-${first}`), style: NO_CURSOR });
      const mapKey = win.getByTestId('drum-map-open');
      if ((await mapKey.count()) > 0) {
        await mapKey.click();
        const map = await shows(win.getByTestId('drum-map'));
        const mapRows = await win.locator('[data-testid^="drum-map-row-"]').count();
        await win.screenshot({ path: shot(`07-drum-map-${first}`), style: NO_CURSOR });
        check(
          `Drum Map opens its panel: the preset and ${mapRows} rows`,
          map && (await drawn(win, 'drum-map-preset')) && mapRows >= 3,
        );
        await mapKey.click();
        check('…and closes it', await shows(win.getByTestId('drum-map'), 'detached', 5000));
      } else {
        check('Drum Map opens its panel', false, "no Drum Map key on a drum kit's grid");
      }
    }
    // ⚠ The room given back: the editor lowered by as many presses, the stage
    // opened again.
    if (raised > 0) {
      await win.getByTestId('splitter-editor').focus();
      for (let press = 0; press < raised; press += 1) await win.keyboard.press('ArrowDown');
    }
    if (stageShut) {
      await openPanel(win, 'stage');
      await shows(win.getByTestId('stage-panel'), 'visible', STAND_MS);
    }

    // ── (8) Settings ▸ MIDI ───────────────────────────────────────────────
    section = '(8) Settings ▸ MIDI';
    await win.getByTestId('panel-button-settings').click();
    await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
    await win.getByTestId('settings-tab-midi').click();
    await win.getByTestId('midi-playing').waitFor({ state: 'visible', timeout: 10_000 });
    const playing = [
      'midi-transpose',
      'midi-bend-range',
      'midi-velocity-curve',
      'midi-chords',
      'midi-chord-size',
    ];
    const playingMissing = [];
    for (const id of playing) if (!(await drawn(win, id))) playingMissing.push(id);
    check(
      'How it plays: transpose, bend range, velocity curve, Chords and the chord size',
      playingMissing.length === 0,
      playingMissing.join(', '),
    );
    const chordsOf = async () => (await invoke(win, 'midi_input_status')).playing.chords;
    const chordsWas = await chordsOf();
    await win.getByTestId('midi-chords').click();
    const chordsOn = await poll(chordsOf, (now) => now === !chordsWas, 5000);
    const sizeLive = await win.getByTestId('midi-chord-size').isEnabled();
    await win.getByTestId('midi-chords').click();
    const chordsBack = await poll(chordsOf, (now) => now === chordsWas, 5000);
    check(
      'Chords switched reaches the backend (the chord size then live), and back',
      chordsOn === !chordsWas && sizeLive === !chordsWas && chordsBack === chordsWas,
      `chords ${chordsWas} → ${chordsOn} → ${chordsBack}`,
    );
    await win.screenshot({ path: shot(`08-midi-${first}`), style: NO_CURSOR });
    const padsMissing = [];
    for (const id of [
      'midi-pads-layout',
      'midi-pads-fingers',
      'midi-pads-learned',
      'midi-pads-learn',
    ]) {
      if (!(await drawn(win, id))) padsMissing.push(id);
    }
    check(
      'Pad controller: its layout, its fingers, learned or not, and Learn',
      padsMissing.length === 0,
      padsMissing.join(', '),
    );
    await win.getByTestId('midi-pads-learn').click();
    const prompt = win.getByTestId('midi-pads-ask');
    const learning = await shows(prompt, 'visible', 5000);
    const said = learning ? ((await prompt.textContent()) ?? '').trim() : '';
    await win.screenshot({ path: shot(`08-midi-learn-${first}`), style: NO_CURSOR });
    check('Learn asks for pad 1 of 16', learning && /\b1\b/.test(said), said);
    await win.keyboard.press('Escape');
    const cancelled = await shows(prompt, 'detached', 3000);
    const learned = (await invoke(win, 'midi_input_status')).pads.learned;
    check(
      'Esc cancels Learn, keeps nothing, and leaves Settings open',
      cancelled &&
        learned === null &&
        (await drawn(win, 'settings')) &&
        (await drawn(win, 'midi-pads-learn')),
      `learned: ${JSON.stringify(learned)}`,
    );
    // ⛔ And Esc again closes Settings, as it does from anywhere in it — which
    // needs the focus still in it (`useModalKeys` hears Esc on the dialog).
    const focusWas = await win.evaluate(() => {
      const doc = globalThis.document;
      const focused = doc.activeElement;
      const inside = doc.querySelector('[data-testid="settings"]')?.contains(focused) === true;
      return `${focused?.tagName.toLowerCase() ?? 'nothing'}${inside ? ', inside Settings' : ', outside Settings'}`;
    });
    await win.keyboard.press('Escape');
    const settingsClosed = await shows(win.getByTestId('settings'), 'detached', 5000);
    check(
      '…and Esc again closes Settings',
      settingsClosed,
      settingsClosed ? '' : `Settings stayed open: the focus was on ${focusWas}`,
    );
    if (!settingsClosed) {
      // ⚠ Closed by its own ✕, so the run carries on.
      await win.getByTestId('settings-close').click();
      await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });
    }

    // ── (9) The budgets ───────────────────────────────────────────────────
    section = '(9) the budgets';
    await openPanel(win, 'stage');
    await follow(win, tracks.grand, STAND.grand);
    const size = await win.evaluate(() => {
      const canvas = globalThis.document.querySelector('[data-testid="stage-canvas"]');
      const box = canvas?.getBoundingClientRect();
      return {
        window: `${globalThis.innerWidth}×${globalThis.innerHeight}`,
        stage: box === undefined ? '—' : `${Math.round(box.width)}×${Math.round(box.height)}`,
        ratio: globalThis.devicePixelRatio,
      };
    });
    const cdp = await mainThread(win);
    // ⚠ First the song with the stage closed: the display's own rate and the
    // page's work without the stage, so the stage's share can be told apart.
    await closePanel(win, 'stage');
    await shows(win.getByTestId('stage-panel'), 'detached', 5000);
    await invoke(win, 'transport_locate', { subticks: 0 });
    const budgetRolling = await play(win);
    await pause(1500);
    const [quiet, quietLoad] = await Promise.all([
      measureFrames(win, cdp, 3000),
      audioLoad(win, 3000),
    ]);
    const opening = await win.evaluate(() => globalThis.performance.now());
    await win.getByTestId('panel-button-stage').click();
    const openMs = await markAfter(win, 'handscore:first-stage-frame', opening);
    check(
      `stage open → first stage frame: ${openMs ?? '—'} ms, the models cached (PRD: ≤ ${OPEN_MS} ms)`,
      openMs !== null && openMs <= OPEN_MS,
      `the first follow, three and the models loading, took ${firstStageFrame ?? '—'} ms`,
    );
    await standing(win, STAND.grand, { settle: false });
    await pause(1000);
    const xrunsBefore = await invoke(win, 'audio_status');
    const [busy, load] = await Promise.all([
      measureFrames(win, cdp, MEASURE_MS),
      audioLoad(win, MEASURE_MS),
    ]);
    const xrunsAfter = await invoke(win, 'audio_status');
    const draws = await drawCalls(win, 1500);
    await shootStage(win, `09-budget-playing-${first}`);
    await stop(win);
    await cdp?.close();

    const display = quiet.stats?.medianFps ?? FPS_MEDIAN;
    const wanted = Math.min(FPS_MEDIAN, Math.round(display * 10) / 10);
    const stats = busy.stats;
    const where = `window ${size.window}, stage ${size.stage} css px at ×${size.ratio}, quality High, ${SONG_TRACKS.length} tracks playing`;
    check(
      `@perf.frames: the stage's frame rate while the song plays, median ${one(stats?.medianFps)} fps (PRD: ≥ ${wanted})`,
      budgetRolling && stats !== null && Math.round(stats.medianFps * 10) / 10 >= wanted,
      `${stats?.frames ?? 0} frames over ${one(stats?.seconds)} s, mean ${one(stats?.meanFps)} fps; ` +
        `the display gave ${one(display)} fps with the stage closed; ${where}`,
    );
    check(
      `@perf.frames: at the 5th percentile ${one(stats?.p5Fps)} fps, the 95th-percentile frame ${one(stats?.p95Ms)} ms (PRD: ≥ ${FPS_P5} fps)`,
      stats !== null && Math.round(stats.p5Fps * 10) / 10 >= FPS_P5,
      `longest frame ${one(stats?.longestMs)} ms`,
    );
    const share = busy.taskMs === null || quiet.taskMs === null ? null : busy.taskMs - quiet.taskMs;
    check(
      `the stage's share of the main thread: ${one(share)} ms a frame (PRD: ≤ ${UI_MS} ms)`,
      share !== null && share <= UI_MS,
      share === null
        ? 'the DevTools protocol gave no task times'
        : `the page's ${one(busy.taskMs)} ms a frame with the stage, ${one(quiet.taskMs)} ms without`,
    );
    const callsPer = draws === null ? [] : draws.map(([calls]) => calls);
    const trianglesPer = draws === null ? [] : draws.map(([, triangles]) => triangles);
    check(
      `the stage's draw calls: ${percentile(callsPer, 50)} a frame at the median, ${Math.max(0, ...callsPer)} at most (PRD: ≤ ${DRAW_CALLS})`,
      callsPer.length > 0 && Math.max(...callsPer) <= DRAW_CALLS,
      draws === null ? 'no WebGL2 context to count' : `${callsPer.length} frames counted`,
    );
    check(
      `the stage's triangles: ${Math.max(0, ...trianglesPer).toLocaleString('en')} a frame at most, every pass counted (PRD: ≤ ${TRIANGLES.toLocaleString('en')} visible)`,
      trianglesPer.length > 0 && Math.max(...trianglesPer) <= TRIANGLES,
    );
    // ⛔⛔ G-1: the audio thread's OWN time per block, with the stage open and
    // the song playing — against `AUDIO_MEAN_SHARE`'s threshold, which says
    // why it is that one. ⚠ The stage-closed seconds beside it, so a load the
    // stage adds is told from the song's own.
    //
    // ⛔ F3P-5, round three: **both over a stream that ran the whole
    // measurement** (`audioKept`) — running at the end as at the start, and at
    // least `MIN_LOAD_WINDOWS` windows read. ▶ One window and a stream running
    // at the start were enough: a stream that died after its first second
    // passed both, its one window under budget and no new xrun from a stream
    // no longer counting them.
    const kept = audioKept({
      before: xrunsBefore,
      after: xrunsAfter,
      load,
      meanShare: AUDIO_MEAN_SHARE,
    });
    check(
      `@perf.audio: the audio thread's time with the stage open: mean ${ofBlock(load?.meanUs, load)}, ` +
        `peak ${ofBlock(load?.peakUs, load)} of the block, ${load?.late ?? '—'} late ` +
        `(threshold: no late block, the mean under ${AUDIO_MEAN_SHARE * 100} %, ` +
        `over ${MIN_LOAD_WINDOWS} windows or more)`,
      budgetRolling && kept.load,
      load === null
        ? `no load reading: no stream running, or no whole window measured${kept.why ? ` (${kept.why})` : ''}`
        : `${kept.why ? `${kept.why}; ` : ''}` +
            `${load.blocks} blocks in ${load.windows} one-second windows, ${load.budgetUs} µs a block ` +
            `(mean ${Math.round(load.meanUs)} µs, longest ${load.peakUs} µs); with the stage closed: ` +
            `mean ${ofBlock(quietLoad?.meanUs, quietLoad)}, peak ${ofBlock(quietLoad?.peakUs, quietLoad)}, ` +
            `${quietLoad?.late ?? '—'} late`,
    );
    check(
      `@perf.audio: the audio thread keeps time with the stage open: ${kept.xruns ?? '—'} new xruns over ${one(stats?.seconds)} s`,
      budgetRolling && kept.timeKept,
      kept.ranThrough
        ? `${xrunsAfter.xruns} xruns since the device opened, ${xrunsBefore.sampleRate} Hz on ${xrunsBefore.device}`
        : kept.why || 'no load reading: no whole window measured',
    );
    console.log(
      "  ⚠ the stage's texture memory is not measured: three's renderer counters are not exposed",
    );

    // ── (10) The Pattern Rack ─────────────────────────────────────────────
    section = '(10) the Pattern Rack';
    // ⚠ The stage closed for the room (opened again at the end of (12), for
    // the other theme), and the editor beside the rack on its clip face, where
    // a row's Edit opens.
    await closePanel(win, 'stage');
    await shows(win.getByTestId('stage-panel'), 'detached', 5000);
    await openPanel(win, 'editor');
    await win.getByTestId('editor-tab-clip').click();
    // ⛔ The playhead to bar 4, located as (2) and (9) locate it: where Place
    // puts a row, and the song's place pattern mode must give back.
    const playheadAt = async () =>
      Math.round((await invoke(win, 'audio_status')).position / SUBTICKS);
    await invoke(win, 'transport_locate', { subticks: PLACE_AT * SUBTICKS });
    await poll(playheadAt, (tick) => tick === PLACE_AT, 5000);
    const rackLit = async () =>
      (await attribute(win, 'panel-button-patterns', 'aria-pressed')) === 'true';
    const rackWas = await rackLit();
    await win.evaluate(() => globalThis.document.activeElement?.blur?.());
    await win.keyboard.press('Control+2');
    const rackShown = await shows(win.getByTestId('pattern-rack'), 'visible', 10_000);
    check(
      'Mod+2 puts the Pattern Rack in the centre, its titlebar key lit',
      !rackWas && rackShown && (await rackLit()),
    );
    /** ⛔ The rack as the backend has it: `pattern_rack`, the open pattern's rows with their steps. */
    const rackOf = (open) => invoke(win, 'pattern_rack', { open });
    let made = null;
    if (rackShown) {
      const key = await keyGlyph(win, 'pattern-add');
      const inline = glyphInline(key.glyph, key.words);
      await win
        .getByTestId('pattern-add')
        .screenshot({ path: shot(`10-new-pattern-key-${first}`), style: NO_CURSOR });
      check(
        "New pattern's glyph sits beside its words, on the label's one line",
        inline.ok,
        inline.why,
      );
      const had = (await rackOf(null)).patterns.map((one) => one.id);
      await win.getByTestId('pattern-add').click();
      const grown = await poll(
        () => rackOf(null),
        (view) => view.patterns.some((one) => !had.includes(one.id)),
        10_000,
      );
      made = grown.patterns.find((one) => !had.includes(one.id)) ?? null;
    }
    if (made === null) {
      check(
        'New pattern makes a pattern and opens it, for (10) and (11) to drive',
        false,
        rackShown
          ? 'no new pattern in pattern_rack: the rows, steps, Place and pattern mode were not driven'
          : 'no Pattern Rack on screen: nothing in (10) or (11) was driven',
      );
    } else {
      const id = made.id;
      const rackNow = () => rackOf(id);
      const patternOf = (view) => view.patterns.find((one) => one.id === id) ?? null;
      const rowOf = (view, track) =>
        patternOf(view)?.rows.find((row) => row.track === track) ?? null;
      const clipsOn = (ids) =>
        invoke(win, 'arrangement_clips', { tracks: ids, fromTick: 0, toTick: FAR });
      let view = await rackNow();
      const chosen = await poll(
        () => selected(win, 'pattern-open'),
        (name) => name === made.name,
        5000,
      );
      const madeRows = patternOf(view)?.rows ?? [];
      const midiRows = madeRows.filter((row) => row.kind === 'midi');
      const undrawn = [];
      for (const row of madeRows) {
        if (!(await drawn(win, `pattern-row-${row.track}`))) undrawn.push(row.name);
      }
      check(
        `New pattern makes ${made.name} and opens it: ${midiRows.length} MIDI rows, each with a part of its own and its steps`,
        chosen === made.name &&
          midiRows.length > 0 &&
          midiRows.every((row) => row.part !== null && row.steps !== null) &&
          undrawn.length === 0,
        `the chooser says "${chosen}"${undrawn.length > 0 ? `; not drawn: ${undrawn.join(', ')}` : ''}`,
      );

      // ⛔⛔ A row ADDED (the owner's dead buttons): the Steel track's row taken
      // out with its ✕ and put back with Add row, so it is a row the rack made
      // just now — its part, its Edit, its Place, its steps.
      const steel = tracks.steel;
      const oldPart = rowOf(view, steel)?.part ?? null;
      if (rowOf(view, steel) !== null) {
        await win.getByTestId(`pattern-row-remove-${steel}`).click();
        view = await poll(rackNow, (now) => rowOf(now, steel) === null, 10_000);
      }
      const removed = rowOf(view, steel) === null;
      if (removed) {
        await win.getByTestId('pattern-add-row').selectOption(steel);
        view = await poll(rackNow, (now) => (rowOf(now, steel)?.part ?? null) !== null, 10_000);
      }
      const row = rowOf(view, steel);
      // ⚠ Only a row the rack made just now is driven as one: a press on the
      // old row's part would prove nothing about the owner's dead buttons.
      const fresh = removed && (row?.part ?? null) !== null && row.part !== oldPart;
      const part = fresh ? row.part : null;
      const note = fresh ? (row.steps?.note ?? null) : null;
      check(
        'Add row: the Steel track, taken out and put back, joins the pattern with a fresh part of its own',
        fresh &&
          note !== null &&
          (await shows(win.getByTestId(`pattern-row-${steel}`), 'visible', 5000)),
        `its part ${oldPart ?? 'none'} → ${row?.part ?? 'none'}`,
      );

      if (part !== null && note !== null) {
        const partName = row.parts.find((one) => one.id === part)?.name ?? null;
        const before = await editorShows(win);
        await win.getByTestId(`pattern-row-open-${steel}`).click();
        const after = await poll(
          () => editorShows(win),
          (now) => now.kind === 'roll' && now.name === partName,
          10_000,
        );
        const opened = openedPart({ before, after, name: partName });
        await win.screenshot({ path: shot(`10-row-edit-${first}`), style: NO_CURSOR });
        check(
          "the new row's Edit opens its part in the piano roll at once, nothing placed",
          opened.ok,
          opened.why,
        );

        const at = await playheadAt();
        const steelBefore = await clipsOn([steel]);
        const one = [{ track: steel, part }];
        await win.getByTestId(`pattern-row-place-${steel}`).click();
        const steelAfter = await poll(
          () => clipsOn([steel]),
          (clips) => placedAt({ rows: one, before: steelBefore, after: clips, at }).ok,
          10_000,
        );
        const rowPlaced = placedAt({ rows: one, before: steelBefore, after: steelAfter, at });
        const shownThere = await shows(win.getByTestId('arrangement-canvas'), 'visible', 5000);
        await win.screenshot({ path: shot(`10-row-placed-${first}`), style: NO_CURSOR });
        check(
          `the new row's Place puts its part on the Steel track at the playhead (tick ${at}), and shows the arrangement`,
          rowPlaced.ok && shownThere,
          rowPlaced.why,
        );
        if (rowPlaced.ok) {
          // ⚠ Taken back, so Place pattern below lands on a Steel track
          // without it.
          await centre(win, 'arrangement');
          await win.getByTestId('arrangement-canvas').focus();
          await win.keyboard.press('Control+z');
          const steelBack = await poll(
            () => clipsOn([steel]),
            (clips) => undone({ placed: rowPlaced, before: steelBefore, after: clips }).ok,
            10_000,
          );
          const back = undone({ placed: rowPlaced, before: steelBefore, after: steelBack });
          check('…and one Ctrl+Z takes it back', back.ok, back.why);
        }
        await centre(win, 'patterns');

        const stepTicks = patternOf(view)?.stepTicks ?? 0;
        for (const step of BEATS) {
          await win.getByTestId(`rack-step-${steel}-${note}-${step}`).click();
        }
        const want = { pitch: note, stepTicks, steps: BEATS };
        view = await poll(
          rackNow,
          (now) => stepsLanded(rowOf(now, steel)?.steps?.notes ?? null, want).ok,
          10_000,
        );
        const landed = stepsLanded(rowOf(view, steel)?.steps?.notes ?? null, want);
        await win
          .getByTestId(`pattern-row-${steel}`)
          .screenshot({ path: shot(`10-row-steps-${first}`), style: NO_CURSOR });
        check(
          `steps ${BEATS.map((step) => step + 1).join(', ')} clicked in the Steel row land in its part, at its note (${note}) — the backend's own pattern_rack`,
          landed.ok,
          landed.why,
        );
      }

      // ⛔ The drum machine's row: a step row per sound, folded and opened, and
      // a step on one of them.
      const machine = tracks.machine;
      const sounds = () =>
        win.evaluate((track) => {
          const prefix = `rack-voice-${track}-`;
          return [...globalThis.document.querySelectorAll(`[data-testid^="${prefix}"]`)].map(
            (voice) => ({
              pitch: Number(voice.getAttribute('data-testid').slice(prefix.length)),
              name: (voice.querySelector('[data-testid^="rack-name-"]')?.textContent ?? '').trim(),
            }),
          );
        }, machine);
      const machineRow = rowOf(view, machine);
      const padNotes = [
        ...new Set((machineRow?.steps?.machine?.pads ?? []).map((pad) => pad.note)),
      ];
      const opensOut = await attribute(win, `rack-fold-${machine}`, 'aria-expanded');
      const voices = await sounds();
      let shut = voices;
      let reopened = [];
      if (opensOut !== null) {
        await win
          .getByTestId(`rack-steps-${machine}`)
          .screenshot({ path: shot(`10-drum-row-${first}`), style: NO_CURSOR });
        await win.getByTestId(`rack-fold-${machine}`).click();
        shut = await poll(sounds, (now) => now.length === 0, 5000);
        await win.getByTestId(`rack-fold-${machine}`).click();
        reopened = await poll(sounds, (now) => now.length === voices.length, 5000);
      }
      check(
        `the drum machine's row opens out into a step row per sound — ${voices.length}, every pad's, each named — and folds shut and open`,
        machineRow?.steps?.drumKit === true &&
          opensOut === 'true' &&
          voices.length >= 2 &&
          padNotes.length > 0 &&
          padNotes.every((pitch) => voices.some((voice) => voice.pitch === pitch)) &&
          voices.every((voice) => voice.name !== '') &&
          shut.length === 0 &&
          reopened.length === voices.length,
        `${voices
          .slice(0, 6)
          .map((voice) => voice.name)
          .join(', ')}…; ${padNotes.length} pads; folded ${shut.length}, opened ${reopened.length}`,
      );
      const low = voices.at(-1)?.pitch ?? null;
      const onFirst = (now) =>
        (rowOf(now, machine)?.steps?.notes ?? []).filter((hit) => hit.startTick === 0).length;
      const hitsWere = onFirst(view);
      if (low !== null) {
        await win.getByTestId(`rack-step-${machine}-${low}-0`).click();
        view = await poll(rackNow, (now) => onFirst(now) === hitsWere + 1, 10_000);
      }
      check(
        `a step clicked on a sound's own row (pitch ${low ?? '—'}) lands in the drum part`,
        low !== null && onFirst(view) === hitsWere + 1,
        `${hitsWere} → ${onFirst(view)} hits on step 1`,
      );

      // ⛔ The length, the grid, the swing.
      const ppq = view.ppq;
      const barTicks = ppq * 4;
      const wasSteps = patternOf(view)?.steps;
      /** The steps the first row draws on its first line. */
      const cells = () =>
        win.evaluate(
          () =>
            globalThis.document
              .querySelector('[data-testid="pattern-rows"] .wavelyne-drums-steps')
              ?.querySelectorAll('[data-rack-step]').length ?? 0,
        );
      await win.getByTestId('pattern-bars').selectOption('2');
      const longer = patternOf(await poll(rackNow, (now) => patternOf(now)?.bars === 2, 10_000));
      const twoBars = shapeIs(longer, { bars: 2, grid: 16, barTicks, ppq });
      await win.getByTestId('pattern-grid').selectOption('8');
      const coarser = patternOf(await poll(rackNow, (now) => patternOf(now)?.grid === 8, 10_000));
      const eighths = shapeIs(coarser, { bars: 2, grid: 8, barTicks, ppq });
      const drewEighths = await poll(cells, (count) => count === coarser?.steps, 5000);
      await win.getByTestId('pattern-grid').selectOption('16');
      view = await poll(rackNow, (now) => patternOf(now)?.grid === 16, 10_000);
      const sixteenths = shapeIs(patternOf(view), { bars: 2, grid: 16, barTicks, ppq });
      const drewSixteenths = await poll(cells, (count) => count === patternOf(view)?.steps, 5000);
      check(
        `Bars 2, then Grid 1/8 and 1/16 again, reshape the pattern: ${wasSteps} → ${longer?.steps} → ${coarser?.steps} → ${patternOf(view)?.steps} steps, each drawn in the rows`,
        twoBars.ok &&
          eighths.ok &&
          sixteenths.ok &&
          drewEighths === coarser?.steps &&
          drewSixteenths === patternOf(view)?.steps,
        `${[twoBars, eighths, sixteenths].map((shape) => shape.why).join(' | ')}; a row drew ${drewEighths}, then ${drewSixteenths}`,
      );
      const swingOf = async () => {
        const now = patternOf(await rackNow());
        const rows = (now?.rows ?? []).filter((each) => each.kind === 'midi');
        return {
          swing: now?.swing ?? null,
          every: rows.length > 0 && rows.every((each) => each.steps?.swing === now?.swing),
        };
      };
      const swingWas = (await swingOf()).swing ?? 0;
      const swingKnob = win.getByTestId('pattern-swing');
      await swingKnob.focus();
      for (let step = 0; step < 4; step += 1) await win.keyboard.press('ArrowUp');
      const swung = await poll(swingOf, (now) => now.swing === swingWas + 4 && now.every, 5000);
      await swingKnob.focus();
      for (let step = 0; step < 4; step += 1) await win.keyboard.press('ArrowDown');
      const straight = await poll(swingOf, (now) => now.swing === swingWas && now.every, 5000);
      check(
        "the pattern's Swing turned four steps reaches every row's part, and turned back",
        swung.swing === swingWas + 4 &&
          swung.every &&
          straight.swing === swingWas &&
          straight.every,
        `${50 + swingWas} % → ${50 + (swung.swing ?? 0)} % → ${50 + (straight.swing ?? 0)} %`,
      );

      // ⛔⛔ Place pattern: every row on its own track at the playhead, ONE undo step.
      view = await rackNow();
      const placing = (patternOf(view)?.rows ?? [])
        .filter((each) => each.kind === 'midi')
        .map((each) => ({ track: each.track, part: each.part }));
      const rowTracks = placing.map((each) => each.track);
      const placeTick = await playheadAt();
      const allBefore = await clipsOn(rowTracks);
      await win.getByTestId('pattern-place-all').click();
      const allAfter = await poll(
        () => clipsOn(rowTracks),
        (clips) => placedAt({ rows: placing, before: allBefore, after: clips, at: placeTick }).ok,
        15_000,
      );
      const all = placedAt({ rows: placing, before: allBefore, after: allAfter, at: placeTick });
      // ⚠ Waited for: *Place pattern* shows the arrangement once its edit has
      // answered (`placeAll`'s `.then`), which the clips can be read before
      // (run 8).
      const arranged =
        (await poll(
          () => attribute(win, 'panel-button-arrangement', 'aria-pressed'),
          (lit) => lit === 'true',
          5000,
        )) === 'true';
      await win.screenshot({ path: shot(`10-place-pattern-${first}`), style: NO_CURSOR });
      check(
        `Place pattern puts all ${placing.length} rows on their own tracks at the playhead (tick ${placeTick}), each a reference to its row's part, and shows the arrangement`,
        all.ok && arranged,
        all.why,
      );
      let allBack = null;
      if (all.ok) {
        await centre(win, 'arrangement');
        await win.getByTestId('arrangement-canvas').focus();
        await win.keyboard.press('Control+z');
        allBack = await poll(
          () => clipsOn(rowTracks),
          (clips) => undone({ placed: all, before: allBefore, after: clips }).ok,
          15_000,
        );
      }
      const taken = undone({ placed: all, before: allBefore, after: allBack ?? allAfter });
      check(
        '…as one undo step: one Ctrl+Z takes every row back off the arrangement',
        taken.ok,
        taken.why,
      );
      await centre(win, 'patterns');
      await win.screenshot({ path: shot(`10-pattern-rack-${first}`), style: NO_CURSOR });

      // ── (11) Pattern mode ───────────────────────────────────────────────
      section = '(11) pattern mode';
      const listening = () => invoke(win, 'transport_listening');
      const shape = patternOf(await rackNow());
      const loopEnd = (shape?.lengthTicks ?? 0) * SUBTICKS;
      const songAt = (await invoke(win, 'audio_status')).position;
      const songWasLit = (await attribute(win, 'transport-listen-song', 'aria-pressed')) === 'true';
      await win.getByTestId('transport-listen-pattern').click();
      const thrown = await poll(listening, (now) => now.mode === 'pattern', 5000);
      const startAt = await poll(
        async () => (await invoke(win, 'audio_status')).position,
        (position) => position === 0,
        5000,
      );
      check(
        `the Pattern / Song switch beside the transport: Pattern loops ${made.name} (transport_listening), the playhead to its start`,
        songWasLit &&
          (await attribute(win, 'transport-listen-pattern', 'aria-pressed')) === 'true' &&
          thrown.mode === 'pattern' &&
          thrown.pattern === id &&
          thrown.lengthTicks === shape?.lengthTicks &&
          startAt === 0,
        `${JSON.stringify(thrown)}; the playhead ${Math.round(songAt / SUBTICKS)} → ${Math.round(startAt / SUBTICKS)} ticks`,
      );

      const looping = await play(win);
      await pause(500);
      const ticks = [];
      const rings = [];
      const watched = Date.now();
      let cameRound = false;
      while (looping && Date.now() - watched < LOOP_MS) {
        const [status, ring] = await Promise.all([invoke(win, 'audio_status'), rackRing(win)]);
        ticks.push(status.position / SUBTICKS);
        rings.push(ring);
        if (ticks.length > 1 && ticks[ticks.length - 1] < ticks[ticks.length - 2]) cameRound = true;
        if (cameRound && ticks.length >= 12 && Date.now() - watched >= 3000) break;
        await pause(150);
      }
      await win.screenshot({ path: shot(`11-pattern-playing-${first}`), style: NO_CURSOR });
      const heard = await listening();
      const looped = loopedInside(ticks, shape?.lengthTicks ?? 0);
      check(
        `Pattern + Play loops the pattern: the playhead inside its ${shape?.lengthTicks ?? '—'} ticks in every snapshot, round ${looped.wraps} time(s)`,
        looping && heard.mode === 'pattern' && looped.ok,
        looping ? looped.why : 'Play is disabled: no audio device is open',
      );
      const walked = ringWalked(rings, shape?.steps ?? 0);
      check(
        "the rack's playhead ring walks the pattern's steps as it plays",
        looping && walked.ok,
        looping ? walked.why : 'Play is disabled: no audio device is open',
      );
      if (note !== null) {
        // ⚠ Judged on that step alone: the beats clicked in (10) have their own check.
        const liveTick = LIVE_STEP * (shape?.stepTicks ?? 0);
        const onLive = (now) =>
          (rowOf(now, steel)?.steps?.notes ?? []).filter((hit) => hit.startTick === liveTick);
        const live = { pitch: note, stepTicks: shape?.stepTicks ?? 0, steps: [LIVE_STEP] };
        await win.getByTestId(`rack-step-${steel}-${note}-${LIVE_STEP}`).click();
        const liveView = await poll(rackNow, (now) => stepsLanded(onLive(now), live).ok, 10_000);
        const landedLive = stepsLanded(onLive(liveView), live);
        const still = await invoke(win, 'audio_status');
        check(
          `a step switched on while the pattern plays (step ${LIVE_STEP + 1}) is in the part on the next read, the pattern still looping`,
          looping &&
            still.transport === 'playing' &&
            (await listening()).mode === 'pattern' &&
            landedLive.ok,
          looping ? landedLive.why : 'Play is disabled: no audio device is open',
        );
      }
      await stop(win);

      // ⛔ Record while the switch says Pattern: refused before any take opens.
      // ⚠ Pressed only with nothing armed — then a refusal that failed would
      // still open no input ("nothing is armed"), and that answer fails here.
      const recorder = await invoke(win, 'record_status');
      const recordKey = win.getByTestId('transport-record');
      if (recorder.armed) {
        console.log(
          '  ⚠ Record in pattern mode not pressed: a track is armed, and a refusal that failed would record the input into the song',
        );
      } else if (!(await recordKey.isEnabled())) {
        check(
          'Record while the switch says Pattern is refused before any take opens, and says why',
          false,
          'Record is disabled: no audio device is open',
        );
      } else {
        const from = ears.asked.length;
        await recordKey.click();
        const answered = await poll(
          () => auditionsSince(ears, from, 'transport_toggle_record').answered,
          (calls) => calls.length > 0,
          5000,
        );
        const asked = newestAsked(answered, 'transport_toggle_record');
        const refusal = refusedFor(asked, PATTERN_RECORD_REFUSAL);
        if (refusal.ok) excused.add(asked);
        const told = await shows(win.getByTestId('transport-error'), 'visible', 5000);
        const words = await textOf(win, 'transport-error');
        const engine = await invoke(win, 'audio_status');
        const take = await invoke(win, 'record_status');
        check(
          'Record while the switch says Pattern is refused before any take opens, and says why',
          refusal.ok &&
            told &&
            words.includes(PATTERN_RECORD_REFUSAL) &&
            engine.transport === 'stopped' &&
            take.writing === false,
          `${refusal.why}; the transport ${engine.transport}, ${take.writing ? 'a take writing' : 'no take'}`,
        );
        // ⚠ Stop takes the sentence down, so the pictures after this do not carry it.
        await stop(win);
      }

      await win.getByTestId('transport-listen-song').click();
      const songAgain = await poll(listening, (now) => now.mode === 'song', 5000);
      const returnedTo = await poll(
        async () => (await invoke(win, 'audio_status')).position,
        (position) => position === songAt,
        5000,
      );
      const returned = backWhereItWas({ songAt, after: returnedTo, loopEnd });
      await win
        .getByTestId('transport')
        .screenshot({ path: shot(`11-listen-switch-${first}`), style: NO_CURSOR });
      check(
        'Song puts the playhead back where the song had it',
        songAgain.mode === 'song' &&
          (await attribute(win, 'transport-listen-song', 'aria-pressed')) === 'true' &&
          returned.ok,
        returned.why,
      );
      console.log(
        "  ⚠ not driven: the switch refused mid-take — a take records the real input into the song (main.rs's transport_listen refuses it)",
      );
    }

    // ── (12) The knob ─────────────────────────────────────────────────────
    section = '(12) the knob';
    await centre(win, 'arrangement');
    const knobs = await knobSurfaces(win, tracks.machine, first);
    const art = knobArtLoaded({ theme: first, surfaces: knobs.surfaces, responses: knobFiles });
    check(
      `the knob's art in the ${first} theme: the mixer's ${knobs.surfaces[0].knobs} and the drum machine's ${knobs.surfaces[1].knobs} knobs, their atlas and pointer the theme's own files, loaded`,
      knobs.shown && art.ok,
      art.why,
    );
    // ⚠ Back as (7) and (9) left them, for the other theme's pictures: the
    // editor on the drum machine's grid, the stage open.
    await openPanel(win, 'editor');
    await win.getByTestId('editor-tab-clip').click();
    await win.getByTestId('arrangement-canvas').focus();
    await win.keyboard.press('Home');
    await openClip(win, tracks.machine, '[data-testid="drum-grid-name"]');
    await openPanel(win, 'stage');
    await shows(win.getByTestId('stage-panel'), 'visible', STAND_MS);

    // ── (13) The other theme ──────────────────────────────────────────────
    section = `(13) the ${other} theme`;
    await setTheme(win, other);
    check(
      `Settings ▸ Theme ▸ ${other} lands`,
      (await win.evaluate(() => globalThis.document.documentElement.getAttribute('data-theme'))) ===
        other,
    );
    const unstood = [];
    for (const expect of STANDS) {
      if (!(await follow(win, tracks[expect.key], expect))) unstood.push(expect.key);
      await shootStage(win, `03-stand-${expect.key}-${other}`);
    }
    check(`every stand stands in the ${other} theme too`, unstood.length === 0, unstood.join(', '));
    await parkPointer(win);
    await win.screenshot({ path: shot(`07-drum-grid-${other}`), style: NO_CURSOR });
    await openPlace(win, 'chains', 'chains-list');
    await win.screenshot({ path: shot(`05-browser-chains-${other}`), style: NO_CURSOR });
    await win.getByTestId('panel-button-settings').click();
    await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
    await win.getByTestId('settings-tab-midi').click();
    await win.getByTestId('midi-playing').waitFor({ state: 'visible', timeout: 10_000 });
    await win.screenshot({ path: shot(`08-midi-${other}`), style: NO_CURSOR });
    await win.keyboard.press('Escape');
    await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });
    // ⛔ (10) to (12) in this theme too: the rack, the switch, and the knob —
    // its art this theme's own files.
    if (await centre(win, 'patterns')) {
      await win.screenshot({ path: shot(`10-pattern-rack-${other}`), style: NO_CURSOR });
      await win
        .getByTestId('pattern-add')
        .screenshot({ path: shot(`10-new-pattern-key-${other}`), style: NO_CURSOR });
    }
    await centre(win, 'arrangement');
    await win
      .getByTestId('transport')
      .screenshot({ path: shot(`11-listen-switch-${other}`), style: NO_CURSOR });
    const otherKnobs = await knobSurfaces(win, tracks.machine, other);
    const otherArt = knobArtLoaded({
      theme: other,
      surfaces: otherKnobs.surfaces,
      responses: knobFiles,
    });
    check(
      `the knob's art in the ${other} theme: the mixer's and the drum machine's knobs, their atlas and pointer the theme's own files, loaded`,
      otherKnobs.shown && otherArt.ok,
      otherArt.why,
    );
    await setTheme(win, first);

    // ⛔ The splash off for the cold start below, and the stage closed, so the
    // next launch opens as a producer's every-day start does.
    await win.getByTestId('panel-button-settings').click();
    await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
    await win.getByTestId('settings-tab-general').click();
    const skip = win.getByTestId('settings-skip-splash');
    if ((await skip.getAttribute('aria-checked')) !== 'true') await skip.click();
    check(
      'Settings ▸ General: the splash switched off, for the cold start',
      (await skip.getAttribute('aria-checked')) === 'true',
    );
    await win.keyboard.press('Escape');
    await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });
    await closePanel(win, 'stage');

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
    const started = processStart(again.child.pid);
    const win = await mainWindow(again.page, BOOT_MS);
    const ears2 = listen(win);
    const splashed = win
      .context()
      .pages()
      .some((candidate) => candidate.url().includes('splash'));
    const frame = await firstFrame(win);
    const ms =
      started === null || frame === null ? null : Math.round(frame.origin + frame.at - started);
    check(
      `@perf.startup: the cold start, the process's start to the main window's first frame: ${ms ?? '—'} ms (PRD: < ${COLD_MS} ms)`,
      ms !== null && ms < COLD_MS,
      `${frame?.how ?? 'no frame'}; ${started === null ? 'Windows gave no start time; ' : ''}` +
        `${splashed ? 'a splash played; ' : ''}the exe ${exeMb} MB, the models and the plugins inside`,
    );
    await pause(1500);
    check(
      'a second launch loads no three, the stage closed',
      (await threeRevision(win)) === null && (await win.getByTestId('stage-panel').count()) === 0,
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
  const kept = existsSync(preferences) ? JSON.parse(readFileSync(preferences, 'utf8')) : {};
  check(
    "the scratch profile held the run, and kept the stage's settings: white key labels, finger numbers, High, tone 4",
    kept.stage?.keyLabels === 'white' &&
      kept.stage?.fingerNumbers === true &&
      kept.stage?.quality === 'high' &&
      kept.stage?.skinTone === 4 &&
      kept.skipSplash === true &&
      kept.panels?.stage === false &&
      existsSync(join(scratch.webview, 'EBWebView')),
    `${PROFILE}: ${JSON.stringify({ stage: kept.stage, skipSplash: kept.skipSplash, stagePanel: kept.panels?.stage })}`,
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
