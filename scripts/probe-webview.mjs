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
    const facts = await page.evaluate(() => ({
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

    // ⛔ Only worth asking when the door is there at all — a `getUserMedia` on
    // `undefined` throws a TypeError that says nothing about permission.
    const asking = facts.getUserMedia
      ? askForAMicrophone(page)
      : Promise.resolve({ outcome: 'unreachable', detail: 'navigator.mediaDevices is undefined' });

    // ⛔ **A picture of whatever is on screen WHILE the ask is outstanding.**
    // ⚠ "It did not answer" and "a permission dialog is showing" are the same
    // observation from JavaScript and completely different facts about the
    // product — and only one of them means a human was asked.
    await new Promise((r) => setTimeout(r, 2_500));
    const { writeFileSync: write } = await import('node:fs');
    write(join(root, 'private', 'live-to-do', 'probe-permission.png'), await page.screenshot());

    const microphone = await asking;

    return { ...facts, microphone };
  } finally {
    app.kill();
  }
}

/**
 * ⛔⛔ **PRESENT IS NOT GRANTED, AND THAT IS THE WHOLE QUESTION.**
 *
 * ▶ `typeof navigator.mediaDevices === 'object'` says the door exists. ⚠ In an
 * **embedded** webview the host application is what decides whether it opens,
 * and the documented failure is that it **denies with no prompt and no error**
 * unless a permission handler is installed. ⛔ So the only honest way to know
 * whether Ronin needs to install one on Windows is to ask for a microphone in
 * the shipped binary and see what comes back.
 *
 * ⚠ **Bounded, because a prompt is a legitimate answer that never settles.** If
 * a WebView2 permission dialog appears and nobody clicks it, the promise hangs
 * for ever — so a timeout here does not mean *broken*, it means *a human was
 * asked*, and that is reported as its own outcome rather than as a failure.
 *
 * ⚠ **`NotFoundError` is a PASS for this question.** It means the permission
 * layer let the call through and the device layer found no microphone, which is
 * what a machine with no microphone should say.
 */
async function askForAMicrophone(page) {
  return await page.evaluate(async () => {
    const ASKED_MS = 6_000;
    try {
      const answer = await Promise.race([
        navigator.mediaDevices
          .getUserMedia({ audio: true, video: false })
          .then((stream) => {
            for (const track of stream.getTracks()) track.stop();
            return { outcome: 'granted', detail: 'a real microphone track was handed over' };
          })
          .catch((error) => ({
            outcome: error.name === 'NotFoundError' ? 'noDevice' : 'refused',
            detail: `${error.name}: ${error.message}`,
          })),
        new Promise((resolve) =>
          setTimeout(
            () => resolve({ outcome: 'prompted', detail: `no answer in ${ASKED_MS} ms` }),
            ASKED_MS,
          ),
        ),
      ]);
      return answer;
    } catch (error) {
      return { outcome: 'threw', detail: String(error) };
    }
  });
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
console.log(`  microphone          ${found.microphone.outcome} — ${found.microphone.detail}`);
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
| \`getUserMedia({ audio: true })\` | ${mark(found.microphone.outcome === 'granted' || found.microphone.outcome === 'refused' || found.microphone.outcome === 'noDevice')} **${found.microphone.outcome}** — ${found.microphone.detail} |

⛔⛔ **THE LAST ROW IS THE ONE THAT MATTERS, AND IT IS THE REASON
\`src-tauri/src/webview.rs\` EXISTS.** ▶ Before TASK-109A installed a permission
handler, this row read **\`prompted — no answer in 6000 ms\`**: the call never
resolved, never rejected, and a screenshot taken 2.5 s in showed **no dialog of
any kind**. ⚠ An embedded webview leaves the request hanging unless the host
answers it, and every catch arm in \`src/lib/room/\` would have folded that into
a generic problem — a camera button that does nothing, with nothing in any log.

✅ **\`refused\` is a PASS here.** Ronin's own consent starts at *no*, so the
handler denying is the handler **working**. \`granted\` appears once the producer
has pressed the microphone button; \`noDevice\` means the permission layer let the
call through and the machine has no microphone. ⛔ **\`prompted\` is the failure**,
and it is what a regression in \`webview.rs\` would look like.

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
