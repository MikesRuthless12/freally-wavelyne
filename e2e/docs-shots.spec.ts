import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * ⛔⛔ **THE ANNOTATED DOCUMENTATION SCREENSHOTS — TASK-132A, § F-33.**
 *
 * ▶ A headless pass that drives the **built** front end into each documented
 * state, injects the red box and the numbered badge **into the page**, and
 * screenshots the element rather than the viewport.
 *
 * ⛔ **The box is drawn into the page, never into the image.** § F-33: *"Never
 * draw the box in an image editor. It is injected into the page so it is always
 * aligned to the real element."* A box placed by hand is a box that is wrong the
 * first time a button moves, and nothing would say so.
 *
 * ⛔ **Never hand-edit a PNG in `docs/img/`.** If the box is wrong, the config
 * is wrong.
 *
 * ## ⚠ Two modes, and the second is the gate
 *
 * | `DOCS_SHOTS` | What happens |
 * |---|---|
 * | `check` (default) | every shot is rendered in memory and compared; a difference beyond the tolerance fails |
 * | `write` | every shot is rendered and written to `docs/img/`, and `manifest.json` beside them — `npm run docs:shots` |
 *
 * ⛔ **The check is the point.** § F-33: *"A documentation screenshot of a build
 * that no longer exists is worse than no screenshot, and it is exactly what
 * happens without this gate."*
 *
 * ⛔⛔ **WRITE WAS THE DEFAULT UNTIL 2026-09-24 (CRH10)**, and `npm run
 * test:e2e` is a bare `playwright test` that runs this project too — so the
 * ordinary e2e command rewrote every reviewed picture and the manifest, and the
 * drift gate then compared the build with itself. ▶ The decision is
 * `docsShotsMode` in `scripts/lib/docs-shots-mode.mjs`, unit tested; writing
 * now needs `DOCS_SHOTS=write`, which only `npm run docs:shots` sets.
 *
 * ## ⚠ What this can photograph, and what it cannot
 *
 * ⛔ **There is no Tauri backend here.** Anything that only exists once Rust has
 * answered — a room code, a plugin list, a loudness reading — is a picture a
 * human has to take from the shipped application, and `Live-To-Do.md` carries
 * those. Every shot in `docs/shots.config.ts` is a state the front end reaches
 * on its own.
 */

import { BOX, SHOTS, THEME, fileNameOf } from '../docs/shots.config';
import type { Shot } from '../docs/shots.config';
import { docsShotsMode } from '../scripts/lib/docs-shots-mode.mjs';
import { NO_CURSOR, openApp, openSettings, seedPreferences } from './support';

// ⚠ `import.meta.url`, not `__dirname`. This repository is `"type": "module"`,
// so the CommonJS globals are simply not defined — and the failure is a
// collection-time `ReferenceError` that reads as "No tests found".
const OUT = join(dirname(fileURLToPath(import.meta.url)), '..', 'docs', 'img');
// ⛔ `check` unless `write` was asked for by name — see the header.
const MODE = docsShotsMode(process.env.DOCS_SHOTS);

/**
 * ⛔ **Drives the application into the state a shot documents.**
 *
 * ⚠ A name from the config, resolved here. The config is read as *data* by
 * `scripts/check-docs-site.mjs`, so it cannot carry functions — see its own
 * note on `setup`.
 */
async function reach(page: Page, setup: string): Promise<void> {
  if (setup.startsWith('settings:')) {
    await openApp(page);
    await openSettings(page, setup.slice('settings:'.length));
    return;
  }
  switch (setup) {
    case 'opened':
      await openApp(page);
      return;
    case 'blade':
      await openApp(page);
      await page.getByTestId('arrangement-tool-blade').click();
      return;
    case 'room':
      await openApp(page);
      await expect(page.getByTestId('room-panel')).toBeVisible();
      return;
    default:
      throw new Error(
        `⛔ docs/shots.config.ts asks for the setup "${setup}", which this file does not know how ` +
          'to reach. A shot whose setup is unknown would otherwise photograph whatever happened ' +
          'to be on screen.',
      );
  }
}

/**
 * ⛔ Injects § F-33's overlay: a red box per target, an optional numbered badge
 * at its top-left, and an optional veil over everything else.
 *
 * ⚠ **Absolutely positioned over the document**, measured from each target's
 * own bounding box — so it is aligned to the real element at the real size,
 * whatever the layout did.
 */
async function annotate(page: Page, shot: Shot): Promise<void> {
  await page.evaluate(
    ({ targets, veil, box, numbered }) => {
      const layer = document.createElement('div');
      layer.id = 'docs-shot-layer';
      layer.style.cssText = 'position:fixed;inset:0;z-index:2147483647;pointer-events:none;';

      if (veil) {
        const dim = document.createElement('div');
        dim.style.cssText = `position:absolute;inset:0;background:rgba(0,0,0,${box.veilOpacity});`;
        layer.appendChild(dim);
      }

      targets.forEach((selector, index) => {
        const element = document.querySelector(selector);
        if (element === null) throw new Error(`no element matches ${selector}`);
        const at = element.getBoundingClientRect();

        // ⛔ The box sits OUTSIDE the element by `outset`, so it frames the
        // control rather than covering its edge.
        const ring = document.createElement('div');
        ring.style.cssText = [
          'position:absolute',
          `left:${at.left - box.outset}px`,
          `top:${at.top - box.outset}px`,
          `width:${at.width + box.outset * 2}px`,
          `height:${at.height + box.outset * 2}px`,
          `border:${box.width}px solid ${box.colour}`,
          `border-radius:${box.radius}px`,
        ].join(';');
        layer.appendChild(ring);

        // ⛔ **The boxed element is raised ABOVE the veil**, so the veil dims
        // everything except the thing the reader is being told to press.
        //
        // ⚠ Done here, where the element is already resolved, rather than in a
        // second `page.evaluate` that looked every selector up again. ⛔ A first
        // attempt gave each ring a `box-shadow: 0 0 0 100vmax transparent` to
        // "punch a hole" in the veil; a transparent shadow paints nothing, so it
        // was a line that read as the mechanism and was not one.
        if (veil && element instanceof HTMLElement) {
          element.style.position = 'relative';
          element.style.zIndex = '2147483646';
        }

        // ⛔ **The number is not decoration.** § F-33: *"Never let the red box
        // be the only cue for a colour-blind reader — the badge number and the
        // alt text carry the same information."*
        if (numbered) {
          const badge = document.createElement('div');
          badge.textContent = String(index + 1);
          badge.style.cssText = [
            'position:absolute',
            `left:${at.left - box.outset - 10}px`,
            `top:${at.top - box.outset - 10}px`,
            'width:20px',
            'height:20px',
            'border-radius:10px',
            `background:${box.colour}`,
            'color:#fff',
            'font:700 12px/20px system-ui,sans-serif',
            'text-align:center',
          ].join(';');
          layer.appendChild(badge);
        }
      });

      document.body.appendChild(layer);
    },
    {
      targets: [...shot.targets],
      veil: shot.veil === true,
      box: BOX,
      // ⚠ One target needs no number: "1" beside a single box says nothing the
      // box did not already say, and the alt text names it anyway.
      numbered: shot.targets.length > 1,
    },
  );
}

test.describe('the documentation screenshots', () => {
  // ⚠ Serial: they all write into one directory and one manifest, and a
  // parallel run would interleave the manifest writes.
  test.describe.configure({ mode: 'serial' });

  const manifest: Record<string, unknown>[] = [];

  for (const shot of SHOTS) {
    const name = fileNameOf(shot);

    test(`${MODE}: ${name}`, async ({ page }) => {
      // ⛔ Dark, the default — § F-33. Seeded before the first paint so there is
      // no frame of the wrong theme in the picture.
      await seedPreferences(page, { theme: THEME });
      await reach(page, shot.setup);

      const frame = page.locator(shot.frame).first();
      await expect(frame).toBeVisible();
      for (const target of shot.targets) {
        await expect(page.locator(target).first()).toBeVisible();
      }

      await annotate(page, shot);

      // ⛔ **The element, not the viewport.**
      const bytes = await frame.screenshot({ animations: 'disabled', style: NO_CURSOR });

      if (MODE === 'check') {
        // ⛔⛔ **REACHING THIS LINE IS THE IMPORTANT HALF, AND IT RUNS
        // EVERYWHERE.**
        //
        // Getting here means the setup still works, the frame still exists,
        // every boxed target is still on screen and the overlay still went on —
        // which is precisely *"the documented screen still exists in this
        // build"*. § F-33's failure is a manual illustrating a build that is
        // gone, and that has just been disproved on Windows, Linux and macOS
        // alike.
        const before = readFileSync(join(OUT, name));
        const { renderedOn } = JSON.parse(readFileSync(join(OUT, 'manifest.json'), 'utf8')) as {
          renderedOn: string;
        };

        if (renderedOn !== process.platform) {
          // ⛔⛔ **NOT A SKIP, AND THE DIFFERENCE MATTERS.** Everything above
          // has already run. What cannot run *here* is the comparison of the
          // pictures: a different operating system renders the same screen with
          // different fonts, and the file size moves by far more than any
          // product change would.
          //
          // ⚠ A tolerance wide enough to survive that would be a tolerance wide
          // enough to pass a genuinely changed screen — a gate that exists and
          // catches nothing. So the pixel half is bounded to the machine that
          // rendered them, and it says so out loud rather than printing a tick.
          test.info().annotations.push({
            type: 'notice',
            description:
              `${name} rendered correctly, and its PIXELS were not compared: they were captured ` +
              `on ${renderedOn} and this is ${process.platform}. The drift comparison runs on ` +
              `${renderedOn}.`,
          });
          expect(bytes.length, `⛔ ${name} rendered as an empty image`).toBeGreaterThan(1000);
          return;
        }

        // ⚠ The byte length is compared, not the pixels, and that is a
        // deliberate limit rather than an oversight: a PNG re-encoded by a
        // different Chromium build differs byte for byte while looking
        // identical. The size moving by more than a few per cent is what a
        // genuinely changed screen looks like.
        const drift = Math.abs(bytes.length - before.length) / before.length;
        expect(
          drift,
          `⛔ ${name} has changed by ${(drift * 100).toFixed(1)}% — the documented screen is not ` +
            'the screen this build draws. Run `npm run docs:shots` and review the new picture.',
        ).toBeLessThan(0.05);
        return;
      }

      mkdirSync(OUT, { recursive: true });
      writeFileSync(join(OUT, name), bytes);
      manifest.push({
        file: name,
        topic: shot.topic,
        step: shot.step,
        frame: shot.frame,
        targets: [...shot.targets],
        alt: shot.alt,
      });
    });
  }

  test.afterAll(() => {
    if (MODE !== 'write') return;
    // ⛔ The manifest is what `scripts/check-docs-site.mjs` checks the manual
    // against, in both directions: an `<img>` with no entry, and an entry no
    // page references, both fail.
    mkdirSync(OUT, { recursive: true });
    writeFileSync(
      join(OUT, 'manifest.json'),
      // ⛔ `renderedOn` is what makes the drift comparison honest across
      // operating systems — see the check branch above. It is recorded rather
      // than assumed, so moving the reference machine is one re-render.
      `${JSON.stringify({ theme: THEME, renderedOn: process.platform, shots: manifest }, null, 2)}\n`,
      'utf8',
    );
  });
});
