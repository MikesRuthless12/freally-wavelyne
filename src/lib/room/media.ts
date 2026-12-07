/**
 * ⛔⛔ **CAN THIS WEBVIEW DO MEDIA AT ALL?** — PRE-9.5-PROBE.
 *
 * ▶ Phase 9.5's media rides the **webview's own** WebRTC stack — owner's
 * decision, 2026-09-09: *"use the webview WebRTC, don't add Rust codecs"*. That
 * buys zero new dependencies and it moves the whole risk into one place:
 * **whether the installed webview offers the APIs at all.**
 *
 * # ⛔⛔ THE SECURE-CONTEXT TRAP, AND WHY IT IS DEV-FINE / INSTALLED-SILENT
 *
 * `navigator.mediaDevices` is **undefined outside a secure context**, and what
 * counts as one differs by platform — in this product, by the scheme the
 * installed build loads from. `main.rs`'s own `allowed_origin` records it:
 *
 * | Windows | `http://tauri.localhost` | ✅ Chromium trusts any `*.localhost` host |
 * | macOS / Linux | `tauri://localhost` | ⚠ a **custom scheme**, which WebKit does not treat as secure automatically |
 *
 * ⚠ **A dev build is fine on every platform** because `tauri dev` serves over
 * `http://127.0.0.1:1420`, which is secure by origin. ▶ So this can be true on
 * the machine that wrote the code and false in the installer that ships — the
 * same shape as `[[lesson-bundled-resources-and-up-dir]]`, which this project has
 * already been bitten by.
 *
 * ✅ **Linux is answered**: `wry` registers its scheme with WebKitGTK's
 * `register_uri_scheme_as_secure`. ⛔ **macOS is the open question** — the
 * WKWebView path uses `setURLSchemeHandler` with no corresponding registration.
 *
 * # ⛔ AND THE THIRD QUESTION IS A **PHASE 9** QUESTION, NOT A 9.5 ONE
 *
 * `WebKitSettings:enable-webrtc` defaults to **false** in many distribution
 * builds and `wry` sets neither it nor `enable-media-stream`. If it is off in
 * the WebKitGTK a user has, **Phase 9's already-shipped data channel is dead on
 * that machine** — and no gate in this repository can see it, because Playwright
 * is Chromium-only and `ci:linux` drives no webview at all.
 *
 * # ⚠ WHY THIS IS THREE SEPARATE FACTS AND NOT ONE BOOLEAN
 *
 * ⛔ **Each one fails differently and a producer has to be told which.** No
 * secure context is a packaging bug to report; no `mediaDevices` on a machine
 * that IS in a secure context is a webview build without media support; no
 * `RTCPeerConnection` means the room itself cannot work and camera is beside the
 * point. ▶ A single *"media unavailable"* would send all three to the same
 * useless sentence.
 */

/** The three expressions, as three answers. */
export interface MediaSupport {
  /**
   * ⛔ `window.isSecureContext`. False here means `mediaDevices` is undefined
   * **because of the scheme**, not because the webview lacks the feature.
   */
  readonly secureContext: boolean;
  /** ⚠ `typeof navigator.mediaDevices` — the camera and microphone door. */
  readonly mediaDevices: boolean;
  /**
   * ⛔ `typeof RTCPeerConnection`. ⚠ **Phase 9 already depends on this**, so a
   * `false` is a report about the shipped room, not about Phase 9.5.
   */
  readonly webrtc: boolean;
}

/**
 * ⛔ **What is missing, named** — or `null` when nothing is.
 *
 * ⚠ Ordered by which fact **explains** the others: a missing secure context is
 * the reason `mediaDevices` is absent, so reporting `noMediaDevices` there would
 * point a producer at the wrong thing entirely.
 */
export type MediaGap = 'insecureContext' | 'noMediaDevices' | 'noWebrtc';

/**
 * Reads the three facts out of whatever this really is.
 *
 * ⚠ **Every access is guarded.** This runs in Playwright's Chromium, in three
 * OS webviews and in Vitest's jsdom, and `navigator` exists in all of them with
 * different things on it. ▶ A throw here would be swallowed by the room's
 * existing catch arms into a generic problem — which is exactly the silence this
 * module was written to break.
 */
export function mediaSupport(): MediaSupport {
  const secureContext = typeof window !== 'undefined' && window.isSecureContext === true;
  const mediaDevices =
    typeof navigator !== 'undefined' &&
    // ⚠ `navigator.mediaDevices` is genuinely `undefined` rather than absent, so
    // `in` would answer the wrong question on some builds.
    typeof navigator.mediaDevices !== 'undefined' &&
    typeof navigator.mediaDevices.getUserMedia === 'function';
  const webrtc = typeof RTCPeerConnection !== 'undefined';
  return { secureContext, mediaDevices, webrtc };
}

/**
 * ⛔ The one thing to tell a producer, or `null` when there is nothing to tell.
 *
 * ⚠ **`webrtc` is checked first** because it is the biggest claim: without it
 * there is no room at all, and a camera message over a room that cannot form
 * would be answering a question nobody asked yet.
 */
export function mediaGap(support: MediaSupport = mediaSupport()): MediaGap | null {
  if (!support.webrtc) return 'noWebrtc';
  if (!support.secureContext) return 'insecureContext';
  if (!support.mediaDevices) return 'noMediaDevices';
  return null;
}

/**
 * ⛔⛔ **THE ONE PLACE THAT ASKS WHETHER THERE IS A `mediaDevices` AT ALL.**
 *
 * ⚠ The guard was hand-rolled at three call sites in the first draft, each
 * slightly different — which is how a triple diverges. ▶ `getUserMedia` on an
 * `undefined` `mediaDevices` throws a `TypeError`, and `problemFor` maps that to
 * `unavailable`: **the packaging, not the machine**. Throwing the same
 * `TypeError` here keeps every caller on one failure path.
 *
 * @throws {TypeError} when this webview has no media door at all.
 */
export function requireMediaDevices(): MediaDevices {
  if (typeof navigator === 'undefined' || navigator.mediaDevices === undefined) {
    throw new TypeError('navigator.mediaDevices is undefined');
  }
  return navigator.mediaDevices;
}
