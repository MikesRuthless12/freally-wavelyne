// A feature probe (TASK-679C, the owner's note on the look's samples: *the preset mark isn't
// saved with the project*): on the release app, a factory preset put on Wavelyne Reverb through
// its card's own menu is the PROJECT's record. That the rack the backend answers names it; that
// it is one operation; that a knob turned on the card marks it edited, on the card and in the
// backend's answer; that one undo takes the edit back and a second takes the preset and its name.
//
// ⚠ A project saved and opened again is held by the Rust test
// (`a_factory_preset_is_worn_in_the_project_and_says_when_it_was_edited`): saving and opening ask
// the producer for a file in a native dialog, which no probe may answer.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  pause,
  poll,
  selectTrack,
  shows,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'preset-worn');
const PROFILE = join(OUT, 'profile');
const PORT = 9379;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-preset-worn.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

const operations = async (win) => (await invoke(win, 'project_summary')).operations;
/** The device's card as the BACKEND answers it now: the project's own record. */
async function cardOf(win, track, device) {
  const rack = await invoke(win, 'device_rack', { track });
  return rack.cards.find((card) => card.id === device) ?? null;
}

/** An audio track with an Wavelyne Reverb on it. Answers `{ track, device }`. */
async function reverbTrack(win) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'audio', name: 'Worn' });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'audio' && each.name === 'Worn')
    .at(-1);
  if (made === undefined) throw new Error('no track was made');
  const before = new Set(
    (await invoke(win, 'device_rack', { track: made.id })).cards.map((card) => card.id),
  );
  await invoke(win, 'device_add', { track: made.id, uid: 'reverb', at: before.size });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track: made.id }),
    (view) => view.cards.some((card) => !before.has(card.id)),
    30_000,
  );
  const card = rack.cards.find((each) => !before.has(each.id));
  if (card === undefined) throw new Error('the reverb did not land');
  return { track: made.id, device: card.id };
}

/** Wherever the Editor is: its own window, or docked in the main one. */
async function editorPage(win) {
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
    const page = await poll(find, (each) => each !== null, press === 0 ? 25_000 : 12_000);
    if (page !== null) return page;
  }
  return null;
}

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  const { track, device } = await reverbTrack(win);
  await selectTrack(win, track).catch(() => false);
  const page = await editorPage(win);
  const tab = page?.getByTestId('editor-tab-rack') ?? null;
  if (tab !== null && (await shows(tab, 'visible', 10_000))) {
    await tab.click({ timeout: 10_000 }).catch(() => {});
  }
  const cardThere =
    page !== null && (await shows(page.getByTestId(`device-card-${device}`), 'visible', 15_000));
  check('the reverb’s card is on the rack', cardThere);
  if (!cardThere) throw new Error('no card to press');

  const library = await invoke(win, 'factory_presets', { library: 'reverb' });
  check('the reverb has a factory library', library.length > 3, `${library.length} presets`);
  const said = page.getByTestId(`device-preset-said-${device}`);

  // ── A new device wears nothing ─────────────────────────────────────────────────────────
  let card = await cardOf(win, track, device);
  check('a new device wears no preset', card.presetName === null && card.presetEdited !== true);
  check('…and its card says none', (await said.count()) === 0);
  const before = await operations(win);

  // ── Put on through the card's own menu ──────────────────────────────────────────────────
  await page.getByTestId(`device-presets-${device}`).click({ timeout: 10_000 });
  const option = page.getByTestId(`device-presets-${device}-option-3`);
  await option.waitFor({ state: 'visible', timeout: 10_000 });
  await option.click({ timeout: 10_000 });
  card = await poll(
    () => cardOf(win, track, device),
    (now) => now?.presetName !== null,
    10_000,
  );
  const name = library.find((entry) => entry.index === 3)?.name;
  check('the project names the preset put on', card?.presetName === name, `${card?.presetName}`);
  check('…unchanged', card?.presetEdited !== true);
  check(
    '…as one operation',
    (await operations(win)) === before + 1,
    `${before} → ${await operations(win)}`,
  );
  const shown = await poll(
    () => said.textContent().catch(() => null),
    (text) => text === name,
    10_000,
  );
  check('the card says it under its name', shown === name, String(shown));
  check('…not edited', (await said.getAttribute('data-edited')) === 'false');

  // ── A knob turned on the card: edited, on the card and in the project ───────────────────
  const knob = page.getByTestId(`device-knob-${device}-mix`);
  await knob.focus();
  await page.keyboard.press('ArrowUp');
  const edited = await poll(
    () => said.getAttribute('data-edited').catch(() => null),
    (value) => value === 'true',
    10_000,
  );
  check('a knob turned on the card marks its preset edited', edited === 'true', String(edited));
  card = await cardOf(win, track, device);
  check(
    '…and the project says so: the same name, edited',
    card?.presetName === name && card?.presetEdited === true,
    JSON.stringify({ name: card?.presetName, edited: card?.presetEdited }),
  );

  // ── Undo takes the edit back, then the preset and its name ──────────────────────────────
  await pause(700);
  await invoke(win, 'project_undo');
  card = await cardOf(win, track, device);
  check(
    'one undo takes the knob back: the preset is unchanged again',
    card?.presetName === name && card?.presetEdited !== true,
    JSON.stringify({ name: card?.presetName, edited: card?.presetEdited }),
  );
  await invoke(win, 'project_undo');
  card = await cardOf(win, track, device);
  check(
    'a second undo takes the preset and its name together',
    card?.presetName === null && card?.presetEdited !== true,
    JSON.stringify({ name: card?.presetName, edited: card?.presetEdited }),
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
