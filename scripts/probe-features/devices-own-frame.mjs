// A feature probe (TASK-679C, its last step; the owner, 2026-11-16: *"now can you have the rest
// of my stock plugins look that good?"*): on the release app, a stock device that drew a face of
// its own before the look is drawn in the look's frame, and keeps what it had.
//
// One device of each family of older faces (Wavelyne Tape, Plate, Gate, Pitch Delay, Echo
// Reverb, Shaper) and one that draws its own picture (Wavelyne Compressor):
//
// - its face is IN its panel (the panel's body), inside the look's frame, in its family;
// - the look's display is over it: the device's own picture, asked of the engine; a face that
//   draws its own picture gets no second one;
// - its controls are cells of the look's grid: named above, a knob's value in its window,
//   under the test ids its face has always had;
// - a main knob turned on the face reaches the device (the backend's own panel says so);
// - and no plain picture of the old panel is left in it.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, addTrack, cardShown, panelOpened } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'own-frame');
const PROFILE = join(OUT, 'profile');
const PORT = 9384;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-own-frame.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** The plain panel's own pictures (`DeviceFace.tsx`): none is left in a framed panel. */
const PLAIN_PICTURES = [
  'face-transfer-curve',
  'face-dynamics',
  'face-scope',
  'face-spectrum',
  'face-field',
];

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  const track = await addTrack(win, 'audio', 'Voice');

  // ⚠ `knob`: a main control of the face, by the test id the face has always given it.
  const devices = [
    { type: 'tape', family: 'colour', pictured: true, knob: 'tape-param-input', id: 'input' },
    { type: 'plate', family: 'space', pictured: true, knob: 'param-decay', id: 'decay' },
    {
      type: 'gate',
      family: 'dynamics',
      pictured: true,
      knob: 'gate-param-threshold',
      id: 'threshold',
    },
    {
      type: 'pitch_delay',
      family: 'time',
      pictured: true,
      knob: 'pitch_delay-param-feedback',
      id: 'feedback',
    },
    {
      type: 'echo_reverb',
      family: 'space',
      pictured: true,
      knob: 'param-feedback',
      id: 'feedback',
    },
    { type: 'shaper', family: null, pictured: true, knob: null, id: null },
    {
      type: 'compressor',
      family: 'dynamics',
      pictured: false,
      knob: 'compressor-threshold',
      id: 'threshold',
    },
  ];

  for (const each of devices) {
    const card = await addDevice(win, track, each.type);
    const page = await cardShown(win, track, card.id);
    check(`${each.type}: its card is on the rack`, page !== null);
    if (page === null) continue;
    check(`${each.type}: its panel opens`, await panelOpened(page, card.id, each.type));
    const panel = page.getByTestId(`device-panel-${each.type}`);
    const frame = panel.getByTestId(`look-frame-${each.type}`);
    check(
      `${each.type}: its panel’s body is the look’s frame`,
      await shows(frame, 'visible', 15_000),
    );
    if (each.family !== null) {
      check(
        `${each.type}: …in its family`,
        (await frame.getAttribute('data-family')) === each.family,
        String(await frame.getAttribute('data-family')),
      );
    }
    // ⛔ Its own face is inside the frame, not under the panel.
    const faces = frame.locator(`[data-testid^="face-${each.type}"], [data-testid^="face-"]`);
    check(
      `${each.type}: its own face is inside the frame`,
      (await faces.count()) > 0 && (await shows(faces.first(), 'visible', 15_000)),
      `${String(await faces.count())} face root(s) in the frame`,
    );

    // ── The look's display, over it ──
    const picture = frame.getByTestId(`${each.type}-picture`);
    if (each.pictured) {
      check(`${each.type}: the look’s display is over it`, await shows(picture, 'visible', 15_000));
      const drawn = await poll(
        () => picture.locator('path').count(),
        (count) => count > 0,
        15_000,
      );
      check(`${each.type}: …drawn from the engine’s answer, not waiting`, drawn > 0);
    } else {
      check(
        `${each.type}: draws its own picture, and is given no second one`,
        (await picture.count()) === 0,
      );
    }
    const plain = [];
    for (const testId of PLAIN_PICTURES) {
      if ((await panel.getByTestId(testId).count()) > 0) plain.push(testId);
    }
    check(
      `${each.type}: no picture of the plain panel is left in it`,
      plain.length === 0,
      plain.join(', '),
    );

    // ── Its controls are cells of the look's grid ──
    const cells = frame.locator('.wavelyne-look-cell');
    const count = await cells.count();
    check(`${each.type}: its controls are cells of the look’s grid`, count > 3, String(count));
    const unnamed = await cells.evaluateAll(
      (all) =>
        all.filter(
          (cell) =>
            cell.getAttribute('data-bare') !== 'true' &&
            (cell.querySelector('.wavelyne-look-name')?.textContent ?? '').trim() === '',
        ).length,
    );
    check(`${each.type}: …each named above its control`, unnamed === 0, `${String(unnamed)} bare`);
    const windows = await frame
      .locator('.wavelyne-look-cell[data-kind="knob"] .wavelyne-knob-readout')
      .count();
    const knobs = await frame.locator('.wavelyne-look-cell[data-kind="knob"]').count();
    check(
      `${each.type}: …each knob’s value in its window`,
      knobs === 0 || windows === knobs,
      `${String(windows)} of ${String(knobs)}`,
    );

    // ── A main knob turned on the face reaches the device ──
    if (each.knob !== null) {
      const valueOf = async () => {
        const view = await invoke(win, 'device_panel', { track, device: card.id });
        return view.params.find((param) => param.id === each.id)?.value;
      };
      const before = await valueOf();
      const control = frame.getByTestId(each.knob);
      check(
        `${each.type}: its ${each.id} knob is where it always was (${each.knob})`,
        await shows(control, 'visible', 10_000),
      );
      await control.focus().catch(() => {});
      for (let press = 0; press < 6; press += 1) await page.keyboard.press('ArrowUp');
      const after = await poll(valueOf, (value) => value !== before, 10_000);
      check(
        `${each.type}: …turned, the device’s own ${each.id} moves`,
        after !== before,
        `${String(before)} → ${String(after)}`,
      );
    }
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
