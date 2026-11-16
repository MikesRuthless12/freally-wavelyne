// A feature probe (TASK-868): the release app's headphone correction, through the real key and
// its dialog. That nothing is fetched until the producer allows it; that allowed, the picked
// model's curve really is fetched (one GET to the open AutoEq project, on a scratch profile);
// that the key, the badge, the phase and the permission each reach the real backend; that none
// of it is a project operation; that the setting is the machine's own file and comes back
// after a restart. Both themes.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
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
const MODEL = 'Sony MDR-7506';
/** Where the masters are exported: Settings ▸ Export's folder, so no dialog is asked. */
const EXPORTS = join(OUT, 'exports');
const BAR = 960 * 4;
/** Two destinations whose masters carry no dither: the same mix is then the same bytes. */
const TICKED = ['spotify', 'apple-music'];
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
  // A tune to export, the export folder as Settings stores it, and two destinations ticked.
  await addTone(win);
  await invoke(win, 'preferences_write', {
    document: JSON.stringify({ export: { ...EXPORT_DEFAULTS, folder: EXPORTS } }),
  });
  await invoke(win, 'finalcheck_destinations', { ids: TICKED });
  let mix = await mixerOf(win);
  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';
  const before = await operations(win);

  // ── Nothing chosen: off, and it says so ────────────────────────────────────────────────
  let now = await state(win);
  let key = await shown(mix);
  check(
    'a machine that never chose: off, no curve, downloads not allowed',
    now.on === false && now.hasCurve === false && now.downloads === false && now.name === null,
    JSON.stringify(now),
  );
  check(
    'the key is on the master strip alone, off, and names nothing yet',
    key !== null && key.master && key.others === 1 && key.pressed === 'false' && key.badge === null,
    `${key?.keyName} · "${key?.name}"`,
  );
  check('nothing hangs out of the master strip', key?.overflow === false);
  check('no setting file exists until something is chosen', stored('headphones.json') === null);
  const models = await invoke(win, 'headphones_models');
  check(
    'the list is names: every published model, the owner’s pair among them',
    models.length > 400 && models.includes(MODEL),
    `${models.length} names`,
  );
  await mix.getByTestId('strip-headphones').scrollIntoViewIfNeeded();
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-off.png`) });

  // ── The key, pressed with nothing chosen, opens the dialog ─────────────────────────────
  await mix.getByTestId('headphones-key').click();
  const dialog = mix.getByTestId('headphones-dialog');
  await dialog.waitFor({ state: 'visible', timeout: 5000 });
  await poll(
    () => mix.getByTestId('headphones-models').getByRole('option').count(),
    (count) => count === models.length,
    5000,
  );
  check(
    'pressed with nothing chosen, it opens the dialog with every model',
    (await mix.getByTestId('headphones-models').getByRole('option').count()) === models.length,
  );
  await mix.getByTestId('headphones-search').fill('mdr 7506');
  await pause(300);
  const found = await mix.getByTestId('headphones-models').getByRole('option').allTextContents();
  check(
    'the search finds a model by its words',
    found.length >= 1 && found.includes(MODEL),
    found.join(' | '),
  );

  // ── ⛔ The pick, before it is allowed: the question, and nothing fetched ────────────────
  await mix
    .getByTestId('headphones-models')
    .getByRole('option', { name: MODEL, exact: true })
    .click();
  await mix.getByTestId('headphones-use').click();
  await mix.getByTestId('headphones-consent').waitFor({ state: 'visible', timeout: 10_000 });
  now = await state(win);
  const consent = await mix.getByTestId('headphones-consent').textContent();
  check(
    '⛔ before it is allowed: the question is put, and there is still no curve',
    now.hasCurve === false && now.downloads === false && stored('headphones.json') === null,
    JSON.stringify({ hasCurve: now.hasCurve, downloads: now.downloads }),
  );
  check(
    'the question says what is fetched, from where, and that nothing about the producer is sent',
    /AutoEq/.test(consent) && /GitHub/.test(consent) && /nothing about you/i.test(consent),
  );
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-asked.png`) });

  // ── ⛔ Allowed: the real fetch ─────────────────────────────────────────────────────────
  await mix.getByTestId('headphones-allow').click();
  now = await poll(
    () => state(win),
    (each) => each.hasCurve === true,
    30_000,
  );
  check(
    '⛔ allowed: the model’s curve is fetched and played',
    now.hasCurve === true &&
      now.on === true &&
      now.name === MODEL &&
      now.bands >= 5 &&
      now.fromFile === false,
    `${now.name} · ${now.bands} bands · on ${now.on}`,
  );
  const file = stored('headphones.json');
  const prefs = stored('preferences.json');
  check(
    'the setting is the machine’s own file, with the curve in it',
    file !== null &&
      file.on === true &&
      file.name === MODEL &&
      Array.isArray(file.curve?.bands) &&
      file.curve.bands.length === now.bands,
    file === null
      ? 'no file'
      : `${file.curve?.bands?.length} bands, preamp ${file.curve?.preampDb} dB`,
  );
  check(
    'the permission is in the stored preferences, where the fetch reads it',
    prefs?.headphoneDownloads === true,
  );
  await pause(400);
  await mix.screenshot({ path: join(OUT, `${TAG}-${first}-picked.png`) });
  await mix.getByTestId('headphones-close').click();
  await dialog.waitFor({ state: 'detached', timeout: 5000 });
  key = await shown(mix);
  check(
    'the key is lit, names the model, and the badge says it is on what is heard only',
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

  // ── The phase, and the permission taken back ───────────────────────────────────────────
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
  await mix.getByTestId('headphones-downloads').click();
  now = await poll(
    () => state(win),
    (each) => each.downloads === false,
    5000,
  );
  check(
    'the permission unticked is off in the stored preferences',
    now.downloads === false && stored('preferences.json')?.headphoneDownloads === false,
  );
  // ⛔ Another model now: the question again, and the playing curve untouched.
  const another = models.find((name) => name !== MODEL && name.startsWith('AKG K371')) ?? models[0];
  await mix.getByTestId('headphones-search').fill(another);
  await pause(300);
  await mix
    .getByTestId('headphones-models')
    .getByRole('option', { name: another, exact: true })
    .click();
  await mix.getByTestId('headphones-use').click();
  await mix.getByTestId('headphones-consent').waitFor({ state: 'visible', timeout: 10_000 });
  now = await state(win);
  check(
    '⛔ with the permission taken back, another model is not fetched: the question again, the playing curve kept',
    now.name === MODEL && now.downloads === false && stored('headphones.json')?.name === MODEL,
    `still ${now.name}`,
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
    '⛔ after a restart the machine still has its headphones: on, the same model, the same curve',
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
