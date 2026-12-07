/**
 * ⛔⛔ **THE INTRO FIRST, THEN THE APP** — TASK-963 (the owner, 2026-11-18, fleet-wide, having
 * watched Freally MIDI Master start: *"it should be the intro, then the app opens, not open the app
 * and the intro at the same time"*; *"every app should do the same"*).
 *
 * ▶ Wavelyne's window is never behind its intro. Five files hold that, and this pins each:
 *
 *   - `tauri.conf.json` builds the main window hidden;
 *   - `main.rs`'s `hand_over` is the one place it is shown, and closes the intro's window first;
 *   - setup reaches `hand_over` on every path: the intro's own call, the watchdog behind it, or at
 *     once when no intro plays;
 *   - `Splash.tsx` calls `splash_finished` only once its fade is over;
 *   - a panel window left open last time waits for the hand-over (`Reopening`, tested in Rust).
 *
 * ⚠ And *Skip the splash screen* is read from the app's own `preferences.json`, never from the
 * intro page's storage, so a skipped start never waits on the intro's webview (MIDI Master's
 * TASK-263).
 *
 * ⚠ A pin on the sources, because the order lives in the shell: the window events cannot be
 * produced without a desktop. The app leg's `@shell.splash` watches the same on the release build.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = join(__dirname, '..', '..');
const MAIN_RS = readFileSync(join(ROOT, 'src-tauri', 'src', 'main.rs'), 'utf8');
const CONF = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8')) as {
  app: { windows: { label?: string; visible?: boolean }[] };
};
const SPLASH_TSX = readFileSync(join(__dirname, 'Splash.tsx'), 'utf8');

/** The body of a top-level Rust function in `main.rs` (its line, to the next `}` at column 0). */
function rustFn(name: string): string {
  const found = new RegExp(`\\nfn ${name}\\([\\s\\S]*?\\n\\}\\n`).exec(MAIN_RS);
  expect(found, `main.rs has no fn ${name}`).not.toBeNull();
  return found?.[0] ?? '';
}

describe('the intro first, then the app', () => {
  it('⛔ the main window is built hidden', () => {
    const main = CONF.app.windows.find((window) => (window.label ?? 'main') === 'main');
    expect(main?.visible).toBe(false);
  });

  it('⛔ the hand-over closes the intro’s window, then shows the app’s', () => {
    const body = rustFn('hand_over');
    const closed = body.indexOf('splash.close()');
    // ⚠ Any `.show()`, however written: nothing is shown before the intro's window is closed.
    const shown = body.search(/\.show\(\)/);
    expect(body).toContain('get_webview_window(SPLASH_WINDOW)');
    expect(body).toContain('get_webview_window(MAIN_WINDOW)');
    expect(closed).toBeGreaterThan(-1);
    expect(shown).toBeGreaterThan(closed);
    // ⚠ And the panels left open last time come after the main window, never under the intro.
    expect(body.indexOf('reopen_panels(')).toBeGreaterThan(shown);
  });

  it('⛔ nothing else shows the main window', () => {
    // Every `.show()` outside the hand-over is a detached panel's, opened by `panel_detach`.
    const shows = [...MAIN_RS.matchAll(/^(?!\s*\/\/).*\.show\(\)/gm)].map((match) => match.index);
    const handOver = MAIN_RS.indexOf(rustFn('hand_over'));
    const detach = MAIN_RS.indexOf(rustFn('panel_detach'));
    const inside = (at: number, start: number, body: string) =>
      at >= start && at < start + body.length;
    for (const at of shows) {
      expect(
        inside(at, handOver, rustFn('hand_over')) || inside(at, detach, rustFn('panel_detach')),
        `a .show() at offset ${at} outside hand_over and panel_detach`,
      ).toBe(true);
    }
    // ⚠ And `panel_detach` opens only panels: its window is `panel_label`'s.
    expect(rustFn('panel_detach')).toContain('panel_label(&region)');
  });

  it('⛔ every start reaches the hand-over: the intro’s call, its watchdog, or at once', () => {
    expect(rustFn('splash_finished')).toContain('hand_over(&app)');
    const setup = /let deadline = should_play_splash\(\)[\s\S]*?\n\s*\}\n\s*Ok\(\(\)\)/.exec(
      MAIN_RS,
    )?.[0];
    expect(setup, 'setup no longer decides the hand-over').toBeDefined();
    // The watchdog, behind a page that never called.
    expect(setup).toMatch(/run_on_main_thread\(move \|\| hand_over\(&inner\)\)/);
    // No intro, or it could not open: the app at once, still through the hand-over.
    expect(setup).toMatch(/\} else \{[\s\S]*hand_over\(&handle\);/);
    expect(setup).not.toContain('.show()');
  });

  it('⛔ the intro hands over only once its fade is over', () => {
    // The scan's hold (its sweeps, or the still under reduced motion), then the fade, then the call.
    const hold = /const hold = setTimeout\([\s\S]*?scanLength\(/.exec(SPLASH_TSX)?.[0];
    expect(hold, 'Splash.tsx has no hold before its hand-over').toBeDefined();
    const leaving = hold?.indexOf('setLeaving(true)') ?? -1;
    const called = hold?.indexOf("callBackend('splash_finished')") ?? -1;
    expect(leaving).toBeGreaterThan(-1);
    expect(called).toBeGreaterThan(leaving);
    expect(hold).toMatch(/\}, LEAVE_MS\);/);
    // ⚠ The one call: nothing else in the page hands over early.
    expect(SPLASH_TSX.match(/callBackend\('splash_finished'\)/g)).toHaveLength(1);
  });

  it('⛔ whether the intro plays is the app’s own record (first run only), read before any intro window opens', () => {
    // The fleet's intro of 2026-12-04: it plays once, on the very first start, and never again;
    // there is no Skip setting any more (`prefs::splash_plays`, the `splashSeen` record).
    const decide = rustFn('should_play_splash');
    expect(decide).toContain('store::read_document(store::PREFERENCES_FILE)');
    expect(decide).toContain('splash_plays');
    expect(decide).not.toMatch(/localStorage|get_webview_window|SKIP_SPLASH/);
    // ⚠ And it is asked before the intro's window is made: a start that skips it opens none.
    expect(MAIN_RS).toMatch(/should_play_splash\(\)\.then\(\|\| open_splash\(&handle\)\)/);
  });
});
