// A feature probe (TASK-654, row 51 of the M12–M14 run): Hold to freeze on the release app's
// Wavelyne Reverb and Wavelyne Echo Reverb, through the real cap. That a hold is PLAYED and
// never written: held, the engine holds the device's Freeze (asking it to hold again changes
// nothing); the project has no new operation, its Freeze still reads off, and the cap is lit; let
// go, the engine has let go and still nothing was written. And that the latched Freeze IS an
// edit (one operation), under which the hold waits.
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
  openPanelCard,
  pause,
  poll,
  selectTrack,
  shows,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'hold-freeze');
const PROFILE = join(OUT, 'profile');
const PORT = 9378;
const TAG = process.argv[2] ?? 'run';

/** The two devices with a hold, and the cap each face draws. */
const DEVICES = [
  { type: 'reverb', name: 'Wavelyne Reverb', cap: 'reverb-hold-freeze' },
  { type: 'echo_reverb', name: 'Wavelyne Echo Reverb', cap: 'echo-reverb-hold-freeze' },
];

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-hold-freeze.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

const operations = async (win) => (await invoke(win, 'project_summary')).operations;
/** The device's Freeze as the PROJECT holds it (the panel reads the project). */
async function storedFreeze(win, track, device) {
  const panel = await invoke(win, 'device_panel', { track, device });
  return panel.params.find((param) => param.id === 'freeze')?.value ?? null;
}
/** ⛔ Asking the engine to hold what it holds, or let go of what it has let go, changes nothing. */
const holdAgain = (win, track, device, held) =>
  invoke(win, 'device_hold', { track, device, control: 'freeze', held });

/** A track with `type` on it. Answers `{ track, device }`. */
async function trackWith(win, type, name) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'audio', name });
  const made = seam.arrangement.tracks
    .filter((each) => each.kind === 'audio' && each.name === name)
    .at(-1);
  if (made === undefined) throw new Error(`no ${name} track was made`);
  const before = new Set(
    (await invoke(win, 'device_rack', { track: made.id })).cards.map((card) => card.id),
  );
  await invoke(win, 'device_add', { track: made.id, uid: type, at: before.size });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track: made.id }),
    (view) => view.cards.some((card) => !before.has(card.id)),
    30_000,
  );
  const card = rack.cards.find((each) => !before.has(each.id));
  if (card === undefined) throw new Error(`${type} did not land on ${name}`);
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

/** ⛔ The page drawing `device`'s face: the Editor's rack on `track`, the device's panel open. */
async function faceOf(win, track, device) {
  await selectTrack(win, track).catch(() => false);
  const page = await editorPage(win);
  if (page === null) return null;
  const tab = page.getByTestId('editor-tab-rack');
  if (await shows(tab, 'visible', 10_000)) await tab.click({ timeout: 10_000 }).catch(() => {});
  if (!(await shows(page.getByTestId(`device-card-${device}`), 'visible', 15_000))) return null;
  const openNow = async () => {
    const order = await page.evaluate(() =>
      [
        ...globalThis.document.querySelectorAll(
          '[data-testid="device-rack"] [data-testid^="device-card-"], [data-testid="device-rack"] [data-testid^="device-panel-"]',
        ),
      ].map((element) => element.getAttribute('data-testid')),
    );
    return openPanelCard(order) === device;
  };
  if (!(await openNow())) {
    await page
      .getByTestId(`device-open-${device}`)
      .click({ timeout: 10_000 })
      .catch(() => {});
    await poll(openNow, (yes) => yes, 10_000);
  }
  return page;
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
  for (const { type, name, cap } of DEVICES) {
    const { track, device } = await trackWith(win, type, name);
    const page = await faceOf(win, track, device);
    const hold = page?.getByTestId(cap) ?? null;
    const there = hold !== null && (await shows(hold, 'visible', 15_000));
    check(`${name}: its face draws the hold`, there);
    if (!there) continue;
    await hold.scrollIntoViewIfNeeded().catch(() => {});
    const box = await hold.boundingBox();
    const before = await operations(win);
    check(`${name}: Freeze is off in a new device`, (await storedFreeze(win, track, device)) === 0);
    check(`${name}: the cap is not lit`, (await hold.getAttribute('aria-pressed')) === 'false');

    // ── Held: played, never written ──────────────────────────────────────────────────────
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    const lit = await poll(
      () => hold.getAttribute('aria-pressed'),
      (pressed) => pressed === 'true',
      5000,
    );
    check(`${name}: held, the cap is lit`, lit === 'true', String(lit));
    await pause(400);
    check(
      `${name}: held, the engine holds the Freeze (holding again changes nothing)`,
      (await holdAgain(win, track, device, true)) === false,
    );
    check(
      `${name}: held, the project has no new operation`,
      (await operations(win)) === before,
      `${before} → ${await operations(win)}`,
    );
    check(
      `${name}: held, the project's Freeze still reads off`,
      (await storedFreeze(win, track, device)) === 0,
    );

    // ── Let go ───────────────────────────────────────────────────────────────────────────
    await page.mouse.up();
    const dark = await poll(
      () => hold.getAttribute('aria-pressed'),
      (pressed) => pressed === 'false',
      5000,
    );
    check(`${name}: let go, the cap is not lit`, dark === 'false', String(dark));
    await pause(300);
    check(
      `${name}: let go, the engine has let go (letting go again changes nothing)`,
      (await holdAgain(win, track, device, false)) === false,
    );
    check(
      `${name}: a whole hold wrote nothing: no undo step`,
      (await operations(win)) === before,
      `${before} → ${await operations(win)}`,
    );

    // ── The keyboard holds too ───────────────────────────────────────────────────────────
    await hold.focus();
    await page.keyboard.down('Space');
    const keyed = await poll(
      () => hold.getAttribute('aria-pressed'),
      (pressed) => pressed === 'true',
      5000,
    );
    await page.keyboard.up('Space');
    const let_go = await poll(
      () => hold.getAttribute('aria-pressed'),
      (pressed) => pressed === 'false',
      5000,
    );
    check(
      `${name}: Space held lights the cap, let go it goes out, and nothing is written`,
      keyed === 'true' && let_go === 'false' && (await operations(win)) === before,
    );

    // ── The latch is the edit, and the hold waits under it ──────────────────────────────
    await page.getByTestId('param-freeze').click({ timeout: 10_000 });
    const latched = await poll(
      () => storedFreeze(win, track, device),
      (value) => value === 1,
      5000,
    );
    check(`${name}: the latched Freeze is written`, latched === 1, String(latched));
    check(
      `${name}: …as one operation`,
      (await operations(win)) === before + 1,
      `${before} → ${await operations(win)}`,
    );
    check(`${name}: latched, the hold waits`, await hold.isDisabled());
    await page.getByTestId('param-freeze').click({ timeout: 10_000 });
    await poll(
      () => storedFreeze(win, track, device),
      (value) => value === 0,
      5000,
    );
  }

  // ── The door holds a switch, and nothing else ───────────────────────────────────────────
  const { track, device } = await trackWith(win, 'reverb', 'Refusals');
  const refused = async (control) =>
    invoke(win, 'device_hold', { track, device, control, held: true }).then(
      () => null,
      (error) => String(error?.message ?? error),
    );
  check('a knob cannot be held', /switch/.test((await refused('mix')) ?? ''), await refused('mix'));
  check('a control the device has not cannot be held', (await refused('no_such')) !== null);
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
