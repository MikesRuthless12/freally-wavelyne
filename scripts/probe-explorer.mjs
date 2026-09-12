#!/usr/bin/env node
/**
 * ⛔⛔ **THE OWNER'S FOUR REPORTS, MEASURED AGAINST THE SHIPPED BINARY.**
 *
 * ▶ **Owner, 2026-09-10**, in four messages:
 *   1. *"ensure that all Factory packs including the Instruments play on first
 *      click, and it does not just not play anything when you click a file in
 *      the File Explorer"*
 *   2. *"ensure that the selection is highlighted across the name for each
 *      thing clicked or selected in the File Explorer"*
 *   3. *"for the first load, the app needs to start maximized"*
 *   4. *"when you add a vst3/clap/au ... it should go straight to Device Rack
 *      not be on Clip"*
 *
 * ⛔ **Every one of these reads as already-correct in the source**, and that is
 * exactly why this file exists. `revealDeviceRack()` has a caller. The row's
 * `onClick` calls `previewEntry`. `data-selected` has a rule. Reading says all
 * four work; the owner says three of them do not. This project's own record
 * settles which to believe: *"drive the SHIPPED app — the only check that
 * catches a green suite over a broken product."*
 *
 * ⚠ **It reports; it does not assert.** A failure here would often be a fact
 * about this machine's sound card, and a gate that goes red on a laptop with no
 * output device is a gate that gets ignored. The reading is at the bottom.
 *
 * Run: `node scripts/probe-explorer.mjs`
 */

import { driveShippedApp } from './lib/shipped-app.mjs';

const PORT = 9225;

const line = (label, value) => console.log(`  ${label.padEnd(28)} ${value}`);

/**
 * ⛔ **The engine is asked until it answers, not once.**
 *
 * ⚠ `Engine::start` blocks for as long as the driver takes, and the previous
 * probe read `audio_status` immediately and reported `running false` — which
 * would be a damning result if it were true, and is worthless if it was simply
 * early. Waiting distinguishes "no device" from "not yet".
 */
async function engine(page, waitMs = 0) {
  const deadline = Date.now() + waitMs;
  for (;;) {
    const status = await page.evaluate(async () => {
      const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
      return invoke ? await invoke('audio_status', {}) : null;
    });
    if (status?.running || Date.now() > deadline) return status;
    await page.waitForTimeout(500);
  }
}

async function main() {
  const { page, kill } = await driveShippedApp(PORT);
  // ⛔ **Whatever the page throws, this hears it.** An `invoke` that rejects
  // inside a `void`-ed promise leaves no trace in the DOM at all — which is
  // exactly what an add that neither succeeds nor refuses looks like.
  const noise = [];
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') {
      noise.push(`${message.type()}: ${message.text().slice(0, 160)}`);
    }
  });
  page.on('pageerror', (error) => noise.push(`pageerror: ${String(error).slice(0, 160)}`));
  try {
    // ── 3. Maximised on first load ────────────────────────────────────────
    // ⚠ The OUTER window, not the viewport: `innerWidth` is the webview and
    // would report the same number whether or not the frame filled the screen.
    const frame = await page.evaluate(async () => {
      const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
      return {
        maximized: invoke ? await invoke('window_is_maximized', {}) : null,
        inner: `${globalThis.innerWidth}x${globalThis.innerHeight}`,
        screen: `${globalThis.screen.availWidth}x${globalThis.screen.availHeight}`,
      };
    });
    console.log('\n  == 3. THE WINDOW, ON FIRST LOAD ==');
    line('reports maximized', frame.maximized);
    line('webview', frame.inner);
    line('screen available', frame.screen);

    // ⛔⛔ **MAXIMISE BEFORE MEASURING THE OTHER THREE.**
    //
    // ⚠ Report 3 is already answered above, and it *causes* the next problem: a
    // 975 px webview is below the 1280 px design width, so the explorer region
    // collapses on its own and there is nothing to click. Measuring reports 1,
    // 2 and 4 in that window would only re-measure report 3.
    if (frame.maximized === false) {
      await page.evaluate(async () => {
        const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
        if (invoke) await invoke('window_toggle_maximize', {});
      });
      await page.waitForTimeout(1200);
      const now = await page.evaluate(() => `${globalThis.innerWidth}x${globalThis.innerHeight}`);
      line('after maximizing', now);
    }

    // ── the engine ────────────────────────────────────────────────────────
    const opened = await engine(page, 15_000);
    console.log('\n  == THE AUDIO ENGINE ==');
    line('running', opened?.running ?? '(no answer)');
    line('device', opened?.device ?? '(none)');

    // ── 1 + 2. Into a place, then a device row ────────────────────────────
    if ((await page.locator('[data-testid="browser"]').count()) === 0) {
      console.log('\n  NO BROWSER ON SCREEN - the explorer region is not shown.');
      return;
    }

    const places = page.locator('[data-testid^="browser-place-"]');
    const placeIds = await places.evaluateAll((nodes) => nodes.map((node) => node.dataset.testid));
    console.log('\n  == THE BROWSER HOME ==');
    line('places', placeIds.join(', ') || '(none)');

    const instruments = page.locator('[data-testid="browser-place-instruments"]');
    if ((await instruments.count()) > 0) {
      await instruments.click();
      await page.waitForTimeout(1200);
    }

    const devices = page.locator('[data-testid^="browser-device-"]');
    const deviceCount = await devices.count();
    console.log('\n  == 1a. AN INSTRUMENT, CLICKED ON ITS ROW ==');
    line('devices listed', deviceCount);

    if (deviceCount > 0) {
      const first = devices.first();
      line('first device', (await first.textContent())?.trim().slice(0, 30));

      // ⛔ **What HOVER looks like, read before the click.** The question in
      // report 2 is not whether a `[data-selected]` rule exists — it does —
      // but whether selected and hover are two different colours on screen.
      await first.hover();
      await page.waitForTimeout(200);
      const hovered = await first.evaluate(
        (node) => globalThis.getComputedStyle(node).backgroundColor,
      );

      await first.click();
      await page.waitForTimeout(1500);
      const after = await page.evaluate(() => ({
        selected: document.querySelectorAll('[data-selected="true"]').length,
        refusal: document.querySelector('[data-testid="preview-refusal"]')?.textContent ?? null,
        title: document.querySelector('[data-testid="preview-title"]')?.textContent ?? null,
      }));
      line('rows marked selected', after.selected);
      line('preview title', after.title ?? '(nothing)');
      line('preview refusal', after.refusal ?? '(none)');

      // ⚠ Read with the pointer moved AWAY, which is the state a producer is
      // in a moment after they click.
      await page.mouse.move(0, 0);
      await page.waitForTimeout(200);
      const selectedBg = await first.evaluate(
        (node) => globalThis.getComputedStyle(node).backgroundColor,
      );
      console.log('\n  == 2. WHAT SELECTED LOOKS LIKE ==');
      line('hover background', hovered);
      line('selected background', selectedBg);
      line('same colour?', hovered === selectedBg ? 'YES - report 2 confirmed' : 'no');
    }

    // ── 1b. A FILE, which is what "File Explorer" actually means ─────────
    //
    // ⛔ The rows above are the DEVICE roster. The owner's words were *"when you
    // click a file in the File Explorer"*, and a file row is a different element
    // with a different click handler — `previewEntry`, not `setSelected`.
    console.log('\n  == 1b. A FILE IN A FACTORY PACK ==');
    // ⚠ **Back to the home screen first.** The places list is only drawn on the
    // categories view, and we are standing inside Instruments — an earlier run
    // of this probe clicked a `browser-place-` selector that was not on screen
    // and reported "0 kits", which is the probe being wrong, not the product.
    const back = page.locator('[data-testid="explorer-bar"] button').first();
    for (let hop = 0; hop < 4; hop += 1) {
      if ((await page.locator('[data-testid="browser-places"]').count()) > 0) break;
      await back.click();
      await page.waitForTimeout(700);
    }
    line('home reached', (await page.locator('[data-testid="browser-places"]').count()) > 0);
    await page.locator('[data-testid="browser-place-drumPacks"]').click();
    await page.waitForTimeout(1500);

    // ⚠ Into the first kit, then look for files.
    const kits = page.locator('[data-testid^="browser-kit-"]');
    line('kits listed', await kits.count());
    if ((await kits.count()) > 0) {
      await kits.first().click();
      await page.waitForTimeout(1500);
    }
    let files = page.locator('[data-testid="browser-file"]');
    let fileCount = await files.count();
    if (fileCount === 0) {
      // ⚠ Maybe the kit opened a folder listing; step into the first folder.
      const folders = page.locator('[data-testid="browser-folder"]');
      if ((await folders.count()) > 0) {
        await folders.first().click();
        await page.waitForTimeout(1500);
        files = page.locator('[data-testid="browser-file"]');
        fileCount = await files.count();
      }
    }
    line('files listed', fileCount);
    if (fileCount > 0) {
      const file = files.first();
      line('first file', (await file.textContent())?.trim().slice(0, 30));
      await file.click();
      await page.waitForTimeout(1500);
      const heard = await page.evaluate(() => ({
        selected: document.querySelectorAll('[data-selected="true"]').length,
        title: document.querySelector('[data-testid="preview-title"]')?.textContent ?? null,
        refusal: document.querySelector('[data-testid="preview-refusal"]')?.textContent ?? null,
      }));
      line('rows marked selected', heard.selected);
      line('preview title', heard.title ?? '(nothing)');
      line('preview refusal', heard.refusal ?? '(none)');

      await page.mouse.move(0, 0);
      await page.waitForTimeout(200);
      const look = await file.evaluate((node) => {
        const style = globalThis.getComputedStyle(node);
        const name = node.querySelector('.wavelyne-browser-name');
        return {
          row: style.backgroundColor,
          text: style.color,
          marked: node.getAttribute('data-selected'),
          focused: node === document.activeElement,
          nameWidth: name ? Math.round(name.getBoundingClientRect().width) : null,
          rowWidth: Math.round(node.getBoundingClientRect().width),
        };
      });
      line('row carries data-selected', look.marked ?? '(absent)');
      line('row has focus', look.focused);
      line('selected row background', look.row);
      line('selected text colour', look.text);
      line('name width / row width', `${look.nameWidth} / ${look.rowWidth}`);
    }

    // ── 4. Add a device, and see which tab the editor lands on ────────────
    console.log('\n  == 4. ADDING A DEVICE ==');
    // ⚠ **A track has to be selected first**, or the Add button is disabled and
    // report 4 gets measured against a control that cannot fire.
    // ⛔⛔ **AN UNHANDLED REJECTION IS NOT A CONSOLE ERROR.**
    //
    // ⚠ `add` calls `void addDevice(...)`, so anything that throws inside it
    // rejects a promise nobody awaits. That reaches neither `console.error` nor
    // Playwright's `pageerror`, which is why the previous run reported the page
    // as saying *nothing* while the reveal plainly did not happen.
    await page.evaluate(() => {
      globalThis.__probeRejections = [];
      globalThis.addEventListener('unhandledrejection', (event) => {
        globalThis.__probeRejections.push(String(event.reason).slice(0, 300));
      });
    });

    const trackHeaders = page.locator('[data-testid^="track-header-"]');
    line('tracks in the project', await trackHeaders.count());
    line(
      'their kinds',
      (await trackHeaders.evaluateAll((nodes) => nodes.map((n) => n.dataset.kind))).join(', '),
    );
    // ⛔⛔ **A MIDI TRACK, NOT WHICHEVER IS FIRST.**
    //
    // ⛔ The first run of this probe clicked track one, which is an AUDIO track,
    // and `device_add` refused with *"an instrument or a note device needs a
    // MIDI track, not an audio one"* — a correct refusal that made the reveal
    // look broken. ⚠ The refusal itself is a finding: it is drawn only inside
    // `DeviceRack`, which is not mounted while the editor is on the clip face,
    // so the producer saw nothing at all.
    const midi = page.locator('[data-testid^="track-header-"][data-kind="midi"]');
    const target = (await midi.count()) > 0 ? midi.first() : trackHeaders.first();
    line('clicking a midi track', (await midi.count()) > 0);
    await target.click();
    await page.waitForTimeout(600);
    for (let hop = 0; hop < 4; hop += 1) {
      if ((await page.locator('[data-testid="browser-places"]').count()) > 0) break;
      await back.click();
      await page.waitForTimeout(700);
    }
    await page.locator('[data-testid="browser-place-instruments"]').click();
    await page.waitForTimeout(1500);
    line(
      'rack showing before',
      await page.evaluate(() => document.querySelector('[data-testid="editor-rack"]') !== null),
    );

    const addButtons = page.locator('[data-testid^="plugin-add-"]');
    const addable = await addButtons.count();
    line('add buttons', addable);
    if (addable > 0) {
      const button = addButtons.first();
      const disabled = await button.isDisabled();
      line('add is disabled', disabled);
      // ⚠ Read NOW, off the very button about to be clicked. Asked later it
      // came back empty, because by then the browser had moved on.
      const uid = (await button.getAttribute('data-testid'))?.replace('plugin-add-', '');
      const trackId = (
        await page.locator('[data-testid^="track-header-"]').first().getAttribute('data-testid')
      )?.replace('track-header-', '');
      line('uid about to be added', uid ?? '(none)');
      line('track selected', trackId ?? '(none)');
      if (!disabled) {
        await button.click();

        // ⛔⛔ **SAMPLED OVER TIME, NOT ONCE AT THE END.**
        //
        // ⚠ One reading four seconds later cannot tell "the rack never
        // appeared" from "the rack appeared and something put it back". Those
        // are different bugs with different fixes, and the whole question in
        // report 4 is which one this is.
        const film = [];
        for (let frame = 0; frame < 25; frame += 1) {
          film.push(
            await page.evaluate(() => {
              const face =
                document.querySelector('[data-testid="editor-rack"]') !== null ? 'rack' : 'clip';
              const refusal = document.querySelector('[data-testid="rack-refusal"]')?.textContent;
              return `${face}${refusal ? '!' : ''}`;
            }),
          );
          await page.waitForTimeout(200);
        }
        // ⚠ Collapsed to the transitions, so 25 frames read as a sentence.
        const story = film.filter((frame, index) => index === 0 || frame !== film[index - 1]);
        line('what the editor did', story.join(' -> '));
        const faceAfter = await page.evaluate(() => ({
          rack: document.querySelector('[data-testid="editor-rack"]') !== null,
          tab: document
            .querySelector('[data-testid="editor-tab-rack"]')
            ?.getAttribute('aria-selected'),
          // ⛔ **Did the add actually succeed?** `addDeviceOnce` returns BEFORE
          // `revealDeviceRack()` when the backend refuses, so a rack that did
          // not appear because nothing was added is a different bug from a rack
          // that did not appear after something was.
          refusal: document.querySelector('[data-testid="rack-refusal"]')?.textContent ?? null,
          cards: document.querySelectorAll('[data-testid^="device-card-"]').length,
        }));
        line('rack showing after', faceAfter.rack);
        line('rack tab selected', faceAfter.tab ?? '(no tab strip)');
        line('add refused with', faceAfter.refusal ?? '(no refusal)');
        const rejections = await page.evaluate(() => globalThis.__probeRejections ?? []);
        line('unhandled rejections', rejections.length === 0 ? '(none)' : rejections.join(' | '));

        // ⛔⛔ **DID THE ADD ITSELF WORK?** With the editor still on the clip
        // face the rack is not in the DOM at all, so counting cards there says
        // nothing. Switching to the tab BY HAND separates the two failures:
        //   · cards > 0  → the device was added and only the REVEAL failed.
        //   · cards == 0 → nothing was added, and report 4 is the symptom of a
        //                  much worse bug than a tab that did not change.
        await page.locator('[data-testid="editor-tab-rack"]').click();
        await page.waitForTimeout(1200);
        const byHand = await page.evaluate(() => ({
          rack: document.querySelector('[data-testid="device-rack"]') !== null,
          cards: document.querySelectorAll('[data-testid^="device-card-"]').length,
          empty: document.querySelector('[data-testid="rack-empty"]') !== null,
          noTrack: document.querySelector('[data-testid="rack-no-track"]') !== null,
          // ⛔⛔ **THE REFUSAL IS ONLY DRAWN INSIDE THE RACK.** Reading it
          // before the tab was switched read a node that could not exist, so a
          // refused add looked identical to an add that silently did nothing —
          // to this probe, and to a producer.
          refusal: document.querySelector('[data-testid="rack-refusal"]')?.textContent ?? null,
          track: document.querySelector('[data-testid="device-rack"]')?.getAttribute('data-track'),
        }));
        line('refusal, once visible', byHand.refusal ?? '(no refusal)');

        // ── device_add, asked directly ─────────────────────────────────────
        //
        // ⛔ **The UI is out of the way here.** The button fired, nothing was
        // added, nothing was refused and the page printed no error — three
        // negatives that cannot be told apart from the outside. Calling the
        // command myself says whether the backend is the problem or the wiring
        // in front of it is.
        const direct = await page.evaluate(
          async ({ track, uid }) => {
            const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
            if (!invoke) return { note: 'no invoke' };
            if (!track || !uid) return { note: 'no track or no uid', track, uid };
            const began = performance.now();
            try {
              const answer = await invoke('device_add', { track, uid, at: 0 });
              return {
                track,
                uid,
                ok: true,
                ms: Math.round(performance.now() - began),
                answer: JSON.stringify(answer).slice(0, 200),
              };
            } catch (error) {
              return {
                track,
                uid,
                ok: false,
                ms: Math.round(performance.now() - began),
                threw: String(error).slice(0, 300),
              };
            }
          },
          { track: trackId, uid },
        );
        line('track id', direct.track ?? '(none)');
        line('uid', direct.uid ?? '(none)');
        line('device_add succeeded', direct.ok);
        line('device_add said', direct.answer ?? direct.threw ?? direct.note ?? '');
        line('device_add took', direct.ms === undefined ? '(not timed)' : `${direct.ms} ms`);

        await page.waitForTimeout(1500);
        line(
          'cards after direct add',
          await page.evaluate(
            () => document.querySelectorAll('[data-testid^="device-card-"]').length,
          ),
        );
        line('-- after clicking the tab --', '');
        line('rack drawn', byHand.rack);
        line('device cards', byHand.cards);
        line('says rack is empty', byHand.empty);
        line('says no track', byHand.noTrack);
      }
    }

    console.log('\n  READ IT LIKE THIS:');
    console.log('    - "reports maximized false" with a webview far smaller than');
    console.log('      the screen is report 3, confirmed.');
    console.log('    - a device row clicked with NO preview title and NO refusal');
    console.log('      is report 1: the click did nothing at all, silently.');
    console.log('    - selected background equal to the hover background means');
    console.log('      report 2 is a colour that cannot be seen, not a missing rule.');
    console.log('    - "add is disabled true" means no track was selected, and');
    console.log('      report 4 was measured against a button that cannot fire.');
    console.log('');
    console.log('  == WHAT THE PAGE SAID ==');
    if (noise.length === 0) console.log('    (nothing)');
    for (const each of noise.slice(-12)) console.log(`    ${each}`);
  } finally {
    kill();
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
