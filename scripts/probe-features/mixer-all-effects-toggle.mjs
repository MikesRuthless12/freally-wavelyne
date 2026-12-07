// A feature probe (TASK-869): the release app's master effects key, through the real key. That
// held off the master plays, and EXPORTS, the mix without its effects (its Granular, and the
// chain Mix it for me sets), that back on it is exactly what it was, that a press is one project
// operation one undo takes back, that no knob is moved, and that Mix it for me brings the
// effects back when it lands. Both themes.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass later). Its first run is its own check too.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  openPanel,
  pause,
  poll,
  setTheme,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'master-effects',
);
const PROFILE = join(OUT, 'profile');
const EXPORTS = join(OUT, 'exports');
const PORT = 9377;
const TAG = process.argv[2] ?? 'run';
const BAR = 960 * 4;
/**
 * Two masters of the probe's own numbers, carrying no dither: the same mix is then the same bytes.
 * ⛔ Numbers set, never a platform ticked (the owner's "Numbers you set", 2026-12-05 night).
 */
const TICKED = [
  {
    name: 'Loud',
    lufs: -14,
    ceilingDbtp: -1,
    toleranceLu: 1,
    format: { format: 'wav', sampleRate: 48_000, depth: 24, dither: false },
  },
  {
    name: 'Quiet',
    lufs: -16,
    ceilingDbtp: -1,
    toleranceLu: 1,
    format: { format: 'wav', sampleRate: 44_100, depth: 24, dither: false },
  },
];
/** Every field of the stored `export` object, the page's own defaults (`state/preferences.ts`). */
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

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
rmSync(EXPORTS, { recursive: true, force: true });
mkdirSync(EXPORTS, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'mixer-all-effects-toggle.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** A short tune of its own, through the app's commands: a grand piano, four notes over two bars. */
async function addTone(win) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name: 'Tone' });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'midi' && each.name === 'Tone')
    .at(-1);
  if (made === undefined) throw new Error('no Tone track was made');
  const at = (await invoke(win, 'device_rack', { track: made.id })).cards.length;
  await invoke(win, 'device_add', { track: made.id, uid: 'factory.grandpiano', at });
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: 2 * BAR, source: null },
  });
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: [made.id],
    fromTick: 0,
    toTick: 2 * BAR,
  });
  const source = clips[0]?.sourceId;
  if (source === undefined) throw new Error('no pattern landed on Tone');
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'addNotes',
      source,
      notes: [57, 60, 64, 69].map((pitch, index) => ({
        startTick: index * 480,
        lengthTicks: BAR,
        pitch,
        velocity: 100,
      })),
    },
  });
}

/** ⛔ The masters, exported by the app's own command into the folder Settings names: each read back. */
async function masters(win) {
  const report = await invoke(win, 'finalcheck_masters');
  if (report === null || report === undefined) throw new Error('the masters asked for a folder');
  return report.masters.map((each) => ({
    id: each.id,
    bytes: statSync(each.file).size,
    sha: createHash('sha256').update(readFileSync(each.file)).digest('hex'),
    lufs: each.integratedLufs,
  }));
}
const sameFiles = (a, b) =>
  a.length === b.length &&
  a.every(
    (each, at) => each.id === b[at].id && each.bytes === b[at].bytes && each.sha === b[at].sha,
  );
const told = (files) =>
  files
    .map((each) => `${each.id} ${each.sha.slice(0, 12)} (${each.lufs.toFixed(1)} LUFS)`)
    .join(' · ');

/** Whether the project holds the master's effects off. */
const heldOff = async (win) =>
  (await invoke(win, 'arrangement_state')).arrangement.settings.masterEffectsOff === true;
const operations = async (win) => (await invoke(win, 'project_summary')).operations;
/** The master's Granular knob as the project holds it. */
const granular = async (win) =>
  (await invoke(win, 'mixer_state')).mixer.strips.find((strip) => strip.kind === 'master')?.fx
    ?.granular;

/** What the master strip's key shows. */
const shown = (mix) =>
  mix.evaluate(() => {
    const block = globalThis.document.querySelector('[data-testid="strip-effects"]');
    if (block === null) return null;
    const strip = block.closest('[data-strip]');
    const box = strip.getBoundingClientRect();
    const key = block.querySelector('[data-testid="master-effects-key"]');
    const badge = block.querySelector('[data-testid="master-effects-badge"]');
    return {
      master: strip.dataset.kind === 'master',
      pressed: key.getAttribute('aria-pressed'),
      badge: badge === null ? null : badge.textContent,
      held: strip.dataset.effects ?? null,
      // ⚠ Nothing of the block may hang out of the master strip.
      overflow: [...block.querySelectorAll('button, span')].some((each) => {
        const at = each.getBoundingClientRect();
        return at.width > 0 && (at.left < box.left - 0.5 || at.right > box.right + 0.5);
      }),
      keys: globalThis.document.querySelectorAll('[data-testid="master-effects-key"]').length,
    };
  });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  // ⚠ Nothing plays here (the transport is stopped): the master stays at 0 dB for the renders.
  await addTone(win);
  await invoke(win, 'preferences_write', {
    document: JSON.stringify({ export: { ...EXPORT_DEFAULTS, folder: EXPORTS } }),
  });
  await invoke(win, 'finalcheck_targets', { targets: TICKED });
  await openPanel(win, 'mixer');
  const panel = await poll(
    () => windowOf(win, 'mixer'),
    (each) => each?.visible === true,
    15_000,
  ).catch(() => null);
  const mix = panel?.page ?? win;
  await mix.getByTestId('mixer-rack').waitFor({ state: 'visible', timeout: 15_000 });
  await pause(800);
  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';

  // ── A new project plays its master's effects ───────────────────────────────────────────
  let key = await shown(mix);
  check(
    'the key is on the master strip alone, lit, with no badge',
    key !== null &&
      key.master &&
      key.keys === 1 &&
      key.pressed === 'true' &&
      key.badge === null &&
      key.held === null,
    JSON.stringify(key),
  );
  check('a new project does not hold them off', (await heldOff(win)) === false);
  check('nothing hangs out of the master strip', key?.overflow === false);

  // ── The master's Granular up: an effect to hold ─────────────────────────────────────────
  await invoke(win, 'mixer_set_fx', { track: null, field: 'granular', value: 0.5 });
  const before = await operations(win);
  const playing = await masters(win);
  check(
    'with the effects playing the app exports its masters',
    playing.length === TICKED.length,
    told(playing),
  );

  // ── ⛔ Held off ────────────────────────────────────────────────────────────────────────
  await mix.getByTestId('master-effects-key').click();
  await poll(
    () => heldOff(win),
    (off) => off === true,
    5000,
  );
  key = await shown(mix);
  check(
    '⛔ pressed, the project holds them off, as ONE operation',
    (await heldOff(win)) === true && (await operations(win)) === before + 1,
    `${(await operations(win)) - before} operation(s)`,
  );
  check(
    'the key is unlit, the badge says so in words, and the strip draws its knob at rest',
    key.pressed === 'false' &&
      key.badge === 'Effects off' &&
      key.held === 'off' &&
      key.overflow === false,
    JSON.stringify(key),
  );
  check(
    '⛔ the Granular knob was not moved',
    Math.abs((await granular(win)) - 0.5) < 1e-6,
    String(await granular(win)),
  );
  await mix.getByTestId('strip-effects').scrollIntoViewIfNeeded();
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-held.png`) });
  const held = await masters(win);
  check(
    '⛔ held off, the export is not the export with the effects playing',
    !sameFiles(playing, held),
    told(held),
  );

  // ── One undo ───────────────────────────────────────────────────────────────────────────
  await invoke(win, 'project_undo');
  await poll(
    () => heldOff(win),
    (off) => off === false,
    5000,
  );
  key = await shown(mix);
  check(
    '⛔ one undo brings the effects back, and the key shows it',
    (await heldOff(win)) === false && key.pressed === 'true' && key.badge === null,
  );
  const back = await masters(win);
  check(
    '⛔ back on, the export is the one it was, byte for byte',
    sameFiles(playing, back),
    told(back),
  );

  // ── ⛔ Held off is the master with nothing on it ────────────────────────────────────────
  await invoke(win, 'mixer_set_fx', { track: null, field: 'granular', value: 0 });
  const bare = await masters(win);
  check(
    '⛔ held off was the master with its Granular at rest, byte for byte',
    sameFiles(held, bare),
    told(bare),
  );

  // ── The chain Mix it for me sets, held and brought back ────────────────────────────────
  const landed = await invoke(win, 'finalcheck_mix_it').catch((error) => ({
    error: String(error),
  }));
  check(
    'Mix it for me lands the mix (a limiter on the master)',
    landed?.error === undefined,
    landed?.error ?? '',
  );
  if (landed?.error === undefined) {
    const mastered = await masters(win);
    await mix.getByTestId('master-effects-key').click();
    await poll(
      () => heldOff(win),
      (off) => off === true,
      5000,
    );
    const unmastered = await masters(win);
    check(
      '⛔ held off, the export does not carry the master’s chain',
      !sameFiles(mastered, unmastered),
      told(unmastered),
    );
    await mix.getByTestId('master-effects-key').click();
    await poll(
      () => heldOff(win),
      (off) => off === false,
      5000,
    );
    const again = await masters(win);
    check(
      '⛔ back on, the mastered export, byte for byte: every device as it was',
      sameFiles(mastered, again),
      told(again),
    );
    // ⛔ Held off, then Mix it for me again: the landing brings the effects back.
    await mix.getByTestId('master-effects-key').click();
    await poll(
      () => heldOff(win),
      (off) => off === true,
      5000,
    );
    await invoke(win, 'finalcheck_mix_it');
    check(
      '⛔ Mix it for me pressed while they are held off brings them back',
      (await heldOff(win)) === false,
    );
  }

  // ── The other theme ────────────────────────────────────────────────────────────────────
  await mix.getByTestId('master-effects-key').click();
  await poll(
    () => heldOff(win),
    (off) => off === true,
    5000,
  );
  await setTheme(win, other);
  await pause(900);
  await mix.getByTestId('strip-effects').scrollIntoViewIfNeeded();
  await mix.screenshot({ path: join(OUT, `${TAG}-${other}-held.png`) });
  key = await shown(mix);
  check(
    `in the ${other} theme the held key draws the same`,
    key.pressed === 'false' && key.badge === 'Effects off' && key.overflow === false,
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? '\nall green' : `\n${red} red`);
process.exit(red === 0 ? 0 : 1);
