/**
 * ⛔⛔ **WHETHER THIS ENGINE CAN BE TRUSTED TO DRAW IN 3D** — the fleet's WebKit rule (*THE WEBKIT
 * LEG*, owner 2026-10-24), ported from Freally Flipcopy's `src/fx/warp.ts` `paints3d()` exactly:
 * the stage's half is Phase M3's TASK-385, and Phase MR's TASK-532 asks every other surface the
 * same question here.
 *
 * ▶ **What WebKit taught the fleet** (Flipcopy's TASK-097, its WebKit leg, 2026-10-11 to 10-24):
 *
 * - **Without accelerated compositing** — WebKitGTK with hardware acceleration off (an older
 *   laptop, a VM, no GPU driver), headless WebKit: `(-webkit-transform-3d)` is false — the engine
 *   **paints a composited layer wrong**: a CSS 3D plane at the wrong size, and a focus ring that
 *   belongs on an element painted off it — or, over a WebGL canvas, **under** it. Measured for the
 *   stage on 2026-10-31 (TASK-385, Playwright's WebKit 2359): a focusable section's 2 px inset
 *   outline over its WebGL2 canvas drew **0** of its 2,784 pixels in WebKit, all of them in
 *   Chromium.
 * - **With it, WebKit may still be drawing every frame on the processor**: Mesa's software OpenGL
 *   (llvmpipe) — one page at 250–370 % CPU, frozen for seconds, its process crashing (the CI
 *   container) — and it cannot be told from a GPU, because WebKit names every renderer "Apple
 *   GPU" / "WebKit WebGL". A perpetual 3D animation (Flipcopy's turning title) held a whole page at
 *   11–14 frames a second there instead of 60.
 *
 * So ⛔ **3D only in Chromium (WebView2, Windows' webview) with 3D compositing**, and **WebKit
 * (WKWebView on macOS, WebKitGTK on Linux) never**. Chromium paints a perspective well with or
 * without a GPU (Skia), and on Windows the stage's frames are measured (the app leg's frame
 * benchmark).
 *
 * ▶ The test builds take `?flat` ([`heldFlat`]), so a Chromium run can hold the WebKit path
 * against the other. ⚠ `isWebKit`, `isMacWebKit` and `composites3d` are the rule's parts, for
 * the one place that widens it (`stage/plays.ts`): one sniff and one query in the fleet.
 */
export function paints3d(): boolean {
  if (heldFlat() || isWebKit()) return false;
  return typeof matchMedia !== 'function' || composites3d();
}

/**
 * ⚠ **The test builds' `?flat`**, which holds the still, flat path against the other in a
 * Chromium run. Never in the shipped build: `MODE` is replaced at build time, and this with it.
 */
export function heldFlat(): boolean {
  if (import.meta.env.MODE === 'production' || typeof location === 'undefined') return false;
  return new URLSearchParams(location.search).has('flat');
}

/**
 * WebKit itself (WKWebView, WebKitGTK), not a Chromium that names it in its user agent. ⚠ jsdom's
 * agent (`… AppleWebKit/537.36 (KHTML, like Gecko) jsdom/…`) reads as WebKit too, so a component
 * test that means WebView2 says so at its own call site.
 */
export function isWebKit(): boolean {
  const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  return /AppleWebKit/.test(ua) && !/Chrome|Chromium|Edg\//.test(ua);
}

/** ⛔ **WKWebView**: WebKit itself on a Mac — the one WebKit that always has a real GPU (TASK-398F). */
export function isMacWebKit(): boolean {
  const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  return isWebKit() && /Macintosh|Mac OS X/.test(ua);
}

/** The engine composites in 3D: false where there is no GPU at all, or nothing to ask. */
export function composites3d(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(-webkit-transform-3d)').matches;
}
