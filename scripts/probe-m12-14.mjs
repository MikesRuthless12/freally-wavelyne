#!/usr/bin/env node
/**
 * ⛔⛔ **PHASES M12 TO M14, IN THE RELEASE WINDOW** — the 38 devices of the run (the dynamics and
 * EQs, the colour, time and space devices, the amp line, Wavelyne Wavetable), the performance
 * meter, the web view's silence and the fleet's cursor and toggles, driven over CDP in the binary a
 * user runs.
 *
 * ▶ The owner's check of a phase is the shipped window (owner, 2026-11-14: *"i would rather you do
 * cdp"*; `CLAUDE.md`: Reticle cannot see it), and this is M12 to M14's as `probe-m11.mjs` was M11's.
 * Each check is a `PASS`/`FAIL` line named by its `e2e/app/coverage.json` id; a check that cannot
 * run on this machine is a `SKIP` line that says why, never a pass.
 *
 * What it drives, in order:
 *
 * 1. **the first run**: the EULA and the update question answered; the master turned down to
 *    −40 dB (the devices are swept to both ends while a phrase plays through the real audio device:
 *    every reading is taken before the master, and the owner's ears are not the probe's);
 * 2. **each device** (`@devices.<id>`, `.face` and its features), on a track of its own playing a
 *    phrase on the grand (Wavelyne Wavetable plays it itself):
 *    - added through the device command, its panel opened on the rack in the Editor's window, its
 *      face (`face-<type>`) beside it — or, where the face has not landed, the generic panel;
 *    - its live readings arriving as figures, not dashes, and its pictures drawn;
 *    - ⛔ **the sweep**: every control of the face worked — knobs to both ends, every choice of every
 *      dropdown and segmented switch, every tab, toggles both ways, number fields up and down, the
 *      buttons pressed and taken back — each change read back from the backend (`device_panel`, or
 *      the answer of the command the control called), and every control a choice or a tab reveals
 *      swept under it;
 *    - ⛔ **the inventory**: any interactive control of the face (by role) that no step worked
 *      fails the device — nothing unwired passes;
 *    - its features, each by the controls that carry it (`@devices.limiter.algorithms` …);
 *    - a factory preset chosen on its face's picker, and one Undo putting every control back;
 *    - its toggles' four looks (`@shell.toggles`) and the fleet cursor over its controls
 *      (`@shell.cursor`);
 *    - photographed in each theme, its panel and its face swept for words over a control
 *      (`@shell.no-overlap`, below);
 * 3. **the performance meter** (`@shell.performance-meter`): left of the panel buttons, its figures
 *    numbers, ▾ arming the per-track timing (the five heaviest tracks), Esc closing it, Settings
 *    hiding it;
 * 3b. ⛔ **no words over a control** (`@shell.no-overlap`, the owner, 2026-11-14: *"there is text over
 *    controls and other text for this app"*): every visible text and control box measured, none
 *    crossing another (1 px of tolerance), cut off by its part, or poking out of its panel — the
 *    titlebar, the arrangement's toolbar and track headers, the mixer and Settings' every section,
 *    in each theme; each hit said (test id, words, both boxes), photographed with the two boxes
 *    outlined into `<out>/shots/overlap/<theme>/`, and all of them in `<out>/overlap.json`; and
 *    **a box's air** (`@shell.box-spacing`, *"all checkboxes and radio buttons have a space
 *    before their text"*): each box in Settings ▸ MIDI, Export and Plugins 6 px or more from its
 *    words;
 * 3c. **every other generic panel**: each stock device not in `ownControls.ts` and not already
 *    photographed, on a track of its own, its panel swept for overlaps in each theme;
 * 4. **a track's MIDI reaching an audio effect** (`work/midi-to-effects`): Wavelyne Voice Changer's
 *    Monotone and Wavelyne Compressor's note trigger, read through their readings;
 * 5. **the audio thread** while each phase's devices played (`@perf.m12`, `@perf.m13`,
 *    `@perf.wavetable`): no late block;
 * 6. **nothing phones home** (`@shell.no-outbound`): the app's own WebView2 processes watched for the
 *    whole drive (`scripts/webview-outbound.mjs`'s `watch`), no connection outside loopback;
 * 7. **the guard** over every window: no console error, no failed IPC call, no bridge refusal the
 *    probe did not ask for, no crash report; and the owner's folders untouched;
 * 8. **the run's own features** (the owner, 2026-11-16: every CDP check written for a feature is in
 *    the full suite): the arrangement's draw and erase, the transport's lit keys, a take's live
 *    waveform, the mixer's views, strip, Headphones key and effects key, and the dialogs' blur —
 *    each a probe of its own in `scripts/probe-features/` (`scripts/lib/probe-features.mjs` lists
 *    them), run here one after another once this probe's app has closed, each check named by its
 *    coverage id. `node scripts/probe-features.mjs <out>` runs them alone.
 *
 * ⚠ **Not drivable here, each a `Live-To-Do.md` row or the owner's eye:** a system file dialog
 * (an audio, image or Scala file chosen: each such key is listed and never pressed); the devices
 * judged by ear; macOS's and Linux's WebKit (THE WEBKIT LEG).
 *
 * # ⛔ WHAT IT DOES TO YOUR MACHINE: NOTHING OUTSIDE `<out>`
 *
 * The app runs on a scratch profile in `<out>/profile` (Handscore's stores looked for in an empty
 * folder there); the owner's own two folders are compared before and after. It refuses to start
 * while an Wavelyne is open. ⚠ It opens the real audio device (the release build has no dummy one)
 * and plays through it, the master at −40 dB. Screenshots go to `<out>/shots/<theme>/`, each
 * device's controls to `<out>/params/<type>.json`, the app's own output to `<out>/app.log` (an
 * exit the probe did not ask for is said there with its section). ⚠ An `<out>` inside the repo
 * (`target/probe-runs/<name>`) launches faster: the repo is excluded from Defender's scan, and a
 * fresh WebView2 profile scanned file by file can miss the debugger's 40 s.
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it; a missing or stale exe is said and nothing is driven.
 *
 * Usage: node scripts/probe-m12-14.mjs <out> [--only=<id,…>] [--themes=dark] [--outbound=<path>]
 *        [--midi-to-effects] [--ids] [--port=<n>] [--native-frames]
 *
 * - `--only` runs what names those coverage ids (a prefix runs everything under it: `devices.eq`);
 * - `--themes` photographs only those themes;
 * - `--outbound` takes `webview-outbound.mjs` from another path (it is on `fix/webview-quiet`
 *   until that merges);
 * - `--midi-to-effects` drives section 4 before `MIDI_TO_EFFECTS_MERGED` says it has merged;
 * - `--ids` prints the ids a run (with its `--only`) would drive, and drives nothing;
 * - `--port` opens the web view's debugger on another port than 9239;
 * - `--native-frames` leaves each window its display's own frame rate (held to 60 otherwise).
 */

import {
  createWriteStream,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { execFileSync } from 'node:child_process';

import { ROOT } from './lib/files.mjs';
import { featureIds, runFeatureProbes } from './lib/probe-features.mjs';
import { coverageGaps, idsIn, spread, tally } from './lib/probe-layout.mjs';
import {
  audioThreadVerdict,
  gapsVerdict,
  gridNamedVerdict,
  hitSaid,
  overlapHits,
  overlapVerdict,
  changedIds,
  cursorVerdict,
  featureVerdict,
  figuresVerdict,
  heaviestVerdict,
  inventoryVerdict,
  leftOf,
  liveReading,
  outboundVerdict,
  parseProbeArgs,
  readBack,
  selected,
  toggleLookVerdict,
} from './lib/probe-sweep.mjs';
import {
  bridgeRefusals,
  checker,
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
  closePanel,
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

/** ⚠ Not one the other probes use (9223–9228, 9231–9238); `--port` names another. */
const PORT = 9239;
/** The first run: the splash, the EULA, the audio device. */
const BOOT_MS = 120_000;
/** ⛔ The master while the devices are swept (every reading is taken before it). */
const MASTER_DB = -40;
/** How long a device's live readings get to arrive while the phrase plays. */
const LIVE_MS = 12_000;
/** ⛔ How deep a choice, a tab or a disclosure may reveal controls the sweep then works under it. */
const MAX_DEPTH = 4;
/**
 * ⚠ **A choice list longer than this is walked this many, spread from its first to its last**, and
 * the sweep's line says so: a matrix's destination list of hundreds, in every slot, is hours.
 */
const MAX_CHOICES = 48;
/** The choices a walk visits of `all`, and a note when it is not all of them. */
function walkOf(ctx, control, all) {
  if (all.length <= MAX_CHOICES) return all;
  ctx.notes.push(`${control.key}: ${MAX_CHOICES} of ${all.length} choices walked, spread`);
  return spread(all.length, MAX_CHOICES).map((at) => all[at]);
}
/** A device's sweep stops here and the inventory says what it never reached. */
const SWEEP_MS = 20 * 60_000;
/** ⛔ `work/midi-to-effects` has merged into `integrate/m12-14` (checked 2026-11-19), so section 4 runs. */
const MIDI_TO_EFFECTS_MERGED = true;
const NO_CURSOR = readFileSync(join(ROOT, 'e2e', 'screenshot.css'), 'utf8');

const ARGS = parseProbeArgs(process.argv.slice(2));
if (ARGS.error) {
  console.error(`probe-m12-14: ${ARGS.error}`);
  console.error(
    'usage: node scripts/probe-m12-14.mjs <out> [--only=<id,…>] [--themes=dark] [--outbound=<path>] [--midi-to-effects]',
  );
  process.exit(2);
}
const THEMES = ARGS.themes;
const OUT = resolve(ARGS.out ?? '.');
const SHOTS = join(OUT, 'shots');
const PARAMS = join(OUT, 'params');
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
/** Set as the probe ends the app itself, so its exit then is not said as a crash. */
let ending = false;
const message = (error) => (error instanceof Error ? error.message : String(error));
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
const PHRASE_BARS = 16;
/**
 * ⛔ **The phrase every device hears**: a chord on each beat, loud and soft in turn, a bass note on
 * each bar, a high line every other beat — sixteen bars, so a dynamics device has a level to work
 * on, an EQ a spectrum, a de-esser a top end, and a Voice Changer a pitch.
 */
const PHRASE = (() => {
  const notes = [];
  const chords = [
    [48, 60, 64, 67],
    [45, 57, 60, 64],
    [41, 53, 57, 60],
    [43, 55, 59, 62],
  ];
  for (let beat = 0; beat < PHRASE_BARS * 4; beat += 1) {
    const chord = chords[Math.floor(beat / 4) % chords.length];
    const velocity = beat % 2 === 0 ? 112 : 64;
    const at = beat * PPQ;
    if (beat % 4 === 0) notes.push([at, BAR - 120, chord[0], 100]);
    for (const pitch of chord.slice(1)) notes.push([at, PPQ - 120, pitch, velocity]);
    if (beat % 2 === 1) notes.push([at, PPQ / 2, chord[3] + 24, 90]);
  }
  return notes;
})();

// ── The 38 devices ────────────────────────────────────────────────────────

/**
 * ⛔⛔ **THE DEVICES OF THE RUN, AND WHAT EACH FACE DRAWS** — `type` the roster id, `key` its
 * coverage id's (`devices.<key>`), `phase` its phase. The face's ids are the face builders'
 * (their reports, 2026-11-14), and a face not yet landed follows the brief's scheme: `face-<type>`,
 * `<type>-param-<id>`. ⚠ Where an id differs once a face lands, it is changed here, nowhere else.
 *
 * - `prefix`: what its controls' test ids put before a control's id (`eq-freq3`);
 * - `live`: readouts that must read as figures while the phrase plays (`{ id, words }`, a meter's
 *   `<id>-value` read where it has one);
 * - `pictures`: what must be drawn (an `svg` with something in it);
 * - `features`: `{ id, said, pattern, needs, keys }` — the stored values (by id) and the face's
 *   own keys (`keys`, test ids) that carry the feature, each of which the sweep must have worked;
 * - `skip`: test ids never pressed, each with why (a system dialog, a key that leaves the rack);
 * - `steps`: a function run after the sweep, for what a sweep cannot reach (two EQs, a sketch).
 */
const DEVICES = [
  // ── M12 ──
  {
    type: 'eq',
    key: 'eq',
    name: 'Wavelyne EQ',
    phase: 'm12',
    prefix: 'eq-',
    live: [{ id: 'eq-spectrum', drawn: true }],
    pictures: ['eq-display', 'eq-curve'],
    features: [
      {
        id: 'devices.eq.dynamic',
        said: 'each band’s threshold, ratio, attack and release, above or below, on its own side-chain',
        pattern:
          /^(dynamics|threshold|range|ratio|attack|release|auto_threshold|trigger|key|detector|key_low|key_high)\d+$/,
        needs: [/^threshold\d/, /^ratio\d/, /^attack\d/, /^release\d/, /^key\d/],
      },
      {
        id: 'devices.eq.spectral',
        said: 'a band working bin by bin on what rings inside it',
        pattern: /^(spectral_density|detector_tilt|dynamics\d+)$/,
        needs: [/^spectral_density$/],
      },
    ],
    skip: {
      'eq-open-': 'leaves this rack for the other EQ’s: pressed by the instance list’s step',
    },
    steps: eqSteps,
  },
  {
    type: 'channel_strip',
    key: 'channel-strip',
    name: 'Wavelyne Channel Strip',
    phase: 'm12',
  },
  { type: 'program_eq', key: 'program-eq', name: 'Wavelyne Program EQ', phase: 'm12' },
  {
    type: 'compressor',
    key: 'compressor',
    name: 'Wavelyne Compressor',
    phase: 'm12',
    prefix: 'compressor-',
    live: [
      { id: 'compressor-reduction' },
      { id: 'compressor-detector' },
      { id: 'compressor-threshold-now' },
    ],
    pictures: ['compressor-transfer'],
    features: [
      {
        id: 'devices.compressor.circuits',
        said: 'its styles, each named and voiced by us, with its circuits and colour',
        pattern: /^(style|cell|voicing|topology|character|circuit_noise|character_position|drive)$/,
        needs: [/^style$/, /^voicing$/],
      },
      {
        id: 'devices.compressor.history',
        said: 'its transfer curve and its level and reduction history, drawn live',
        pictures: ['compressor-transfer', 'compressor-history'],
        // ⚠ On the generic panel, its level curve and its reduction's trace are the same two.
        generic: ['face-level-curve', 'face-gain-trace'],
      },
    ],
  },
  {
    type: 'bus_compressor',
    key: 'bus-compressor',
    name: 'Wavelyne Bus Compressor',
    phase: 'm12',
    prefix: 'bus-compressor-',
    live: [{ id: 'bus-compressor-reduction' }, { id: 'bus-compressor-programme' }],
    pictures: ['bus-compressor-history'],
  },
  {
    type: 'multiband',
    key: 'multiband',
    name: 'Wavelyne Multiband',
    phase: 'm12',
    prefix: 'multiband-param-',
    live: [{ id: 'multiband-gain-0' }],
    pictures: ['multiband-map'],
    features: [
      {
        id: 'devices.multiband.floating',
        said: 'floating bands (up to six) on dynamic, linear or minimum phase crossovers',
        pattern: /^(bands|crossover_\d|crossover_phase|slope|band\d_(floating|frequency|q))$/,
        needs: [/^bands$/, /^crossover_phase$/, /floating/],
      },
      {
        id: 'devices.multiband.updown',
        said: 'upward and downward compression in every band',
        pattern: /^(band\d_ratio_(up|down)|upward|downward|mode)$/,
        needs: [/ratio_up/, /ratio_down/],
      },
    ],
  },
  {
    type: 'gate',
    key: 'gate',
    name: 'Wavelyne Gate',
    phase: 'm12',
    prefix: 'gate-param-',
    live: [{ id: 'gate-detector-readout' }, { id: 'gate-now-in' }, { id: 'gate-now-out' }],
    pictures: ['gate-detector'],
  },
  {
    type: 'limiter',
    key: 'limiter',
    name: 'Wavelyne Limiter',
    phase: 'm12',
    prefix: 'limiter-',
    live: [{ id: 'limiter-reduction' }, { id: 'limiter-momentary' }, { id: 'limiter-true-peak' }],
    pictures: ['limiter-waveform'],
    features: [
      {
        id: 'devices.limiter.algorithms',
        said: 'eight algorithms, lookahead, channel linking, true peak and dither',
        pattern:
          /^(character|lookahead|attack|transient_link|release_link|unity_gain|dc_filter|bit_depth|dither|noise_shaping)$/,
        needs: [/^character$/, /^lookahead$/, /_link$/, /^dither$/],
        choices: { id: 'character', count: 8 },
      },
      {
        id: 'devices.limiter.multiband',
        said: 'its multiband mode, each band limited from its own split',
        pattern:
          /^(multiband|crossover\d|band\d_(gain|priority)|separation|band_solo|priority_link)$/,
        needs: [/^multiband$/, /^crossover\d/, /^band\d_gain$/],
      },
    ],
  },
  {
    type: 'transient_shaper',
    key: 'transient-shaper',
    name: 'Wavelyne Transient Shaper',
    phase: 'm12',
    prefix: 'transient-param-',
    live: [{ id: 'transient-now-gain' }],
    pictures: [],
  },
  {
    type: 'de_esser',
    key: 'de-esser',
    name: 'Wavelyne De-Esser',
    phase: 'm12',
    prefix: 'de-esser-param-',
    live: [{ id: 'de-esser-detector-readout' }, { id: 'de-esser-now-level' }],
    pictures: ['de-esser-detector'],
  },
  {
    type: 'smart_gate',
    key: 'smart-gate',
    name: 'Wavelyne Smart Gate',
    phase: 'm12',
    prefix: 'smart-gate-param-',
    // ⛔ #51: its own readings, drawn by the Gate's part (`GateNow`) — the same ids under its stem.
    live: [
      { id: 'smart-gate-detector-readout' },
      { id: 'smart-gate-now-in' },
      { id: 'smart-gate-now-out' },
    ],
    pictures: ['smart-gate-detector'],
  },
  { type: 'utility', key: 'utility', name: 'Wavelyne Utility', phase: 'm12' },
  {
    type: 'resonance',
    key: 'resonance',
    name: 'Wavelyne Resonance',
    phase: 'm12',
    plain: false,
    prefix: 'resonance-',
    live: [{ id: 'resonance-cut-db' }, { id: 'resonance-in-level' }, { id: 'resonance-out-level' }],
    pictures: ['resonance-spectrum'],
    features: [
      {
        id: 'devices.resonance.tame',
        said: 'resonances found against the smoothed spectrum and cut only while they ring',
        pattern: /^(mode|amount|precision|prominence|focus|attack|release|range)$/,
        needs: [/^mode$/, /^amount$/, /^prominence$/],
      },
      {
        id: 'devices.resonance.balance',
        said: 'masked detail brought up and what dominates tamed',
        pattern: /^(unmask|subdue|lift_share|spectral_lean|listening_level|low_freq|high_freq)$/,
        needs: [/^unmask$/, /^subdue$/],
      },
    ],
  },
  // ── M13 ──
  {
    type: 'clipper',
    key: 'clipper',
    name: 'Wavelyne Clipper',
    phase: 'm13',
    live: [{ id: 'clipper-drive' }, { id: 'clipper-out' }],
    features: [
      {
        id: 'devices.clipper.flagship',
        said: 'its curves and the level-raising soft-clip mode',
        pattern: /^(mode|curve|knee_width|internal_headroom|squash|grit)$/,
        needs: [/^mode$/, /^curve$/],
      },
    ],
  },
  {
    type: 'tube_saturator',
    key: 'tube-saturator',
    name: 'Wavelyne Tube Saturator',
    phase: 'm13',
    features: [
      {
        id: 'devices.tube-saturator.flagship',
        said: 'the tube preamp and level stage with two inputs',
        pattern: /preamp|stage|input|level|tube/,
        needs: [/preamp|stage/, /input/],
      },
    ],
  },
  {
    type: 'tape',
    key: 'tape',
    name: 'Wavelyne Tape',
    phase: 'm13',
    live: [{ id: 'tape-in' }, { id: 'tape-out' }],
    features: [
      {
        id: 'devices.tape.flagship',
        said: 'machines, speeds, formulations, bias, wow and flutter, hiss, head bump and calibration',
        pattern: /^(path|speed|formulation|bias|wow|flutter|hiss|head_bump|calibration)$/,
        needs: [/^speed$/, /^formulation$/, /^wow$/, /^flutter$/, /^hiss$/, /^calibration$/],
      },
    ],
  },
  {
    type: 'drive',
    key: 'drive',
    name: 'Wavelyne Drive',
    phase: 'm13',
    features: [
      {
        id: 'devices.drive.flagship',
        said: 'five drive circuits, the +20 dB switch, tone, steep and auto gain',
        pattern: /circuit|boost|20|tone|steep|auto_gain/,
        needs: [/circuit/, /tone/, /steep/, /auto_gain/],
      },
    ],
  },
  { type: 'amp_head', key: 'amp-head', name: 'Wavelyne Amp Head', phase: 'm13' },
  { type: 'cabinet', key: 'cabinet', name: 'Wavelyne Cabinet', phase: 'm13' },
  {
    type: 'guitar_amp',
    key: 'guitar-amp',
    name: 'Wavelyne Guitar Amp',
    phase: 'm13',
    features: [
      {
        id: 'devices.guitar-amp-suite',
        said: 'pedals, amps, modelled cabinets and microphones, the tuner, the gate and the doubler',
        pattern: /pedal|model|amp|cab|mic|tuner|gate|doubl/,
        needs: [/pedal/, /cab/, /mic/, /tuner/, /gate/, /doubl/],
      },
    ],
  },
  {
    type: 'delay',
    key: 'delay',
    name: 'Wavelyne Delay',
    phase: 'm13',
    features: [
      {
        id: 'devices.delay.lines',
        said: 'its two lines, the filters in the feedback and its modulation slots',
        pattern: /line|^time|feedback|low_cut|high_cut|mod/,
        needs: [/line|2$/, /low_cut/, /mod/],
      },
      {
        id: 'devices.delay.taps',
        said: 'its multi-tap mode of up to 64 taps',
        pattern: /tap/,
      },
    ],
  },
  {
    type: 'tape_echo',
    key: 'tape-echo',
    name: 'Wavelyne Tape Echo',
    phase: 'm13',
    features: [
      {
        id: 'devices.tape-echo.rhythm',
        said: 'its styles and its rhythm mode of up to 16 taps',
        pattern: /rhythm|tap|style|heads|medium/,
        needs: [/rhythm|tap/, /style|medium/],
      },
    ],
  },
  { type: 'pitch_delay', key: 'pitch-delay', name: 'Wavelyne Pitch Delay', phase: 'm13' },
  {
    type: 'reverb',
    key: 'reverb',
    name: 'Wavelyne Reverb',
    phase: 'm13',
    live: [{ id: 'reverb-rt60' }, { id: 'reverb-in' }, { id: 'reverb-out' }],
    pictures: ['reverb-curves'],
    features: [
      {
        id: 'devices.reverb.eras',
        said: 'its colour eras and modes, its decay-rate and post EQs, ducking and freeze',
        pattern: /^(era|mode|decay_mode|decay_eq\d+_\w+|band\d+_\w+|duck|duck_release|freeze)$/,
        needs: [/^era$/, /^mode$/, /^decay_eq/, /^duck$/, /^freeze$/],
      },
    ],
    skip: { 'reverb-match-pick': 'opens the system’s audio file dialog (`reverb_match_impulse`)' },
  },
  {
    type: 'plate',
    key: 'plate',
    name: 'Wavelyne Plate',
    phase: 'm13',
    live: [{ id: 'plate-rt60' }, { id: 'plate-in' }, { id: 'plate-out' }],
    pictures: ['plate-curves'],
    features: [
      {
        id: 'devices.plate.sizes',
        said: 'its sizes and damping',
        pattern: /^(plate|size|damping|damper|tension)$/,
        needs: [/^size$|^plate$/, /^damp/],
      },
    ],
  },
  {
    type: 'chorus',
    key: 'chorus',
    name: 'Wavelyne Chorus',
    phase: 'm13',
  },
  {
    type: 'phaser',
    key: 'phaser',
    name: 'Wavelyne Phaser',
    phase: 'm13',
    live: [{ id: 'phaser-sweep' }, { id: 'phaser-out' }],
  },
  { type: 'flanger', key: 'flanger', name: 'Wavelyne Flanger', phase: 'm13' },
  {
    type: 'filter',
    key: 'filter',
    name: 'Wavelyne Filter',
    phase: 'm13',
    live: [{ id: 'filter-sweep' }, { id: 'filter-out' }],
  },
  { type: 'stutter', key: 'stutter', name: 'Wavelyne Stutter', phase: 'm13' },
  { type: 'lo_fi', key: 'lo-fi', name: 'Wavelyne Lo-Fi', phase: 'm13' },
  {
    type: 'room',
    key: 'room',
    name: 'Wavelyne Room',
    phase: 'm13',
    live: [{ id: 'room-rt60' }, { id: 'room-in' }, { id: 'room-out' }],
    pictures: ['room-curves'],
    features: [
      {
        id: 'devices.room.chambers',
        said: 'its chambers, the speaker and microphone placed',
        pattern: /^(chamber|speaker|speaker_facing|mic_type|mic_position|mics)$/,
        needs: [/^chamber$/, /^speaker/, /^mic/],
      },
    ],
  },
  {
    type: 'saturator',
    key: 'saturator',
    name: 'Wavelyne Saturator',
    phase: 'm13',
    features: [
      {
        id: 'devices.saturator.flagship',
        said: 'multiband saturation (up to six bands), its styles and its modulation',
        pattern: /band|style|mod|crossover/,
        needs: [/band/, /style/, /mod/],
      },
    ],
  },
  { type: 'shaper', key: 'shaper', name: 'Wavelyne Shaper', phase: 'm13' },
  {
    type: 'voice_changer',
    key: 'voice-changer',
    name: 'Wavelyne Voice Changer',
    phase: 'm13',
    prefix: 'param-',
    live: [{ id: 'voice-changer-heard' }, { id: 'voice-changer-latency' }],
  },
  { type: 'echo_reverb', key: 'echo-reverb', name: 'Wavelyne Echo Reverb', phase: 'm13' },
  {
    type: 'doubler',
    key: 'doubler',
    name: 'Wavelyne Doubler',
    phase: 'm13',
    plain: false,
    faceId: null,
    features: [
      {
        id: 'devices.doubler.voices',
        said: 'its Voices mode: two or four voices, each with gain, pan, delay, detune, pitch modulation, feedback with its high-pass and an octave below; the direct sound, shelves on the voices, and meters',
        pattern: /voice|gain|pan|delay|detune|feedback|octave|direct|shelf/,
        needs: [/voices/, /gain/, /pan/, /detune/, /feedback/, /octave/, /direct/, /shelf/],
      },
    ],
  },
  // ── M14 ──
  {
    type: 'wavetable',
    key: 'wavetable',
    name: 'Wavelyne Wavetable',
    phase: 'm14',
    plain: false,
    instrument: true,
    prefix: 'wt-param-',
    sweepMs: 40 * 60_000,
    live: [{ id: 'wt-live-voices' }, { id: 'wt-live-note', words: true }],
    pictures: ['wt-view-1'],
    features: [
      {
        id: 'devices.wavetable.voices',
        said: 'three oscillators, a sub and noise, unison to 16, mono, poly and legato, 32 voices',
        pattern: /^(voice_mode|voices|glide\w*|osc\d_(on|unison|detune)|sub_\w+|noise_\w+)$/,
        needs: [/^voices$/, /^voice_mode$/, /^osc3_/, /unison/, /^sub_/, /^noise_/],
      },
      {
        id: 'devices.wavetable.warp',
        said: 'its wavetable mode and its warps',
        pattern: /^osc\d_warp/,
      },
      {
        id: 'devices.wavetable.editor',
        said: 'its wavetable editor: draw, a formula, audio and images imported',
        keys: [/^wt-editor-\d+$|^wt-editor-tools/, /^wt-editor-(insert|duplicate|reverse)/],
      },
      {
        id: 'devices.wavetable.sample',
        said: 'its Sample mode',
        pattern: /^osc\d_(sample_\w+|loop_\w+|slice\w*|tempo_lock|round_robin|timbre_shift)$/,
      },
      {
        id: 'devices.wavetable.multisample',
        said: 'its Multisample mode, on MIDI Master’s library',
        keys: [/^wt-osc\d-(family|instrument-pick)$/],
      },
      { id: 'devices.wavetable.granular', said: 'its Granular mode', pattern: /^osc\d_grain_/ },
      {
        id: 'devices.wavetable.spectral',
        said: 'its Spectral mode and its spectral warps',
        pattern: /spectral/,
      },
      {
        id: 'devices.wavetable.mixer',
        said: 'its mixer and routing',
        pattern: /^(osc\d_(level|pan|route|bus\d)|bus\d\w*|direct\w*)$/,
      },
      {
        id: 'devices.wavetable.filters',
        said: 'its two filters and their types',
        pattern: /^filter\d?_/,
        needs: [/^filter1_/, /^filter2_/],
      },
      {
        id: 'devices.wavetable.mod',
        said: 'its modulation: envelopes, LFOs, macros and the matrix',
        pattern: /^(env\d|lfo\d+|macro\d|mseg\d|random\d|math\d|tracker\d)/,
        keys: [/^wt-slot-\d+-|^wt-matrix/],
      },
      { id: 'devices.wavetable.arp', said: 'its arpeggiator', pattern: /^arp_/ },
      { id: 'devices.wavetable.clips', said: 'its clip sequencer', pattern: /^clips?_/ },
      {
        id: 'devices.wavetable.fx',
        said: 'its effects rack, Wavelyne’s own devices inside',
        keys: [/^wt-effects-(add|rack)/, /^wt-card-/],
      },
      {
        id: 'devices.wavetable.tuning',
        said: 'its microtuning, layers and MPE',
        pattern: /^(tuning|concert\w*|root|scale\w*|layer\w*|split\w*|bend\w*|key\w*)$/,
      },
    ],
    skip: {
      'wt-file-':
        'chooses a file through the system dialog (`device_samples_pick`); `-off` clears it',
      'wt-spectral-picture-choose': 'opens the system’s picture dialog (`wavetable_image_pick`)',
      'wt-scale-choose': 'opens the system’s Scala dialog (`wavetable_tuning_pick`)',
      'wt-editor-import-audio': 'opens the system’s audio dialog (`wavetable_editor_audio`)',
      'wt-editor-import-image': 'opens the system’s picture dialog (`wavetable_editor_image`)',
    },
  },
];

/** A device's coverage ids: its own, its face's, its features', its library's and its budget's. */
function idsOf(spec) {
  const plain = spec.plain === false ? null : `devices.${spec.key}`;
  const face = spec.faceId === null ? null : (spec.faceId ?? `devices.${spec.key}.face`);
  const presets =
    spec.phase === 'm12'
      ? 'devices.m12-presets'
      : spec.phase === 'm13'
        ? 'devices.m13-presets'
        : 'devices.wavetable.presets';
  const perf =
    spec.phase === 'm12' ? 'perf.m12' : spec.phase === 'm13' ? 'perf.m13' : 'perf.wavetable';
  const features = (spec.features ?? []).map((feature) => feature.id);
  return { plain, face, features, presets, perf, primary: plain ?? face ?? features[0] };
}

/** ⛔ Every id this probe exists to drive (TASK-621 to TASK-679B's); any never named nor skipped is a hole. */
const ALL_IDS = [
  ...new Set([
    ...DEVICES.flatMap((spec) => {
      const ids = idsOf(spec);
      return [ids.plain, ids.face, ...ids.features, ids.presets, ids.perf].filter(Boolean);
    }),
    'devices.eq.sketch',
    'devices.eq.instances',
    'devices.wavetable.face',
    'shell.performance-meter',
    'shell.no-outbound',
    'shell.cursor',
    'shell.toggles',
    'shell.no-overlap',
    'shell.box-spacing',
    'devices.grid-named',
    // ⛔ The run's own features, each a probe of its own (`scripts/probe-features/`, section 8).
    ...featureIds(),
  ]),
];
const WANTED = ALL_IDS.filter((id) => selected(ARGS.only, [id]));
const runsDevice = (spec) => {
  const ids = idsOf(spec);
  const extra = spec.type === 'eq' ? ['devices.eq.sketch', 'devices.eq.instances'] : [];
  return selected(ARGS.only, [ids.plain, ids.face, ...ids.features, ...extra].filter(Boolean));
};
if (ARGS.listIds) {
  for (const id of WANTED) console.log(id);
  const devices = DEVICES.filter(runsDevice).map((spec) => spec.type);
  console.log(`${WANTED.length} id(s); ${devices.length} device(s): ${devices.join(', ')}`);
  process.exit(0);
}

// ── The guard's ears, over every window ───────────────────────────────────

const heardPages = new WeakSet();
const watchedLaunches = new WeakSet();

/** ⛔ Where a red line came from, said as it happens (probe-m11's `traceErrors`). */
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
  page.on('response', async (response) => {
    if (!response.url().includes('ipc.localhost/') || response.request().method() !== 'POST')
      return;
    const headers = await response.allHeaders().catch(() => ({}));
    if (response.status() < 400 && headers['tauri-response'] !== 'error') return;
    const during = section;
    const command = decodeURIComponent(
      response.url().split('ipc.localhost/')[1]?.split('?')[0] ?? '',
    );
    const body = await response.text().catch(() => '');
    void where().then((window) => {
      console.log(`  ⚠ ${command} refused in ${window}, during ${during}: ${body.slice(0, 200)}`);
    });
  });
}

/**
 * ⛔⛔ **ANIMATION FRAMES HELD TO SIXTY A SECOND, AS A 60 HZ DISPLAY DRAWS THEM.** Every window
 * asks its meters (and an open face its readings) once a frame: on this machine's 240 Hz display
 * that is some 400 requests a second a window, which the CDP driver must take in one by one, and on
 * a loaded machine it falls behind them, a press timing out on a control that is there. Each frame
 * a window asks for is given no sooner than 14 ms after it asked (`requestAnimationFrame` wrapped,
 * `cancelAnimationFrame` with it), which is what a 60 Hz display gives it anyway; nothing else of
 * the window changes. ⚠ `--native-frames` leaves the display's own rate.
 */
async function sixtyFrames(page) {
  if (ARGS.nativeFrames) return;
  await page
    .evaluate(() => {
      const window = globalThis;
      if (window.__probeSixty === true) return;
      window.__probeSixty = true;
      const ask = window.requestAnimationFrame.bind(window);
      const cancel = window.cancelAnimationFrame.bind(window);
      const live = new Map();
      let next = 1;
      window.requestAnimationFrame = (callback) => {
        const id = next;
        next += 1;
        const asked = window.performance.now();
        const step = (now) => {
          if (now - asked >= 14) {
            live.delete(id);
            callback(now);
          } else {
            live.set(id, ask(step));
          }
        };
        live.set(id, ask(step));
        return id;
      };
      window.cancelAnimationFrame = (id) => {
        const native = live.get(id);
        if (native !== undefined) cancel(native);
        live.delete(id);
      };
    })
    .catch(() => {});
}

/** ⛔ One set of ears over every window of a launch, now and after (probe-m11's). */
function hearEverywhere(win, ears) {
  heardPages.add(win);
  void sixtyFrames(win);
  const attach = (page) => {
    if (heardPages.has(page)) return;
    heardPages.add(page);
    listen(page, ears);
    traceErrors(page, null);
    void sixtyFrames(page);
  };
  const context = win.context();
  for (const page of context.pages()) attach(page);
  if (!watchedLaunches.has(context)) {
    watchedLaunches.add(context);
    context.on('page', attach);
  }
}

/** The refusals this probe ASKS for, each excused by its own check, never by kind. */
const excused = new Set();
const refusalsSaid = (refusals) =>
  refusals
    .slice(0, 4)
    .map((each) => `${each.call.command}: ${JSON.stringify(each.refusal)}`)
    .join(' | ');

/**
 * ⛔ **The commands that read and poll**: the probe's own reads and every face's live polls. A
 * control's move is judged by the commands it called, never by these.
 */
const BACKGROUND = new Set([
  'device_panel',
  'device_rack',
  'device_readings',
  'arrangement_state',
  'arrangement_clips',
  'perf_reading',
  'factory_presets',
  'mixer_state',
  'crash_list',
  'audio_status',
  'transport_locate',
  'transport_play',
  'transport_stop',
  'sub_view',
  'pair_view',
  'eq_view',
  'eq_instances',
  'resonance_view',
  'resonance_curve',
  'compressor_view',
  'bus_compressor_view',
  'limiter_view',
  'reverb_view',
  'plate_view',
  'room_view',
  'wavetable_live',
  'wavetable_curves',
  'wavetable_table',
  'wavetable_catalogue',
  'wavetable_sample',
  'wavetable_spectrum',
  'motion_block_get',
  'voice_changer_scale',
  'meter_levels',
  'window_is_maximized',
  'armed_instrument_panel',
]);

/**
 * ⛔ **The polls this window makes by itself, learnt by listening**: every command asked while
 * nothing is pressed for `ms` joins `BACKGROUND`, so a dead key is never passed by a poll that
 * happened to answer while it was pressed. Answers the commands learnt.
 */
async function learnBackground(ears, ms = 2500) {
  const from = markOf(ears);
  await pause(ms);
  const learnt = [...new Set(ears.asked.slice(from))].filter((command) => !BACKGROUND.has(command));
  for (const command of learnt) BACKGROUND.add(command);
  return learnt;
}

/**
 * ⛔ **A place in the ears' `asked`, and how many calls were answered then** — a call asked from
 * there on is answered after it, so its answer is among the calls from that count on. ⚠ Read from
 * there, never from the run's first call: a long run hears tens of thousands.
 */
const callMarks = new Map();
function markOf(ears) {
  const at = ears.asked.length;
  callMarks.set(at, ears.calls.length);
  return at;
}
/** The calls answered since place `from`. */
const callsSince = (ears, from) => ears.calls.slice(callMarks.get(from) ?? 0);

/** The commands asked since place `from` that are a control's own (not a read, not a poll). */
const ownAsked = (ears, from) =>
  ears.asked.slice(from).filter((command) => !BACKGROUND.has(command));
/** Those answered, and those refused. */
function ownCalls(ears, from) {
  const calls = callsSince(ears, from).filter(
    (call) => (call.askedAt ?? -1) >= from && !BACKGROUND.has(call.command),
  );
  return {
    answered: calls.filter((call) => call.ok).map((call) => call.command),
    refused: calls.filter((call) => !call.ok),
  };
}

/** Polls `read` every `every` ms until `done`, or `timeout`; answers the last value read. */
async function pollFast(read, done, timeout = 2000, every = 60) {
  const deadline = Date.now() + timeout;
  for (;;) {
    const value = await read();
    if (done(value) || Date.now() > deadline) return value;
    await pause(every);
  }
}

/**
 * ⛔ **Waits for what a press set going**: every command of the control's own asked since `from`
 * answered (by `timeout`), then a frame. ⚠ A press that called nothing waits `quiet` ms.
 */
async function settle(ears, from, { timeout = 2500, quiet = 350 } = {}) {
  const started = Date.now();
  for (;;) {
    const asked = ownAsked(ears, from).length;
    const answered = callsSince(ears, from).filter(
      (call) => (call.askedAt ?? -1) >= from && !BACKGROUND.has(call.command),
    ).length;
    if (asked > 0 && answered >= asked) break;
    if (asked === 0 && Date.now() - started > quiet) break;
    if (Date.now() - started > timeout) break;
    await pause(30);
  }
  await pause(50);
}

// ── Small readings and presses ────────────────────────────────────────────

const shotPath = (theme, at, name) => {
  const dir = join(SHOTS, theme);
  mkdirSync(dir, { recursive: true });
  return join(dir, `${String(at).padStart(2, '0')}-${name}.png`);
};
const undo = (win) => fromMenu(win, 'edit', 'menu-undo');
const undoLabel = async (win) =>
  (await invoke(win, 'arrangement_state').catch(() => null))?.summary?.undoLabelKey ?? null;
/**
 * ⛔ **Where the undo log stands**: its length and what Undo and Redo would do. ⚠ Two edits of
 * one kind share a label, so a label alone cannot say a second one landed; the length can.
 */
const editMark = async (win) => {
  const summary = (await invoke(win, 'arrangement_state').catch(() => null))?.summary;
  return summary === undefined
    ? null
    : `${summary.operations}|${summary.undoLabelKey}|${summary.redoLabelKey}|${summary.canUndo}`;
};
const parkIn = (page) => page.mouse.move(2, 2);
const box = (page, testId) =>
  page
    .getByTestId(testId)
    .first()
    .boundingBox()
    .catch(() => null);
const exists = async (page, testId) => (await page.getByTestId(testId).count()) > 0;

// ── Building through the app's own commands (probe-m11's) ─────────────────

async function clipsOf(win, tracks) {
  const { arrangement } = await invoke(win, 'arrangement_state');
  return invoke(win, 'arrangement_clips', {
    tracks,
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks, 64 * BAR),
  });
}

/** ⛔ A device added through the device command, at the end of the rack; its card, or `null`. */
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

/** ⛔ A MIDI track with its rack and one pattern of `notes`. Answers `{ id, clip }`. */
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

/** A device's panel as the backend answers it, or `null`. */
const panelOf = (win, track, device) =>
  invoke(win, 'device_panel', { track, device }).catch(() => null);
/** A panel's controls by id: `{ id: value }`. */
const valuesIn = (panel) =>
  Object.fromEntries((panel?.params ?? []).map((param) => [param.id, param.value]));

/** ⛔ Plays the phrase from its start. */
async function playFromStart(win) {
  await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
  return invoke(win, 'transport_play').catch(() => null);
}

/** ⛔ Whether the transport is running with its playhead moving: two readings, half a second apart. */
async function playing(win) {
  const first = await invoke(win, 'audio_status').catch(() => null);
  await pause(500);
  const second = await invoke(win, 'audio_status').catch(() => null);
  return {
    ok: second?.running === true && (second?.position ?? 0) > (first?.position ?? 0),
    why: `${second?.transport ?? '?'}, position ${first?.position ?? '?'} → ${second?.position ?? '?'}`,
  };
}

/** ⚠ A readout of what reaches the device that says it hears nothing: an input at −100 dB or under. */
const hearsNothing = (text) => {
  const level = /\bIn\s+(-?\d+(?:\.\d+)?)/.exec(String(text ?? ''));
  return level !== null && Number(level[1]) <= -100;
};
const stopPlaying = (win) => invoke(win, 'transport_stop').catch(() => {});

/** ⛔ Wherever the Editor is: its own window or docked (probe-m11's `editorPage`). */
async function editorPage(win, ears) {
  const find = async () => {
    const own = await windowOf(win, 'editor');
    if (own !== null) return own.page;
    const docked = win.getByTestId('region-editor');
    return (await docked.count()) > 0 && (await docked.first().isVisible()) ? win : null;
  };
  const already = await find();
  if (already !== null) return already;
  for (let press = 0; press < 3; press += 1) {
    await win
      .getByTestId('panel-button-editor')
      .click({ timeout: 10_000 })
      .catch(() => {});
    // ⚠ Made for the first time, the window takes longer than it does after.
    const page = await poll(find, (each) => each !== null, press === 0 ? 25_000 : 12_000);
    if (page !== null) {
      hearEverywhere(win, ears);
      return page;
    }
  }
  return null;
}

/** ⛔ The Editor's window on `track`'s rack, once `card` is on it (probe-m11's `editorRack`). */
async function editorRack(win, track, card, ears) {
  if (!(await selectTrack(win, track).catch(() => false))) {
    const header = win.getByTestId(`track-header-${track}`);
    await header.scrollIntoViewIfNeeded().catch(() => {});
    await header.click({ position: { x: 3, y: 3 }, timeout: 10_000 }).catch(() => {});
    await poll(
      () => header.getAttribute('data-selected').catch(() => null),
      (value) => value === 'true',
      5000,
    );
  }
  const page = await editorPage(win, ears);
  if (page === null) return null;
  const tab = page.getByTestId('editor-tab-rack');
  if (await shows(tab, 'visible', 10_000)) await tab.click({ timeout: 10_000 }).catch(() => {});
  if (!(await shows(page.getByTestId(`device-card-${card}`), 'visible', 15_000))) {
    await page
      .screenshot({ path: shotPath('flows', 91, `editor-${card}`), style: NO_CURSOR })
      .catch(() => {});
    return null;
  }
  return page;
}

/** ⛔ Opens `card`'s panel on the rack, never pressing *Open* on one already open. */
async function openCard(page, card) {
  const open = page.getByTestId(`device-open-${card}`);
  const openNow = async () => {
    const order = await page.evaluate(() =>
      [
        ...globalThis.document.querySelectorAll(
          '[data-testid="device-rack"] [data-testid^="device-card-"], [data-testid="device-rack"] [data-testid^="device-panel-"]',
        ),
      ].map((element) => element.getAttribute('data-testid')),
    );
    return openPanelCard(order) === card;
  };
  if (await openNow()) return true;
  if (!(await shows(open, 'visible', 10_000))) return false;
  await open.click({ timeout: 10_000 }).catch(() => {});
  return poll(openNow, (yes) => yes, 10_000);
}

/**
 * ⛔ **Photographed in each theme**: the theme set through Settings in the main window, waited for
 * in `page`, then the window and `alone` by itself into `<out>/shots/<theme>/`.
 */
async function photograph(win, page, at, name, alone, overlap = []) {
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
    // ⛔ No words over a control, in this theme, in each part photographed.
    for (const part of overlap) await overlapCheck(page, { ...part, theme });
    said.push({ theme, landed });
  }
  return said;
}
const themesLanded = (said) =>
  said.length === THEMES.length && said.every((each) => each.landed === each.theme);
const themesSaid = (said) => said.map((each) => `${each.theme}→${each.landed}`).join(', ');

// ── No words over a control (the owner, 2026-11-14) ───────────────────────

/**
 * ⛔ **EVERY TEXT AND CONTROL BOX IN A PANEL, AS THE PAGE DRAWS IT** — read in the page: each
 * visible control (by role) and each visible run of words, its box, its place in the panel's tree
 * (`path`, so a box inside another is never said to cross it) and the box that bounds it (the
 * panel, a part that clips, or a part that scrolls). ⚠ Pictures (`svg`) are drawings, whose
 * marks sit on each other by design, and stay out; so does whatever is hidden or transparent.
 */
function measureInPage({ selector }) {
  const document = globalThis.document;
  const root = document.querySelector(selector);
  if (root === null) return null;
  const rect = (box) => ({ x: box.x, y: box.y, width: box.width, height: box.height });
  const hidden = (element) => {
    for (let at = element; at !== null && at !== root.parentElement; at = at.parentElement) {
      const style = globalThis.getComputedStyle(at);
      if (
        style.display === 'none' ||
        style.visibility === 'hidden' ||
        Number(style.opacity) === 0
      ) {
        return true;
      }
      // ⚠ Words kept for a screen reader only: a box of a pixel or less that clips what is in it.
      if (style.overflow !== 'visible' || style.clipPath.startsWith('inset')) {
        const box = at.getBoundingClientRect();
        if (box.width <= 1 || box.height <= 1) return true;
      }
    }
    return false;
  };
  const paths = new Map([[root, '0']]);
  const pathOf = (element) => {
    if (paths.has(element)) return paths.get(element);
    const parent = element.parentElement;
    const path = `${pathOf(parent)}/${[...parent.children].indexOf(element)}`;
    paths.set(element, path);
    return path;
  };
  const clipOf = (element, from = element.parentElement) => {
    for (let at = from; at !== null; at = at.parentElement) {
      const style = globalThis.getComputedStyle(at);
      const x = style.overflowX;
      if (x === 'auto' || x === 'scroll') return { kind: 'scroll' };
      if (x === 'hidden' || x === 'clip') {
        const ellipsis = [element, at].some(
          (each) => globalThis.getComputedStyle(each).textOverflow === 'ellipsis',
        );
        return {
          kind: at === root ? 'root' : 'clip',
          rect: rect(at.getBoundingClientRect()),
          ellipsis,
          id:
            at.getAttribute('data-testid') ?? at.className?.toString().split(' ')[0] ?? at.tagName,
        };
      }
      if (at === root) break;
    }
    return { kind: 'root' };
  };
  // ⚠ What of a box can ever show: cut to every part around it that clips (an ellipsis's whole
  // line is wider than what shows). ⚠ Never by a part that scrolls: a row scrolled away still
  // crosses what it crosses, and shows it when scrolled to (Settings ▸ Credits' last rows).
  // ⚠ A run of words is cut by its own element too (`from` the element itself); a control by those
  // around it only (its own overflow clips what is inside it, not itself).
  const shownOf = (element, box, from = element.parentElement) => {
    let shown = { left: box.left, top: box.top, right: box.right, bottom: box.bottom };
    for (let at = from; at !== null; at = at.parentElement) {
      const style = globalThis.getComputedStyle(at);
      const cuts = (axis) => axis === 'hidden' || axis === 'clip';
      const scrolls = (axis) => axis === 'auto' || axis === 'scroll';
      // ⚠ What is past a part that scrolls is cut by nothing above it: it shows when scrolled to.
      if (scrolls(style.overflowX) || scrolls(style.overflowY)) break;
      if (cuts(style.overflowX) || cuts(style.overflowY)) {
        const clip = at.getBoundingClientRect();
        shown = {
          left: Math.max(shown.left, clip.left),
          top: Math.max(shown.top, clip.top),
          right: Math.min(shown.right, clip.right),
          bottom: Math.min(shown.bottom, clip.bottom),
        };
      }
      if (at === root) break;
    }
    return {
      x: shown.left,
      y: shown.top,
      width: Math.max(0, shown.right - shown.left),
      height: Math.max(0, shown.bottom - shown.top),
    };
  };
  const idOf = (element) =>
    element.closest('[data-testid]')?.getAttribute('data-testid') ?? element.tagName.toLowerCase();
  const SELECTOR =
    '[role="slider"],select,[role="radiogroup"],[role="radio"],[role="switch"],[aria-pressed],[role="checkbox"],input:not([type="hidden"]),textarea,[role="tablist"],[role="tab"],[aria-haspopup="listbox"],[role="spinbutton"],button,[role="button"],[role="menuitem"],a[href]';
  const boxes = [];
  for (const element of root.querySelectorAll(SELECTOR)) {
    if (element.closest('svg') !== null || hidden(element)) continue;
    const box = element.getBoundingClientRect();
    // ⚠ A native box drawn over by its own look is a pixel square, and no box to a producer.
    if (box.width < 3 || box.height < 3) continue;
    const shown = shownOf(element, box);
    if (shown.width < 1 || shown.height < 1) continue;
    boxes.push({
      kind: 'control',
      shown,
      id: idOf(element),
      text: (element.getAttribute('aria-label') ?? element.textContent ?? '')
        .replace(/\s+/g, ' ')
        .trim()
        .slice(0, 40),
      rect: rect(box),
      path: pathOf(element),
      clip: clipOf(element),
    });
  }
  const walker = document.createTreeWalker(root, 4);
  let count = 0;
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const words = (node.textContent ?? '').replace(/\s+/g, ' ').trim();
    const parent = node.parentElement;
    if (words === '' || parent === null) continue;
    if (parent.closest('svg,select,option,textarea,script,style') !== null || hidden(parent))
      continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const at = count;
    count += 1;
    for (const box of range.getClientRects()) {
      if (box.width < 1 || box.height < 1) continue;
      const shown = shownOf(parent, box, parent);
      if (shown.width < 1 || shown.height < 1) continue;
      boxes.push({
        kind: 'text',
        shown,
        id: idOf(parent),
        text: words.slice(0, 40),
        rect: rect(box),
        path: `${pathOf(parent)}#t${at}`,
        clip: clipOf(parent, parent),
      });
    }
  }
  return { root: rect(root.getBoundingClientRect()), boxes };
}

/** Every overlap hit of the run, by part and theme, for `<out>/overlap.json`. */
const overlapLog = [];
/** ⚠ Hits photographed per part and theme, the rest said in `overlap.json`. */
const OVERLAP_SHOTS = 8;

/**
 * ⛔⛔ **NO WORDS OVER A CONTROL** (`@shell.no-overlap`, the owner, 2026-11-14: *"there is text
 * over controls and other text for this app"*): every visible text and control box of `selector`
 * in `page` measured, none may cross another (1 px of tolerance) or poke out of its panel. Each
 * hit is said with its test id, its words and both boxes, and photographed with the two boxes
 * outlined, into `<out>/shots/overlap/<theme>/`.
 */
async function overlapCheck(page, { name, selector, theme }) {
  const measured = await page.evaluate(measureInPage, { selector }).catch(() => null);
  const hits = measured === null ? [] : overlapHits({ boxes: measured.boxes, root: measured.root });
  const verdict = overlapVerdict(measured === null ? null : { boxes: measured.boxes.length, hits });
  check(
    `@shell.no-overlap: ${name} (${theme}) — no words over a control, nothing past its panel`,
    verdict.ok,
    verdict.why,
  );
  for (const hit of hits) overlapLog.push({ part: name, theme, said: hitSaid(hit), hit });
  for (const [at, hit] of hits.slice(0, OVERLAP_SHOTS).entries()) {
    const moved = await page
      .evaluate(
        ({ selector: within, path }) => {
          const root = globalThis.document.querySelector(within);
          let element = root;
          for (const step of path.split('#')[0].split('/').slice(1)) {
            element = element?.children[Number(step)] ?? null;
          }
          if (!element) return { dx: 0, dy: 0 };
          const was = element.getBoundingClientRect();
          element.scrollIntoView({ block: 'center', inline: 'center' });
          const now = element.getBoundingClientRect();
          return { dx: now.x - was.x, dy: now.y - was.y };
        },
        { selector, path: hit.a.path },
      )
      .catch(() => ({ dx: 0, dy: 0 }));
    const shift = (box) => ({ ...box, x: box.x + moved.dx, y: box.y + moved.dy });
    const boxes = [shift(hit.a.rect), shift(hit.b.rect)];
    await page
      .evaluate((marks) => {
        for (const [index, mark] of marks.entries()) {
          const outline = globalThis.document.createElement('div');
          outline.setAttribute('data-probe-mark', '');
          Object.assign(outline.style, {
            position: 'fixed',
            left: `${mark.x}px`,
            top: `${mark.y}px`,
            width: `${mark.width}px`,
            height: `${mark.height}px`,
            outline: `2px solid ${index === 0 ? '#ff2d55' : '#2d9cff'}`,
            pointerEvents: 'none',
            zIndex: '2147483647',
          });
          globalThis.document.body.appendChild(outline);
        }
      }, boxes)
      .catch(() => {});
    const x = Math.max(0, Math.min(...boxes.map((box) => box.x)) - 24);
    const y = Math.max(0, Math.min(...boxes.map((box) => box.y)) - 24);
    const width = Math.max(...boxes.map((box) => box.x + box.width)) + 24 - x;
    const height = Math.max(...boxes.map((box) => box.y + box.height)) + 24 - y;
    const dir = join(SHOTS, 'overlap', theme);
    mkdirSync(dir, { recursive: true });
    const file = `${name.replace(/[^\w.-]+/g, '-')}-${String(at + 1).padStart(2, '0')}.png`;
    await page.screenshot({ path: join(dir, file), clip: { x, y, width, height } }).catch(() => {});
    await page
      .evaluate(() => {
        for (const mark of globalThis.document.querySelectorAll('[data-probe-mark]')) mark.remove();
      })
      .catch(() => {});
  }
  for (const hit of hits.slice(0, 20))
    console.log(`  ▶ overlap in ${name} (${theme}): ${hitSaid(hit)}`);
  return { hits: hits.length, ok: verdict.ok };
}

// ── The sweep ─────────────────────────────────────────────────────────────

/** ⛔ The hardware set's art, whose on state is its own render (the toggles' rule leaves it). */
const ART = [
  'wavelyne-toggle',
  'wavelyne-hard-button',
  'wavelyne-hard-toggle',
  'wavelyne-meter-clip',
];

/**
 * ⛔ **EVERY CONTROL IN A FACE'S ROOTS, AS THE PAGE DRAWS THEM NOW** — read in the page in one
 * pass: each visible interactive element (by role, or what its tag is), its kind, its name, its
 * test id, whether it is disabled, and a tag (`data-probe`) the probe finds it by. A radio of a
 * radiogroup and a tab of a tablist are `member`s of their group, worked by it. ⚠ The shell's
 * Suggest and Recipe tools are earlier phases' and stay out.
 */
function gatherInPage({ roots, mark, art }) {
  const document = globalThis.document;
  const shown = (element) => {
    const rect = element.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return false;
    const style = globalThis.getComputedStyle(element);
    return style.visibility !== 'hidden' && style.display !== 'none';
  };
  const nameOf = (element) => {
    const label = element.getAttribute('aria-label');
    if (label) return label.trim();
    const by = element.getAttribute('aria-labelledby');
    if (by) {
      const text = by
        .split(/\s+/)
        .map((id) => document.getElementById(id)?.textContent ?? '')
        .join(' ')
        .replace(/\s+/g, ' ')
        .trim();
      if (text) return text;
    }
    return (element.textContent ?? '').replace(/\s+/g, ' ').trim().slice(0, 40);
  };
  const disabledOf = (element) =>
    element.disabled === true ||
    element.getAttribute('aria-disabled') === 'true' ||
    element.closest('[aria-disabled="true"]') !== null;
  const roleOf = (element) => {
    const role = element.getAttribute('role');
    if (role) return role;
    const tag = element.tagName;
    if (tag === 'SELECT') return 'combobox';
    if (tag === 'TEXTAREA') return 'textbox';
    if (tag === 'A') return 'link';
    if (tag === 'INPUT') {
      if (element.type === 'checkbox') return 'checkbox';
      if (element.type === 'radio') return 'radio';
      if (element.type === 'range') return 'slider';
      if (element.type === 'number') return 'spinbutton';
      if (['button', 'submit', 'reset'].includes(element.type)) return 'button';
      return 'textbox';
    }
    return 'button';
  };
  const SELECTOR = [
    '[role="slider"]',
    'select',
    '[role="radiogroup"]',
    '[role="radio"]',
    '[role="switch"]',
    '[aria-pressed]',
    '[role="checkbox"]',
    'input:not([type="hidden"])',
    'textarea',
    '[role="tablist"]',
    '[role="tab"]',
    '[aria-haspopup="listbox"]',
    '[role="spinbutton"]',
    'button',
    '[role="button"]',
    '[role="menuitem"]',
    'a[href]',
  ].join(',');
  const out = [];
  let n = 0;
  const tags = new Map();
  for (const rootId of roots) {
    const root = document.querySelector(`[data-testid="${rootId}"]`);
    if (root === null) continue;
    for (const element of root.querySelectorAll(SELECTOR)) {
      if (element.closest('.wavelyne-device-tools')) continue;
      if (!shown(element)) continue;
      const role = roleOf(element);
      const group = element.closest('[role="radiogroup"],[role="tablist"]');
      let kind;
      if ((role === 'radio' || role === 'tab') && group !== null && group !== element)
        kind = 'member';
      else if (role === 'radiogroup') kind = 'segmented';
      else if (role === 'tablist') kind = 'tabs';
      else if (role === 'slider') kind = 'knob';
      else if (element.tagName === 'SELECT') kind = 'select';
      else if (element.getAttribute('aria-haspopup') === 'listbox') kind = 'dropdown';
      else if (role === 'spinbutton') kind = 'number';
      else if (role === 'textbox' || role === 'searchbox' || role === 'combobox') kind = 'text';
      else if (
        role === 'switch' ||
        role === 'checkbox' ||
        role === 'radio' ||
        element.hasAttribute('aria-pressed')
      ) {
        kind = 'toggle';
      } else if (role === 'link') kind = 'link';
      else kind = 'button';
      // ⚠ A drawn handle is pressed by dragging it.
      const testId = element.getAttribute('data-testid');
      if (
        kind === 'button' &&
        element.namespaceURI === 'http://www.w3.org/2000/svg' &&
        /handle|-node-\d+$|-point-\d+$|curve-band/.test(testId ?? '')
      ) {
        kind = 'drag';
      }
      // ⚠ An element keeps the tag it was given first, so a view read again names it the same.
      let tag = element.getAttribute('data-probe');
      if (!tag) {
        tag = `${mark}-${n}`;
        n += 1;
        element.setAttribute('data-probe', tag);
      }
      tags.set(element, tag);
      out.push({
        tag,
        root: rootId,
        role,
        kind,
        testId,
        name: nameOf(element),
        disabled: disabledOf(element),
        group: group !== null && group !== element ? (tags.get(group) ?? null) : null,
        value: element.getAttribute('data-value'),
        art: art.some((name) => element.closest(`.${name}`) !== null),
        // ⚠ What the control shows of itself: a press elsewhere that moved it is a press that did something.
        state: [
          'aria-pressed',
          'aria-checked',
          'aria-selected',
          'aria-expanded',
          'data-value',
          'aria-valuenow',
        ]
          .map((name) => element.getAttribute(name) ?? '')
          .concat(String(element.value ?? ''))
          .join('|'),
      });
    }
  }
  return out;
}

/** ⛔ The key a control is known by across views: its test id, or its role, name and place. */
function keyed(controls) {
  const seen = new Map();
  return controls.map((control) => {
    if (control.testId) return { ...control, key: control.testId };
    const base = `${control.role}:${control.name || '(unnamed)'}`;
    const count = (seen.get(base) ?? 0) + 1;
    seen.set(base, count);
    return { ...control, key: count === 1 ? base : `${base}#${count}` };
  });
}

let gathers = 0;
/** The controls of `ctx`'s roots now, keyed. */
async function gather(ctx) {
  gathers += 1;
  const raw = await ctx.page
    .evaluate(gatherInPage, { roots: ctx.roots, mark: `g${gathers}`, art: ART })
    .catch(() => []);
  return keyed(raw);
}

/** The control's element now: by its tag, else by its test id in the roots, else regathered. */
async function locate(ctx, control) {
  const tagged = ctx.page.locator(`[data-probe="${control.tag}"]`);
  if ((await tagged.count()) > 0) return tagged.first();
  if (control.testId) {
    for (const root of ctx.roots) {
      const found = ctx.page.locator(`[data-testid="${root}"] [data-testid="${control.testId}"]`);
      if ((await found.count()) > 0) return found.first();
    }
  }
  const again = (await gather(ctx)).find((each) => each.key === control.key);
  return again === undefined ? null : ctx.page.locator(`[data-probe="${again.tag}"]`).first();
}

/** ⛔ The stored value a control moves, where its test id names one (`<prefix><id>`). */
function paramFor(ctx, testId) {
  if (!testId) return null;
  const params = ctx.panel?.params ?? [];
  const index = (id) => params.findIndex((param) => param.id === id);
  for (const prefix of ctx.prefixes) {
    if (testId.startsWith(prefix)) {
      const at = index(testId.slice(prefix.length));
      if (at >= 0) return { ...params[at], index: at };
    }
  }
  // ⚠ Otherwise the longest control id the test id ends with, after a hyphen — never for the
  // shell's own keys (`device-power` is no device's Power control).
  if (testId.startsWith('device-')) return null;
  let best = -1;
  for (let at = 0; at < params.length; at += 1) {
    const id = params[at].id;
    if (testId.endsWith(`-${id}`) && (best < 0 || id.length > params[best].id.length)) best = at;
  }
  return best < 0 ? null : { ...params[best], index: best };
}

/** ⛔ The device's stored values now: the newest `device_set_param` answer since `from`, else asked. */
async function readValues(ctx, from) {
  if (from !== undefined) {
    const call = newestAsked(
      callsSince(ctx.ears, from).filter(
        (each) => each.command === 'device_set_param' && (each.askedAt ?? -1) >= from && each.ok,
      ),
      'device_set_param',
    );
    const answer = call === null ? null : orNull(() => JSON.parse(call.body));
    if (answer?.panel?.id === ctx.device && Array.isArray(answer.panel.params)) {
      ctx.panel = answer.panel;
      return valuesIn(answer.panel);
    }
  }
  const panel = await panelOf(ctx.win, ctx.track, ctx.device);
  if (panel !== null) ctx.panel = panel;
  return valuesIn(panel);
}

/** ⛔ Puts the stored values `changed` back where `was` had them, through the device command. */
async function restoreValues(ctx, was, changed) {
  const params = ctx.panel?.params ?? [];
  for (const id of changed) {
    const index = params.findIndex((param) => param.id === id);
    if (index < 0 || was[id] === undefined) continue;
    const answer = await invoke(ctx.win, 'device_set_param', {
      track: ctx.track,
      device: ctx.device,
      index,
      value: was[id],
    }).catch(() => null);
    // ⚠ The panel comes back with the answer: the device as it now stands, with no second read.
    if (answer?.panel?.id === ctx.device && Array.isArray(answer.panel.params)) {
      ctx.panel = answer.panel;
    }
  }
}

/** Records a control's outcome. */
function note(ctx, control, ok, why, param = null) {
  if (ok) {
    ctx.worked.add(control.key);
    if (param !== null) ctx.paramsWorked.add(param.id);
  } else {
    ctx.failed.set(control.key, why);
    if (param !== null) ctx.paramsFailed.add(param.id);
  }
  for (const id of ctx.lastChanged ?? []) ctx.paramsWorked.add(id);
  ctx.lastChanged = [];
}

/** ⛔ Keeps the phrase playing through a long sweep. */
async function keepPlaying(ctx) {
  if (Date.now() - ctx.playedAt > (PHRASE_BARS * 4 * 60_000) / 120 - 4000) {
    await playFromStart(ctx.win);
    ctx.playedAt = Date.now();
  }
}

/** The look of an element now: its ink and its fill, as the engine computed them. */
const lookOf = (locator) =>
  locator
    .evaluate(
      (element) => {
        const style = globalThis.getComputedStyle(element);
        return { color: style.color, background: style.backgroundColor };
      },
      undefined,
      { timeout: 3000 },
    )
    .catch(() => null);

/** ⛔ The toggles' tokens in `page`'s theme, computed as the engine computes a toggle's. */
async function tokensOf(page) {
  return page
    .evaluate(() => {
      const probe = globalThis.document.createElement('span');
      globalThis.document.body.appendChild(probe);
      const read = (property, value) => {
        probe.style[property] = value;
        return globalThis.getComputedStyle(probe)[property];
      };
      const tokens = {
        gray: read('color', 'var(--color-text-2)'),
        white: read('color', 'var(--color-text)'),
        ink: read('color', 'var(--color-primary-ink)'),
        fill: read('backgroundColor', 'var(--color-primary)'),
      };
      probe.remove();
      return tokens;
    })
    .catch(() => null);
}

/** The state a toggle shows: `aria-pressed`, `aria-checked` or `checked`. */
const stateOf = (locator) =>
  locator
    .evaluate(
      (element) =>
        element.getAttribute('aria-pressed') ??
        element.getAttribute('aria-checked') ??
        String(element.checked === true),
      undefined,
      { timeout: 3000 },
    )
    .catch(() => null);

/** ⛔ The fleet cursor over `locator`: the cursor the engine computes there, and the ring's state. */
async function cursorOver(page, locator, wait = 3000) {
  await locator.hover({ timeout: wait }).catch(() => {});
  await pause(80);
  return locator
    .evaluate(
      (element) => {
        const ring = globalThis.document.querySelector('.freally-cursor');
        const typing =
          element.tagName === 'TEXTAREA' ||
          (element.tagName === 'INPUT' &&
            !['checkbox', 'radio', 'range', 'button'].includes(element.type));
        return {
          cursor: globalThis.getComputedStyle(element).cursor,
          typing,
          on: globalThis.document.documentElement.classList.contains('freally-cursor-on'),
          box: {
            present: ring !== null,
            shown: ring?.hasAttribute('data-shown') === true,
            hover: ring?.hasAttribute('data-hover') === true,
            native: ring?.hasAttribute('data-native') === true,
          },
        };
      },
      undefined,
      { timeout: wait },
    )
    .catch(() => null);
}

/**
 * ⛔ Sweeps whatever a move revealed: the controls of the view now that were not in `baseline`.
 * Answers how many there were.
 */
async function revealed(ctx, baseline, depth) {
  const now = await gather(ctx);
  for (const control of now) if (control.kind !== 'link') ctx.seen.set(control.key, control);
  const fresh = now.filter((control) => !baseline.has(control.key));
  if (fresh.length === 0) return 0;
  if (depth >= MAX_DEPTH) {
    ctx.notes.push(`${fresh.length} control(s) revealed past depth ${MAX_DEPTH}`);
    return fresh.length;
  }
  // ⛔ A new tab or choice in a row already there is worked by that row, again.
  const rows = now.filter(
    (control) =>
      (control.kind === 'segmented' || control.kind === 'tabs') &&
      !fresh.includes(control) &&
      fresh.some((member) => member.group === control.tag),
  );
  await sweepControls(ctx, now, [...fresh, ...rows], depth + 1);
  return fresh.length;
}

/** ⛔ Whether a control has had its turn: a row when every member has, anything else by its key. */
function done(ctx, control, view) {
  const had = (key) => ctx.worked.has(key) || ctx.failed.has(key) || ctx.skipped.has(key);
  if (control.kind === 'segmented' || control.kind === 'tabs') {
    const members = view.filter((each) => each.group === control.tag && !each.disabled);
    return members.length > 0 ? members.every((member) => had(member.key)) : had(control.key);
  }
  return had(control.key);
}

/** The keys of the view now. */
const keysNow = async (ctx) => new Set((await gather(ctx)).map((control) => control.key));

/** Why a control is never pressed here, or `null`. */
function skipWhy(ctx, control) {
  for (const [prefix, why] of Object.entries(ctx.skip)) {
    if (control.testId?.startsWith(prefix) && !control.testId.endsWith('-off')) return why;
  }
  // ⚠ Any key that says it fetches a file opens the system's dialog, which nothing answers here.
  if (
    control.kind === 'button' &&
    /(choose|pick|browse|import|load).*(file|sample|audio|image|picture|scala|impulse)|(file|sample|audio|image|picture|scala|impulse).*(choose|pick|browse|import|load)/i.test(
      `${control.testId ?? ''} ${control.name}`,
    )
  ) {
    return 'its name says it opens a system file dialog, which no probe answers';
  }
  return null;
}

/**
 * ⛔⛔ **SWEEPS `todo` OF THE VIEW `view`** — each control worked by its kind, each change read
 * back, each control a move reveals swept under it (to `MAX_DEPTH`). ⚠ A control already worked,
 * failed or skipped is not worked twice; the sweep stops at its deadline and the inventory says so.
 */
async function sweepControls(ctx, view, todo, depth) {
  // ⚠ What closes a view goes last in it.
  const order = [...todo].sort(
    (a, b) =>
      Number(/close|done|cancel/i.test(`${a.testId} ${a.name}`)) -
      Number(/close|done|cancel/i.test(`${b.testId} ${b.name}`)),
  );
  for (const control of order) {
    if (control.kind === 'member' || control.kind === 'link') continue;
    if (done(ctx, control, view)) continue;
    if (Date.now() > ctx.deadline) {
      ctx.outOfTime = true;
      return;
    }
    const why = skipWhy(ctx, control);
    if (why !== null) {
      ctx.skipped.set(control.key, why);
      continue;
    }
    if (control.disabled) {
      ctx.disabled.add(control.key);
      continue;
    }
    await keepPlaying(ctx);
    // ⚠ A long sweep says where it is once a minute, so a slow one is never a silent one.
    if (Date.now() - (ctx.saidAt ?? 0) > 60_000) {
      ctx.saidAt = Date.now();
      console.log(
        `  ▶ ${ctx.type}: ${ctx.worked.size} worked, ${ctx.failed.size} wrong so far; now ${control.key} (${control.kind})`,
      );
    }
    const members = view.filter((each) => each.group === control.tag);
    try {
      await work(ctx, control, members, depth);
    } catch (error) {
      note(ctx, control, false, `threw: ${message(error).split('\n')[0].slice(0, 160)}`);
      await ctx.page.keyboard.press('Escape').catch(() => {});
    }
  }
}

/** Works one control by its kind. */
async function work(ctx, control, members, depth) {
  switch (control.kind) {
    case 'knob':
      return workKnob(ctx, control);
    case 'select':
      return workSelect(ctx, control, depth);
    case 'segmented':
    case 'tabs':
      return workGroup(ctx, control, members, depth);
    case 'dropdown':
      return workDropdown(ctx, control, depth);
    case 'toggle':
      return workToggle(ctx, control, depth);
    case 'number':
      return workNumber(ctx, control);
    case 'text':
      return workText(ctx, control);
    case 'drag':
      return workDrag(ctx, control);
    default:
      return workButton(ctx, control, depth);
  }
}

/** ⛔ Presses Undo (each a second after the last edit, so none merges) until `back`, twice at most. */
async function undoUntil(ctx, back) {
  for (let press = 0; press < 2 && !(await back()); press += 1) {
    await pause(1100);
    await undo(ctx.win);
    await pause(250);
  }
}

/** ⛔ A knob: to its top (`End`) and its bottom (`Home`), each read back; then back where it was. */
async function workKnob(ctx, control) {
  const element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const param = paramFor(ctx, control.testId);
  await element.scrollIntoViewIfNeeded().catch(() => {});
  await element.focus({ timeout: 12_000 });
  // ⚠ The device as the last answer left it (every move and every putting-back answers with it).
  const before =
    ctx.panel !== null && ctx.panel !== undefined ? valuesIn(ctx.panel) : await readValues(ctx);
  const nowOf = () => element.getAttribute('aria-valuenow').catch(() => null);
  const startedAt = await nowOf();
  const mark = param === null ? await editMark(ctx.win) : null;
  let from = markOf(ctx.ears);
  await ctx.page.keyboard.press('End');
  await settle(ctx.ears, from);
  const top = await readValues(ctx, from);
  const atTop = await nowOf();
  const upOwn = ownCalls(ctx.ears, from);
  const up = readBack({
    param,
    want: param === null ? null : 'max',
    before,
    after: top,
    answered: upOwn.answered,
    moved: atTop !== startedAt,
  });
  from = markOf(ctx.ears);
  await ctx.page.keyboard.press('Home');
  await settle(ctx.ears, from);
  const bottom = await readValues(ctx, from);
  const downOwn = ownCalls(ctx.ears, from);
  const down = readBack({
    param,
    want: param === null ? null : 'min',
    before: top,
    after: bottom,
    answered: downOwn.answered,
    moved: (await nowOf()) !== atTop,
  });
  ctx.lastChanged = [...new Set([...up.changed, ...down.changed])];
  const refused = [...upOwn.refused, ...downOwn.refused];
  await restoreValues(ctx, before, changedIds(before, bottom));
  // ⚠ A knob that is not a stored value (a modulation depth, a table edit) goes back by Undo.
  if (
    param === null &&
    changedIds(before, bottom).length === 0 &&
    (await nowOf()) !== startedAt &&
    (await editMark(ctx.win)) !== mark
  ) {
    await undoUntil(ctx, async () => (await nowOf()) === startedAt);
  }
  const ok = refused.length === 0 && (param !== null ? up.ok && down.ok : up.ok || down.ok);
  return note(
    ctx,
    control,
    ok,
    refused.length > 0
      ? `refused: ${refused[0].command} ${refused[0].body.slice(0, 100)}`
      : `top: ${up.why}; bottom: ${down.why}`,
    param,
  );
}

/** ⛔ A native `<select>`: every option chosen and read back, what each reveals swept; then back. */
async function workSelect(ctx, control, depth) {
  const element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const param = paramFor(ctx, control.testId);
  const options = await element.evaluate((select) =>
    [...select.options].filter((option) => !option.disabled).map((option) => option.value),
  );
  const original = await element.inputValue();
  const base = await keysNow(ctx);
  const bad = [];
  let before = await readValues(ctx);
  const start = before;
  for (const value of walkOf(ctx, control, options)) {
    if (value === original && options.length > 1) continue;
    const from = markOf(ctx.ears);
    const here = await locate(ctx, control);
    if (here === null) break;
    // ⚠ By its value alone: a choice labelled "1" is not the option valued "1".
    await here.selectOption({ value }, { timeout: 12_000 });
    await settle(ctx.ears, from);
    const after = await readValues(ctx, from);
    const own = ownCalls(ctx.ears, from);
    const opened = await revealed(ctx, base, depth);
    const said = readBack({
      param,
      want: param !== null && /^\d+$/.test(value) ? Number(value) : null,
      before,
      after,
      answered: own.answered,
      moved: true,
      local: param === null,
      revealed: opened,
    });
    if (!said.ok || own.refused.length > 0) bad.push(`${value}: ${said.why}`);
    ctx.lastChanged = [...(ctx.lastChanged ?? []), ...said.changed];
    before = opened > 0 ? await readValues(ctx) : after;
  }
  const back = await locate(ctx, control);
  if (back !== null && options.includes(original))
    await back.selectOption({ value: original }).catch(() => {});
  await pause(150);
  await restoreValues(ctx, start, changedIds(start, await readValues(ctx)));
  return note(
    ctx,
    control,
    bad.length === 0,
    bad.length === 0 ? `${options.length} options` : bad.slice(0, 3).join('; '),
    param,
  );
}

/**
 * ⛔ **A segmented switch or a row of tabs**: each member chosen — its `aria-checked` or
 * `aria-selected` landing, a choice's stored value read back — what it reveals swept; then the one
 * chosen at the start chosen again.
 */
async function workGroup(ctx, control, members, depth) {
  const tabs = control.kind === 'tabs';
  const attribute = tabs ? 'aria-selected' : 'aria-checked';
  const param = tabs ? null : paramFor(ctx, control.testId);
  if (members.length === 0) return note(ctx, control, false, 'no member drawn');
  const isOn = (locator) => locator.getAttribute(attribute).catch(() => null);
  let original = null;
  for (const member of members) {
    const located = await locate(ctx, member);
    if (located !== null && (await isOn(located)) === 'true') original = member;
  }
  const base = await keysNow(ctx);
  const start = await readValues(ctx);
  let before = start;
  const bad = [];
  // ⚠ Each member not yet chosen, then the one chosen at the start, which puts the row back.
  const had = (member) => ctx.worked.has(member.key) || ctx.failed.has(member.key);
  const others = members.filter((member) => member !== original && !had(member));
  const order = original === null ? others : [...others, original];
  for (const member of order) {
    if (member.disabled) {
      ctx.disabled.add(member.key);
      continue;
    }
    const located = await locate(ctx, member);
    if (located === null) {
      bad.push(`${member.key} gone`);
      continue;
    }
    const from = markOf(ctx.ears);
    await located.scrollIntoViewIfNeeded().catch(() => {});
    await located.click({ timeout: 12_000 });
    await settle(ctx.ears, from);
    const landed = await pollFast(
      () => isOn(located),
      (now) => now === 'true',
      1500,
    );
    const after = await readValues(ctx, from);
    const own = ownCalls(ctx.ears, from);
    let ok = landed === 'true' && own.refused.length === 0;
    let why = `${member.key}: ${attribute} ${landed}`;
    if (!tabs && member !== original) {
      const said = readBack({
        param,
        want: param !== null && /^\d+$/.test(member.value ?? '') ? Number(member.value) : null,
        before,
        after,
        answered: own.answered,
        moved: landed === 'true',
        local: param === null,
      });
      ok = ok && said.ok;
      why = `${why}, ${said.why}`;
      ctx.lastChanged = [...(ctx.lastChanged ?? []), ...said.changed];
    }
    if (ok) ctx.worked.add(member.key);
    else {
      ctx.failed.set(member.key, why);
      bad.push(why);
    }
    const opened = member !== original ? await revealed(ctx, base, depth) : 0;
    before = opened > 0 ? await readValues(ctx) : after;
  }
  if (!tabs) await restoreValues(ctx, start, changedIds(start, await readValues(ctx)));
  return note(
    ctx,
    control,
    bad.length === 0,
    bad.length === 0 ? `${members.length} chosen` : bad.slice(0, 3).join('; '),
    param,
  );
}

/** The values a kit Dropdown offers (its portalled list opened and closed again), and the list. */
async function dropdownOptions(ctx, element) {
  await element.scrollIntoViewIfNeeded().catch(() => {});
  if ((await element.getAttribute('aria-expanded')) !== 'true')
    await element.click({ timeout: 12_000 });
  const listId = await pollFast(
    () => element.getAttribute('aria-controls'),
    (id) => Boolean(id),
    2000,
  );
  if (!listId) return { values: null, listId: null };
  const list = ctx.page.locator(`[id="${listId}"]`);
  await shows(list, 'visible', 3000);
  const values = await list
    .locator('[role="option"][data-value]:not([aria-disabled="true"])')
    .evaluateAll((all) => all.map((option) => option.getAttribute('data-value')));
  await ctx.page.keyboard.press('Escape');
  await pause(80);
  return { values, listId };
}

/** Chooses `value` on a kit Dropdown, as a producer does. Answers whether the option was there. */
async function dropdownChoose(ctx, element, value) {
  if ((await element.getAttribute('aria-expanded')) !== 'true')
    await element.click({ timeout: 12_000 });
  const listId = await pollFast(
    () => element.getAttribute('aria-controls'),
    (id) => Boolean(id),
    2000,
  );
  if (!listId) return false;
  const option = ctx.page.locator(
    `[id="${listId}"] [role="option"][data-value="${CSS_ESCAPE(value)}"]`,
  );
  if ((await option.count()) === 0) {
    await ctx.page.keyboard.press('Escape');
    return false;
  }
  await option
    .first()
    .scrollIntoViewIfNeeded()
    .catch(() => {});
  await option.first().click({ timeout: 12_000 });
  return true;
}
const CSS_ESCAPE = (value) => String(value).replace(/["\\]/g, '\\$&');

/**
 * ⛔ **A kit Dropdown**: every option chosen in one pass — the field's `data-value` and the stored
 * value read back, what each reveals swept. ⚠ A dropdown whose choosing is an act (an *Add* list:
 * its value springs back and an edit lands) has each act swept and then taken back by one Undo.
 */
async function workDropdown(ctx, control, depth) {
  let element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const param = paramFor(ctx, control.testId);
  const original = await element.getAttribute('data-value');
  const { values } = await dropdownOptions(ctx, element);
  if (values === null) return note(ctx, control, false, 'its list never opened');
  const choices = values.filter((value) => value !== original);
  if (choices.length === 0) {
    return note(ctx, control, true, `one choice (${original}), nothing else offered`, param);
  }
  const base = await keysNow(ctx);
  const start = await readValues(ctx);
  let before = start;
  const bad = [];
  for (const value of walkOf(ctx, control, choices)) {
    if (Date.now() > ctx.deadline) {
      ctx.outOfTime = true;
      break;
    }
    element = await locate(ctx, control);
    if (element === null) break;
    const label = await editMark(ctx.win);
    const from = markOf(ctx.ears);
    if (!(await dropdownChoose(ctx, element, value))) {
      bad.push(`${value}: not offered when asked`);
      continue;
    }
    await settle(ctx.ears, from);
    const now = await (await locate(ctx, control))?.getAttribute('data-value');
    const after = await readValues(ctx, from);
    const own = ownCalls(ctx.ears, from);
    const act = now !== value && (await editMark(ctx.win)) !== label;
    const opened = await revealed(ctx, base, depth);
    const said = readBack({
      param,
      want: param !== null && /^\d+$/.test(value) ? Number(value) : null,
      before,
      after,
      answered: own.answered,
      moved: now === value || act,
      local: param === null,
      revealed: opened,
    });
    if (!said.ok || own.refused.length > 0) bad.push(`${value}: ${said.why}`);
    ctx.lastChanged = [...(ctx.lastChanged ?? []), ...said.changed];
    if (act) {
      await pause(1100);
      await undo(ctx.win);
      await pause(300);
    }
    before = opened > 0 || act ? await readValues(ctx) : after;
  }
  element = await locate(ctx, control);
  if (element !== null && original !== null && choices.length < values.length) {
    await dropdownChoose(ctx, element, original).catch(() => {});
    await pause(150);
  }
  await restoreValues(ctx, start, changedIds(start, await readValues(ctx)));
  return note(
    ctx,
    control,
    bad.length === 0,
    bad.length === 0
      ? `${choices.length + 1} choices`
      : `${bad.length} of ${choices.length}: ${bad.slice(0, 3).join('; ')}`,
    param,
  );
}

/**
 * ⛔ **A toggle, both ways**: pressed on (or off) and back, its state and its stored value read
 * back each time, what it reveals swept; and, on a face, its four looks (`@shell.toggles`).
 */
async function workToggle(ctx, control, depth) {
  let element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const param = paramFor(ctx, control.testId);
  const base = await keysNow(ctx);
  const start = await readValues(ctx);
  const looks = {};
  const lookNow = async (state) => {
    if (control.art || !ctx.faceRoot || control.root !== ctx.faceRoot) return;
    const here = await locate(ctx, control);
    if (here === null) return;
    await parkIn(ctx.page);
    await pause(60);
    const rest = await lookOf(here);
    await here.hover({ timeout: 2000 }).catch(() => {});
    await pause(120);
    const hover = await lookOf(here);
    await parkIn(ctx.page);
    if (state === 'true') {
      looks.onRest = rest;
      looks.onHover = hover;
    } else {
      looks.offRest = rest;
      looks.offHover = hover;
    }
  };
  const first = await stateOf(element);
  await lookNow(first);
  const presses = [];
  let before = start;
  for (let press = 0; press < 2; press += 1) {
    element = await locate(ctx, control);
    if (element === null) {
      presses.push({ ok: false, why: 'gone after its first press' });
      break;
    }
    const was = await stateOf(element);
    const from = markOf(ctx.ears);
    await element.scrollIntoViewIfNeeded().catch(() => {});
    await element.click({ timeout: 12_000 });
    await settle(ctx.ears, from);
    const now = await pollFast(
      async () => stateOf((await locate(ctx, control)) ?? element),
      (state) => state !== was,
      1500,
    );
    const after = await readValues(ctx, from);
    const own = ownCalls(ctx.ears, from);
    const opened = press === 0 ? await revealed(ctx, base, depth) : 0;
    const said = readBack({
      param,
      want: null,
      before,
      after,
      answered: own.answered,
      moved: now !== was,
      local: param === null,
      revealed: opened,
    });
    ctx.lastChanged = [...(ctx.lastChanged ?? []), ...said.changed];
    presses.push({
      ok: now !== was && said.ok && own.refused.length === 0,
      why: `${was}→${now}, ${said.why}${own.refused.length > 0 ? `, refused ${own.refused[0].command}` : ''}`,
    });
    await lookNow(now);
    before = after;
  }
  await restoreValues(ctx, start, changedIds(start, await readValues(ctx)));
  if (looks.offRest && looks.onRest) {
    const verdict = toggleLookVerdict({ looks, tokens: ctx.tokens });
    ctx.toggles.push({ key: control.key, ...verdict });
  }
  const ok = presses.length === 2 && presses.every((each) => each.ok);
  return note(ctx, control, ok, presses.map((each) => each.why).join(' | '), param);
}

/** ⛔ A number field: up a step and down again, each read back. */
async function workNumber(ctx, control) {
  const element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const param = paramFor(ctx, control.testId);
  await element.scrollIntoViewIfNeeded().catch(() => {});
  await element.focus({ timeout: 12_000 });
  const start = await readValues(ctx);
  const results = [];
  let before = start;
  for (const key of ['ArrowUp', 'ArrowDown', 'ArrowDown']) {
    const shown = await element.inputValue().catch(() => null);
    const from = markOf(ctx.ears);
    await ctx.page.keyboard.press(key);
    await settle(ctx.ears, from);
    const after = await readValues(ctx, from);
    const own = ownCalls(ctx.ears, from);
    const moved = (await element.inputValue().catch(() => null)) !== shown;
    const said = readBack({
      param,
      want: null,
      before,
      after,
      answered: own.answered,
      moved,
      local: param === null,
    });
    ctx.lastChanged = [...(ctx.lastChanged ?? []), ...said.changed];
    results.push(said);
    before = after;
    if (said.ok && results.length >= 2) break;
  }
  await restoreValues(ctx, start, changedIds(start, await readValues(ctx)));
  await ctx.page.keyboard.press('Tab').catch(() => {});
  const ok = results.filter((each) => each.ok).length >= 1;
  return note(ctx, control, ok, results.map((each) => each.why).join(' | '), param);
}

/** ⛔ A text field: its own text typed back and committed — it takes typing and says nothing red. */
async function workText(ctx, control) {
  const element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const text = await element.inputValue().catch(() => '');
  const from = markOf(ctx.ears);
  await element.fill(text);
  await element.press('Enter').catch(() => {});
  await settle(ctx.ears, from);
  const own = ownCalls(ctx.ears, from);
  await ctx.page.keyboard.press('Escape').catch(() => {});
  return note(
    ctx,
    control,
    own.refused.length === 0,
    own.refused.length === 0
      ? `typed "${text.slice(0, 20)}" back`
      : `refused: ${own.refused[0].command}`,
  );
}

/** ⛔ A drawn handle: dragged, the move read back, then taken back by one Undo. */
async function workDrag(ctx, control) {
  const element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const rect = await element.boundingBox();
  if (rect === null) return note(ctx, control, false, 'not drawn');
  const before = await readValues(ctx);
  const label = await editMark(ctx.win);
  const from = markOf(ctx.ears);
  const x = rect.x + rect.width / 2;
  const y = rect.y + rect.height / 2;
  await ctx.page.mouse.move(x, y);
  await ctx.page.mouse.down();
  await ctx.page.mouse.move(x + 18, y - 12, { steps: 4 });
  await ctx.page.mouse.move(x + 36, y - 24, { steps: 4 });
  await ctx.page.mouse.up();
  await settle(ctx.ears, from);
  const after = await readValues(ctx, from);
  const own = ownCalls(ctx.ears, from);
  const said = readBack({ before, after, answered: own.answered, moved: own.answered.length > 0 });
  ctx.lastChanged = said.changed;
  if ((await editMark(ctx.win)) !== label) {
    await pause(1100);
    await undo(ctx.win);
    await pause(300);
  }
  await restoreValues(ctx, before, changedIds(before, await readValues(ctx)));
  return note(ctx, control, said.ok && own.refused.length === 0, `dragged: ${said.why}`);
}

/** What a press can change that is not a stored value: the view's size and what floats over it. */
/**
 * ⛔ **Which member each row has chosen** — every tab row's and segmented switch's chosen member
 * by key, from a gather (`state`'s `aria-checked` and `aria-selected`).
 */
function choicesIn(view) {
  const chosen = new Map();
  for (const row of view.filter((each) => each.kind === 'tabs' || each.kind === 'segmented')) {
    const on = view.find((member) => {
      if (member.group !== row.tag) return false;
      const [, checked, picked] = member.state.split('|');
      return checked === 'true' || picked === 'true';
    });
    if (on) chosen.set(row.key, on.key);
  }
  return chosen;
}

/**
 * ⛔ **Puts every row back on the member it had chosen** (`was`, from [`choicesIn`]) — what a key
 * that jumps to another section (a source chip to the matrix) moved. Answers how many it put back.
 */
async function restoreChoices(ctx, was) {
  let back = 0;
  for (let pass = 0; pass < 3; pass += 1) {
    const view = await gather(ctx);
    const now = choicesIn(view);
    const moved = [...was].filter(([row, member]) => now.has(row) && now.get(row) !== member);
    if (moved.length === 0) break;
    for (const [, member] of moved) {
      const target = view.find((each) => each.key === member);
      if (target === undefined) continue;
      await ctx.page
        .locator(`[data-probe="${target.tag}"]`)
        .first()
        .click()
        .catch(() => {});
      back += 1;
      await pause(120);
    }
  }
  return back;
}

/**
 * What a press can change that is not a stored value: the face's controls and what each shows
 * of itself, and what floats over the window. ⚠ Never the readouts' text, which moves with the
 * sound on its own and would pass a key wired to nothing.
 */
async function viewSignature(ctx) {
  const controls = (await gather(ctx))
    .map((control) => `${control.key}=${control.state}`)
    .join(';');
  const floating = await ctx.page
    .evaluate(
      () =>
        [
          ...globalThis.document.querySelectorAll(
            '[role="dialog"],[role="listbox"],[role="menu"],[role="alertdialog"]',
          ),
        ].filter((element) => element.getBoundingClientRect().width > 0).length,
    )
    .catch(() => 0);
  return { controls, floating };
}

/**
 * ⛔⛔ **A KEY THAT IS NOT A STORED VALUE**: pressed, and what it did found — a stored value
 * changed, a command answered, something opened over the window, the view grew or changed, its
 * `aria-expanded` flipped — then taken back (Escape for what floats, its own press again for a
 * disclosure, one Undo for an edit). ⚠ A key that did nothing at all is a key wired to nothing.
 */
async function workButton(ctx, control, depth) {
  let element = await locate(ctx, control);
  if (element === null) return note(ctx, control, false, 'gone from its view');
  const before = await readValues(ctx);
  const label = await editMark(ctx.win);
  const shape = await viewSignature(ctx);
  const base = await keysNow(ctx);
  const choices = choicesIn(await gather(ctx));
  const expanded = await element.getAttribute('aria-expanded').catch(() => null);
  const from = markOf(ctx.ears);
  await element.scrollIntoViewIfNeeded().catch(() => {});
  await element.click({ timeout: 12_000 });
  await settle(ctx.ears, from, { timeout: 8000, quiet: 500 });
  const after = await readValues(ctx, from);
  const own = ownCalls(ctx.ears, from);
  const nowShape = await viewSignature(ctx);
  element = await locate(ctx, control);
  const nowExpanded =
    element === null ? null : await element.getAttribute('aria-expanded').catch(() => null);
  const edited = (await editMark(ctx.win)) !== label;
  const changed = changedIds(before, after);
  ctx.lastChanged = changed;
  const did = [];
  if (changed.length > 0) did.push(`${changed.length} stored value(s)`);
  if (own.answered.length > 0) did.push(`answered by ${[...new Set(own.answered)].join(', ')}`);
  if (nowShape.floating > shape.floating) did.push('opened something over the window');
  if (nowShape.controls !== shape.controls) did.push('changed its controls');
  if (nowExpanded !== expanded) did.push(`aria-expanded ${expanded}→${nowExpanded}`);
  if (edited) did.push('an undo step');
  // ⛔ What it opened inside the face is swept before it is taken back.
  if (nowShape.controls !== shape.controls && nowShape.floating <= shape.floating) {
    await revealed(ctx, base, depth);
  }
  if (nowShape.floating > shape.floating) {
    await ctx.page.keyboard.press('Escape');
    await pause(150);
  }
  if (nowExpanded === 'true' && expanded !== 'true' && element !== null) {
    await element.click().catch(() => {});
    await pause(150);
  }
  if (edited) {
    await pause(1100);
    await undo(ctx.win);
    await pause(300);
  }
  // ⚠ A key that jumped to another section is put back where the sweep was.
  const putBack = await restoreChoices(ctx, choices);
  if (putBack > 0) did.push(`moved ${putBack} row(s), put back`);
  await restoreValues(ctx, before, changedIds(before, await readValues(ctx)));
  const ok = did.length > 0 && own.refused.length === 0;
  return note(
    ctx,
    control,
    ok,
    own.refused.length > 0
      ? `refused: ${own.refused[0].command} ${own.refused[0].body.slice(0, 100)}`
      : did.length > 0
        ? did.join(', ')
        : 'pressed, and nothing changed: wired to nothing?',
  );
}

/** ⛔ The whole sweep of a face's roots: the first view, everything under it, and the inventory. */
async function sweep(ctx) {
  const view = await gather(ctx);
  for (const control of view) if (control.kind !== 'link') ctx.seen.set(control.key, control);
  await sweepControls(ctx, view, view, 0);
}

// ── (2) A device ──────────────────────────────────────────────────────────

/** The live-reading samples of the audio thread, by phase, while each device played. */
const audioSamples = { m12: [], m13: [], m14: [] };
let playingPhase = null;

/** ⛔ The fleet's checks of one face, summed for the run's `@shell.toggles` and `@shell.cursor`. */
const fleet = { toggles: [], cursor: [] };

/** A figure from a readout: a meter's `<id>-value`, else its own text. */
async function figureOf(page, testId) {
  const value = page.getByTestId(`${testId}-value`).first();
  if ((await value.count()) > 0) return (await value.textContent().catch(() => '')) ?? '';
  const own = page.getByTestId(testId).first();
  if ((await own.count()) === 0) return null;
  return (await own.textContent().catch(() => '')) ?? '';
}

/** ⛔ The generic panel's live picture, by what the device declared (`DeviceFace.tsx`). */
const GENERIC_LIVE = {
  eqCurve: { picture: null, live: 'curve-spectrum' },
  gainReduction: { picture: 'face-dynamics', live: 'face-gain-trace' },
  transferCurve: { picture: 'face-transfer-curve', live: 'face-transfer-dot' },
  spectrum: { picture: 'face-spectrum', live: 'face-spectrum' },
  scope: { picture: 'face-scope', live: 'face-scope-plot' },
  stereoField: { picture: 'face-field', live: 'face-vector-points' },
  envelope: { picture: null, live: null },
  none: { picture: null, live: null },
};

/**
 * ⛔ A look face's live picture (`look/LookFace.tsx`, TASK-679C): the look's own display
 * (`<type>-picture`) with the level coming out on its meter, and under it what no still picture
 * says, by what the device declared: a dynamics device's reduction over time, a stereo
 * device's vectorscope. ⚠ `live` is `null` where the display carries all of it.
 */
const LOOK_UNDER = {
  gainReduction: (type) => `${type}-reduction-trace`,
  stereoField: (type) => `${type}-field-points`,
};

/** ⛔ Whether a look face's meter is lit: the level coming out of the device now, as cells. */
async function lookMeterLit(page, panelRoot) {
  const lit = await page
    .locator(`[data-testid="${panelRoot}"] [data-testid="look-meter"]`)
    .first()
    .getAttribute('data-lit', { timeout: 1000 })
    .catch(() => null);
  return lit !== null && Number(lit) > 0;
}

/** Whether a picture is drawn with something in it: visible, and an svg's paths not empty. */
async function pictureDrawn(page, testId) {
  const target = page.getByTestId(testId).first();
  if (!(await shows(target, 'visible', 4000))) return { ok: false, why: `${testId} not drawn` };
  const inked = await target
    .evaluate((element) => {
      const paths = [...element.querySelectorAll('path,polyline,line,rect,circle,image')];
      if (element.tagName.toLowerCase() === 'canvas') return true;
      if (paths.length === 0)
        return element.querySelectorAll('canvas').length > 0 || element.children.length > 0;
      return paths.some(
        (path) => (path.getAttribute('d') ?? 'x') !== '' && path.getBoundingClientRect().width > 0,
      );
    })
    .catch(() => false);
  return { ok: inked, why: `${testId} ${inked ? 'drawn' : 'drawn empty'}` };
}

/**
 * ⛔⛔ **ONE DEVICE, AS A PRODUCER MEETS IT — AND EVERY CONTROL OF IT WORKED.** See the module
 * header, section 2.
 */
async function deviceFlow(win, ears, spec, at) {
  const ids = idsOf(spec);
  const P = `@${ids.primary}`;
  const F = ids.face === null ? P : `@${ids.face}`;
  const both = ids.plain !== null && ids.face !== null ? `${P} ${F}` : F;

  // ── The track and the device ──
  const host = await addTrack(win, {
    name: `${spec.name} host`,
    devices: spec.instrument ? [] : ['factory.grandpiano'],
    notes: PHRASE,
    length: PHRASE_BARS * BAR,
  });
  const card = await addDevice(win, host.id, spec.type);
  check(
    `${P}: ${spec.name} added through the device command, its card on the rack`,
    card !== null && card.name === spec.name,
    card === null ? 'no card' : `"${card.name}"${card.missing ? ', MISSING' : ''}`,
  );
  if (card === null) return host.id;

  const page = await editorRack(win, host.id, card.id, ears);
  const opened = page !== null && (await openCard(page, card.id));
  const panelRoot = `device-panel-${spec.type}`;
  const panelShown = opened && (await shows(page.getByTestId(panelRoot), 'visible', 10_000));
  check(
    `${P}: its panel opens on the rack in the Editor’s window (${panelRoot})`,
    panelShown,
    `the Editor's rack ${page !== null ? 'shown' : 'never shown'}, the card ${opened ? 'opened' : 'not opened'}`,
  );
  if (!panelShown) {
    await (page ?? win)
      .screenshot({ path: shotPath('flows', 90, `failed-${spec.type}`), style: NO_CURSOR })
      .catch(() => {});
    return host.id;
  }
  const faceRootId = spec.faceRoot ?? `face-${spec.type}`;
  const face = await shows(page.getByTestId(faceRootId).first(), 'visible', 6000);
  const panel = await panelOf(win, host.id, card.id);
  mkdirSync(PARAMS, { recursive: true });
  writeFileSync(
    join(PARAMS, `${spec.type}.json`),
    `${JSON.stringify(
      (panel?.params ?? []).map(({ id, min, max, choices, value }) => ({
        id,
        min,
        max,
        choices,
        value,
      })),
      null,
      1,
    )}\n`,
  );
  // ⚠ What the lines below judge: the face where it landed, else the device on its generic panel.
  const W = face ? F : P;
  check(
    `${F}: its face (${faceRootId}) drawn beside its panel`,
    face,
    face
      ? `${panel?.params.length ?? '?'} controls`
      : `no ${faceRootId}: its generic panel (${panelRoot}, ${panel?.params.length ?? '?'} controls) is swept instead`,
  );

  // ── Live, with the phrase playing ──
  await playFromStart(win);
  playingPhase = spec.phase === 'm14' ? 'm14' : spec.phase;
  const visual = panel?.face?.visual ?? 'none';
  // ⛔ A device the look draws has the look's display in its panel: judged by that, not by the
  // plain panel's picture (which the look replaced).
  const lookPicture = `${spec.type}-picture`;
  const wearsLook = await exists(page, lookPicture);
  const generic = wearsLook
    ? { picture: lookPicture, live: LOOK_UNDER[visual]?.(spec.type) ?? null, look: true }
    : { ...(GENERIC_LIVE[visual] ?? GENERIC_LIVE.none), look: false };
  const ownLive = face ? (spec.live ?? []) : [];
  if (ownLive.length > 0) {
    const read = await poll(
      async () => {
        const figures = [];
        for (const each of ownLive) {
          // ⚠ A picture that appears only with sound is a reading by being drawn.
          const text = each.drawn
            ? (await exists(page, each.id))
              ? 'drawn 1'
              : ''
            : ((await figureOf(page, each.id)) ?? '');
          figures.push({ testId: each.id, text, words: each.words === true });
        }
        return figures;
      },
      (figures) => figuresVerdict(figures).ok,
      LIVE_MS,
    );
    const verdict = figuresVerdict(read);
    check(
      `${F}: its live readings arrive as figures while the phrase plays, not dashes`,
      verdict.ok,
      verdict.why,
    );
  } else if (generic.look || generic.live !== null) {
    // ⛔ Waited for until the picture is drawn AND its readout hears the phrase: the first frames
    // after Play are the silence before the first note, and read then they say nothing reaches it.
    const readNow = async () => {
      // ⚠ A look face: its meter lit, and the picture under its display where it has one.
      const drawn = generic.look
        ? (await lookMeterLit(page, panelRoot)) &&
          (generic.live === null || (await exists(page, generic.live)))
        : await exists(page, generic.live);
      const readout = await page
        .locator(`[data-testid="${panelRoot}"] .wavelyne-face-readout`)
        .first()
        .textContent({ timeout: 1000 })
        .catch(() => null);
      const reading =
        readout === null
          ? { ok: true, why: 'no readout' }
          : hearsNothing(readout)
            ? { ok: false, why: `"${readout}": nothing reaches it` }
            : liveReading(readout);
      return { drawn, reading };
    };
    const { drawn: live, reading } = await poll(
      readNow,
      (now) => now.drawn && now.reading.ok,
      LIVE_MS,
    );
    check(
      `${W}: its panel’s live picture (${visual}) arrives while the phrase plays`,
      live && reading.ok,
      `${generic.look ? `the look's meter${generic.live === null ? '' : ` and ${generic.live}`}` : generic.live} ${live ? 'drawn' : 'never drawn'}; readout ${reading.why}`,
    );
  } else if (face) {
    check(
      `${F}: its live readings arrive as figures while the phrase plays, not dashes`,
      false,
      `no readout named for face-${spec.type} in this probe's table (DEVICES), and no live picture on its panel (${visual})`,
    );
  } else {
    skip(
      `${P}: its live readings`,
      `the device declares no live picture (${visual}) and has no face of its own here`,
    );
  }

  const moving = await playing(win);
  check(
    `${W}: the phrase plays through it (the transport running, its playhead moving)`,
    moving.ok,
    moving.why,
  );

  // ── Its pictures ──
  const ownPictures = face ? (spec.pictures ?? []) : [];
  const wanted = ownPictures.length > 0 ? ownPictures : [generic.picture].filter(Boolean);
  if (wanted.length > 0) {
    const drawn = [];
    for (const testId of wanted) drawn.push(await pictureDrawn(page, testId));
    check(
      `${W}: its picture draws (${wanted.join(', ')})`,
      drawn.every((each) => each.ok),
      drawn.map((each) => each.why).join(', '),
    );
  } else if (visual === 'eqCurve') {
    // ⚠ `DeviceCurve`'s line, on the panel's own picture.
    const d = await page
      .locator(`[data-testid="${panelRoot}"] .wavelyne-device-curve-line`)
      .first()
      .getAttribute('d', { timeout: 4000 })
      .catch(() => null);
    check(`${W}: its curve draws`, Boolean(d), d ? 'the curve drawn' : 'no curve line');
  } else if (face) {
    skip(`${F}: its picture`, `no picture named for face-${spec.type} in this probe's table`);
  }

  // ── The cursor over its controls ──
  const roots = face ? [panelRoot, faceRootId] : [panelRoot];
  const ctx = {
    win,
    page,
    ears,
    track: host.id,
    device: card.id,
    type: spec.type,
    roots,
    faceRoot: face ? faceRootId : null,
    prefixes: [
      ...new Set([
        spec.prefix ?? `${spec.type}-param-`,
        `${spec.type}-param-`,
        `${spec.key}-param-`,
        'param-',
      ]),
    ],
    skip: spec.skip ?? {},
    panel,
    seen: new Map(),
    worked: new Set(),
    failed: new Map(),
    skipped: new Map(),
    disabled: new Set(),
    paramsWorked: new Set(),
    paramsFailed: new Set(),
    notes: [],
    toggles: [],
    lastChanged: [],
    deadline: Date.now() + (spec.sweepMs ?? SWEEP_MS),
    outOfTime: false,
    playedAt: Date.now(),
    tokens: await tokensOf(page),
  };
  if (!face) await gridNamed(page, `${spec.name}’s generic panel`, `[data-testid="${panelRoot}"]`);
  const learnt = await learnBackground(ears);
  if (learnt.length > 0)
    console.log(`  ▶ ${spec.type}: polls heard and set aside: ${learnt.join(', ')}`);
  await cursorChecks(ctx, W);

  // ── The sweep ──
  section = `(2) ${spec.name}: the sweep`;
  const sweptAt = Date.now();
  const start = valuesIn(panel);
  await sweep(ctx);
  const seconds = Math.round((Date.now() - sweptAt) / 1000);
  const failures = [...ctx.failed.entries()];
  check(
    `${face ? both : P}: the sweep — every control worked, each change read back from the backend`,
    failures.length === 0 && ctx.worked.size > 0,
    `${ctx.worked.size} worked in ${seconds} s${
      failures.length > 0
        ? `; ${failures.length} wrong: ${failures
            .slice(0, 5)
            .map(([key, why]) => `${key} (${why.slice(0, 140)})`)
            .join(' | ')}`
        : ''
    }${ctx.notes.length > 0 ? `; ${ctx.notes.slice(0, 3).join('; ')}${ctx.notes.length > 3 ? ` (+${ctx.notes.length - 3} more below)` : ''}` : ''}`,
  );
  for (const said of ctx.notes.slice(3)) console.log(`  ▶ ${spec.type}: ${said}`);
  for (const [key, why] of failures.slice(5, 40))
    console.log(`  ▶ ${spec.type}: ${key} — ${why.slice(0, 200)}`);
  for (const [key, why] of ctx.skipped)
    console.log(`  ▶ ${spec.type}: not pressed: ${key} — ${why}`);
  // ⚠ Anything the sweep left moved is put back, so the preset's Undo is judged from where it began.
  const left = changedIds(start, await readValues(ctx));
  if (left.length > 0) {
    console.log(
      `  ▶ ${spec.type}: the sweep left ${left.length} value(s) moved (${left.slice(0, 6).join(', ')}); put back`,
    );
    await restoreValues(ctx, start, left);
  }

  // ── The inventory ──
  const seenKeys = [...ctx.seen.values()]
    .filter((control) => !ctx.disabled.has(control.key) && !control.disabled)
    .map((control) => control.key);
  const inventory = inventoryVerdict({
    seen: seenKeys,
    worked: [...ctx.worked],
    skipped: ctx.skipped,
  });
  check(
    `${W}: the inventory — every interactive control of ${face ? 'its face' : 'its panel'} was worked (by role)`,
    inventory.ok && !ctx.outOfTime,
    `${inventory.why}${ctx.disabled.size > 0 ? `; ${ctx.disabled.size} disabled` : ''}${ctx.outOfTime ? `; the sweep ran out of its ${Math.round((spec.sweepMs ?? SWEEP_MS) / 60_000)} min` : ''}`,
  );

  // ── Its features ──
  const paramIds = (ctx.panel?.params ?? []).map((param) => param.id);
  for (const feature of spec.features ?? []) {
    if (!selected(ARGS.only, [feature.id, ids.plain, ids.face].filter(Boolean))) continue;
    const parts = [];
    let ok = true;
    if (feature.pattern) {
      const verdict = featureVerdict({
        pattern: feature.pattern,
        params: paramIds,
        worked: [...ctx.paramsWorked],
        failed: [...ctx.paramsFailed],
        needs: feature.needs ?? [],
      });
      ok = ok && verdict.ok;
      parts.push(verdict.why);
    }
    if (feature.choices) {
      const param = ctx.panel?.params.find((each) => each.id === feature.choices.id);
      const count = param?.choices.length ?? 0;
      ok = ok && count >= feature.choices.count;
      parts.push(`${feature.choices.id}: ${count} choices`);
    }
    for (const pattern of feature.keys ?? []) {
      const keys = [...ctx.worked].filter((key) => pattern.test(key));
      ok = ok && keys.length > 0;
      parts.push(
        keys.length > 0 ? `${keys.length} key(s) ${pattern} worked` : `no key ${pattern} worked`,
      );
    }
    for (const testId of (face ? feature.pictures : (feature.generic ?? feature.pictures)) ?? []) {
      const drawn = await pictureDrawn(page, testId);
      ok = ok && drawn.ok;
      parts.push(drawn.why);
    }
    check(`@${feature.id}: ${feature.said}`, ok, parts.join('; '));
  }

  // ── A factory preset and one Undo ──
  section = `(2) ${spec.name}: a factory preset`;
  await presetFlow(ctx, spec, { F: W, presetsId: ids.presets, face });

  // ── What a sweep cannot reach ──
  if (spec.steps) {
    section = `(2) ${spec.name}: its own steps`;
    await spec.steps(ctx, spec);
  }

  // ── The fleet's toggles on this face ──
  if (ctx.toggles.length > 0) {
    const wrong = ctx.toggles.filter((each) => !each.ok);
    fleet.toggles.push(...ctx.toggles);
    check(
      `@shell.toggles: ${spec.name}’s face — every toggle gray off, white under the pointer, green on`,
      wrong.length === 0,
      wrong.length === 0
        ? `${ctx.toggles.length} toggle(s)`
        : `${wrong.length} of ${ctx.toggles.length}: ${wrong
            .slice(0, 3)
            .map((each) => `${each.key} (${each.why})`)
            .join(' | ')}`,
    );
  }

  await stopPlaying(win);
  playingPhase = null;

  // ── Photographed ──
  section = `(2) ${spec.name}: photographed`;
  const alone = face ? faceRootId : panelRoot;
  const said = await photograph(win, page, at, spec.type, alone, [
    { name: `${spec.name}’s panel`, selector: `[data-testid="${panelRoot}"]` },
    ...(face ? [{ name: `${spec.name}’s face`, selector: `[data-testid="${faceRootId}"]` }] : []),
  ]);
  checkedPanels.add(spec.type);
  check(
    `${W}: ${face ? 'its face' : 'its panel'} photographed in ${THEMES.join(' and ')}`,
    themesLanded(said),
    themesSaid(said),
  );
  return host.id;
}

/** ⛔ The fleet cursor over a face's controls: one of each kind hovered, and no inline cursor. */
async function cursorChecks(ctx, F) {
  // ⚠ A panel just opened draws again once its answer lands: the hover waits for that.
  await pause(500);
  const view = await gather(ctx);
  const sample = [];
  for (const kind of ['knob', 'toggle', 'button', 'dropdown', 'select', 'segmented', 'number']) {
    const found = view.find((control) => control.kind === kind && !control.disabled);
    if (found) sample.push(found);
  }
  const inline = await ctx.page
    .evaluate(
      (roots) =>
        roots.flatMap((id) =>
          [
            ...(globalThis.document
              .querySelector(`[data-testid="${id}"]`)
              ?.querySelectorAll('[style]') ?? []),
          ]
            .filter((element) => /(^|;)\s*cursor\s*:/.test(element.getAttribute('style') ?? ''))
            .map((element) => element.getAttribute('data-testid') ?? element.tagName.toLowerCase()),
        ),
      ctx.roots,
    )
    .catch(() => ['(not read)']);
  const verdicts = [];
  for (const control of sample) {
    const element = await locate(ctx, control);
    if (element === null) continue;
    // ⚠ Once more, longer, on a machine loaded enough to miss the first 3 s.
    const over =
      (await cursorOver(ctx.page, element)) ??
      (await cursorOver(ctx.page, (await locate(ctx, control)) ?? element, 10_000));
    if (over === null) continue;
    const verdict = cursorVerdict(over);
    verdicts.push({ key: control.key, on: over.on, ...verdict });
  }
  await parkIn(ctx.page);
  fleet.cursor.push(...verdicts);
  const wrong = verdicts.filter((each) => !each.ok || !each.on);
  check(
    `@shell.cursor: ${F.slice(1)} — the ring over its controls, the arrow and hand never, no inline cursor`,
    verdicts.length > 0 && wrong.length === 0 && inline.length === 0,
    `${verdicts.length} hovered${wrong.length > 0 ? `; ${wrong.map((each) => `${each.key}: ${each.on ? each.why : 'freally-cursor-on not on <html>'}`).join(' | ')}` : ''}${inline.length > 0 ? `; inline cursor on ${inline.slice(0, 4).join(', ')}` : ''}`,
  );
}

/**
 * ⛔ **A factory preset and one Undo** — chosen on the face's picker where it has one (any
 * `…-presets` control of the face); where the device is still on its generic panel, the picker's
 * half is a SKIP and the library's is proven by the command behind it (`factory_apply`).
 */
async function presetFlow(ctx, spec, { F, presetsId, face }) {
  const presets = await invoke(ctx.win, 'factory_presets', { library: spec.type }).catch(() => []);
  const count = Array.isArray(presets) ? presets.length : 0;
  const pickerId = await ctx.page
    .evaluate((roots) => {
      for (const id of roots) {
        const found = globalThis.document
          .querySelector(`[data-testid="${id}"]`)
          ?.querySelector('[data-testid$="-presets"],[data-testid$="-preset"]');
        if (found) return found.getAttribute('data-testid');
      }
      return null;
    }, ctx.roots)
    .catch(() => null);
  if (count === 0) {
    skip(
      `${F} @${presetsId}: a factory preset chosen, and one Undo`,
      `factory_presets("${spec.type}") lists no library on this build (none due, or not merged yet)`,
    );
    return;
  }
  const before = await readValues(ctx);
  let chosen = null;
  let how;
  let after = before;
  let refused = '';
  // ⚠ A preset that is where the device already stands sets nothing: the next is tried, three at most.
  const landed = () =>
    pollFast(
      () => readValues(ctx),
      (now) => changedIds(before, now).length > 0,
      4000,
      150,
    );
  if (pickerId !== null) {
    const element = ctx.page.getByTestId(pickerId).first();
    const tag = await element.evaluate((each) => each.tagName).catch(() => '');
    const values =
      tag === 'SELECT'
        ? await element.evaluate((select) =>
            [...select.options].filter((o) => !o.disabled).map((o) => o.value),
          )
        : ((await dropdownOptions(ctx, element)).values ?? []);
    for (const value of values.filter((each) => each !== '' && each !== '0').slice(0, 3)) {
      chosen = value;
      if (tag === 'SELECT') await element.selectOption({ value });
      else await dropdownChoose(ctx, element, value);
      after = await landed();
      if (changedIds(before, after).length > 0) break;
    }
    how = `chosen on ${pickerId}`;
  } else {
    if (face) {
      check(
        `${F} @${presetsId}: a factory preset chosen on its face’s picker`,
        false,
        `no …-presets picker on face-${spec.type}; ${count} presets in its library`,
      );
    } else {
      skip(
        `${F} @${presetsId}: a factory preset chosen on its face’s picker`,
        `its face has not landed; the generic panel draws no picker (${count} presets in its library)`,
      );
    }
    for (let index = Math.min(1, count - 1); index < Math.min(count, 4); index += 1) {
      chosen = String(index);
      try {
        await invoke(ctx.win, 'factory_apply', { track: ctx.track, device: ctx.device, index });
      } catch (error) {
        refused = message(error).slice(0, 160);
        break;
      }
      after = await landed();
      if (changedIds(before, after).length > 0) break;
    }
    how = 'through the command behind a picker (`factory_apply`)';
  }
  const changed = changedIds(before, after);
  const label = await undoLabel(ctx.win);
  check(
    `${F} @${presetsId}: a factory preset sets its controls (${how})`,
    chosen !== null && changed.length > 0,
    `preset ${chosen ?? 'none'} of ${count}; ${changed.length} control(s) set; undo ${label}${refused ? `; refused: ${refused}` : ''}`,
  );
  if (changed.length === 0) return;
  await pause(1100);
  await undo(ctx.win);
  const back = await pollFast(
    () => readValues(ctx),
    (now) => changedIds(before, now).length === 0,
    5000,
    150,
  );
  const still = changedIds(before, back);
  check(
    `${F} @${presetsId}: … and one Undo puts every control back`,
    still.length === 0 && changed.length > 0,
    still.length === 0 ? '' : `${still.length} still differ: ${still.slice(0, 5).join(', ')}`,
  );
}

// ── Wavelyne EQ's own steps: two EQs, the instance list, a sketch, a match ──

async function eqSteps(ctx) {
  const { win, page, ears } = ctx;
  if (!(await exists(page, 'face-eq'))) {
    check(
      '@devices.eq.instances: every Wavelyne EQ in the project seen from one instance list',
      false,
      'no face-eq to list them on',
    );
    check(
      '@devices.eq.sketch: the sketched curve, its match, and the resonance and collision views',
      false,
      'no face-eq to sketch on',
    );
    return;
  }
  // ⛔ A second EQ, on a second track, for the list and the comparison.
  section = '(2) Wavelyne EQ: a second EQ';
  const other = await addTrack(win, {
    name: 'Second EQ',
    devices: ['factory.grandpiano'],
    notes: PHRASE.slice(0, 40),
    length: 2 * BAR,
  });
  const second = await addDevice(win, other.id, 'eq');
  // ── The instance list ──
  section = '(2) Wavelyne EQ: the instance list';
  const tab = page.getByTestId('eq-tabs-instances');
  if (await shows(tab, 'visible', 3000)) await tab.click();
  const listed = await poll(
    () =>
      page
        .locator('[data-testid^="eq-instance-"]')
        .evaluateAll((rows) => rows.map((row) => row.getAttribute('data-testid'))),
    (rows) => rows.length >= 2,
    6000,
  );
  const open = page.getByTestId(`eq-open-${second?.id}`);
  let reached = false;
  if (second !== null && (await shows(open, 'visible', 3000))) {
    await open.click();
    reached = await shows(page.getByTestId(`device-card-${second.id}`), 'visible', 8000);
    ctx.worked.add(`eq-open-${second.id}`);
  }
  check(
    '@devices.eq.instances: every Wavelyne EQ in the project seen from one instance list, and another opened from it',
    listed.length >= 2 && reached,
    `${listed.length} listed (${listed.slice(0, 3).join(', ')}); eq-open-${second?.id} ${reached ? 'opened its rack' : 'did not open it'}`,
  );
  // ⚠ Back to the first EQ's rack.
  await editorRack(win, ctx.track, ctx.device, ears);
  await openCard(page, ctx.device);
  await shows(page.getByTestId('face-eq'), 'visible', 6000);
  // ── The sketch ──
  section = '(2) Wavelyne EQ: a sketch';
  const sketch = page.getByTestId('eq-mode-sketch');
  const surface = page.getByTestId('eq-surface');
  let sketched = { ok: false, why: 'no eq-mode-sketch or eq-surface' };
  if ((await shows(sketch, 'visible', 3000)) && (await shows(surface, 'visible', 3000))) {
    await sketch.click();
    const before = await readValues(ctx);
    const label = await editMark(win);
    const rect = await surface.boundingBox();
    const from = markOf(ears);
    await page.mouse.move(rect.x + rect.width * 0.15, rect.y + rect.height * 0.5);
    await page.mouse.down();
    for (let step = 1; step <= 12; step += 1) {
      await page.mouse.move(
        rect.x + rect.width * (0.15 + step * 0.06),
        rect.y + rect.height * (0.5 + 0.25 * Math.sin(step / 2)),
      );
    }
    await page.mouse.up();
    await settle(ears, from, { timeout: 5000 });
    const own = ownCalls(ears, from);
    const after = await readValues(ctx, from);
    sketched = {
      ok:
        own.answered.includes('eq_sketch') &&
        changedIds(before, after).length > 0 &&
        own.refused.length === 0,
      why: `${own.answered.join(', ') || 'no command'}; ${changedIds(before, after).length} value(s) set`,
    };
    if ((await editMark(win)) !== label) {
      await pause(1100);
      await undo(win);
    }
    await page
      .getByTestId('eq-mode-edit')
      .click()
      .catch(() => {});
  }
  // ── The match and the collision view, against the second EQ ──
  let matched = { ok: false, why: 'no eq-compare-with' };
  const compare = page.getByTestId('eq-compare-with');
  if (second !== null && (await shows(compare, 'visible', 3000))) {
    await dropdownChoose(ctx, compare.first(), second.id);
    const collision = await shows(page.getByTestId('eq-collision'), 'attached', 8000);
    const match = page.getByTestId('eq-match');
    const label = await editMark(win);
    const from = markOf(ears);
    if (await shows(match, 'visible', 3000)) await match.click();
    await settle(ears, from, { timeout: 8000 });
    const own = ownCalls(ears, from);
    matched = {
      ok: own.answered.includes('eq_match') && own.refused.length === 0 && collision,
      why: `match ${own.answered.join(', ') || 'no command'}; eq-collision ${collision ? 'drawn' : 'not drawn'}`,
    };
    if ((await editMark(win)) !== label) {
      await pause(1100);
      await undo(win);
    }
    await dropdownChoose(ctx, compare.first(), '').catch(() => {});
  }
  check(
    '@devices.eq.sketch: a curve sketched on the surface, matched to another EQ, the collision view drawn',
    sketched.ok && matched.ok,
    `sketch: ${sketched.why}; ${matched.why}`,
  );
  await invoke(win, 'mixer_remove_track', { track: other.id }).catch(() => {});
}

// ── (3) The performance meter (TASK-638) ──────────────────────────────────

async function performanceMeter(win, ears) {
  const T = '@shell.performance-meter';
  // ⛔ Six tracks playing, so the timing has more than its five to rank.
  const tracks = [];
  for (let n = 1; n <= 6; n += 1) {
    tracks.push(
      (
        await addTrack(win, {
          name: `Load ${n}`,
          devices: ['factory.grandpiano'],
          notes: PHRASE,
          length: PHRASE_BARS * BAR,
        })
      ).id,
    );
  }
  await playFromStart(win);
  const meter = win.getByTestId('perf-meter');
  const drawn = await shows(meter, 'visible', 10_000);
  const place = leftOf(await box(win, 'perf-meter'), await box(win, 'panel-buttons'));
  check(
    `${T}: the meter sits in the title bar, left of the panel buttons`,
    drawn && place.ok,
    drawn ? place.why : 'perf-meter not drawn',
  );
  const figureIds = ['perf-rate', 'perf-audio', 'perf-cpu', 'perf-ram'];
  const figures = await poll(
    async () => {
      const out = [];
      for (const testId of figureIds) {
        const value = win.locator(`[data-testid="${testId}"] .wavelyne-perf-value`).first();
        const text =
          (await value.count()) > 0
            ? await value.textContent()
            : await win
                .getByTestId(testId)
                .first()
                .textContent()
                .catch(() => '');
        out.push({ testId, text: text ?? '' });
      }
      return out;
    },
    (out) => figuresVerdict(out).ok,
    15_000,
  );
  const verdict = figuresVerdict(figures);
  check(
    `${T}: its figures are numbers, not dashes (rate and buffer, audio, CPU, RAM)`,
    verdict.ok,
    verdict.why,
  );
  // ── ▾ ──
  const from = markOf(ears);
  await win.getByTestId('perf-open').click();
  const detail = await shows(win.getByTestId('perf-detail'), 'visible', 5000);
  await settle(ears, from);
  const armed = ears.calls.some(
    (call) =>
      call.command === 'perf_detail' &&
      (call.askedAt ?? -1) >= from &&
      call.ok &&
      /"open"\s*:\s*true/.test(call.sent),
  );
  const items = await poll(
    () =>
      win.locator('[data-testid="perf-heavy-tracks"] li').evaluateAll((rows) =>
        rows.map((row) => ({
          name: row.querySelector('.wavelyne-perf-name')?.textContent?.trim() ?? '',
        })),
      ),
    (rows) => rows.length >= 5,
    15_000,
  );
  // ⛔ TASK-679I: the three graphs in the fleet's pen: the first series a lit line over a fill of
  // light, the second dotted; never the old polylines.
  const pen = await win
    .getByTestId('perf-detail')
    .evaluate((detail) => ({
      fills: detail.querySelectorAll('svg [data-series="first"] .plot-fill').length,
      lines: detail.querySelectorAll('svg [data-series="first"] .plot-line').length,
      dotted: detail.querySelectorAll('svg [data-series="second"] .plot-line[data-kind="dotted"]')
        .length,
      polylines: detail.querySelectorAll('polyline').length,
    }))
    .catch(() => null);
  check(
    `${T}: its graphs are drawn in the fleet's pen (lit, filled with light, the second dotted)`,
    pen !== null && pen.fills > 0 && pen.lines > 0 && pen.dotted > 0 && pen.polylines === 0,
    JSON.stringify(pen),
  );
  const heavy = heaviestVerdict({ items, sounding: tracks.length });
  check(
    `${T}: ▾ opens its detail, which arms the per-track timing — its five heaviest tracks appear`,
    detail && armed && heavy.ok,
    `detail ${detail ? 'open' : 'not open'}; perf_detail(open) ${armed ? 'answered' : 'not asked'}; ${heavy.why}`,
  );
  await win
    .screenshot({ path: shotPath('dark', 80, 'perf-detail'), style: NO_CURSOR })
    .catch(() => {});
  // ── Esc ──
  const closeFrom = markOf(ears);
  await win
    .getByTestId('perf-detail')
    .focus()
    .catch(() => {});
  await win.keyboard.press('Escape');
  const closed = await shows(win.getByTestId('perf-detail'), 'detached', 5000);
  await settle(ears, closeFrom);
  const disarmed = ears.calls.some(
    (call) =>
      call.command === 'perf_detail' &&
      (call.askedAt ?? -1) >= closeFrom &&
      call.ok &&
      /"open"\s*:\s*false/.test(call.sent),
  );
  check(
    `${T}: Esc closes the detail and disarms the timing`,
    closed && disarmed,
    `detail ${closed ? 'closed' : 'still open'}; perf_detail(close) ${disarmed ? 'answered' : 'not asked'}`,
  );
  // ── Settings hides it ──
  await win.getByTestId('panel-button-settings').click();
  await shows(win.getByTestId('settings'), 'visible', 10_000);
  await win.getByTestId('settings-tab-appearance').click();
  const toggle = win.getByTestId('settings-perf-meter');
  const was = await toggle.getAttribute('aria-checked');
  // ⚠ A change in Settings is kept by Apply (Settings' bar, 2026-11-17).
  await toggle.click();
  await win.getByTestId('settings-apply').click();
  const hidden = await shows(win.getByTestId('perf-meter'), 'detached', 5000);
  await toggle.click();
  await win.getByTestId('settings-apply').click();
  const back = await shows(win.getByTestId('perf-meter'), 'attached', 5000);
  await win.keyboard.press('Escape');
  await shows(win.getByTestId('settings'), 'detached', 5000);
  check(
    `${T}: Settings hides it, and shows it again`,
    was === 'true' && hidden && back,
    `it was ${was}; hidden ${hidden}; back ${back}`,
  );
  await stopPlaying(win);
  for (const track of tracks) await invoke(win, 'mixer_remove_track', { track }).catch(() => {});
}

// ── (3b) No words over a control, across the app; a box's air ─────────────

/** The roster's types whose panels this run has already swept for overlaps. */
const checkedPanels = new Set();

/** ⛔ The devices whose faces draw every control themselves (`ownControls.ts`), read from the tree. */
function ownControls() {
  const text = orNull(() =>
    readFileSync(join(ROOT, 'src', 'components', 'devices', 'ownControls.ts'), 'utf8'),
  );
  const set = /OWN_CONTROLS[^=]*=\s*new Set\(\[([^\]]*)\]/.exec(text ?? '');
  return new Set([...(set?.[1] ?? '').matchAll(/'([^']+)'/g)].map((found) => found[1]));
}

/**
 * ⛔ **A box's air before its words** (`@shell.box-spacing`, the owner, 2026-11-14: *"all
 * checkboxes and radio buttons have a space before their text"*): every checkbox and radio in
 * `selector`, the pixels between its box and the first of its words (the far side in a right-to-
 * left language).
 */
function boxGapsInPage({ selector }) {
  const document = globalThis.document;
  const root = document.querySelector(selector);
  if (root === null) return [];
  const out = [];
  for (const input of root.querySelectorAll('input[type="checkbox"],input[type="radio"]')) {
    const box = input.getBoundingClientRect();
    if (box.width < 2 || box.height < 2) continue;
    const label =
      input.closest('label') ??
      (input.id ? document.querySelector(`label[for="${input.id}"]`) : null);
    const id =
      input.getAttribute('data-testid') ??
      input.closest('[data-testid]')?.getAttribute('data-testid') ??
      null;
    let words = null;
    if (label !== null) {
      const walker = document.createTreeWalker(label, 4);
      for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
        const text = node.textContent ?? '';
        const first = text.search(/\S/);
        if (first < 0 || !(input.compareDocumentPosition(node) & 4)) continue;
        const range = document.createRange();
        range.setStart(node, first);
        range.setEnd(node, first + 1);
        const glyph = range.getClientRects()[0];
        if (glyph) {
          words = { text: text.trim().slice(0, 40), box: glyph };
          break;
        }
      }
    }
    const rtl = globalThis.getComputedStyle(label ?? input).direction === 'rtl';
    out.push({
      id,
      text: words?.text ?? '',
      gap: words === null ? null : rtl ? box.left - words.box.right : words.box.left - box.right,
    });
  }
  return out;
}

/**
 * ⛔ **The generic grid's names, as the page draws them** (`@devices.grid-named`): each knob's
 * cell — its own accessible name, the name drawn under it, its value — and each dropdown's name
 * and whether it sits above the box.
 */
function gridNamesInPage({ selector }) {
  const document = globalThis.document;
  const grid = document.querySelector(selector)?.querySelector('.wavelyne-device-grid');
  if (!grid) return { knobs: [], choices: [], grid: false };
  const knobs = [];
  const choices = [];
  for (const cell of grid.querySelectorAll('.wavelyne-device-cell')) {
    const knob = cell.querySelector('[role="slider"]');
    const select = cell.querySelector('select');
    if (knob !== null) {
      const name = cell.querySelector('.wavelyne-device-knob-name');
      const readout = cell.querySelector('.wavelyne-knob-readout');
      const nameBox = name?.getBoundingClientRect();
      const readoutBox = readout?.getBoundingClientRect();
      knobs.push({
        id: knob.getAttribute('data-testid'),
        label: knob.getAttribute('aria-label') ?? '',
        name: name !== null && nameBox.width > 0 ? (name.textContent ?? '').trim() : '',
        readout: (readout?.textContent ?? '').trim(),
        under:
          nameBox !== undefined && readoutBox !== undefined && nameBox.top >= readoutBox.bottom - 1,
      });
    } else if (select !== null) {
      const label = cell.querySelector('label');
      const labelBox = label?.getBoundingClientRect();
      const box = select.getBoundingClientRect();
      choices.push({
        id: select.getAttribute('data-testid'),
        label: (label?.textContent ?? '').trim(),
        above: labelBox !== undefined && labelBox.bottom <= box.top + 1,
      });
    }
  }
  return { knobs, choices, grid: true };
}

/** ⛔ The generic grid of the panel `selector` in `page` names each knob and each dropdown. */
async function gridNamed(page, name, selector) {
  const read = await page.evaluate(gridNamesInPage, { selector }).catch(() => null);
  if (read === null || !read.grid) return;
  const verdict = gridNamedVerdict(read);
  check(
    `@devices.grid-named: ${name} — every knob named under its value, every dropdown named above it`,
    verdict.ok,
    verdict.why,
  );
}

/** Where a region is drawn: its own window's page, or the main window's. */
async function regionPage(win, id) {
  const own = await windowOf(win, id);
  if (own !== null) return own.page;
  return (await win.getByTestId(`region-${id}`).count()) > 0 ? win : null;
}

/**
 * ⛔⛔ **NO WORDS OVER A CONTROL, ACROSS THE APP**: the titlebar, the arrangement's toolbar and its
 * track headers, the mixer, and Settings' every section, in each theme; and each box's air in
 * Settings ▸ MIDI, Export and Plugins.
 */
async function appOverlap(win, ears) {
  for (const [index, theme] of THEMES.entries()) {
    await setTheme(win, theme);
    await parkIn(win);
    await overlapCheck(win, { name: 'the titlebar', selector: '[data-testid="titlebar"]', theme });
    await overlapCheck(win, {
      name: 'the arrangement’s toolbar',
      selector: '.wavelyne-arr-toolbar',
      theme,
    });
    await overlapCheck(win, {
      name: 'the arrangement’s track headers',
      selector: '[data-testid="arrangement-headers"]',
      theme,
    });
    // ── The mixer ──
    await openPanel(win, 'mixer');
    // ⚠ Made for the first time, its window takes longer; a key that missed is pressed again.
    let mixer = await poll(
      () => regionPage(win, 'mixer'),
      (page) => page !== null,
      30_000,
    );
    if (mixer === null) {
      await closePanel(win, 'mixer');
      await openPanel(win, 'mixer');
      mixer = await poll(
        () => regionPage(win, 'mixer'),
        (page) => page !== null,
        20_000,
      );
    }
    if (mixer !== null) {
      hearEverywhere(win, ears);
      await shows(mixer.getByTestId('region-mixer'), 'visible', 10_000);
      await parkIn(mixer);
      await pause(300);
      await overlapCheck(mixer, {
        name: 'the mixer',
        selector: '[data-testid="region-mixer"]',
        theme,
      });
    } else {
      check(`@shell.no-overlap: the mixer (${theme})`, false, 'its region never showed');
    }
    await closePanel(win, 'mixer');
    // ── Settings, every section ──
    await win.getByTestId('panel-button-settings').click();
    await shows(win.getByTestId('settings'), 'visible', 10_000);
    const sections = await win
      .locator('[data-testid^="settings-tab-"]')
      .evaluateAll((tabs) => tabs.map((tab) => tab.getAttribute('data-testid')));
    for (const tab of sections) {
      const name = tab.slice('settings-tab-'.length);
      await win.getByTestId(tab).click();
      await pause(350);
      await parkIn(win);
      await overlapCheck(win, {
        name: `Settings ▸ ${name}`,
        selector: '[data-testid="settings"]',
        theme,
      });
      // ⛔ A box's air is the same in each theme: measured once.
      if (index === 0 && ['midi', 'export', 'plugins'].includes(name)) {
        const gaps = await win.evaluate(boxGapsInPage, { selector: '[data-testid="settings"]' });
        if (gaps.length === 0) {
          skip(
            `@shell.box-spacing: Settings ▸ ${name} — each box 6 px or more from its words`,
            name === 'plugins'
              ? 'no plugin folder is listed on this profile, so there is no box to measure'
              : 'no box drawn in it',
          );
        } else {
          const verdict = gapsVerdict(gaps, 6);
          check(
            `@shell.box-spacing: Settings ▸ ${name} — each box 6 px or more from its words`,
            verdict.ok,
            verdict.why,
          );
        }
      }
    }
    await win.keyboard.press('Escape');
    await shows(win.getByTestId('settings'), 'detached', 5000);
  }
}

/**
 * ⛔ **EVERY OTHER PANEL THAT DRAWS THE GENERIC GRID** — each stock device of the roster not in
 * `ownControls.ts` and not already photographed by this run, added to a track of its own, its
 * panel opened, swept for overlaps in each theme, and the track taken away again.
 */
async function rosterOverlap(win, ears) {
  const own = ownControls();
  const types = new Map();
  for (const place of ['instruments', 'audioEffects', 'midiEffects']) {
    const rows = await invoke(win, 'browser_place', { place, lane: null }).catch(() => []);
    for (const row of rows ?? []) {
      if (typeof row.typeId === 'string' && !row.typeId.includes('.'))
        types.set(row.typeId, row.domain);
    }
  }
  const todo = [...types].filter(([type]) => !own.has(type) && !checkedPanels.has(type));
  console.log(
    `  ▶ ${types.size} stock devices listed; ${todo.length} generic panels to sweep (${own.size} draw their own)`,
  );
  for (const [type, domain] of todo) {
    section = `(3c) the generic panel of ${type}`;
    const seam = await invoke(win, 'mixer_add_track', {
      kind: domain === 'audio' ? 'audio' : 'midi',
      name: `Grid ${type}`,
    }).catch(() => null);
    const track = seam?.arrangement.tracks
      .filter((each) => each.name === `Grid ${type}`)
      .at(-1)?.id;
    if (track === undefined) {
      check(`@shell.no-overlap: ${type}’s panel`, false, 'no track to put it on');
      continue;
    }
    try {
      await oneGenericPanel(win, ears, type, track);
    } catch (error) {
      check(
        `@shell.no-overlap: ${type}’s panel`,
        false,
        `threw: ${message(error).split('\n')[0].slice(0, 160)}`,
      );
      await win.keyboard.press('Escape').catch(() => {});
    }
    await invoke(win, 'mixer_remove_track', { track }).catch(() => {});
  }
}

/** One stock device's generic panel, on \`track\`: its names, and its overlaps in each theme. */
async function oneGenericPanel(win, ears, type, track) {
  {
    const card = await addDevice(win, track, type).catch(() => null);
    const page = card === null ? null : await editorRack(win, track, card.id, ears);
    const open = page !== null && (await exists(page, `device-open-${card.id}`));
    if (card === null || page === null) {
      check(
        `@shell.no-overlap: ${type}’s panel`,
        false,
        card === null ? 'it was not added' : 'its rack never showed',
      );
    } else if (!open) {
      skip(
        `@shell.no-overlap: ${type}’s panel`,
        'its card has no Open key (no knobs on the card), so no panel to open',
      );
    } else if (await openCard(page, card.id)) {
      await pause(300);
      await gridNamed(page, `${type}’s generic panel`, `[data-testid="device-panel-${type}"]`);
      for (const theme of THEMES) {
        await setTheme(win, theme);
        await parkIn(page);
        await pause(250);
        await overlapCheck(page, {
          name: `${type}’s panel`,
          selector: `[data-testid="device-panel-${type}"]`,
          theme,
        });
      }
    } else {
      check(`@shell.no-overlap: ${type}’s panel`, false, 'its panel did not open');
    }
  }
}

// ── (4) A track's MIDI reaching an audio effect (work/midi-to-effects) ────

/** The choice of `param` whose label `wanted` matches, or `null`. */
const choiceOf = (param, wanted) => {
  const at = (param?.choices ?? []).findIndex((choice) => wanted.test(choice));
  return at < 0 ? null : at;
};

async function midiToEffects(win, ears) {
  const T = '@devices.voice-changer @devices.compressor';
  if (!MIDI_TO_EFFECTS_MERGED && !ARGS.midiToEffects) {
    skip(
      `${T}: a track’s MIDI reaching an audio effect — Voice Changer’s Monotone and Compressor’s note trigger`,
      '`work/midi-to-effects` has not merged; set MIDI_TO_EFFECTS_MERGED (or pass --midi-to-effects) when it has',
    );
    return;
  }
  const host = await addTrack(win, {
    name: 'Notes to effects',
    devices: ['factory.grandpiano'],
    notes: PHRASE,
    length: PHRASE_BARS * BAR,
  });
  const voice = await addDevice(win, host.id, 'voice_changer');
  const comp = await addDevice(win, host.id, 'compressor');
  // ⛔ Monotone, and the compressor triggered by notes.
  const set = async (card, id, wanted) => {
    const panel = await panelOf(win, host.id, card.id);
    const index = (panel?.params ?? []).findIndex((param) => param.id === id);
    const value = choiceOf(panel?.params[index], wanted);
    if (index < 0 || value === null) return `${id}: no ${wanted} choice`;
    await invoke(win, 'device_set_param', { track: host.id, device: card.id, index, value });
    return null;
  };
  const problems = [
    await set(voice, 'mode', /monotone/i),
    await set(comp, 'trigger', /notes?/i),
  ].filter(Boolean);
  const readingsOf = async (card) => {
    const page = await editorRack(win, host.id, card.id, ears);
    if (page === null || !(await openCard(page, card.id))) return null;
    return poll(
      () => invoke(win, 'device_readings', { device: card.id }).catch(() => null),
      (now) => Array.isArray(now),
      5000,
    );
  };
  await playFromStart(win);
  // ⚠ `voice_changer::reading::KEY` (5): the newest held key, −1 for none.
  await readingsOf(voice);
  const key = await poll(
    async () =>
      (await invoke(win, 'device_readings', { device: voice.id }).catch(() => null))?.[5] ?? null,
    (value) => typeof value === 'number' && value >= 0,
    10_000,
  );
  // ⚠ `compressor::face::reading::KEY_DB` (5): the trigger's loudest in the block, dBFS.
  await readingsOf(comp);
  const keyDb = await poll(
    async () =>
      (await invoke(win, 'device_readings', { device: comp.id }).catch(() => null))?.[5] ?? null,
    (value) => typeof value === 'number' && value > -12,
    10_000,
  );
  await stopPlaying(win);
  check(
    `${T}: a track’s MIDI clip reaches its audio effects — Voice Changer’s Monotone follows the held key, Compressor’s note trigger hears the notes`,
    problems.length === 0 &&
      typeof key === 'number' &&
      key >= 0 &&
      typeof keyDb === 'number' &&
      keyDb > -12,
    `${problems.join('; ')}${problems.length > 0 ? '; ' : ''}Voice Changer key ${key}; Compressor trigger ${typeof keyDb === 'number' ? keyDb.toFixed(1) : keyDb} dBFS`,
  );
  await invoke(win, 'mixer_remove_track', { track: host.id }).catch(() => {});
}

// ── The run ───────────────────────────────────────────────────────────────

async function runSection(name, body) {
  section = name;
  try {
    await body();
  } catch (error) {
    console.error(`\n⛔ in ${section}: ${message(error)}`);
    check(`${name} ran to its end`, false, message(error).split('\n')[0]);
  }
}

/** How many web view processes of an Wavelyne are running (an earlier run's, on its way out). */
function webViewsLeft() {
  if (process.platform !== 'win32') return 0;
  try {
    const said = execFileSync(
      'powershell',
      [
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        "@(Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object { $_.CommandLine -like '*webview-exe-name=freally-wavelyne.exe*' }).Count",
      ],
      { encoding: 'utf8', windowsHide: true },
    );
    return Number(said.trim()) || 0;
  } catch {
    return 0;
  }
}

/** ⛔ `webview-outbound.mjs`'s `watch`, from `--outbound` or the tree; `null` with why where absent. */
async function outboundWatcher() {
  const path =
    ARGS.outbound === null ? join(ROOT, 'scripts', 'webview-outbound.mjs') : resolve(ARGS.outbound);
  if (!existsSync(path)) {
    return {
      watch: null,
      why: `${path} is not here (it is on \`fix/webview-quiet\` until that merges; --outbound=<path> takes a copy)`,
    };
  }
  const module = await import(pathToFileURL(path).href);
  return typeof module.watch === 'function'
    ? { watch: module.watch, name: module.WEBVIEW_PROCESS ?? 'msedgewebview2.exe', why: '' }
    : { watch: null, why: `${path} exports no watch()` };
}

async function main() {
  const exe = shippedExe();
  const problem = staleExeProblem(exe, ROOT);
  if (problem !== null) {
    console.error(problem);
    process.exit(1);
  }
  if (wavelyneIsRunning()) {
    console.error('⛔ an Wavelyne is open: close it first (a launch would reach its profile)');
    process.exit(1);
  }
  // ⚠ An Wavelyne web view an earlier run left behind (ended, its window gone) can take a minute
  // to go, and a launch meanwhile never opens its debugger: waited for, a minute at most.
  const lingering = await poll(webViewsLeft, (count) => count === 0, 60_000);
  if (lingering > 0)
    console.log(`  ⚠ ${lingering} Wavelyne web view process(es) still going; launching anyway`);
  mkdirSync(OUT, { recursive: true });
  freshProfile(PROFILE, join(OUT, '.probe-m12-14-profile'), 'scripts/probe-m12-14.mjs');
  freshProfile(SHOTS, join(OUT, '.probe-m12-14-shots'), 'scripts/probe-m12-14.mjs');
  freshProfile(PARAMS, join(OUT, '.probe-m12-14-params'), 'scripts/probe-m12-14.mjs');
  mkdirSync(HANDSCORE, { recursive: true });
  process.env.HANDSCORE_DATA_DIR = HANDSCORE;

  const owner = ownersProfile();
  const before = { store: footprint(owner.store), webview: footprint(owner.webview) };
  const outbound = selected(ARGS.only, ['shell.no-outbound']) ? await outboundWatcher() : null;

  // ⚠ A web view that would not take the debugger's connection is launched once more, on the next
  // port (a stuck one from an earlier run can still hold the first).
  // ⛔ What the app writes to its stdout and stderr goes to `<out>/app.log`: a process that ends
  // without a crash report (a stack overflow, an abort) leaves its last words there.
  const appLog = createWriteStream(join(OUT, 'app.log'), { flags: 'a' });
  const launchOn = async (port) => {
    const launched = await driveShippedApp(port, {
      exe,
      profile: PROFILE,
      readySelector: null,
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    launched.child.stdout?.pipe(appLog, { end: false });
    launched.child.stderr?.pipe(appLog, { end: false });
    launched.child.on('exit', (code, signal) => {
      appLog.write(`\n[the app exited: code ${code}, signal ${signal}, during ${section}]\n`);
      if (!ending) {
        console.log(
          `  ⛔ the app exited (code ${code}, signal ${signal}) during ${section}: see app.log`,
        );
      }
    });
    return launched;
  };
  const port = ARGS.port ?? PORT;
  // ⚠ Twice more at most, each after the failed one's web view has gone (a minute at most): on a
  // loaded machine a fresh profile's web view can miss the debugger's 40 s.
  const launch = await (async () => {
    for (let attempt = 0; ; attempt += 1) {
      try {
        return await launchOn(port + attempt);
      } catch (error) {
        if (attempt === 2) throw error;
        console.log(
          `  ⚠ launch ${attempt + 1} failed (${message(error).split('\n')[0]}): once more, on ${port + attempt + 1}`,
        );
        await poll(webViewsLeft, (count) => count === 0, 60_000);
        await pause(3000);
      }
    }
  })();
  // ⛔ The web view watched from its first moment to its last.
  const watching =
    outbound?.watch === null || outbound === null
      ? null
      : outbound.watch({ tree: launch.child.pid, name: outbound.name }, { everyMs: 500 });
  // ⛔ The audio thread read every two seconds while a device plays, for its phase's budget line.
  let activeWin = null;
  const sampler = setInterval(() => {
    if (playingPhase === null || activeWin === null) return;
    const phase = playingPhase;
    void invoke(activeWin, 'perf_reading')
      .then((reading) => {
        if (reading?.audio?.load) audioSamples[phase].push(reading.audio.load);
      })
      .catch(() => {});
  }, 2000);
  const startedAt = Date.now();
  let trimmer = null;
  try {
    const win = await mainWindow(launch.page, BOOT_MS);
    const ears = listen(win);
    // ⛔ The ears keep every answer whole, and a sweep's answers carry the device's whole panel
    // (100 KB a move for Wavelyne EQ): all but the newest few hundred are cut to 4 KB, which keeps
    // a refusal's words and a bridge answer whole. Uncut, a full run held gigabytes.
    let trimmed = 0;
    trimmer = setInterval(() => {
      const keep = ears.calls.length - 400;
      for (; trimmed < keep; trimmed += 1) {
        const call = ears.calls[trimmed];
        if (typeof call.body === 'string' && call.body.length > 4096)
          call.body = call.body.slice(0, 4096);
      }
    }, 5000);
    traceErrors(win, 'the main window');

    await runSection('(1) the first run', async () => {
      const scrims = await firstRun(win, BOOT_MS);
      check(
        'the first run asks nothing more once the EULA and updates are answered',
        scrims.length === 0,
        scrims.join(', '),
      );
    });
    hearEverywhere(win, ears);
    activeWin = win;
    await runSection('(1) a new project, the master down', async () => {
      await fromMenu(win, 'file', 'menu-new');
      await pause(800);
      await invoke(win, 'mixer_set_gain', { track: null, gainDb: MASTER_DB });
      // ⚠ Play is the song's, so every device's track sounds from its start.
      const listening = await invoke(win, 'transport_listening').catch(() => null);
      if (listening?.mode !== 'song') {
        await invoke(win, 'transport_listen', { mode: 'song', pattern: null });
      }
      console.log(
        `  ▶ listening to the ${listening?.mode ?? '?'}${listening?.mode !== 'song' ? ', now the song' : ''}`,
      );
    });

    let at = 10;
    for (const spec of DEVICES) {
      if (!runsDevice(spec)) continue;
      let host = null;
      await runSection(`(2) ${spec.name}`, async () => {
        host = await deviceFlow(win, ears, spec, at);
      });
      await stopPlaying(win);
      playingPhase = null;
      if (host !== null) await invoke(win, 'mixer_remove_track', { track: host }).catch(() => {});
      at += 1;
    }

    if (selected(ARGS.only, ['shell.performance-meter'])) {
      await runSection('(3) the performance meter', () => performanceMeter(win, ears));
    }
    if (selected(ARGS.only, ['shell.no-overlap', 'shell.box-spacing'])) {
      await runSection('(3b) no words over a control, across the app', () => appOverlap(win, ears));
    }
    if (selected(ARGS.only, ['shell.no-overlap', 'devices.grid-named'])) {
      await runSection('(3c) every generic panel', () => rosterOverlap(win, ears));
    }
    if (overlapLog.length > 0) {
      writeFileSync(join(OUT, 'overlap.json'), `${JSON.stringify(overlapLog, null, 1)}\n`);
      console.log(`  ▶ ${overlapLog.length} overlap hit(s) in ${join(OUT, 'overlap.json')}`);
    }
    if (selected(ARGS.only, ['devices.voice-changer', 'devices.compressor'])) {
      await runSection('(4) a track’s MIDI reaching an audio effect', () =>
        midiToEffects(win, ears),
      );
    }

    await runSection('(5) the audio thread while the devices played', async () => {
      for (const [phase, id] of [
        ['m12', 'perf.m12'],
        ['m13', 'perf.m13'],
        ['m14', 'perf.wavetable'],
      ]) {
        if (
          !selected(ARGS.only, [id]) &&
          !DEVICES.some((spec) => spec.phase === phase && runsDevice(spec))
        )
          continue;
        // ⚠ Asked for by name with none of its phase's devices run: nothing played to measure.
        if (!DEVICES.some((spec) => spec.phase === phase && runsDevice(spec))) {
          skip(
            `@${id}: no late block on the audio thread while its devices played`,
            `no device of ${phase.toUpperCase()} was run (--only)`,
          );
          continue;
        }
        const verdict = audioThreadVerdict(audioSamples[phase]);
        check(
          `@${id}: no late block on the audio thread while ${phase === 'm14' ? 'Wavelyne Wavetable' : `${phase.toUpperCase()}’s devices`} played through their sweeps, at both ends of every control`,
          verdict.ok,
          `${verdict.why} (the budget at the heaviest settings is the bench’s too)`,
        );
      }
    });

    // ── The fleet, summed ──
    if (selected(ARGS.only, ['shell.toggles']) && fleet.toggles.length === 0) {
      // ⚠ The generic panel’s switches are the hardware set’s art, which keeps its own lit state.
      skip(
        '@shell.toggles: every toggle of the faces gray off, white under the pointer, green on',
        'no face of this run with a toggle was drawn in this build (the generic panels’ switches are the hardware set’s art)',
      );
    }
    if (selected(ARGS.only, ['shell.cursor']) && fleet.cursor.length === 0) {
      check('@shell.cursor: the run hovered a face’s control', false, 'no control hovered');
    }

    await runSection('(7) the guard', async () => {
      await pause(1000);
      guardLines(check, ears, (call) => excused.has(call));
      const refusals = bridgeRefusals(ears.calls, (call) => excused.has(call));
      check(
        'no bridge refusal the probe did not ask for',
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
    clearInterval(sampler);
    if (trimmer !== null) clearInterval(trimmer);
    activeWin = null;
    if (watching !== null) {
      section = '(6) nothing phones home';
      const report = await watching.stop().catch((error) => ({ error: message(error) }));
      if (report.error)
        check('@shell.no-outbound: the web view watched for the whole drive', false, report.error);
      else {
        const verdict = outboundVerdict(report);
        check(
          '@shell.no-outbound: the app’s own web view made no connection outside this machine, for the whole drive',
          verdict.ok,
          verdict.why,
        );
      }
    } else if (outbound !== null) {
      skip(
        '@shell.no-outbound: the app’s own web view made no connection outside this machine',
        outbound.why,
      );
    }
    ending = true;
    launch.kill();
    console.log(`\n▶ the drive took ${Math.round((Date.now() - startedAt) / 60_000)} min`);
  }

  // ── The profiles ──
  section = '(7) the profiles';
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

// ── The summary ───────────────────────────────────────────────────────────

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
// ── (8) The run's own features ──
// ⛔ The owner, 2026-11-16: every CDP check written for a feature is in the full suite. Each is a
// probe of its own in `scripts/probe-features/`, run here once this probe's app has closed: the
// release app again, on a scratch profile of its own under `<out>/features`, one after another.
if (selected(ARGS.only, featureIds())) {
  section = '(8) the run’s own features';
  const features = runFeatureProbes({
    out: join(OUT, 'features'),
    wanted: (ids) => selected(ARGS.only, ids),
    say: (line) => {
      console.log('');
      console.log(line);
    },
  });
  for (const each of features) check(each.name, each.ok, each.why);
}

const run = tally(results);
const gaps = coverageGaps({
  named: [...results, ...skipped].flatMap((each) => idsIn(each.name)),
  listed: listedIds(),
  wanted: WANTED,
});
if (gaps.unlisted.length > 0)
  console.log(`\n▶ named here and not in this tree's coverage.json: ${gaps.unlisted.join(', ')}`);
if (gaps.undriven.length > 0)
  console.log(`⛔ wanted and never driven: ${gaps.undriven.join(', ')}`);
console.log(
  `\n${run.passed} of ${run.total} passed${skipped.length > 0 ? `, ${skipped.length} skipped` : ''}  ·  screenshots in ${SHOTS}`,
);
for (const name of run.failedNames.slice(0, 80)) console.log(`  FAIL ${name}`);
for (const each of skipped) console.log(`  SKIP ${each.name} — ${each.why}`);
process.exit(run.green && gaps.undriven.length === 0 ? 0 : 1);
