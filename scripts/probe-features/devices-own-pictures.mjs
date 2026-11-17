// A feature probe (TASK-679I; the owner, 2026-11-16: *"ensure you finish every single stock
// plugin with the kit that you made and ensure that they all look phenomenal"*): on the release
// app, the pictures a stock device's own face draws are in the display's pen, as the look's are.
//
// Six older faces, each playing a phrase (the Compressor, the EQ, the Limiter, Resonance, the
// Shaper and the Wavetable):
//
// - its pictures' windows are the display's glass (a lit edge, the 10 px corner the look's screens
//   have) and every shape it draws from a measurement is filled with the display's inks (a fill
//   that names a gradient, never a flat colour);
// - its lit line glows in the dark theme and does not in the light (an LCD's);
// - no picture of it is drawn as a flat block.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, cardShown, panelOpened } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, setTheme } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'own-pictures');
const PROFILE = join(OUT, 'profile');
const PORT = 9386;
const TAG = process.argv[2] ?? 'run';

const BAR = 3840;
const PHRASE = Array.from({ length: 32 }, (_, at) => [at * 480, 420, 48 + (at % 5) * 3, 110]);

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-own-pictures.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** A MIDI track playing a phrase through `type` (a piano before it, unless it is an instrument). */
async function playingTrack(win, name, type, instrument) {
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name });
  const made = seam.arrangement.tracks.filter((each) => each.name === name).at(-1);
  if (made === undefined) throw new Error(`no ${name} track was made`);
  if (!instrument) await addDevice(win, made.id, 'factory.grandpiano');
  const card = await addDevice(win, made.id, type);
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
 * ⚠ Whether a `filter` lights nothing: no drop-shadow, or every drop-shadow's colour fully
 * transparent, however the engine writes it (`transparent`, `rgba(…, 0)`, or WebView2's
 * `color(srgb r g b / 0)` for a `color-mix` with none of the colour in it).
 */
const unlit = (filter) => {
  if (filter === null || filter === undefined || !filter.includes('drop-shadow')) return true;
  const colours = filter.match(/(rgba?\([^)]*\)|color\([^)]*\)|transparent)/g) ?? [];
  return (
    colours.length > 0 &&
    colours.every(
      (colour) =>
        colour === 'transparent' ||
        /,\s*0(\.0+)?\)$/.test(colour) ||
        /\/\s*0(\.0+)?\)$/.test(colour),
    )
  );
};

/**
 * ⚠ The theme reached `page` too: the faces are in the Editor's own window, which takes a theme
 * the main window was given a moment later (found by the release pass of 2026-11-17: a face read
 * at once still wore the dark theme's glow).
 */
const themed = (page, theme) =>
  page
    .waitForFunction(
      (wanted) => globalThis.document.documentElement.getAttribute('data-theme') === wanted,
      theme,
      { timeout: 10_000 },
    )
    .catch(() => {});

/** What `face`'s pictures are drawn with, read off the page. */
const penOf = (page, face, windows, line) =>
  page.evaluate(
    ({ face: id, windows: windowSelector, line: lineSelector }) => {
      const root = globalThis.document.querySelector(`[data-testid="${id}"]`);
      if (root === null) return null;
      const shown = [...root.querySelectorAll(windowSelector)];
      const fills = [...root.querySelectorAll('.wavelyne-look-band-fill')].map((el) =>
        el.getAttribute('fill'),
      );
      const lit = root.querySelector(lineSelector);
      return {
        windows: shown.length,
        corners: shown.map((el) => globalThis.getComputedStyle(el).borderTopLeftRadius),
        fills: fills.length,
        inked: fills.every((fill) => /^url\(#/.test(fill ?? '')),
        glow: lit === null ? null : globalThis.getComputedStyle(lit).filter,
      };
    },
    { face, windows, line },
  );

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  const faces = [
    {
      type: 'compressor',
      face: 'face-compressor',
      windows: '.wavelyne-flag-window',
      line: '.wavelyne-flag-curve',
    },
    {
      type: 'eq',
      face: 'face-eq',
      windows: '.wavelyne-flag-window',
      line: '.wavelyne-flag-curve',
    },
    {
      type: 'limiter',
      face: 'face-limiter',
      windows: '.wavelyne-flag-window',
      line: '.wavelyne-flag-wave-out',
    },
    {
      type: 'resonance',
      face: 'face-resonance',
      windows: '.wavelyne-flag-window',
      line: '.wavelyne-flag-spectrum-out',
    },
    {
      type: 'shaper',
      face: 'face-shaper',
      windows: '.wavelyne-shaper-graph',
      line: '.wavelyne-shaper-trace',
    },
    {
      type: 'wavetable',
      face: 'face-wavetable',
      // ⚠ Its Motion page's pictures: each envelope's and LFO's own window and lit line.
      windows: '.wavelyne-wt-line',
      line: '.wavelyne-wt-line-path',
      instrument: true,
      // ⚠ Its measured shapes (the envelopes and LFOs) are on its Motion page; its table's
      // ridges are opaque, each hiding the ones behind it, by design.
      section: 'wt-sections-motion',
    },
  ];
  for (const each of faces) {
    const { track, card } = await playingTrack(
      win,
      `Pen ${each.type}`,
      each.type,
      each.instrument === true,
    );
    const page = await cardShown(win, track, card.id);
    const open = page !== null && (await panelOpened(page, card.id, each.type));
    check(`${each.type}: its face opens`, open);
    if (!open) continue;
    if (each.section !== undefined) {
      await page
        .getByTestId(each.section)
        .click({ timeout: 10_000 })
        .catch(() => {});
    }
    for (const theme of ['dark', 'light']) {
      await setTheme(win, theme);
      await themed(page, theme);
      await play(win);
      const pen = await poll(
        () => penOf(page, each.face, each.windows, each.line),
        (read) => read !== null && read.windows > 0 && read.fills > 0,
        20_000,
      );
      check(
        `${each.type} (${theme}): its pictures stand in the display's glass`,
        pen !== null && pen.windows > 0 && pen.corners.every((corner) => corner === '10px'),
        JSON.stringify(pen?.corners ?? null),
      );
      check(
        `${each.type} (${theme}): …and every shape it measures is filled with the display's inks`,
        pen !== null && pen.fills > 0 && pen.inked,
        `${String(pen?.fills ?? 0)} fills`,
      );
      const glows =
        pen?.glow !== null && pen?.glow !== undefined && pen.glow.includes('drop-shadow');
      const dark = theme === 'dark';
      check(
        `${each.type} (${theme}): its lit line ${dark ? 'glows' : 'does not glow'}`,
        dark ? glows : unlit(pen?.glow),
        String(pen?.glow ?? null),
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
