/**
 * ⛔ The fleet's WebKit rule, the engine's half (TASK-385; Freally Flipcopy's `warp.test.ts` case,
 * carried): **3D only in Chromium with 3D compositing — WebKit never**, because there a software
 * GPU cannot be told from a real one.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { paints3d } from './paints3d';

/** This window's agent, as the engine names itself. */
const ua = (agent: string) => vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(agent);

/** The engine's answer to `(-webkit-transform-3d)`: whether it composites in 3D. */
const composites = (on: boolean) =>
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query === '(-webkit-transform-3d)' ? on : false,
  }));

const WEBKITGTK =
  'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15';
const WKWEBVIEW =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const WEBVIEW2 =
  'Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36 Edg/140.0';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  window.history.replaceState(null, '', '/');
});

describe('paints3d — the fleet’s WebKit rule', () => {
  it('is never true in WebKit, even where it composites: a software GPU cannot be told there', () => {
    composites(true);
    ua(WEBKITGTK);
    expect(paints3d(), 'WebKitGTK, even composited').toBe(false);
    ua(WKWEBVIEW);
    expect(paints3d(), 'WKWebView').toBe(false);
    ua(WEBVIEW2);
    expect(paints3d(), 'WebView2 (Chromium)').toBe(true);
  });

  it('is false in Chromium too where it cannot composite in 3D, and under the test builds’ ?flat', () => {
    ua(WEBVIEW2);
    composites(false);
    expect(paints3d()).toBe(false);
    composites(true);
    expect(paints3d()).toBe(true);
    window.history.replaceState(null, '', '/?flat');
    expect(paints3d()).toBe(false);
  });
});
