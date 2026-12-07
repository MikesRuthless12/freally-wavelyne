// A feature probe (TASK-868): the release app's headphone correction, through the real key and
// its dialog. ⛔ A curve file of the producer's own, only (the owner's choice of 2026-12-05 night;
// Sonarworks US 10,021,484 B2): the dialog offers no model and asks nothing of the network. The
// system's file picker can't be driven, so the curve is the one a producer's earlier load left
// in the machine's own file (written to the scratch profile before launch). That the key, the
// badge and the phase each reach the real backend; that none
// of it is a project operation; that the setting is the machine's own file and comes back
// after a restart. Both themes.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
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

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'headphones');
const PROFILE = join(OUT, 'profile');
const STORE = join(PROFILE, 'Roaming', 'Freally Wavelyne');
const PORT = 9374;
const TAG = process.argv[2] ?? 'run';
/** The name a curve file of the producer's own is kept under: its file's stem. */
const MODEL = 'probe-curve';
/** Where the masters are exported: Settings ▸ Export's folder, so no dialog is asked. */
const EXPORTS = join(OUT, 'exports');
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
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'mixer-headphone-correction.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
// ⛔ The curve a producer's own file left (a made-up curve, never a real model's numbers), off.
mkdirSync(STORE, { recursive: true });
writeFileSync(
  join(STORE, 'headphones.json'),
  JSON.stringify({
    on: false,
    linearPhase: false,
    name: MODEL,
    fromFile: true,
    worstDb: 0.2,
    curve: {
      preampDb: -6.5,
      bands: [
        { shape: 'lowShelf', hz: 110, gainDb: 6.5, q: 0.7 },
        { shape: 'bell', hz: 52, gainDb: -6, q: 0.6 },
        { shape: 'bell', hz: 2800, gainDb: -2.4, q: 5 },
        { shape: 'bell', hz: 5400, gainDb: 3, q: 3 },
        { shape: 'highShelf', hz: 10_000, gainDb: 3.5, q: 0.7 },
      ],
    },
  }),
);
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** A stored document of the scratch profile, parsed; `null` when it is not there. */
const stored = (name) => {
  const path = join(STORE, name);
  if (!existsSync(path)) return null;
  try {
    return JSON.parse(readFileSync(path, 'utf8'));
  } catch {
    return null;
  }
};

async function launch() {
  const app = await driveShippedApp(PORT, {
    exe: shippedExe(),
    profile: PROFILE,
    readySelector: null,
  });
  const browser = app.page.context().browser();
  const win = await pageOf(browser, 'main');
  return { app, browser, win };
}

/** The mixer's page: its own window where its key opens one. */
async function mixerOf(win) {
  await openPanel(win, 'mixer');
  const panel = await poll(
    () => windowOf(win, 'mixer'),
    (each) => each?.visible === true,
    15_000,
  ).catch(() => null);
  const mix = panel?.page ?? win;
  await mix.getByTestId('mixer-rack').waitFor({ state: 'visible', timeout: 15_000 });
  await pause(800);
  return mix;
}

/** What the master strip's key shows. */
const shown = (mix) =>
  mix.evaluate(() => {
    const block = globalThis.document.querySelector('[data-testid="strip-headphones"]');
    if (block === null) return null;
    const strip = block.closest('[data-strip]');
    const box = strip.getBoundingClientRect();
    const key = block.querySelector('[data-testid="headphones-key"]');
    const badge = block.querySelector('[data-testid="headphones-badge"]');
    return {
      master: strip.dataset.kind === 'master',
      pressed: key.getAttribute('aria-pressed'),
      keyName: key.getAttribute('aria-label') ?? key.getAttribute('title'),
      name: block.querySelector('[data-testid="headphones-choose"]').textContent,
      badge: badge === null ? null : badge.textContent,
      // ⚠ Nothing of the block may hang out of the master strip.
      overflow: [...block.querySelectorAll('button, span')].some((each) => {
        const at = each.getBoundingClientRect();
        return at.width > 0 && (at.left < box.left - 0.5 || at.right > box.right + 0.5);
      }),
      others: globalThis.document.querySelectorAll('[data-testid="strip-headphones"]').length,
    };
  });

const state = (win) => invoke(win, 'headphones_state');
const operations = async (win) => (await invoke(win, 'project_summary')).operations;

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

/** ⛔ The masters, exported by the app's own command into the folder Settings names: each file read back. */
async function masters(win) {
  const report = await invoke(win, 'finalcheck_masters');
  if (report === null || report === undefined) throw new Error('the masters asked for a folder');
  return report.masters.map((each) => ({
    id: each.id,
    file: each.file,
    bytes: statSync(each.file).size,
    sha: createHash('sha256').update(readFileSync(each.file)).digest('hex'),
    lufs: each.integratedLufs,
    peak: each.samplePeakDbfs,
  }));
}
const sameFiles = (a, b) =>
  a.length === b.length &&
  a.every(
    (each, at) => each.id === b[at].id && each.bytes === b[at].bytes && each.sha === b[at].sha,
  );
const told = (files) =>
  files
    .map(
      (each) =>
        `${each.id} ${each.bytes} bytes ${each.sha.slice(0, 12)} (${each.lufs.toFixed(1)} LUFS)`,
    )
    .join(' · ');

let { app, browser, win } = await launch();
try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  // A tune to export, the export folder as Settings stores it, and two masters set.
  await addTone(win);
  await invoke(win, 'preferences_write', {
    document: JSON.stringify({ export: { ...EXPORT_DEFAULTS, folder: EXPORTS } }),
  });
  await invoke(win, 'finalcheck_targets', { targets: TICKED });
  let mix = await mixerOf(win);
  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';
  const before = await operations(win);

  // ── A curve of the producer's own, off: the key says so ───────────────────────────────
  let now = await state(win);
  let key = await shown(mix);
  check(
    'the machine’s own curve file is read: a curve, off, named by its file',
    now.on === false &&
      now.hasCurve === true &&
      now.fromFile === true &&
      now.name === MODEL &&
      now.bands === 5,
    JSON.stringify(now),
  );
  check('⛔ the view carries no download permission', !('downloads' in now), JSON.stringify(now));
  check(
    'the key is on the master strip alone, off',
    key !== null && key.master && key.others === 1 && key.pressed === 'false' && key.badge === null,
    `${key?.keyName} · "${key?.name}"`,
  );
  check('nothing hangs out of the master strip', key?.overflow === false);
  const file = stored('headphones.json');
  await mix.getByTestId('strip-headphones').scrollIntoViewIfNeeded();
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-off.png`) });

  // ── ⛔ The dialog: a curve file of your own, no model, no download ─────────────────────
  await mix.getByTestId('headphones-choose').click();
  const dialog = mix.getByTestId('headphones-dialog');
  await dialog.waitFor({ state: 'visible', timeout: 5000 });
  const text = await dialog.textContent();
  check(
    '⛔ the dialog offers no model, no search and no download, and says Wavelyne downloads nothing',
    (await mix.getByTestId('headphones-search').count()) === 0 &&
      (await mix.getByRole('listbox').count()) === 0 &&
      (await mix.getByTestId('headphones-downloads').count()) === 0 &&
      /downloads nothing/i.test(text ?? '') &&
      !/AutoEq/.test(text ?? ''),
  );
  check(
    'a curve file of your own can be loaded',
    await mix.getByTestId('headphones-file').isEnabled(),
  );
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-dialog.png`) });
  await mix.getByTestId('headphones-close').click();
  await dialog.waitFor({ state: 'detached', timeout: 5000 });

  // ── With a curve, the key turns it on ────────────────────────────────────────────────
  await mix.getByTestId('headphones-key').click();
  now = await poll(
    () => state(win),
    (each) => each.on === true,
    5000,
  );
  key = await shown(mix);
  check(
    'the key is lit, names the curve, and the badge says it is on what is heard only',
    key.pressed === 'true' &&
      key.name === MODEL &&
      key.badge === 'Monitoring only' &&
      key.overflow === false,
    `"${key.name}" · badge "${key.badge}"`,
  );
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-on.png`) });

  // ── The key is the switch ──────────────────────────────────────────────────────────────
  await mix.getByTestId('headphones-key').click();
  now = await poll(
    () => state(win),
    (each) => each.on === false,
    5000,
  );
  key = await shown(mix);
  check(
    'pressed with a curve, it switches the correction off: no dialog, no badge',
    now.on === false &&
      key.pressed === 'false' &&
      key.badge === null &&
      (await dialog.count()) === 0,
  );
  await mix.getByTestId('headphones-key').click();
  now = await poll(
    () => state(win),
    (each) => each.on === true,
    5000,
  );
  check('and on again', now.on === true && (await shown(mix)).pressed === 'true');

  // ── The phase ─────────────────────────────────────────────────────────────────────────
  await mix.getByTestId('headphones-choose').click();
  await dialog.waitFor({ state: 'visible', timeout: 5000 });
  await mix.getByTestId('headphones-phase-linear').click();
  now = await poll(
    () => state(win),
    (each) => each.linearPhase === true,
    5000,
  );
  check('linear phase reaches the backend', now.linearPhase === true);
  await mix.getByTestId('headphones-phase-zero').click();
  now = await poll(
    () => state(win),
    (each) => each.linearPhase === false,
    5000,
  );
  check('and zero latency again', now.linearPhase === false);
  check(
    '⛔ nothing asked the network, and no permission was ever written',
    stored('preferences.json')?.headphoneDownloads === undefined,
  );
  await mix.getByTestId('headphones-close').click();

  // ── None of it is the project's ────────────────────────────────────────────────────────
  check(
    '⛔ none of it was a project operation',
    (await operations(win)) === before,
    `${(await operations(win)) - before} operation(s)`,
  );

  // ── ⛔ An export is the same file, key on or off ───────────────────────────────────────
  // The master back to 0 dB for the renders (nothing plays: the transport is stopped).
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: 0 });
  now = await state(win);
  const lit = await masters(win);
  check(
    'with the key lit, the app exports its masters, and they are music, not silence',
    now.on === true &&
      now.hasCurve === true &&
      lit.length === TICKED.length &&
      lit.every((each) => Number.isFinite(each.lufs) && each.lufs > -40 && each.bytes > 100_000),
    `${told(lit)}; the curve playing has a preamp of ${file.curve.preampDb} dB, so a corrected export could not be these bytes`,
  );
  await mix.getByTestId('headphones-key').click();
  now = await poll(
    () => state(win),
    (each) => each.on === false,
    5000,
  );
  const dark = await masters(win);
  check(
    '⛔ the same export with the key off is the same file, byte for byte',
    now.on === false && sameFiles(lit, dark),
    told(dark),
  );
  await mix.getByTestId('headphones-key').click();
  now = await poll(
    () => state(win),
    (each) => each.on === true,
    5000,
  );
  const again = await masters(win);
  check(
    'and with the key lit again: the same bytes a third time',
    now.on === true && sameFiles(lit, again),
    told(again),
  );
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });

  // ── The other theme ────────────────────────────────────────────────────────────────────
  await setTheme(win, other);
  await pause(900);
  await mix.getByTestId('strip-headphones').scrollIntoViewIfNeeded();
  await mix.screenshot({ path: join(OUT, `${TAG}-${other}-on.png`) });
  await mix.getByTestId('headphones-choose').click();
  await dialog.waitFor({ state: 'visible', timeout: 5000 });
  await pause(400);
  await mix.screenshot({ path: join(OUT, `${TAG}-${other}-dialog.png`) });
  await mix.getByTestId('headphones-close').click();
  check(`in the ${other} theme the key draws the same`, (await shown(mix)).overflow === false);

  // ── ⛔ It comes back after a restart ───────────────────────────────────────────────────
  await browser.close().catch(() => {});
  app.kill();
  await poll(
    async () => wavelyneIsRunning(),
    (running) => running === false,
    20_000,
  );
  await pause(1500);
  ({ app, browser, win } = await launch());
  await pause(3000);
  now = await poll(
    () => state(win).catch(() => null),
    (each) => each !== null && each !== undefined,
    30_000,
  );
  check(
    '⛔ after a restart the machine still has its headphones: on, the same curve',
    now?.on === true &&
      now?.name === MODEL &&
      now?.hasCurve === true &&
      now?.bands === file.curve.bands.length,
    JSON.stringify({ on: now?.on, name: now?.name, bands: now?.bands }),
  );
  mix = await mixerOf(win);
  key = await shown(mix);
  check(
    'and the key shows it at once',
    key?.pressed === 'true' && key?.name === MODEL && key?.badge !== null,
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? '\nall green' : `\n${red} red`);
process.exit(red === 0 ? 0 : 1);
