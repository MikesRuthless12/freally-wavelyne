#!/usr/bin/env node
// ⛔⛔ **DRIVE THE SHIPPED BINARY AND WRITE DOWN WHAT A TESTER SHOULD SEE.**
//
// ▶ **This project has found six defects that only the shipped application
// could show**, every one of them with a green suite behind it. `ci:local`
// proves the code; this proves the product — it launches
// `target/release/freally-ronin.exe`, drives it over the Chrome DevTools
// Protocol, and writes an annotated walkthrough a person can follow by hand.
//
// ▶ **The red box is the point.** A screenshot with a caption is a screenshot;
// a screenshot with a rectangle around the one control the step is about is an
// instruction. Every figure here is drawn from the element's own bounding box,
// so the box cannot drift from what it is pointing at.
//
// ⚠ **Nothing here is committed.** `Live-To-Do.md` and `private/` are both
// gitignored — this is the owner's checklist, not a document.
//
// Usage: node scripts/live-to-do.mjs

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { chromium } from 'playwright';

import { decodePng, encodePng } from './lib/png.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');

// ⛔⛔ **THE VERSION IS READ, NOT TYPED.**
//
// ▶ **It was spelled out in three places here and bumped in two other files.**
// Worse, the heading this script searches for carried the version too — so a
// bump made the search miss the previous walkthrough, prepend a new one, and
// leave the old section in the document. ⚠ The reader was then given two
// contradictory walkthroughs, the stale one insisting the correct build is
// stale. Found by `/code-review` on the v0.3.0 → v0.4.0 bump.
const VERSION = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).version;
const shots = join(root, 'private', 'live-to-do');

/** ⛔ The port WebView2 is told to listen on. */
const PORT = 9223;

/** How long to wait for the window to answer. */
const READY_MS = 40_000;

/**
 * ⛔ **Draw a red rectangle on a PNG**, in place, four pixels thick.
 *
 * ⚠ **Drawn rather than composited from an overlay**, because an overlay needs
 * an alpha blend and a rectangle needs four runs of memcpy. The box is the
 * brightest red the sRGB gamut has, on purpose: it has to survive being looked
 * at on a phone in a studio.
 */
function box(image, { x, y, width, height }, thickness = 4) {
  const left = Math.max(0, Math.round(x) - thickness);
  const top = Math.max(0, Math.round(y) - thickness);
  const right = Math.min(image.width, Math.round(x + width) + thickness);
  const bottom = Math.min(image.height, Math.round(y + height) + thickness);

  const paint = (px, py) => {
    if (px < 0 || py < 0 || px >= image.width || py >= image.height) return;
    const at = (py * image.width + px) * 4;
    image.data[at] = 255;
    image.data[at + 1] = 32;
    image.data[at + 2] = 32;
    image.data[at + 3] = 255;
  };

  for (let px = left; px < right; px += 1) {
    for (let t = 0; t < thickness; t += 1) {
      paint(px, top + t);
      paint(px, bottom - 1 - t);
    }
  }
  for (let py = top; py < bottom; py += 1) {
    for (let t = 0; t < thickness; t += 1) {
      paint(left + t, py);
      paint(right - 1 - t, py);
    }
  }
}

/** Wait until the debugger answers, or give up loudly. */
async function waitForDebugger() {
  const deadline = Date.now() + READY_MS;
  for (;;) {
    try {
      const response = await fetch(`http://127.0.0.1:${PORT}/json/version`);
      if (response.ok) return;
    } catch {
      // ⚠ Not yet. A connection refused here is the ordinary case for the
      // first second or two, not a failure.
    }
    if (Date.now() > deadline) {
      throw new Error(`the window never opened a debugger on ${PORT} within ${READY_MS} ms`);
    }
    await new Promise((done) => setTimeout(done, 250));
  }
}

/**
 * ⛔ **One figure**: screenshot the window, box `selector`, save it.
 *
 * ⚠ A selector that matches nothing is a **failure**, not a plain screenshot.
 * A walkthrough whose boxes quietly stopped being drawn would be worse than one
 * with no boxes at all, because the reader would trust it.
 */
async function figure(page, name, selector, { optional = false } = {}) {
  const shot = await page.screenshot();
  const image = decodePng(shot);

  if (selector) {
    const target = page.locator(selector).first();
    const found = await target.count();
    if (found === 0) {
      if (!optional) throw new Error(`nothing matched ${selector} for ${name}`);
      console.log(`  ⚠ ${name}: ${selector} matched nothing`);
    } else {
      const bounds = await target.boundingBox();
      if (bounds) {
        // ⛔⛔ **A SCREENSHOT IS IN DEVICE PIXELS AND A BOUNDING BOX IS NOT.**
        //
        // ▶ `page.screenshot()` captures at the display's own scale — 2561 px
        // wide on a 1707 px viewport at 150 % — while `boundingBox()` answers
        // in CSS pixels. Drawing one in the other's coordinates puts the
        // rectangle two thirds of the way towards the thing it is pointing at,
        // which is worse than no rectangle: it points confidently at the wrong
        // control. ⚠ Measured rather than assumed, because a tester on a
        // 100 % display and a tester on a 4K laptop are different numbers.
        // ⚠ `window` here is the PAGE's, not this script's — the arrow is
        // serialised and run inside the application. ESLint cannot see that
        // boundary, so it is named.
        // eslint-disable-next-line no-undef
        const inner = await page.evaluate(() => window.innerWidth);
        const scale = image.width / inner;
        box(
          image,
          {
            x: bounds.x * scale,
            y: bounds.y * scale,
            width: bounds.width * scale,
            height: bounds.height * scale,
          },
          Math.max(3, Math.round(4 * scale)),
        );
      } else if (!optional) {
        throw new Error(`${selector} has no box for ${name}`);
      }
    }
  }

  const file = join(shots, `${name}.png`);
  writeFileSync(file, encodePng(image));
  console.log(`  ✔ ${name}.png`);
  return `private/live-to-do/${name}.png`;
}

async function main() {
  const exe = join(root, 'target', 'release', 'freally-ronin.exe');
  if (!existsSync(exe)) {
    throw new Error(`${exe} does not exist — run \`npm run tauri:build\` first`);
  }
  mkdirSync(shots, { recursive: true });

  console.log(`▶ launching ${exe}`);
  const app = spawn(exe, [], {
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
    stdio: 'ignore',
    detached: false,
  });

  const steps = [];
  try {
    await waitForDebugger();
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.waitForEvent('page'));
    await page.waitForLoadState('domcontentloaded');
    // ⚠ The splash has its own time; the transport is the first thing that is
    // definitely the application.
    await page.waitForSelector('[data-testid="transport-play"]', {
      timeout: READY_MS,
    });

    steps.push({
      title: 'The window opens',
      figure: await figure(page, '01-window', '[data-testid="app-identity"]'),
      look: `The title bar reads **Freally Ronin v${VERSION}**. If it says any other version, the build is stale.`,
    });

    steps.push({
      title: 'The transport is stopped',
      figure: await figure(page, '02-transport', '[data-testid="transport-state"]'),
      look: 'The status region reads **Stopped** and **No track is armed**.',
    });

    await page.click('[data-testid="transport-play"]');
    await page.waitForTimeout(1200);
    steps.push({
      title: 'Press play',
      figure: await figure(page, '03-playing', '[data-testid="transport-play"]'),
      look: 'It reads **Playing**, and the position counter is moving. The playhead crosses the ruler.',
    });

    await page.click('[data-testid="transport-stop"]');
    await page.waitForTimeout(400);
    steps.push({
      title: 'Press stop twice',
      figure: await figure(page, '04-stopped', '[data-testid="transport-stop"]'),
      look: 'The first stop halts it where it is; the second returns to **1.1 • 0:00.0**.',
    });

    steps.push({
      title: 'The status bar',
      figure: await figure(page, '05-status-bar', '[data-testid="status-bar"]'),
      look: 'The right end names your output device, the sample rate and **0 dropouts**. A rising dropout count is the number to report.',
    });

    // ⛔⛔ **THE DEFECT THAT SHIPPED SIX TIMES.** Typing a stock device's name
    // into the browser filter is the one gesture that proves the roster is
    // reachable, and it is the gesture no test performed until this one.
    const filter = page.locator('[data-testid="plugins-filter"]').first();
    if ((await filter.count()) > 0) {
      await filter.fill('vise');
      await page.waitForTimeout(400);
    }
    steps.push({
      title: 'The File Explorer finds Ronin’s own devices',
      figure: await figure(page, '06-explorer', '[data-testid="plugins-filter"]', {
        optional: true,
      }),
      look: '⛔ The list under the boxed filter must show **Vise · Ronin · Add**. If it is empty, the sixty-nine stock devices are unreachable again — that is the defect this build fixed, and it has shipped six times. ⚠ **You will also see a `Set aside` list of old `os error 2` failures.** Those are remembered from the scan cache written before this build; they clear the first time you press **Rescan** (the next step). They are history, not a live failure.',
    });

    if ((await filter.count()) > 0) {
      await filter.fill('');
      await page.waitForTimeout(300);
    }
    steps.push({
      title: 'The whole roster is there',
      figure: await figure(page, '06b-roster', '[data-testid="plugins-filter"]', {
        optional: true,
      }),
      look: 'Scroll the list. **Sixty-nine** devices say `Ronin`, and six more appear greyed with no controls — `Quarry`, `Herald`, `Bevel`, `Outpost`, `Ember` and `Salvage`. Each has a written reason in the changelog.',
    });

    // ⛔ The owner's own bug: the rescan that could not find the sandbox.
    //
    // ⚠ **By test id, and it must be found.** This was `getByText('Rescan')`,
    // which matched nothing — so the click never happened, the wait never
    // mattered, and the figure below came out **byte-identical to the roster
    // shot above it**: the walkthrough showed a picture of the previous step
    // and called it the rescan. ⛔ A capture that silently skips its own
    // subject is the same defect this whole document exists to catch, so it
    // now throws rather than shrugging.
    const rescan = page.locator('[data-testid="plugins-rescan"]').first();
    if ((await rescan.count()) === 0) {
      throw new Error(
        'plugins-rescan is not on the page — the File Explorer panel is not ' +
          'showing, and figure 06c would have been a copy of 06b.',
      );
    }
    await rescan.click();
    // ⚠ **Wait for the scan to finish, not for a guessed number of seconds.**
    // `plugins-progress` is present only while one is running; a fixed
    // `waitForTimeout` photographed whatever the machine happened to be doing.
    await page
      .locator('[data-testid="plugins-progress"]')
      .waitFor({ state: 'detached', timeout: 120_000 })
      .catch(() => {});
    await page.waitForTimeout(600);
    steps.push({
      title: 'Rescan for plugins',
      // ⚠ **The button, not the filter** — the reader is being told what to
      // press, and the box should be around the thing they press.
      figure: await figure(page, '06c-rescan', '[data-testid="plugins-rescan"]', {
        optional: true,
      }),
      look: '⛔⛔ **THE ONE TO WATCH.** Before this build the scan stopped with *"plugin not found: …ronin-hostproc.exe: The system cannot find the file specified. (os error 2)"* for every plugin you own, because the sandbox binary was never built into the release and never packaged into an installer. It should now find your VST3 and CLAP plugins. **If any red error text appears, copy it.**',
    });

    steps.push({
      title: 'The mixer',
      figure: await figure(page, '07-mixer', '[data-testid="mixer-rack"]', {
        optional: true,
      }),
      look: 'One strip a track and a master. Drag a fader: the number under it moves with your hand.',
    });

    steps.push({
      title: 'The arrangement toolbar',
      figure: await figure(page, '08-toolbar', '[data-testid="arrangement-metre"]'),
      look: '⛔ **The boxed control is the time signature.** Its label must read **Metre** — one word. If a whole sentence is drawn there, the label and its hint are transposed again.',
    });

    await page.hover('[data-testid="arrangement-metre"]');
    await page.waitForTimeout(300);
    steps.push({
      title: 'Hover the time signature',
      figure: await figure(page, '09-metre-hint', '[data-testid="status-hint"]', {
        optional: true,
      }),
      look: 'The **status bar** now explains it: *the project’s time signature — how many beats a bar has, and what a beat is worth.* That sentence belongs down there and nowhere else.',
    });

    // ⛔ Add one of Ronin's own devices to a track, which is the other half of
    // "reachable": it has to be in the list AND it has to load.
    // ⚠ **A track has to be selected first**, and the product says so: the
    // button's own tooltip reads "Select a track first." A walkthrough that
    // clicked it blind would hang for thirty seconds and tell the reader
    // nothing.
    await page
      .locator('text=Vocal')
      .first()
      .click({ timeout: 5_000 })
      .catch(() => {});
    await page.waitForTimeout(400);
    const addVise = page.locator('[data-testid^="plugin-add-"]:not([disabled])').first();
    if ((await addVise.count()) > 0) {
      await addVise.click().catch(() => {});
      await page.waitForTimeout(700);
    }
    steps.push({
      title: 'Add a device to a track',
      figure: await figure(page, '09b-device-added', '[data-testid="region-editor"]', {
        optional: true,
      }),
      look: 'Open **Editor → Device rack**. The device you added is there with its own controls, and every knob shows a readout in the device’s own units. ⛔ Move one: the number under it must move with your hand, not jump.',
    });

    // ⛔⛔ **THE BROWSER**, set up the way Ableton's is.
    const places = page.locator('[data-testid="browser-places"]').first();
    if ((await places.count()) === 0) {
      throw new Error('the browser did not mount — no places list');
    }
    steps.push({
      title: 'The File Explorer, and what is in it',
      figure: await figure(page, '13-browser-home', '[data-testid="browser-places"]', {
        optional: true,
      }),
      look: '⛔ **The boxed list is the home screen** — Instruments, Audio Effects, MIDI Effects, Plugins, each with a ›. Under it, **Add folder**, and under that the folders you have added **by name**. ⚠ The ← and → above go back to these categories and forward into the folder you were last in.',
    });

    await page.locator('[data-testid="browser-place-instruments"]').first().click();
    await page.waitForTimeout(500);
    steps.push({
      title: 'Inside a category',
      figure: await figure(page, '14-browser-place', '[data-testid="browser-devices"]', {
        optional: true,
      }),
      look: 'Every instrument Ronin has, alphabetically, each with **Add**. ⛔ A ▶ appears **only** where there is something to hear — an effect has no voice at all. Six of these sound as they are; the rest are samplers, and their ▶ tells you so. ⚠ Press ← to come back to the categories.',
    });

    // ⛔ **One that can actually be heard**, not merely the first ▶.
    //
    // ⚠ Most of Ronin's instruments are samplers: their ▶ answers *"load a
    // sample into it"*, which is a true answer and a useless screenshot under a
    // caption promising a waveform. This step drove `Armory` for one build and
    // pictured the refusal. Six devices sound unaided; take one of those.
    const hear = page.locator('[data-testid^="plugin-preview-"][data-can-hear="true"]').first();
    if ((await hear.count()) === 0) {
      throw new Error('no instrument can demonstrate itself unaided');
    }
    await hear.click();
    // ⛔ **Wait for the WAVEFORM, not for a guessed number of seconds.**
    // Rendering an audition builds a synth engine and renders several seconds
    // of audio; a fixed wait screenshotted the panel mid-flight, with the
    // device's name set and the strip still saying "choose a device".
    await page
      .locator('[data-testid="preview-wave"][data-seekable="true"]')
      .waitFor({ state: 'visible', timeout: 30_000 })
      .catch(() => {});
    await page.waitForTimeout(400);

    steps.push({
      title: 'The preview player, below the File Explorer',
      figure: await figure(page, '15-preview-player', '[data-testid="preview-player"]', {
        optional: true,
      }),
      look: '⛔ **A waveform of what you are hearing**, the played part on a different ground, a playhead crossing it, and **seconds / total seconds**. ⚠ **Click anywhere on the waveform** and it plays from there; drag along it to rub through the sound.',
    });

    steps.push({
      title: 'The transport under the waveform',
      figure: await figure(page, '16-preview-transport', '[data-testid="preview-playstop"]', {
        optional: true,
      }),
      look: '▶ / ❚❚ then ■ (stop rewinds; pause holds), ◀ and ▶ for backwards and forwards, ⟳ for loop. ⛔ **Press ⟳ twice** — it must turn *off* again.',
    });

    steps.push({
      title: 'A track header',
      figure: await figure(page, '12-track', '[data-testid="arrangement-headers"]', {
        optional: true,
      }),
      look: 'Click **R** to arm. The status region changes to **Records into …** and names the track.',
    });

    steps.push({
      title: 'Settings',
      figure: await figure(page, '17-settings-button', '[data-testid="panel-button-settings"]', {
        optional: true,
      }),
      look: 'Open it — the boxed button. ⛔ **The DAW behind the dialog must be blurred**, not merely darkened. If you can read the arrangement through it, the backdrop filter is not applied.',
    });

    const settings = page.locator('[data-testid="panel-button-settings"]').first();
    if ((await settings.count()) > 0) {
      await settings.click();
      await page.waitForTimeout(600);
      steps.push({
        title: 'The settings dialog, over a blurred session',
        figure: await figure(page, '18-settings-open', '[data-testid="settings"]', {
          optional: true,
        }),
        look: 'Every section in the left column opens. **Audio** is the one to check first — it should let you choose a device and a buffer size.',
      });
      await page.keyboard.press('Escape');
      await page.waitForTimeout(400);
    }

    await browser.close();
  } finally {
    app.kill();
  }

  const lines = [
    `## ▶▶▶ HOW TO TEST \`v${VERSION}\` BY HAND — driven, boxed and captioned`,
    '',
    `⚠ Written by \`scripts/live-to-do.mjs\` on ${new Date().toISOString()}, by`,
    'launching `target/release/freally-ronin.exe` and driving it. Every figure is a',
    'real screenshot of that binary, and **every red box is drawn from the**',
    "**element's own bounding box** — so a box cannot point at the wrong thing.",
    '',
    '⛔ **Do these in order.** Each step names exactly what to look at.',
    '',
  ];
  steps.forEach((step, index) => {
    lines.push(`### ${index + 1}. ${step.title}`);
    lines.push('');
    lines.push(`![${step.title}](${step.figure})`);
    lines.push('');
    lines.push(`⛔ **Look for:** ${step.look}`);
    lines.push('');
  });

  const doc = join(root, 'Live-To-Do.md');
  const existing = readFileSync(doc, 'utf8');
  // ⛔ **Matches ANY previous walkthrough, whatever version it names**, so the
  // section is replaced rather than accumulated. A version-specific search is
  // how the v0.3.0 section would have survived the bump.
  const previous = /^## ▶▶▶ HOW TO TEST `v[^`]+` BY HAND/m.exec(existing);
  const at = previous === null ? -1 : previous.index;
  const next = at === -1 ? -1 : existing.indexOf('\n## ', at + previous[0].length);
  const section = `${lines.join('\n')}\n`;
  const updated =
    at === -1
      ? `${section}\n${existing}`
      : existing.slice(0, at) + section + (next === -1 ? '' : existing.slice(next + 1));
  writeFileSync(doc, updated);
  console.log(`✔ ${steps.length} steps written into Live-To-Do.md`);
}

main().catch((error) => {
  console.error(`⛔ ${error.message}`);
  process.exitCode = 1;
});
