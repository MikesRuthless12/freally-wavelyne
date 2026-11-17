// A feature probe (TASK-991 and TASK-992, the owner, 2026-11-16: *"now can you have the rest of
// my stock plugins look that good? and can you create the face and UI cards of all of them"*;
// *"make all my plugins look that good for the ui card and the main ui"*): on the release app, no
// stock device draws the plain control grid. One device of each family that has no face of its
// own is put on a rack and its panel opened:
//
// - the panel's body is the look face (its head, its picture, its main row, its detail), in
//   the device's family, and the plain grid is not drawn under it;
// - every control the device has is on the face: each one is found by its own id, behind the
//   detail's tabs and unit pickers where the face keeps it there;
// - a main-row knob turned reaches the device (the engine's own value moves);
// - a note device, which draws no picture, still wears the face (narrower, no empty screen);
// - and a device with a face of its own keeps it.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, addTrack, cardShown, panelOpened } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, setTheme, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'no-plain-grid',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9382;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-no-plain-grid.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/**
 * ⛔ Every control of `ids` found on the face `page` shows, walking the detail: each tab of the
 * rail (where there is one), each kind and each unit of a run. Answers the ids never found.
 */
async function missingControls(page, type, ids) {
  const wanted = new Set(ids);
  const sweep = async () => {
    for (const id of [...wanted]) {
      // ⚠ A synced time's sync is on its dial as the link toggle (`param-<time>-sync`) while
      // the time is free, and as its division (`param-<sync>`) once it is synced.
      const found =
        (await page.getByTestId(`param-${id}`).count()) > 0 ||
        (await page.locator(`[data-testid^="param-"][data-testid$="-${id}"]`).count()) > 0;
      if (found) wanted.delete(id);
    }
  };
  const units = async () => {
    const pickers = page.locator(`[data-testid^="${type}-"][data-testid$="-units"]`);
    for (let at = 0; at < (await pickers.count()); at += 1) {
      const picker = pickers.nth(at);
      const kinds = picker.locator(
        `[data-testid$="-kind"] [role="radio"], [data-testid$="-kind"] button`,
      );
      const kindCount = Math.max(1, await kinds.count());
      for (let kind = 0; kind < kindCount; kind += 1) {
        if ((await kinds.count()) > 0)
          await kinds
            .nth(kind)
            .click({ timeout: 5_000 })
            .catch(() => {});
        const count = Number((await picker.getAttribute('data-count')) ?? '1');
        const unit = picker.locator('[data-testid$="-unit"]');
        for (let number = 1; number <= count; number += 1) {
          // ⚠ A row of caps (eight units or fewer) or a dropdown (more): both take the number.
          const cap = unit.locator(`[role="radio"]`).nth(number - 1);
          if ((await cap.count()) > 0) await cap.click({ timeout: 5_000 }).catch(() => {});
          else
            await unit
              .locator('select')
              .selectOption(String(number))
              .catch(() => {});
          await sweep();
        }
      }
    }
  };
  await sweep();
  const tabs = page.locator(`[data-testid="${type}-tabs"] [role="tab"]`);
  const tabCount = await tabs.count();
  if (tabCount === 0) await units();
  for (let tab = 0; tab < tabCount; tab += 1) {
    await tabs
      .nth(tab)
      .click({ timeout: 5_000 })
      .catch(() => {});
    await sweep();
    await units();
  }
  return [...wanted];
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
  const audio = await addTrack(win, 'audio', 'Voice');
  const midi = await addTrack(win, 'midi', 'Keys');

  // ⚠ One device of each family that draws no face of its own, small and large.
  const devices = [
    { type: 'section_compressor', track: audio, family: 'dynamics', pictured: true },
    { type: 'drive', track: audio, family: 'colour', pictured: true },
    { type: 'spring', track: audio, family: 'space', pictured: true },
    { type: 'tape_echo', track: audio, family: 'time', pictured: true },
    { type: 'doubler', track: audio, family: 'motion', pictured: true },
    { type: 'utility', track: audio, family: 'utility', pictured: true },
    { type: 'program_eq', track: audio, family: 'tone', pictured: true },
    { type: 'drums', track: midi, family: 'instrument', pictured: true },
    // ⛔ TASK-679L: a note device draws what it does to a played phrase: pictured, as all are.
    { type: 'arpeggiator', track: midi, family: 'note', pictured: true, at: 0 },
  ];

  for (const each of devices) {
    const card = await addDevice(win, each.track, each.type, each.at);
    const page = await cardShown(win, each.track, card.id);
    check(`${each.type}: its card is on the rack`, page !== null);
    if (page === null) continue;
    check(`${each.type}: its panel opens`, await panelOpened(page, card.id, each.type));
    const face = page.getByTestId(`face-${each.type}`);
    check(`${each.type}: the panel’s body is the look face`, await shows(face, 'visible', 15_000));
    check(
      `${each.type}: …in its family`,
      (await face.getAttribute('data-family')) === each.family,
      String(await face.getAttribute('data-family')),
    );
    const panel = page.getByTestId(`device-panel-${each.type}`);
    check(
      `${each.type}: ⛔ the plain grid is not drawn`,
      (await panel.locator('.wavelyne-device-grid').count()) === 0,
    );
    const picture = page.getByTestId(`${each.type}-picture`);
    if (each.pictured) {
      check(
        `${each.type}: its picture is drawn, from the engine`,
        (await shows(picture, 'visible', 15_000)) &&
          (await poll(
            () => picture.locator('path, rect').count(),
            (count) => count > 0,
            20_000,
          )) > 0,
      );
    } else {
      check(
        `${each.type}: a device with no picture keeps no empty screen`,
        (await picture.count()) === 0 && (await face.getAttribute('data-pictured')) === 'false',
      );
    }

    // ── Every control the device has is on its face ───────────────────────────────────────
    const view = await invoke(win, 'device_panel', { track: each.track, device: card.id });
    const ids = (view?.params ?? []).map((param) => param.id);
    check(`${each.type}: the engine lists its controls`, ids.length > 0, String(ids.length));
    const missing = await missingControls(page, each.type, ids);
    check(
      `${each.type}: ⛔ every one of its ${String(ids.length)} controls is on the face`,
      missing.length === 0,
      missing.slice(0, 8).join(', '),
    );

    // ── A main-row knob turned reaches the device ─────────────────────────────────────────
    const main = page.getByTestId(`${each.type}-main`);
    // ⚠ A knob, never the link toggle a synced time carries beside its name (`…-sync`).
    const knob = main
      .locator('[data-testid^="param-"]:not([data-testid$="-sync"]):not([data-testid$="-now"])')
      .first();
    if ((await knob.count()) === 0) {
      check(`${each.type}: its main row carries a knob`, false);
    } else {
      const id = ((await knob.getAttribute('data-testid')) ?? '').replace(/^param-/, '');
      const valueOf = async () =>
        (await invoke(win, 'device_panel', { track: each.track, device: card.id }))?.params.find(
          (param) => param.id === id,
        )?.value;
      const before = await valueOf();
      await knob.focus();
      for (let press = 0; press < 6; press += 1) await page.keyboard.press('ArrowUp');
      let after = await poll(valueOf, (value) => value !== before, 5_000);
      if (after === before) {
        // ⚠ At its top already: down moves it.
        for (let press = 0; press < 6; press += 1) await page.keyboard.press('ArrowDown');
        after = await poll(valueOf, (value) => value !== before, 5_000);
      }
      check(
        `${each.type}: a main knob turned (${id}) reaches the device`,
        after !== undefined && after !== before,
        `${String(before)} → ${String(after)}`,
      );
    }
    await page.screenshot({ path: join(OUT, `${each.type}-dark.png`) }).catch(() => {});
  }

  // ── Both themes of one face ─────────────────────────────────────────────────────────────
  await setTheme(win, 'light').catch(() => {});
  {
    const last = devices.find((each) => each.type === 'drive');
    const rack = await invoke(win, 'device_rack', { track: last.track });
    const card = rack.cards.find((each) => each.typeId === 'drive');
    const page = card === undefined ? null : await cardShown(win, last.track, card.id);
    if (page !== null && (await panelOpened(page, card.id, 'drive'))) {
      await page.screenshot({ path: join(OUT, 'drive-light.png') }).catch(() => {});
      check(
        'the face is drawn in the light theme too',
        await shows(page.getByTestId('face-drive')),
      );
    } else {
      check('the face is drawn in the light theme too', false);
    }
  }
  await setTheme(win, 'dark').catch(() => {});

  // ── A device with a face of its own keeps it ────────────────────────────────────────────
  {
    const card = await addDevice(win, audio, 'limiter');
    const page = await cardShown(win, audio, card.id);
    const opened = page !== null && (await panelOpened(page, card.id, 'limiter'));
    check('a device with a face of its own opens', opened);
    if (opened) {
      const panel = page.getByTestId('device-panel-limiter');
      // ⚠ Its own face, in the look's frame since TASK-679C (the own-frame probe holds the
      // frame): never the look's generated face in its place, never the plain grid.
      check(
        '…and keeps that face, in the look’s frame, and no plain grid under it',
        (await shows(panel.getByTestId('face-limiter'), 'visible', 10_000)) &&
          (await panel.locator('.wavelyne-device-grid').count()) === 0,
      );
    }
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
