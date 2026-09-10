#!/usr/bin/env node
/**
 * ⛔⛔ **DOES RONIN'S OWN CONSENT ACTUALLY OPEN THE DOOR?** — the DoD check for
 * the defect two independent reviews found first.
 *
 * ▶ `probe-webview.mjs` proves the **deny** path: with Ronin's consent at *no*,
 * the handler refuses immediately instead of leaving `getUserMedia` hanging.
 * ⚠ That proves the handler runs. It does **not** prove the other branch works —
 * and the other branch is the feature.
 *
 * # ⛔⛔ WHAT THIS CAUGHT, WHICH NOTHING ELSE COULD
 *
 * On 2026-09-10 this reported `refused` **with consent granted**, and
 * `media_consent` came back `handlerNeverRan`. ▶ The cause was in the WebView2
 * **user-data profile**: a permission decision saved there is answered from
 * disk, and the `PermissionRequested` event is **never raised at all**. One
 * recorded BLOCK — written by an earlier probe run, before
 * `SetSavesInProfile(false)` existed — made the microphone permanently
 * unopenable, across restarts, with nothing in the interface able to recover it.
 *
 * ⚠ **No unit test and no e2e could have seen that**, because it is a fact about
 * a file beside the installed application. `src-tauri/src/webview.rs` now resets
 * that state to DEFAULT — *"ask me"*, not *"allow"* — every time the window is
 * created.
 *
 * # ⚠ WHAT IT DOES TO YOUR MACHINE
 *
 * ⛔ **It opens the microphone for a fraction of a second and stops it.** Nothing
 * is recorded, nothing is written, nothing leaves the machine, and the consent is
 * set back to *no* before the process exits. ▶ It is not a CI gate for that
 * reason — run it by hand, at a phase gate, on a build you are about to ship.
 *
 * Usage: npm run probe:consent
 */

import { driveShippedApp } from './lib/shipped-app.mjs';

/** ⚠ Not 9223 or 9224 — the other two probes use those. */
const PORT = 9225;

const { page, kill } = await driveShippedApp(PORT);

try {
  const said = await page.evaluate(async () => {
    // ⛔ **The real seam**, not a stub: the same command the microphone button
    // calls, through the runtime the page really uses.
    // ⚠ `globalThis`, not `window`: this body is stringified and run in the
    // page, but ESLint lints it as the Node module it is written in.
    const internals = globalThis.__TAURI_INTERNALS__;
    if (internals === undefined) {
      return { outcome: 'noSeam', detail: 'no __TAURI_INTERNALS__ — is this a dev build?' };
    }

    const before = await internals.invoke('media_consent');
    await internals.invoke('media_consent_set', { yes: true });

    const asked = await Promise.race([
      navigator.mediaDevices
        .getUserMedia({ audio: true, video: false })
        .then((stream) => {
          const settings = stream.getAudioTracks()[0]?.getSettings() ?? {};
          // ⚠ Stopped the instant it arrives.
          for (const track of stream.getTracks()) track.stop();
          return { outcome: 'granted', detail: JSON.stringify(settings) };
        })
        .catch((error) => ({ outcome: 'refused', detail: `${error.name}: ${error.message}` })),
      new Promise((resolve) =>
        setTimeout(() => resolve({ outcome: 'hung', detail: 'no answer in 8000 ms' }), 8000),
      ),
    ]);

    const after = await internals.invoke('media_consent');
    // ⛔ Back to no, always — this must not leave a standing grant behind it.
    await internals.invoke('media_consent_set', { yes: false });
    return { before, after, ...asked };
  });

  console.log('');
  console.log(`  consent before        ${said.before}`);
  console.log(`  getUserMedia          ${said.outcome} — ${said.detail}`);
  console.log(`  consent after         ${said.after}`);
  console.log('');

  if (said.outcome === 'granted') {
    console.log("  ✅ RONIN'S OWN CONSENT OPENS THE DOOR.");
    console.log('');
    console.log('  ⚠ Read the settings above. `echoCancellation`, `noiseSuppression` and');
    console.log('    `autoGainControl` must all be true and `channelCount` must be 1 —');
    console.log('    that is what was REQUESTED AND GRANTED, and it is the only honest');
    console.log('    evidence this product has about the audio pipeline.');
    process.exitCode = 0;
  } else if (said.outcome === 'refused') {
    console.log('  ⛔⛔ REFUSED WITH CONSENT GRANTED.');
    console.log('');
    console.log('  ▶ If `consent after` reads `handlerNeverRan`, the WebView2 profile is');
    console.log('    answering from a saved decision and Ronin never sees the request.');
    console.log('    Check the profile beside the app:');
    console.log(
      '      %LOCALAPPDATA%\\com.havocsoftware.freally-ronin\\EBWebView\\Default\\Preferences',
    );
    console.log(
      '      profile.content_settings.exceptions.media_stream_mic  ("setting": 2 is BLOCK)',
    );
    process.exitCode = 1;
  } else if (said.outcome === 'hung') {
    console.log('  ⛔⛔ NO ANSWER AT ALL — the permission handler did not run.');
    console.log('    That is the state `src-tauri/src/webview.rs` exists to make impossible.');
    process.exitCode = 1;
  } else {
    console.log(`  ⚠ ${said.outcome} — ${said.detail}`);
    process.exitCode = 1;
  }
  console.log('');
} finally {
  kill();
}
