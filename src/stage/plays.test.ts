/**
 * ⛔ TASK-398F (owner, 2026-11-02): **the stage plays on macOS and stands still on Linux.** The
 * fleet's WebKit rule (`lib/paints3d.ts`) keeps 3D still in every WebKit because WebKitGTK can
 * draw WebGL in software while calling itself a GPU; macOS's WebKit always has a real one.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { stagePlays } from './plays';

const ua = (agent: string) => vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(agent);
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

describe('stagePlays — where the stage animates while a song plays (TASK-398F)', () => {
  it('plays in WebView2 (Windows) and in WKWebView (macOS), and stands still in WebKitGTK (Linux)', () => {
    composites(true);
    ua(WEBVIEW2);
    expect(stagePlays(), 'Windows').toBe(true);
    ua(WKWEBVIEW);
    expect(stagePlays(), 'macOS').toBe(true);
    ua(WEBKITGTK);
    expect(stagePlays(), 'Linux').toBe(false);
  });

  it('stands still in Chromium without 3D compositing, as the fleet rule says', () => {
    ua(WEBVIEW2);
    composites(false);
    expect(stagePlays()).toBe(false);
  });

  it('stands still on macOS too where WebKit cannot composite in 3D (no GPU at all)', () => {
    ua(WKWEBVIEW);
    composites(false);
    expect(stagePlays()).toBe(false);
  });

  it('stands still under the test builds’ ?flat, which holds the still path against the other', () => {
    ua(WKWEBVIEW);
    composites(true);
    window.history.replaceState(null, '', '/?flat');
    expect(stagePlays()).toBe(false);
  });
});
