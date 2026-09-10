#!/usr/bin/env node
/**
 * ⛔⛔ **WHAT THE INSTALLED WEBVIEW ACTUALLY OFFERS** — PRE-9.5-PROBE.
 *
 * ▶ Phase 9.5's media rides the webview's own WebRTC stack, so three
 * expressions decide whether the whole phase is possible on a given platform:
 *
 *   1. `window.isSecureContext`
 *   2. `typeof navigator.mediaDevices`
 *   3. `typeof RTCPeerConnection`
 *
 * # ⛔⛔ WHY THIS CANNOT BE ANSWERED BY ANY EXISTING GATE
 *
 * ⚠ **A dev build answers a different question.** `tauri dev` serves over
 * `http://127.0.0.1:1420`, which is a secure origin everywhere — while the
 * installed build loads from `main.rs`'s `allowed_origin`: `http://tauri.localhost`
 * on Windows (Chromium trusts any `*.localhost`, so it is fine) and
 * `tauri://localhost` elsewhere, **a custom scheme WebKit does not treat as
 * secure automatically**. So `navigator.mediaDevices` can be `undefined` in the
 * shipped application on macOS and Linux and present on every developer's
 * machine — dev-fine / installed-silent, the shape this project has been bitten
 * by twice.
 *
 * ⛔ And `navigator.mediaDevices.getUserMedia(...)` on `undefined` throws a
 * `TypeError` that the room's existing catch arms fold into a generic problem.
 * **Nobody would see a cause.**
 *
 * # ⚠ WHAT THIS SCRIPT CAN AND CANNOT DO
 *
 * ▶ It drives the **installed Windows binary** over the Chrome DevTools
 * Protocol, which is how `scripts/live-to-do.mjs` already reaches it, and writes
 * the answer into `Live-To-Do.md`.
 *
 * ⛔ **It cannot answer macOS or Linux.** CDP here depends on
 * `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, which is WebView2 and therefore
 * Windows only. ▶ Those two legs are read by a human out of **Settings →
 * Collaboration**, which renders the same three facts from
 * `src/lib/room/media.ts` — the same code, in the real build, on the real
 * machine. This script writes those rows as `☐`, never as an assumption.
 *
 * Usage: node scripts/probe-webview.mjs
 */

import { spawn } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { chromium } from 'playwright';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');

/** ⚠ Not 9223 — `live-to-do.mjs` uses that, and the two must be runnable together. */
const PORT = 9224;
const READY_MS = 40_000;

async function waitForDebugger() {
  const deadline = Date.now() + READY_MS;
  for (;;) {
    try {
      const answer = await fetch(`http://127.0.0.1:${PORT}/json/version`);
      if (answer.ok) return;
    } catch {
      // ⚠ Not yet listening. The deadline below is what makes this terminate.
    }
    if (Date.now() > deadline) {
      throw new Error(`the webview never opened a debugger on ${PORT} within ${READY_MS} ms`);
    }
    await new Promise((r) => setTimeout(r, 250));
  }
}

async function probe() {
  const exe = join(root, 'target', 'release', 'freally-ronin.exe');
  if (!existsSync(exe)) {
    throw new Error(`${exe} does not exist — run \`npm run tauri:build\` first`);
  }

  console.log(`▶ launching ${exe}`);
  const app = spawn(exe, [], {
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
    stdio: 'ignore',
  });

  try {
    await waitForDebugger();
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.waitForEvent('page'));
    await page.waitForLoadState('domcontentloaded');
    await page.waitForSelector('[data-testid="transport-play"]', { timeout: READY_MS });

    // ⛔ **The three expressions, evaluated in the shipped webview.** ⚠ `origin`
    // and the user agent come too, because when an answer is `false` the very
    // next question is *"loaded from what?"* and a second run to find out is a
    // second chance to run it against a different build.
    return await page.evaluate(() => ({
      // ⚠ `globalThis` rather than `window`: this body is stringified and run in
      // the page, but ESLint lints it as the Node module it is written in, where
      // `window` is not a global. `globalThis` is correct in both.
      origin: globalThis.location.origin,
      protocol: globalThis.location.protocol,
      isSecureContext: globalThis.isSecureContext === true,
      mediaDevices: typeof navigator.mediaDevices,
      getUserMedia:
        typeof navigator.mediaDevices !== 'undefined' &&
        typeof navigator.mediaDevices.getUserMedia === 'function',
      getDisplayMedia:
        typeof navigator.mediaDevices !== 'undefined' &&
        typeof navigator.mediaDevices.getDisplayMedia === 'function',
      rtcPeerConnection: typeof RTCPeerConnection,
      userAgent: navigator.userAgent,
    }));
  } finally {
    app.kill();
  }
}

function mark(ok) {
  return ok ? '✅' : '❌';
}

const found = await probe();

const verdict =
  found.rtcPeerConnection === 'undefined'
    ? '⛔⛔ NO WebRTC — Phase 9’s data channel cannot form on this build'
    : !found.isSecureContext
      ? '⛔⛔ NOT A SECURE CONTEXT — getUserMedia will refuse, whatever else is true'
      : !found.getUserMedia
        ? '⛔ SECURE, BUT NO getUserMedia — a webview built without media support'
        : '✅ CAMERA AND MICROPHONE ARE REACHABLE IN THE INSTALLED BUILD';

console.log('');
console.log(`  origin              ${found.origin}`);
console.log(`  isSecureContext     ${mark(found.isSecureContext)} ${found.isSecureContext}`);
console.log(
  `  navigator.mediaDevices  ${mark(found.mediaDevices !== 'undefined')} ${found.mediaDevices}`,
);
console.log(`  getUserMedia        ${mark(found.getUserMedia)} ${found.getUserMedia}`);
console.log(`  getDisplayMedia     ${mark(found.getDisplayMedia)} ${found.getDisplayMedia}`);
console.log(
  `  RTCPeerConnection   ${mark(found.rtcPeerConnection !== 'undefined')} ${found.rtcPeerConnection}`,
);
console.log('');
console.log(`  ${verdict}`);
console.log('');

const section = `## ⛔⛔ PRE-9.5-PROBE — WHAT THE INSTALLED WEBVIEW OFFERS

⚠ Written by \`scripts/probe-webview.mjs\` on ${new Date().toISOString()}.

▶ **Phase 9.5's media rides the webview's own WebRTC stack**, so these three
expressions decide whether the phase is possible at all on a platform. ⛔ A
\`tauri dev\` build cannot answer them: it serves over \`http://127.0.0.1:1420\`,
which is a secure origin everywhere, while the installed build loads from the
scheme \`main.rs\`'s \`allowed_origin\` names.

### ✅ Windows — measured, not assumed

| Fact | Answer |
|---|---|
| origin | \`${found.origin}\` |
| \`window.isSecureContext\` | ${mark(found.isSecureContext)} \`${found.isSecureContext}\` |
| \`typeof navigator.mediaDevices\` | ${mark(found.mediaDevices !== 'undefined')} \`${found.mediaDevices}\` |
| \`getUserMedia\` | ${mark(found.getUserMedia)} \`${found.getUserMedia}\` |
| \`getDisplayMedia\` | ${mark(found.getDisplayMedia)} \`${found.getDisplayMedia}\` |
| \`typeof RTCPeerConnection\` | ${mark(found.rtcPeerConnection !== 'undefined')} \`${found.rtcPeerConnection}\` |

**${verdict}**

### ☐ macOS — NOT ANSWERED, and it gates TASK-109, 110 and 111 there

⛔⛔ **This needs Apple hardware that does not exist on this machine**, and an
**installed** build rather than \`tauri dev\`. ▶ \`wry\`'s WKWebView path uses
\`setURLSchemeHandler\` with **no** call registering \`tauri://\` as a secure
scheme, so \`navigator.mediaDevices\` may be \`undefined\` in the shipped app.

- ☐ Install the macOS build. Open **Settings → Collaboration**.
- ☐ Read the **What this machine can do** block. Write the three answers here.
- ☐ ⛔ If *secure context* is ❌: the fix is (1) patch \`wry\` to register the
      scheme as secure, or (2) force \`http://tauri.localhost\` on non-Windows —
      ⛔⛔ **and if (2), \`allowed_origin()\` in \`main.rs\` MUST change with it or
      every meter in the product goes dead on that platform.**

### ☐ Linux — NOT ANSWERED, and one row is a PHASE 9 BUG REPORT

✅ The secure-context half is expected to pass: \`wry\` calls
\`register_uri_scheme_as_secure\` on the WebKitGTK path. ⛔ **The WebRTC row is
the one that matters and nobody has ever run it.**

▶ \`WebKitSettings:enable-webrtc\` and \`:enable-media-stream\` default to
**false** in many distribution builds, and \`wry\`'s \`set_webview_settings\`
touches neither. ⚠ If WebRTC is off in the WebKitGTK a user has, **Phase 9's
already-shipped data channel is dead on that machine** — and no gate here can
see it: Playwright is Chromium-only and \`ci:linux\` drives no webview.

- ☐ Install the AppImage or deb on a real desktop — ideally one GNOME and one KDE.
- ☐ **Settings → Collaboration**, read the three answers, write them here.
- ☐ ⛔ If \`RTCPeerConnection\` is ❌, **stop and file it against Phase 9**, not 9.5.

`;

const doc = join(root, 'Live-To-Do.md');
const existing = readFileSync(doc, 'utf8');
const previous = /^## ⛔⛔ PRE-9\.5-PROBE/m.exec(existing);
const at = previous === null ? -1 : previous.index;
const next = at === -1 ? -1 : existing.indexOf('\n## ', at + previous[0].length);
const updated =
  at === -1
    ? `${section}\n${existing}`
    : existing.slice(0, at) + section + (next === -1 ? '' : existing.slice(next + 1));
writeFileSync(doc, updated);
console.log('✔ the probe is written into Live-To-Do.md, with macOS and Linux left as ☐');
