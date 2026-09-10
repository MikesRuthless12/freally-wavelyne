/**
 * ⛔⛔ **DRIVING THE SHIPPED BINARY, WRITTEN ONCE.**
 *
 * ▶ Two scripts launch `target/release/freally-wavelyne.exe` and attach to it over
 * the Chrome DevTools Protocol: `scripts/live-to-do.mjs`, which photographs it,
 * and `scripts/probe-webview.mjs`, which interrogates it. ⚠ The second was
 * written by copying the first, and the copied part is **the load-bearing
 * detail**: the debugger poll, the `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`
 * spawn, and the `contexts()[0] → pages()[0] ?? waitForEvent` dance that gets a
 * usable page out of a Tauri window.
 *
 * ⛔ **That sequence going subtly wrong is how a harness reports on a build it
 * never attached to.** One copy is the only way it cannot drift.
 *
 * ⚠ **Windows only, and that is not an oversight.** CDP here rides
 * `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, which is WebView2 — so the macOS and
 * Linux legs of anything built on this are read by a human out of the running
 * application, never assumed. See `Live-To-Do.md`.
 */

import { spawn } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { chromium } from 'playwright';

import { ROOT } from './files.mjs';

/** ⚠ The application takes a moment: audio devices, the plugin scan, the splash. */
export const READY_MS = 40_000;

/** Where the built application is, for both callers. */
export function shippedExe() {
  return join(ROOT, 'target', 'release', 'freally-wavelyne.exe');
}

/**
 * Waits for the webview to open a debugger on `port`.
 *
 * ⚠ Bounded rather than a bare loop: a build that never starts must fail with a
 * sentence rather than hang a CI job for ever.
 */
export async function waitForDebugger(port) {
  const deadline = Date.now() + READY_MS;
  for (;;) {
    try {
      const answer = await fetch(`http://127.0.0.1:${port}/json/version`);
      if (answer.ok) return;
    } catch {
      // ⚠ Not listening yet. The deadline below is what makes this terminate.
    }
    if (Date.now() > deadline) {
      throw new Error(`the webview never opened a debugger on ${port} within ${READY_MS} ms`);
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

/**
 * ⛔ **Launches the shipped application and hands back a usable page.**
 *
 * ⚠ Waits for `transport-play` rather than for `load`: the splash covers
 * everything at start-up and `domcontentloaded` fires long before the
 * application is the application.
 *
 * @returns `{ page, kill }` — call `kill()` in a `finally`, always.
 */
export async function driveShippedApp(port) {
  const exe = shippedExe();
  if (!existsSync(exe)) {
    throw new Error(`${exe} does not exist — run \`npm run tauri:build\` first`);
  }

  console.log(`▶ launching ${exe}`);
  const app = spawn(exe, [], {
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
    stdio: 'ignore',
  });

  await waitForDebugger(port);
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const context = browser.contexts()[0];
  const page = context.pages()[0] ?? (await context.waitForEvent('page'));
  await page.waitForLoadState('domcontentloaded');
  await page.waitForSelector('[data-testid="transport-play"]', { timeout: READY_MS });

  return {
    page,
    kill: () => {
      app.kill();
    },
  };
}

/**
 * ⛔ **Replaces a named section of `Live-To-Do.md`, or adds it at the top.**
 *
 * ⚠ **Matched by a heading pattern rather than by exact text**, so a section is
 * replaced rather than accumulated when the version or the date in its heading
 * changes. ▶ That is how the previous walkthrough would otherwise have survived
 * a version bump and sat under the new one, both looking current.
 */
export function replaceSection(headingPattern, section) {
  const doc = join(ROOT, 'Live-To-Do.md');
  const existing = readFileSync(doc, 'utf8');
  const previous = headingPattern.exec(existing);
  const at = previous === null ? -1 : previous.index;
  const next = at === -1 ? -1 : existing.indexOf('\n## ', at + previous[0].length);
  const updated =
    at === -1
      ? `${section}\n${existing}`
      : existing.slice(0, at) + section + (next === -1 ? '' : existing.slice(next + 1));
  writeFileSync(doc, updated);
}
