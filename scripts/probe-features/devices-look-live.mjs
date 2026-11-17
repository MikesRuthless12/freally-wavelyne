// A feature probe (TASK-679C, the look's faces live): on the release app, a stock device that
// wears the look draws what it is doing NOW while a phrase plays through it, on the look's own
// display and under it, and nothing of it at rest.
//
// - a dynamics device (Wavelyne Section Compressor): at rest its measured level curve alone;
//   playing, the level coming out on the display's meter, the sound now as a dot on its curve,
//   and under it its reduction over the last seconds with the reduction now as a figure;
// - a stereo device (Wavelyne Width): playing, its goniometer and its correlation as a figure;
// - a device that declares a curve (Wavelyne Channel Strip): playing, the spectrum of what
//   is sounding behind its curve;
// - a device that declares a transfer (Wavelyne Drive): playing, the sound now on it;
// - and stopped again, each picture's live half is gone or dark within the engine's own time.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, cardShown, panelOpened } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'look-live');
const PROFILE = join(OUT, 'profile');
const PORT = 9383;
const TAG = process.argv[2] ?? 'run';

/** One bar, in ticks (960 a quarter note). */
const BAR = 3840;
/** A phrase of eighth notes over four bars: sound for as long as the probe reads. */
const PHRASE = Array.from({ length: 32 }, (_, at) => [at * 480, 420, 48 + (at % 5) * 3, 110]);

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-look-live.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** How many cells of the look's meter are lit in `type`'s panel, or `null` with no meter. */
const meterLit = async (page, type) => {
  const lit = await page
    .locator(`[data-testid="device-panel-${type}"] [data-testid="look-meter"]`)
    .first()
    .getAttribute('data-lit', { timeout: 2_000 })
    .catch(() => null);
  return lit === null ? null : Number(lit);
};

/** Whether `testId` is on the page. */
const drawn = async (page, testId) => (await page.getByTestId(testId).count()) > 0;

/** A MIDI track with a piano, the phrase on it, and `type` after the piano. */
async function playingTrack(win, name, type) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks.filter((each) => each.name === name).at(-1);
  if (made === undefined) throw new Error(`no ${name} track was made`);
  await addDevice(win, made.id, 'factory.grandpiano');
  const card = await addDevice(win, made.id, type);
  await invoke(win, 'arrangement_edit', {
    edit: {
      do: 'placePattern',
      track: made.id,
      startTick: 0,
      lengthTicks: 4 * BAR,
      source: null,
    },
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

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);

  /**
   * `type`'s look face opened on a track that plays through it. Answers its page, or `null`
   * (said as a failed check).
   */
  const faceOf = async (name, type) => {
    const { track, card } = await playingTrack(win, name, type);
    const page = await cardShown(win, track, card.id);
    const open = page !== null && (await panelOpened(page, card.id, type));
    check(`${type}: its look face opens on the rack`, open);
    if (!open) return null;
    check(
      `${type}: …with the look's display in it`,
      await shows(page.getByTestId(`${type}-picture`), 'visible', 15_000),
    );
    return page;
  };

  // ── A dynamics device: the sound now on its curve, its reduction under it ───────────────
  {
    const type = 'section_compressor';
    const page = await faceOf('Squeezed', type);
    if (page !== null) {
      check(
        `${type}: at rest its meter is dark and nothing of a sound is drawn`,
        (await meterLit(page, type)) === 0 &&
          !(await drawn(page, `${type}-picture-now`)) &&
          !(await drawn(page, `${type}-reduction-trace`)),
        `meter ${String(await meterLit(page, type))}`,
      );
      await play(win);
      const lit = await poll(
        () => meterLit(page, type),
        (cells) => cells !== null && cells > 0,
        20_000,
      );
      check(`${type}: playing, the level coming out lights its meter`, lit !== null && lit > 0);
      check(
        `${type}: …the sound now rides its level curve`,
        await poll(
          () => drawn(page, `${type}-picture-now`),
          (there) => there,
          10_000,
        ),
      );
      check(
        `${type}: …and its reduction over the last seconds is drawn under it`,
        await poll(
          () => drawn(page, `${type}-reduction-trace`),
          (there) => there,
          10_000,
        ),
      );
      const figure = await poll(
        () =>
          page
            .getByTestId(`${type}-reduction-now`)
            .textContent({ timeout: 2_000 })
            .catch(() => null),
        (text) => text !== null && /^[−+]?\d+\.\d dB$/.test(text),
        10_000,
      );
      check(`${type}: …with the reduction now as a figure`, figure !== null, String(figure));
      await stop(win);
      const dark = await poll(
        () => meterLit(page, type),
        (cells) => cells === 0,
        20_000,
      );
      check(`${type}: stopped, its meter goes dark`, dark === 0, String(dark));
    }
  }

  // ── A stereo device: its goniometer and its correlation ─────────────────────────────────
  {
    const type = 'width';
    const page = await faceOf('Wide', type);
    if (page !== null) {
      check(`${type}: at rest no stereo field is drawn`, !(await drawn(page, `${type}-field`)));
      await play(win);
      check(
        `${type}: playing, its goniometer is drawn`,
        await poll(
          () => drawn(page, `${type}-field-points`),
          (there) => there,
          20_000,
        ),
      );
      const figure = await poll(
        () =>
          page
            .getByTestId(`${type}-field-correlation`)
            .textContent({ timeout: 2_000 })
            .catch(() => null),
        (text) => text !== null && /^[−+]?\d\.\d\d$/.test(text),
        10_000,
      );
      check(`${type}: …and its correlation is a figure`, figure !== null, String(figure));
      await stop(win);
    }
  }

  // ── A curve: what is sounding behind it. A transfer: the sound now on it ────────────────
  for (const each of [
    { type: 'channel_strip', name: 'Strip', live: 'channel_strip-picture-spectrum-out' },
    { type: 'drive', name: 'Driven', live: 'drive-picture-now' },
  ]) {
    const page = await faceOf(each.name, each.type);
    if (page === null) continue;
    check(`${each.type}: at rest nothing of a sound is drawn`, !(await drawn(page, each.live)));
    await play(win);
    check(
      `${each.type}: playing, ${each.live} is drawn`,
      await poll(
        () => drawn(page, each.live),
        (there) => there,
        20_000,
      ),
    );
    const lit = await poll(
      () => meterLit(page, each.type),
      (cells) => cells !== null && cells > 0,
      10_000,
    );
    check(`${each.type}: …and its meter is lit`, lit !== null && lit > 0, String(lit));
    await stop(win);
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
