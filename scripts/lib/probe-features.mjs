/**
 * ⛔⛔ **THE FEATURE PROBES: THE RELEASE APP'S OWN CHECKS, ONE FILE A FEATURE** — the owner,
 * 2026-11-16: *"ensure that you put all the tests for cdp for the dragging of the mouse on the
 * arrangement view and drawing and then dragging back and undrawing and any other tests that you
 * have made today or yesterday into the "FULL SUITE" of tests for cdp for this app so that I can
 * test it again with a full app leg at some point"*.
 *
 * ▶ Each feature of the run (the arrangement's draw and erase, the transport's lit keys, a take's
 * live waveform, the mixer's views, strip, Headphones key and effects key, the dialogs' blur) was
 * checked on the release app by a probe of its own: the real window over CDP, on a scratch
 * profile, each check a `PASS` or `FAIL` line. They were scratch files under `target/`, which a
 * clean deletes. They live in `scripts/probe-features/` now, and THIS is the list of them.
 *
 * - `node scripts/probe-features.mjs <out>` runs every one, or `--only=<id,…>` some;
 * - `scripts/probe-m12-14.mjs` (the run's full probe) runs them as its last section, each check
 *   named by its `e2e/app/coverage.json` id;
 * - `scripts/probe-features.test.mjs` holds the list: every file here is on it, every id is a
 *   feature of `coverage.json`, and every import of every probe resolves.
 *
 * ⚠ **Each probe starts the release app itself**, on its own scratch profile under `<out>`, and
 * refuses to while an Wavelyne is open. They run one after another, never two at once.
 * ⚠ `ran` is the day it last ran green on a release build, or `null` for one written and not yet
 * run: said when the suite starts, never hidden.
 */

import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

import { ROOT } from './files.mjs';

/** Where the probes live. */
export const FEATURES_DIR = join(ROOT, 'scripts', 'probe-features');

/**
 * ⛔ **Every feature probe.** `file` in [`FEATURES_DIR`]; `ids` its `coverage.json` features;
 * `task` what built the feature; `runs` the argument list of each run it makes (one run unless it
 * has modes); `ran` the day it last ran green on a release build.
 */
export const FEATURE_PROBES = [
  {
    file: 'arrange-paint-picked-pattern.mjs',
    ids: ['arrange.paint-picked-pattern'],
    task: 'TASK-901',
    what: 'a pattern added or picked in the Pattern Rack can be drawn and painted on a track',
    runs: [['run']],
    ran: '2026-11-16',
  },
  {
    file: 'arrange-erase-drag.mjs',
    ids: ['arrange.erase-drag-restores'],
    task: 'TASK-903',
    what: 'an erase drag takes clips out as it goes and puts them back as it returns, one undo step',
    runs: [['run']],
    ran: '2026-11-16',
  },
  {
    file: 'arrange-transport-lit-keys.mjs',
    ids: ['arrange.transport-lit-keys'],
    task: 'TASK-902',
    what: 'Play, Stop and Record each lit for what the transport is doing, both themes',
    runs: [['run']],
    ran: '2026-11-16',
  },
  {
    file: 'record-live-waveform.mjs',
    ids: ['record.live-waveform'],
    task: 'TASK-900',
    what: 'a take drawn while it records, the landed clip the same shape; monitoring, a count-in',
    runs: [[], ['monitor'], ['countin']],
    ran: '2026-11-16',
  },
  {
    file: 'mixer-simple-full-view.mjs',
    ids: ['mixer.simple-full-view'],
    task: 'TASK-866',
    what: 'the mixer in its two views through the real switch, the place and selection kept',
    runs: [['run']],
    ran: '2026-11-16',
  },
  {
    file: 'mixer-strip.mjs',
    ids: ['mixer.strip-comp-sources', 'mixer.strip-tame'],
    task: 'TASK-867',
    what: "the strip compressor's sources and Tame through the real controls, and the audio thread's cost",
    runs: [['run']],
    ran: '2026-11-16',
  },
  {
    file: 'mixer-headphone-correction.mjs',
    ids: ['mixer.headphone-correction'],
    task: 'TASK-868',
    what: 'the Headphones key and its dialog, one real download, a restart, and an export the same bytes on and off',
    runs: [['run']],
    ran: '2026-11-16',
  },
  {
    file: 'mixer-all-effects-toggle.mjs',
    ids: ['mixer.all-effects-toggle'],
    task: 'TASK-869',
    what: "the master's FX key: held off the export is the mix without the master's effects, back on what it was",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'shell-modal-blur.mjs',
    ids: ['shell.modal-blur'],
    task: 'TASK-868',
    what: 'a dialog over the app blurs the room behind it, in the built stylesheet',
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-hold-freeze.mjs',
    ids: ['devices.hold-freeze'],
    task: 'TASK-654',
    what: "Hold to freeze on both reverbs is played and never written: no undo step, the project's Freeze untouched",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-instrument-picture.mjs',
    ids: ['devices.cards.instrument-picture'],
    task: 'TASK-679C',
    what: "An instrument's card draws the note it plays from the engine, redraws on a knob, and a silent one says so",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-preset-worn.mjs',
    ids: ['devices.preset-worn'],
    task: 'TASK-679C',
    what: "A factory preset put on a card is the project's record: named, one operation, edited once a knob moves, both undone",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-effect-picture.mjs',
    ids: ['devices.cards.effect-picture'],
    task: 'TASK-990',
    what: "Every stock effect's card draws its own picture from the engine: its curve, transfer or levels, else its answer to a hit (echoes, a tail, or a short answer's spectrum)",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-no-plain-grid.mjs',
    ids: ['devices.no-plain-grid'],
    task: 'TASK-992',
    what: 'No stock device draws the plain grid: each without a face of its own wears the look face, every control on it, a main knob reaching the device',
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-note-phrase.mjs',
    ids: ['devices.cards.note-phrase'],
    task: 'TASK-679L',
    what: "Every stock note device's card and face draw what it does to a played phrase, from the engine: the notes in, faint, and the notes it sends on, lit; redrawn when a control moves",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'arrange-waveform-depth.mjs',
    ids: ['arrange.waveform-depth'],
    task: 'TASK-679I',
    what: "An audio clip's peaks carry each slice's loudness beside its extremes, within them, loud where the sound is and quiet where it has died away: what its waveform in depth is drawn from",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-own-pictures.mjs',
    ids: ['devices.own-faces.pen'],
    task: 'TASK-679I',
    what: "A stock device's own face draws its pictures in the display's pen: its windows the display's glass, every measured shape filled with the display's inks, its lit line glowing in the dark theme and not in the light",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'hardware-meters.mjs',
    ids: ['shell.hardware.meters'],
    task: 'TASK-679K',
    what: "Every meter is a ladder of the set's rendered LEDs: the mixer's (dark at rest, lit while a track plays), the ladder beside a look display, an older face's bar meter across; the set's layers shipped and loading; and the kit's lamp the set's rendered one, dark stopped and lit playing",
    runs: [['run']],
    ran: null,
  },
  {
    file: 'devices-own-frame.mjs',
    ids: ['devices.own-faces.frame'],
    task: 'TASK-679C',
    what: "A stock device with a face of its own is drawn in the look's frame: its face in its panel, the look's display over it, every control a named cell under its own test id, a main knob reaching the device",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'devices-look-live.mjs',
    ids: ['devices.look.live'],
    task: 'TASK-679C',
    what: "A look face is live while its device plays: the level out on its display's meter, the sound now on its curve, its reduction over time or its stereo field under it; nothing of it at rest",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'explorer-preview-depth.mjs',
    ids: ['explorer.preview-depth'],
    task: 'TASK-679I',
    what: "The Explorer's preview strip draws what it plays in depth from the engine's three figures a column (lowest, highest, loudness): the band soft, the loudness lit inside it, a fine lit edge, matte where not yet played and lit under the playhead",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'editor-lanes-pen.mjs',
    ids: ['editors.lanes.pen'],
    task: 'TASK-679I',
    what: "The Editor's lanes in the fleet pen, read off their canvases: the velocity bars filled with light and capped, a CC lane and the automation lane filled with light under a lit line",
    runs: [['run']],
    ran: '2026-11-17',
  },
  {
    file: 'shell-settings-apply.mjs',
    ids: ['shell.settings.apply'],
    task: 'TASK-676',
    what: 'Settings saves nothing until Apply or OK: the theme shown at once and not saved, Cancel and Escape put it back, Apply saves and stays open, Restore Defaults then OK saves the defaults',
    runs: [['run']],
    ran: null,
  },
  {
    file: 'devices-rack-fold.mjs',
    ids: ['devices.racks.fold', 'devices.cards.head', 'devices.racks.select'],
    task: 'TASK-102',
    what: "Every stock device's collapsed card is Ableton's small card: head, picture, main knobs and acts, one height; its head the lamp then the arrow; the lamp switches the device, the arrow expands and retracts it, a knob turned on it reaches the engine, its Remove takes the device off",
    runs: [['run']],
    ran: null,
  },
  {
    file: 'shell-eula.mjs',
    ids: ['shell.eula'],
    task: 'TASK-679L',
    what: "The first run's agreement is the fleet's form (the kit's gate and 680 px panel, its Markdown in a box, Decline and I Agree); Escape does not pass it, and the app behind it cannot be reached (a click on Play lands on the gate, Space plays nothing); I Agree waits for the end; Decline leaves the app inert in the form's frame and Read it again brings it back; I Agree records it and lets the app in; About reads it again with one Close",
    runs: [['run']],
    ran: '2026-11-17',
  },
];

/** Every coverage id a feature probe names. */
export function featureIds() {
  return [...new Set(FEATURE_PROBES.flatMap((probe) => probe.ids))];
}

/** A probe's ids as a check's prefix: `@a.b @c.d`. */
const tag = (probe) => probe.ids.map((id) => `@${id}`).join(' ');

/**
 * ⛔ **One run's output as checks.** Every `PASS` and `FAIL` line the probe printed is a check
 * named by the probe's ids, and three things are failures of their own:
 * - it ended with a failure code and no `FAIL` line (it threw: the reason is its last words);
 * - it ended well having checked nothing (a probe that proves nothing must not pass);
 * - it could not be started at all.
 */
export function foldFeatureOutput(
  probe,
  { stdout = '', stderr = '', status = 0, error = null, mode = '' },
) {
  const at = mode === '' ? '' : ` (${mode})`;
  const checks = [];
  for (const line of stdout.split(/\r?\n/)) {
    const found = /^(PASS|FAIL)\s+(.*)$/.exec(line);
    if (found === null) continue;
    checks.push({
      name: `${tag(probe)}${at}: ${found[2].trim()}`,
      ok: found[1] === 'PASS',
      why: '',
    });
  }
  const said = (text) =>
    text
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line !== '')
      .slice(-3)
      .join(' | ')
      .slice(0, 400);
  if (error !== null) {
    checks.push({
      name: `${tag(probe)}${at}: ${probe.file} started`,
      ok: false,
      why: String(error),
    });
  } else if (status !== 0 && !checks.some((check) => !check.ok)) {
    checks.push({
      name: `${tag(probe)}${at}: ${probe.file} ran to its end`,
      ok: false,
      why: `exit ${String(status)}: ${said(stderr) || said(stdout)}`,
    });
  } else if (status === 0 && checks.length === 0) {
    checks.push({
      name: `${tag(probe)}${at}: ${probe.file} checked something`,
      ok: false,
      why: 'it ended well and printed no check',
    });
  }
  return checks;
}

/**
 * ⛔ **Runs the feature probes, one after another**, each in a process of its own with `out` as
 * the folder its scratch profile and photographs go under. `wanted(ids)` chooses (all, by
 * default); `say` is told each probe as it starts. Answers every check, in order.
 */
export function runFeatureProbes({
  out,
  wanted = () => true,
  say = () => {},
  timeoutMs = 600_000,
}) {
  const checks = [];
  for (const probe of FEATURE_PROBES) {
    if (!wanted(probe.ids)) continue;
    for (const args of probe.runs) {
      const mode = args.filter((arg) => arg !== 'run').join(' ');
      say(
        `▶ ${probe.file}${mode === '' ? '' : ` ${mode}`} (${probe.task}: ${probe.what})${
          probe.ran === null ? ' — ⚠ never yet run on a release build' : ''
        }`,
      );
      const run = spawnSync(process.execPath, [join(FEATURES_DIR, probe.file), ...args], {
        cwd: ROOT,
        env: { ...process.env, PROBE_FEATURES_OUT: out },
        encoding: 'utf8',
        timeout: timeoutMs,
        maxBuffer: 64 * 1024 * 1024,
      });
      checks.push(
        ...foldFeatureOutput(probe, {
          stdout: run.stdout ?? '',
          stderr: run.stderr ?? '',
          status: run.status ?? 1,
          error: run.error ?? null,
          mode,
        }),
      );
    }
  }
  return checks;
}
