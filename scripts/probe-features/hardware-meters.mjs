// A feature probe (TASK-679K; the owner, 2026-11-16: *"can you ensure that all my meters and
// anything else that can use blender to look and feel "ULTRA-REALISTIC" can do so within these
// apps, across the entire fleet?"*): on the release app, every meter is a ladder of the fleet
// set's rendered LEDs, and the level it shows is still the engine's.
//
// - the set's meter layers are shipped (each `--hw-art-meter_*` token loads its WebP);
// - the mixer's meter: each of its 24 LEDs wears the set's tile, dark at rest, lit (the `on`
//   tile, green to yellow to red by its band) while a track plays, and dark again after;
// - the look's ladder beside a display: its cells are the set's LEDs, lit while the device plays;
// - an older face's bar meter (Wavelyne Tape's level in): a strip of the set's LEDs across,
//   lit to the level's share, its figure beside it;
// - the kit's lamp (the transport's state): the set's rendered lamp, dark stopped, lit playing.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, cardShown, panelOpened } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'hardware-meters',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9387;
const TAG = process.argv[2] ?? 'run';

const BAR = 3840;
const PHRASE = Array.from({ length: 32 }, (_, at) => [at * 480, 420, 48 + (at % 5) * 3, 120]);
const LAYERS = [
  'meter_bezel',
  'meter_glass',
  'meter_cell_off_green',
  'meter_cell_on_red',
  'meter_cell_on_green_across',
  'lamp_off',
  'lamp_on',
  'lamp_warn',
  'lamp_stop',
];

/** Which of the set's lamp tiles the transport's state lamp wears (`off`, `on`…), or what it wears. */
const transportLamp = (win) =>
  win.evaluate(() => {
    const lamp = globalThis.document.querySelector(
      '[data-testid="transport-state"] .wavelyne-kit-led',
    );
    if (lamp === null) return null;
    const image = globalThis.getComputedStyle(lamp, '::before').backgroundImage;
    return /lamp_(off|on|warn|stop)\.webp/.exec(image)?.[1] ?? image;
  });

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'hardware-meters.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

async function playingTrack(win, name, type) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks.filter((each) => each.name === name).at(-1);
  if (made === undefined) throw new Error(`no ${name} track was made`);
  await addDevice(win, made.id, 'factory.grandpiano');
  const card = type === null ? null : await addDevice(win, made.id, type);
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: 4 * BAR, source: null },
  });
  const { arrangement } = await invoke(win, 'arrangement_state');
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: [made.id],
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks, 8 * BAR),
  });
  const clip = clips.find((each) => each.startTick === 0);
  if (clip === undefined) throw new Error(`no pattern landed on ${name}`);
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'addNotes',
      source: clip.sourceId,
      notes: PHRASE.map(([startTick, lengthTicks, pitch, velocity]) => ({
        startTick,
        lengthTicks,
        pitch,
        velocity,
      })),
    },
  });
  return { track: made.id, card };
}

const play = async (win) => {
  await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
  await invoke(win, 'transport_play').catch(() => null);
};
const stop = (win) => invoke(win, 'transport_stop').catch(() => {});

/**
 * The mixer's LEDs, read off every window the app has (the mixer may be a window of its own): how
 * many, how many wear the set's tile, how many are lit.
 */
const mixerLeds = async (win) => {
  const out = { count: 0, tiled: 0, on: 0 };
  for (const page of win.context().pages()) {
    const read = await page
      .evaluate(() => {
        const leds = [...globalThis.document.querySelectorAll('.wavelyne-meter-led')];
        const art = leds.map((led) => globalThis.getComputedStyle(led).backgroundImage);
        return {
          count: leds.length,
          tiled: art.filter((image) => /meter_cell_(on|off)_(green|yellow|red)\.webp/.test(image))
            .length,
          on: art.filter((image) => /meter_cell_on_/.test(image)).length,
        };
      })
      .catch(() => null);
    if (read === null) continue;
    out.count += read.count;
    out.tiled += read.tiled;
    out.on += read.on;
  }
  return out;
};

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);

  // ── The set's meter layers are shipped and load ──────────────────────────────────────────
  const loaded = await win.evaluate(async (layers) => {
    const style = globalThis.getComputedStyle(globalThis.document.documentElement);
    const out = {};
    for (const layer of layers) {
      const value = style.getPropertyValue(`--hw-art-${layer}`).trim();
      const url = /url\(["']?([^"')]+)["']?\)/.exec(value)?.[1] ?? null;
      out[layer] = url === null ? 0 : (await fetch(url)).status;
    }
    return out;
  }, LAYERS);
  check(
    "the set's meter layers are shipped, each token's file loading",
    Object.values(loaded).every((status) => status === 200),
    JSON.stringify(loaded),
  );

  // ── The mixer's meter ─────────────────────────────────────────────────────────────────────
  await playingTrack(win, 'Metered', null);
  await win
    .getByTestId('panel-button-mixer')
    .click({ timeout: 10_000 })
    .catch(() => {});
  const rest = await poll(
    () => mixerLeds(win),
    (read) => read.count > 0,
    20_000,
  );
  check(
    "the mixer's meters: every LED wears the set's rendered tile",
    rest.count > 0 && rest.tiled === rest.count,
    `${String(rest.tiled)} of ${String(rest.count)}`,
  );
  check('…dark at rest (the dark tile on each)', rest.on === 0, `${String(rest.on)} lit`);
  await play(win);
  const playing = await poll(
    () => mixerLeds(win),
    (read) => read.on > 0,
    20_000,
  );
  check('…lit while a track plays (the lit tile)', playing.on > 0, `${String(playing.on)} lit`);
  await stop(win);
  const after = await poll(
    () => mixerLeds(win),
    (read) => read.on === 0,
    20_000,
  );
  check('…and dark again when it stops', after.on === 0, `${String(after.on)} lit`);

  // ── The kit's lamp: the set's rendered one (TASK-679K, after the meter) ───────────────────
  const unlit = await poll(
    () => transportLamp(win),
    (tile) => tile !== null,
    10_000,
  );
  check(
    "the transport's state lamp wears the set's tile: dark, stopped",
    unlit === 'off',
    String(unlit),
  );
  await play(win);
  const lit = await poll(
    () => transportLamp(win),
    (tile) => tile === 'on',
    10_000,
  );
  check('…lit while it plays', lit === 'on', String(lit));
  await stop(win);

  // ── The look's ladder, and an older face's bar meter ─────────────────────────────────────
  {
    const type = 'tape';
    const { track, card } = await playingTrack(win, 'Taped', type);
    const page = await cardShown(win, track, card.id);
    const open = page !== null && (await panelOpened(page, card.id, type));
    check(`${type}: its face opens`, open);
    if (open) {
      await play(win);
      const ladder = await poll(
        () =>
          page.evaluate((id) => {
            const meter = globalThis.document.querySelector(
              `[data-testid="device-panel-${id}"] [data-testid="look-meter"]`,
            );
            if (meter === null) return null;
            const cells = [...meter.querySelectorAll('image')];
            return {
              cells: cells.length,
              tiled: cells.filter((cell) => /meter_cell_/.test(cell.getAttribute('href') ?? ''))
                .length,
              lit: Number(meter.getAttribute('data-lit')),
            };
          }, type),
        (read) => read !== null && read.lit > 0,
        20_000,
      );
      check(
        `${type}: the ladder beside its display is the set's LEDs, lit while it plays`,
        ladder !== null && ladder.cells > 0 && ladder.tiled === ladder.cells && ladder.lit > 0,
        JSON.stringify(ladder),
      );
      const strip = await poll(
        () =>
          page.evaluate(() => {
            const led = globalThis.document.querySelector('[data-testid="tape-in-fill"]');
            const figure = globalThis.document.querySelector('[data-testid="tape-in-value"]');
            if (led === null) return null;
            return {
              across: led.getAttribute('data-across'),
              lit: Number(led.getAttribute('data-lit')),
              runs: led.querySelectorAll('.wavelyne-led-run').length,
              figure: figure?.textContent ?? null,
            };
          }),
        (read) => read !== null && read.lit > 0,
        20_000,
      );
      check(
        `${type}: its level in is a strip of the set's LEDs across, lit, its figure beside it`,
        strip !== null &&
          strip.across === 'true' &&
          strip.runs > 0 &&
          strip.lit > 0 &&
          /dB/.test(strip.figure ?? ''),
        JSON.stringify(strip),
      );
      await stop(win);
    }
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
