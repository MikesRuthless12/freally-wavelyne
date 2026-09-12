#!/usr/bin/env node
/**
 * ⛔⛔ **WHAT ACTUALLY FREEZES WHILE A DEVICE IS BEING ADDED.**
 *
 * ▶ **Owner, 2026-09-10:** *"it freezes for a few seconds when you switch
 * between them"*, then, precisely: *"the rack appears to freeze the app while
 * it's loading the instrument onto the clip as the ui card — that's what's
 * freezing."*
 *
 * ⛔ **`device_add` is already `async`, and that is why this is confusing.** Its
 * own comment records the cost — *"constructing one Secretarium instrument costs
 * a mean of 1,390 ms, worst 3,785 ms"* — and says `async` keeps it off the UI
 * thread. That is true and it is not enough: an `async` command runs on a
 * worker, but whatever **lock** it holds for those 1,390 ms is a lock every
 * *synchronous* command still queues behind, and a synchronous command **does**
 * run on the UI thread. So the freeze is not the add. It is everything else,
 * waiting for the add.
 *
 * ⚠ **This measures that claim rather than asserting it.** It fires an add and,
 * while it is in flight, times the ordinary commands the interface makes on its
 * own — `audio_status` is polled once a second by the status strip, so if that
 * one blocks, the whole window does.
 *
 * ⛔ **Read the SPREAD, not the mean.** A command that normally answers in 2 ms
 * and answers in 1,400 ms once is the freeze; the average of the two hides it.
 *
 * Run: `node scripts/probe-freeze.mjs`
 */

import { driveShippedApp } from './lib/shipped-app.mjs';

const PORT = 9226;

const line = (label, value) => console.log(`  ${label.padEnd(30)} ${value}`);

/** ⚠ The commands the interface issues without being asked. */
const IDLE_COMMANDS = ['audio_status', 'rack_view', 'browser_home'];

async function main() {
  const { page, kill } = await driveShippedApp(PORT);
  try {
    // ⛔ **Maximise first.** The default window is 975 CSS px on this desktop,
    // which is under the 1280 px design width, so the explorer region collapses
    // and there is no Add button anywhere on screen — an earlier run measured
    // an add with no `uid` and reported 4 ms, which is the probe standing in the
    // wrong place rather than a fast add.
    await page.evaluate(async () => {
      const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
      if (invoke && !(await invoke('window_is_maximized', {}))) {
        await invoke('window_toggle_maximize', {});
      }
    });
    await page.waitForTimeout(1200);

    // ⛔ **Into Instruments**, which is where the Add buttons are drawn.
    await page.locator('[data-testid="browser-place-instruments"]').click();
    await page.waitForTimeout(1500);
    line('add buttons on screen', await page.locator('[data-testid^="plugin-add-"]').count());

    // ── A MIDI track, so the add is not refused before it costs anything ──
    const setup = await page.evaluate(() => {
      const header = document.querySelector('[data-testid^="track-header-"][data-kind="midi"]');
      header?.click();
      return {
        track: header?.getAttribute('data-testid')?.replace('track-header-', '') ?? null,
      };
    });
    line('midi track', setup.track ?? '(none)');
    if (setup.track === null) {
      console.log('\n  NO MIDI TRACK - cannot measure an add that is not refused.');
      return;
    }

    // ── What these commands cost with nothing else running ───────────────
    const quiet = await page.evaluate(async (commands) => {
      const invoke = globalThis.__TAURI_INTERNALS__.invoke;
      const out = {};
      for (const name of commands) {
        const began = performance.now();
        try {
          await invoke(name, {});
        } catch {
          /* ⚠ A refusal is still a round trip, and the round trip is the measurement. */
        }
        out[name] = Math.round(performance.now() - began);
      }
      return out;
    }, IDLE_COMMANDS);
    console.log('\n  == WITH THE APPLICATION IDLE ==');
    for (const [name, ms] of Object.entries(quiet)) line(name, `${ms} ms`);

    // ── The same commands, DURING an add ─────────────────────────────────
    //
    // ⛔ The add is deliberately NOT awaited. The question is what happens to
    // everything else while it runs, which is the producer's actual experience.
    const busy = await page.evaluate(
      async ({ track, commands }) => {
        const invoke = globalThis.__TAURI_INTERNALS__.invoke;
        const uid = document
          .querySelector('[data-testid^="plugin-add-"]')
          ?.getAttribute('data-testid')
          ?.replace('plugin-add-', '');

        const began = performance.now();
        const add = invoke('device_add', { track, uid, at: 0 }).then(
          () => ({ ok: true, ms: Math.round(performance.now() - began) }),
          (error) => ({
            ok: false,
            ms: Math.round(performance.now() - began),
            error: String(error),
          }),
        );

        // ⛔⛔ **SAMPLED FOR THE WHOLE ADD, NOT ONCE AT THE START.**
        //
        // ⚠ The first version of this took one reading 50 ms in, found
        // `audio_status` answering in 2 ms, and concluded Rust was innocent. An
        // add takes **ten seconds**; a stall at second seven is invisible to a
        // sample at millisecond fifty. What matters is the WORST reading across
        // the whole thing.
        const worst = {};
        const rafGaps = [];
        let done = false;
        void add.then(() => {
          done = true;
        });

        // ⚠ **And whether the page painted.** A command answering quickly while
        // the webview never gets a frame is a freeze the round trips cannot see
        // — it would mean the fix is in the front end, not in Rust.
        let last = performance.now();
        const tick = () => {
          const now = performance.now();
          rafGaps.push(Math.round(now - last));
          last = now;
          if (!done) globalThis.requestAnimationFrame(tick);
        };
        globalThis.requestAnimationFrame(tick);

        // ⛔⛔ **ONE LOOP PER COMMAND, RUN CONCURRENTLY.**
        //
        // ⚠ The previous version walked the commands in order inside one loop.
        // `audio_status` came first, stalled for nine seconds, and by the time
        // the loop reached `rack_view` the add had already finished — so the
        // other two were never once measured under contention and looked
        // innocent. Sequential sampling cannot measure a stall; the first
        // victim hides every other.
        const counts = {};
        await Promise.all(
          commands.map(async (name) => {
            counts[name] = 0;
            while (!done) {
              const at = performance.now();
              try {
                await invoke(name, {});
              } catch {
                /* the round trip is the measurement */
              }
              const took = Math.round(performance.now() - at);
              counts[name] += 1;
              if (took > (worst[name] ?? 0)) worst[name] = took;
              await new Promise((resolve) => setTimeout(resolve, 100));
            }
          }),
        );

        rafGaps.sort((a, b) => b - a);
        return {
          uid,
          counts,
          samples: worst,
          frames: rafGaps.length,
          worstFrameGap: rafGaps[0] ?? 0,
          longFrames: rafGaps.filter((gap) => gap > 100).length,
          add: await add,
        };
      },
      { track: setup.track, commands: IDLE_COMMANDS },
    );

    console.log('\n  == WHILE device_add IS IN FLIGHT ==');
    line('adding', busy.uid ?? '(none)');
    for (const [name, ms] of Object.entries(busy.samples)) {
      const idle = quiet[name] ?? 0;
      line(name, `worst ${ms} ms  (idle ${idle} ms, ${busy.counts[name]} calls)`);
    }
    line('device_add itself', `${busy.add.ms} ms, ok=${busy.add.ok}`);
    line('frames painted', busy.frames);
    line('worst gap between frames', `${busy.worstFrameGap} ms`);
    line('frames over 100 ms apart', busy.longFrames);
    if (!busy.add.ok) line('device_add refused', busy.add.error?.slice(0, 120));

    console.log('\n  READ IT LIKE THIS:');
    console.log('    - any command that is milliseconds when idle and SECONDS');
    console.log('      during the add is the freeze, and the lock it waits on is');
    console.log('      the thing to fix. audio_status matters most: the status');
    console.log('      strip polls it once a second, from the UI thread.');
    console.log('    - if every command stays fast, the freeze is in the WEBVIEW');
    console.log('      (rendering the new card), not in Rust, and the fix is a');
    console.log('      different one entirely.');
  } finally {
    kill();
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
